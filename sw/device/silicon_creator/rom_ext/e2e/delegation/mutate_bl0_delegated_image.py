#!/usr/bin/env python3
# Copyright lowRISC contributors (OpenTitan project).
# Licensed under the Apache License, Version 2.0, see LICENSE for details.
# SPDX-License-Identifier: Apache-2.0
"""Mutate and re-sign an Option 2 delegated BL0 image for negative E2E tests.

This test-only post-processor modifies specific fields in a valid Option 2
`DLGC` delegation chain (or outer BL0 manifest) that `opentitantool`'s strict
production validator intentionally refuses to emit, then re-signs every
affected certificate tier and the outer BL0 payload with real ECDSA P-256
private keys via `opentitantool ecdsa sign`.

Supports `--zero-cert-sig` exclusively for the negative test proving that
ROM_EXT rejects all-zero certificate signatures even in RMA lifecycle.
"""

import argparse
import hashlib
import json
import os
import struct
import subprocess
import tempfile

MANIFEST_ECDSA_SIG_OFF = 0
MANIFEST_USAGE_CONSTRAINTS_OFF = 384
MANIFEST_SIGNED_REGION_END_OFF = 828
MANIFEST_LENGTH_OFF = 832
MANIFEST_VERSION_MAJOR_OFF = 836
MANIFEST_SECVER_OFF = 844
MANIFEST_EXT_TABLE_OFF = 904
MANIFEST_EXT_SPX_SIG_IDX = 1
MANIFEST_EXT_SPX_SIG_ENTRY_OFF = (
    MANIFEST_EXT_TABLE_OFF + MANIFEST_EXT_SPX_SIG_IDX * 8
)
MANIFEST_EXT_DLGC_IDX = 8
MANIFEST_EXT_DLGC_ENTRY_OFF = MANIFEST_EXT_TABLE_OFF + MANIFEST_EXT_DLGC_IDX * 8
MANIFEST_EXT_DLGS_IDX = 9
MANIFEST_EXT_DLGS_ENTRY_OFF = MANIFEST_EXT_TABLE_OFF + MANIFEST_EXT_DLGS_IDX * 8

EXT_ID_SPX_SIG = 0xad77f84a
EXT_ID_DLGC = 0xcb49a2b1
EXT_NAME_DLGC = b"DLGC"
EXT_ID_DLGS = 0xb6ea8a5c
EXT_NAME_DLGS = b"DLGS"

SPX_SIG_HEADER_SIZE = 8
SPX_KEY_SIZE = 32
SPX_SIG_SIZE = 7856
DLGS_HEADER_SIZE = 12
DLGS_ENTRY_SIZE = SPX_KEY_SIZE + SPX_SIG_SIZE

DLGC_HEADER_SIZE = 12
CERT_SIZE = 252
CERT_SIGNED_AREA_SIZE = 188
CERT_SIG_SIZE = 64

CERT_OFF_CERT_TYPE = 0
CERT_OFF_ISSUER_KEY_ID = 8
CERT_OFF_DELEGATE_KEY_ALG = 12
CERT_OFF_TARGET_ID = 80
CERT_OFF_MIN_SECVER = 84
CERT_OFF_MAX_SECVER = 88
CERT_OFF_ALLOWED_SLOTS = 92
CERT_OFF_EXPIRATION_EPOCH = 96
CERT_OFF_KEY_DOMAIN = 156
CERT_OFF_KEY_DIVERSIFIER = 160
CERT_OFF_ISSUER_SIG = 188

PREIMAGE_PREFIX = b"OT-DLGC-v1\x00\x00"


def parse_tier_val(spec: str) -> tuple[int, int]:
    tier_s, val_s = spec.split(":", 1)
    return int(tier_s, 0), int(val_s, 0)


def get_ecdsa_key_id(opentitantool: str, key_path: str) -> int:
    """Return the 32-bit ECDSA P-256 key ID (`x[0]` in LE), matching C."""
    proc = subprocess.run(
        [
            opentitantool,
            "--rcfile=",
            "--format=json",
            "ecdsa",
            "key",
            "show",
            key_path,
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    info = json.loads(proc.stdout)
    otp_hex = info["otp_encoded"]
    if otp_hex.startswith("0x") or otp_hex.startswith("0X"):
        otp_hex = otp_hex[2:]
    raw_yx = bytes.fromhex(otp_hex)
    assert len(raw_yx) == 64, f"Unexpected otp_encoded length {len(raw_yx)}"
    # otp_encoded is big-endian (Y || X); little-endian X word 0 is last 4 bytes reversed.
    x_le = raw_yx[32:64][::-1]
    return struct.unpack_from("<I", x_le, 0)[0]


def sign_digest(opentitantool: str, key_path: str, digest_bytes: bytes,
                tmpdir: str, tag: str) -> bytes:
    assert len(digest_bytes) == 32
    digest_path = os.path.join(tmpdir, f"{tag}.digest.bin")
    sig_path = os.path.join(tmpdir, f"{tag}.sig.bin")
    with open(digest_path, "wb") as f:
        f.write(digest_bytes)
    subprocess.run(
        [
            opentitantool,
            "--rcfile=",
            "--quiet",
            "ecdsa",
            "sign",
            f"--input={digest_path}",
            f"--output={sig_path}",
            key_path,
        ],
        check=True,
    )
    with open(sig_path, "rb") as f:
        sig = f.read()
    assert len(sig) == CERT_SIG_SIZE, f"Unexpected ECDSA sig length {len(sig)}"
    assert any(b != 0 for b in sig), "Refusing to write all-zero signature"
    return sig


def sign_spx(opentitantool: str, key_path: str, msg_bytes: bytes, domain: str,
             tmpdir: str, tag: str) -> bytes:
    if domain not in ("Pure", "PreHashedSha256"):
        raise ValueError(f"Unsupported SPX domain: {domain!r}")
    payload = (
        hashlib.sha256(msg_bytes).digest()
        if domain == "PreHashedSha256"
        else msg_bytes
    )
    msg_path = os.path.join(tmpdir, f"{tag}.spx.msg.bin")
    sig_path = os.path.join(tmpdir, f"{tag}.spx.sig.bin")
    with open(msg_path, "wb") as f:
        f.write(payload)
    subprocess.run(
        [
            opentitantool,
            "--rcfile=",
            "--quiet",
            "spx",
            "sign",
            f"--domain={domain}",
            f"--output={sig_path}",
            msg_path,
            key_path,
        ],
        check=True,
    )
    with open(sig_path, "rb") as f:
        sig = f.read()
    assert len(sig) == SPX_SIG_SIZE, f"Unexpected SPX sig length {len(sig)}"
    assert any(b != 0 for b in sig), "Refusing to write all-zero SPX signature"
    return sig


def get_spx_public_key_bytes(opentitantool: str, key_path: str) -> bytes:
    """Return raw 32-byte SPHINCS+ public key matching `sigverify_spx_key_t`."""
    proc = subprocess.run(
        [
            opentitantool,
            "--rcfile=",
            "--format=json",
            "spx",
            "key",
            "show",
            key_path,
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    info = json.loads(proc.stdout)
    otp_hex = info["otp_encoded"]
    if otp_hex.startswith("0x") or otp_hex.startswith("0X"):
        otp_hex = otp_hex[2:]
    raw_pk = bytes.fromhex(otp_hex)[::-1]
    assert len(raw_pk) == SPX_KEY_SIZE, f"Unexpected SPX key length {len(raw_pk)}"
    words_pk = b"".join(struct.pack("<I", w) for w in info["public_key"])
    assert raw_pk == words_pk, "Mismatch between otp_encoded and public_key words"
    return raw_pk


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--opentitantool", required=True)
    parser.add_argument("--input", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--issuer0-key", default=None)
    parser.add_argument("--issuer1-key", default=None)
    parser.add_argument("--leaf-key", default=None)
    parser.add_argument("--issuer0-spx-key", default=None)
    parser.add_argument("--issuer1-spx-key", default=None)
    parser.add_argument("--leaf-spx-key", default=None)
    parser.add_argument("--spx-domain",
                        choices=["Pure", "PreHashedSha256"],
                        default=None)
    parser.add_argument("--set-cert-type", action="append", default=[])
    parser.add_argument("--set-issuer-key-id", action="append", default=[])
    parser.add_argument("--set-delegate-key-alg", action="append", default=[])
    parser.add_argument("--set-target-id", action="append", default=[])
    parser.add_argument("--set-min-secver", action="append", default=[])
    parser.add_argument("--set-max-secver", action="append", default=[])
    parser.add_argument("--set-allowed-slots", action="append", default=[])
    parser.add_argument("--set-key-domain", action="append", default=[])
    parser.add_argument("--set-manifest-secver", default=None)
    parser.add_argument("--set-manifest-version-major", default=None)
    parser.add_argument("--corrupt-cert-sig", type=int, default=None)
    parser.add_argument("--zero-cert-sig", type=int, default=None)
    parser.add_argument("--corrupt-dlgs-sig", type=int, default=None)
    parser.add_argument("--corrupt-manifest-ecdsa-sig", action="store_true")
    parser.add_argument("--corrupt-manifest-spx-sig", action="store_true")
    parser.add_argument("--corrupt-expiration-epoch-no-resign", type=int, default=None)
    parser.add_argument("--strip-tier", type=int, choices=[0, 1], default=None)
    parser.add_argument("--patch-cert0-type-no-resign", default=None)
    parser.add_argument("--patch-cert0-issuer-id-from-key", default=None)
    parser.add_argument("--resign-cert0-only", action="store_true")
    parser.add_argument("--no-resign", action="store_true")
    parser.add_argument("--sig-src", default=None)
    parser.add_argument("--allow-no-dlgc", action="store_true")
    parser.add_argument("--set-manifest-selector-bits", default=None)
    parser.add_argument("--copy-manifest-sig-to-cert0", action="store_true")
    parser.add_argument("--copy-cert0-sig-to-manifest", action="store_true")
    parser.add_argument("--strip-dlgs", action="store_true")
    parser.add_argument("--swap-dlgs-pk", default=None)
    parser.add_argument("--resign-cert0-ecdsa-over-swapped-pk", action="store_true")
    parser.add_argument("--resign-dlgs-only", action="store_true")
    args = parser.parse_args()

    with open(args.input, "rb") as f:
        data = bytearray(f.read())

    signed_region_end = struct.unpack_from("<I", data,
                                           MANIFEST_SIGNED_REGION_END_OFF)[0]
    manifest_length = struct.unpack_from("<I", data, MANIFEST_LENGTH_OFF)[0]
    ext_id, dlgc_off = struct.unpack_from("<II", data,
                                          MANIFEST_EXT_DLGC_ENTRY_OFF)
    has_dlgc = ext_id == EXT_ID_DLGC and dlgc_off != 0
    if not has_dlgc:
        if not args.allow_no_dlgc:
            raise ValueError(
                f"Input image missing DLGC in entries[8] (id=0x{ext_id:08x}, off=0x{dlgc_off:x})"
            )
        cert_count = 0
    else:
        hdr_id, hdr_name, cert_count = struct.unpack_from("<I4sI", data, dlgc_off)
        if hdr_id != EXT_ID_DLGC or hdr_name != EXT_NAME_DLGC:
            raise ValueError(
                f"Malformed DLGC header at 0x{dlgc_off:x}: id=0x{hdr_id:08x}, name={hdr_name!r}"
            )
        if cert_count not in (1, 2):
            raise ValueError(f"Unsupported DLGC cert_count={cert_count}")

    if args.strip_tier is not None:
        if cert_count != 2:
            raise ValueError(
                f"--strip-tier requires cert_count == 2, got {cert_count}"
            )
        c0_off = dlgc_off + DLGC_HEADER_SIZE
        c1_off = c0_off + CERT_SIZE
        dlgc_end = c1_off + CERT_SIZE
        if dlgc_end != signed_region_end or signed_region_end != manifest_length:
            raise ValueError(
                f"--strip-tier expects DLGC at tail of signed image "
                f"(dlgc_end=0x{dlgc_end:x}, signed_region_end=0x{signed_region_end:x}, "
                f"length=0x{manifest_length:x})"
            )
        if args.strip_tier == 0:
            data[c0_off:c0_off + CERT_SIZE] = data[c1_off:c1_off + CERT_SIZE]
        struct.pack_into("<I", data, dlgc_off + 8, 1)
        cert_count = 1
        del data[c1_off:dlgc_end]
        signed_region_end -= CERT_SIZE
        manifest_length -= CERT_SIZE
        struct.pack_into("<I", data, MANIFEST_SIGNED_REGION_END_OFF,
                         signed_region_end)
        struct.pack_into("<I", data, MANIFEST_LENGTH_OFF, manifest_length)

    ext9_id, dlgs_off = struct.unpack_from("<II", data,
                                           MANIFEST_EXT_DLGS_ENTRY_OFF)
    has_dlgs = ext9_id == EXT_ID_DLGS and dlgs_off != 0
    if has_dlgs:
        spx_hdr_id, spx_hdr_name, spx_cert_count = struct.unpack_from(
            "<I4sI", data, dlgs_off
        )
        if spx_hdr_id != EXT_ID_DLGS or spx_hdr_name != EXT_NAME_DLGS:
            raise ValueError(
                f"Malformed DLGS header at 0x{dlgs_off:x}: id=0x{spx_hdr_id:08x}, name={spx_hdr_name!r}"
            )
        if spx_cert_count != cert_count:
            raise ValueError(
                f"DLGS cert_count ({spx_cert_count}) != DLGC cert_count ({cert_count})"
            )

    if args.strip_dlgs:
        struct.pack_into("<II", data, MANIFEST_EXT_DLGS_ENTRY_OFF, 0, 0)
        has_dlgs = False

    def cert_off(tier: int) -> int:
        if tier < 0 or tier >= cert_count:
            raise ValueError(f"Tier {tier} out of range for cert_count={cert_count}")
        return dlgc_off + DLGC_HEADER_SIZE + tier * CERT_SIZE

    def dlgs_entry_off(tier: int) -> int:
        if not has_dlgs:
            raise ValueError("Input image has no DLGS container in entries[9]")
        if tier < 0 or tier >= cert_count:
            raise ValueError(f"Tier {tier} out of range for DLGS cert_count={cert_count}")
        return dlgs_off + DLGS_HEADER_SIZE + tier * DLGS_ENTRY_SIZE

    for spec in args.set_cert_type:
        tier, val = parse_tier_val(spec)
        struct.pack_into("<I", data, cert_off(tier) + CERT_OFF_CERT_TYPE, val)

    for spec in args.set_issuer_key_id:
        tier, val = parse_tier_val(spec)
        struct.pack_into("<I", data, cert_off(tier) + CERT_OFF_ISSUER_KEY_ID, val)

    for spec in args.set_delegate_key_alg:
        tier, val = parse_tier_val(spec)
        struct.pack_into("<I", data, cert_off(tier) + CERT_OFF_DELEGATE_KEY_ALG, val)

    for spec in args.set_target_id:
        tier, val = parse_tier_val(spec)
        struct.pack_into("<I", data, cert_off(tier) + CERT_OFF_TARGET_ID, val)

    for spec in args.set_min_secver:
        tier, val = parse_tier_val(spec)
        struct.pack_into("<I", data, cert_off(tier) + CERT_OFF_MIN_SECVER, val)

    for spec in args.set_max_secver:
        tier, val = parse_tier_val(spec)
        struct.pack_into("<I", data, cert_off(tier) + CERT_OFF_MAX_SECVER, val)

    for spec in args.set_allowed_slots:
        tier, val = parse_tier_val(spec)
        struct.pack_into("<I", data, cert_off(tier) + CERT_OFF_ALLOWED_SLOTS, val)

    for spec in args.set_key_domain:
        tier, val = parse_tier_val(spec)
        off = cert_off(tier)
        struct.pack_into("<I", data, off + CERT_OFF_KEY_DOMAIN, val)
        if val == 0:
            data[off + CERT_OFF_KEY_DIVERSIFIER:off + CERT_OFF_ISSUER_SIG] = (
                b"\x00" * 28
            )

    if args.set_manifest_secver is not None:
        struct.pack_into("<I", data, MANIFEST_SECVER_OFF,
                         int(args.set_manifest_secver, 0))

    if args.set_manifest_version_major is not None:
        struct.pack_into("<I", data, MANIFEST_VERSION_MAJOR_OFF,
                         int(args.set_manifest_version_major, 0))

    if args.set_manifest_selector_bits is not None:
        struct.pack_into("<I", data, MANIFEST_USAGE_CONSTRAINTS_OFF,
                         int(args.set_manifest_selector_bits, 0))

    if args.swap_dlgs_pk is not None:
        tier_s, spx_key_path = args.swap_dlgs_pk.split(":", 1)
        tier = int(tier_s, 0)
        e = dlgs_entry_off(tier)
        old_pk = bytes(data[e:e + SPX_KEY_SIZE])
        new_pk = get_spx_public_key_bytes(args.opentitantool, spx_key_path)
        if new_pk == old_pk:
            raise ValueError(
                f"--swap-dlgs-pk key at {spx_key_path} matches existing DLGS.entries[{tier}] key"
            )
        data[e:e + SPX_KEY_SIZE] = new_pk

    if args.resign_dlgs_only:
        if not has_dlgs:
            raise ValueError("--resign-dlgs-only requires DLGS in entries[9]")
        if not args.issuer0_spx_key or not args.spx_domain:
            raise ValueError(
                "--resign-dlgs-only requires --issuer0-spx-key and --spx-domain"
            )
        orig_prefix = bytes(data[:signed_region_end])
        with tempfile.TemporaryDirectory() as tmpdir:
            c0 = cert_off(0)
            e0 = dlgs_entry_off(0)
            spx_pk0 = bytes(data[e0:e0 + SPX_KEY_SIZE])
            old_sig0 = bytes(data[e0 + SPX_KEY_SIZE:e0 + DLGS_ENTRY_SIZE])
            pre0 = (
                PREIMAGE_PREFIX
                + bytes(data[c0:c0 + CERT_SIGNED_AREA_SIZE])
                + spx_pk0
            )
            new_sig0 = sign_spx(
                args.opentitantool, args.issuer0_spx_key, pre0,
                args.spx_domain, tmpdir, "dlgs_only"
            )
            if new_sig0 == old_sig0:
                raise ValueError(
                    "Re-signed DLGS.entries[0].signature unexpectedly matched original bytes"
                )
            data[e0 + SPX_KEY_SIZE:e0 + DLGS_ENTRY_SIZE] = new_sig0
        assert bytes(data[:signed_region_end]) == orig_prefix, (
            "--resign-dlgs-only must leave [0..signed_region_end) byte-for-byte identical"
        )
        with open(args.output, "wb") as f:
            f.write(data)
        return

    skip_cert_resign = (
        args.patch_cert0_type_no_resign is not None
        or args.patch_cert0_issuer_id_from_key is not None
        or args.corrupt_expiration_epoch_no_resign is not None
        or args.copy_manifest_sig_to_cert0
        or args.strip_dlgs
        or args.swap_dlgs_pk is not None
        or not has_dlgc
    )

    with tempfile.TemporaryDirectory() as tmpdir:
        if not args.no_resign and not skip_cert_resign:
            if not args.issuer0_key:
                raise ValueError("--issuer0-key is required when re-signing certs")
            # Re-sign Tier 1 (`certs[0]`) with real Tier-0 Root private key(s).
            c0 = cert_off(0)
            spx_pk0 = (
                bytes(data[dlgs_entry_off(0):dlgs_entry_off(0) + SPX_KEY_SIZE])
                if has_dlgs
                else b""
            )
            pre0 = PREIMAGE_PREFIX + bytes(data[c0:c0 + CERT_SIGNED_AREA_SIZE]) + spx_pk0
            sig0 = sign_digest(args.opentitantool, args.issuer0_key,
                               hashlib.sha256(pre0).digest(), tmpdir, "tier0")
            data[c0 + CERT_OFF_ISSUER_SIG:c0 + CERT_SIZE] = sig0
            if has_dlgs and args.issuer0_spx_key:
                if not args.spx_domain:
                    raise ValueError("--spx-domain is required when re-signing SPX")
                spx_sig0 = sign_spx(args.opentitantool, args.issuer0_spx_key,
                                    pre0, args.spx_domain, tmpdir, "tier0")
                e0 = dlgs_entry_off(0)
                data[e0 + SPX_KEY_SIZE:e0 + DLGS_ENTRY_SIZE] = spx_sig0

            # If corrupting/zeroing Tier-1 (`certs[0]`) ECDSA signature on a
            # depth-2 chain, apply before signing Tier-2 (`certs[1]`) so
            # downstream Tier-2 signatures validly chain to the mutated Tier-1
            # bytes while Tier-1's DLGS SPX signature remains valid.
            if args.corrupt_cert_sig == 0:
                data[c0 + CERT_OFF_ISSUER_SIG] ^= 0x01
            if args.zero_cert_sig == 0:
                data[c0 + CERT_OFF_ISSUER_SIG:c0 + CERT_SIZE] = b"\x00" * CERT_SIG_SIZE

            # Re-sign Tier 2 (`certs[1]`) chained to `SHA256_BE(certs[0])`,
            # unless `--resign-cert0-only` leaves `certs[1]` untouched.
            if cert_count == 2 and not args.resign_cert0_only:
                if not args.issuer1_key:
                    raise ValueError("--issuer1-key is required for depth-2 images")
                c1 = cert_off(1)
                spx_pk1 = (
                    bytes(data[dlgs_entry_off(1):dlgs_entry_off(1) + SPX_KEY_SIZE])
                    if has_dlgs
                    else b""
                )
                parent_hash = hashlib.sha256(
                    bytes(data[c0:c0 + CERT_SIZE])
                ).digest()
                pre1 = (PREIMAGE_PREFIX + parent_hash +
                        bytes(data[c1:c1 + CERT_SIGNED_AREA_SIZE]) + spx_pk1)
                sig1 = sign_digest(args.opentitantool, args.issuer1_key,
                                   hashlib.sha256(pre1).digest(), tmpdir, "tier1")
                data[c1 + CERT_OFF_ISSUER_SIG:c1 + CERT_SIZE] = sig1
                if has_dlgs and args.issuer1_spx_key:
                    if not args.spx_domain:
                        raise ValueError("--spx-domain is required when re-signing SPX")
                    spx_sig1 = sign_spx(args.opentitantool, args.issuer1_spx_key,
                                        pre1, args.spx_domain, tmpdir, "tier1")
                    e1 = dlgs_entry_off(1)
                    data[e1 + SPX_KEY_SIZE:e1 + DLGS_ENTRY_SIZE] = spx_sig1

            if args.corrupt_cert_sig == 1:
                c1 = cert_off(1)
                data[c1 + CERT_OFF_ISSUER_SIG] ^= 0x01
            if args.zero_cert_sig == 1:
                c1 = cert_off(1)
                data[c1 + CERT_OFF_ISSUER_SIG:c1 + CERT_SIZE] = b"\x00" * CERT_SIG_SIZE

        if args.resign_cert0_ecdsa_over_swapped_pk:
            if not args.issuer0_key:
                raise ValueError(
                    "--issuer0-key is required with --resign-cert0-ecdsa-over-swapped-pk"
                )
            c0 = cert_off(0)
            spx_pk0 = bytes(
                data[dlgs_entry_off(0):dlgs_entry_off(0) + SPX_KEY_SIZE]
            )
            pre0 = (
                PREIMAGE_PREFIX
                + bytes(data[c0:c0 + CERT_SIGNED_AREA_SIZE])
                + spx_pk0
            )
            sig0 = sign_digest(args.opentitantool, args.issuer0_key,
                               hashlib.sha256(pre0).digest(), tmpdir,
                               "tier0_swapped_pk")
            data[c0 + CERT_OFF_ISSUER_SIG:c0 + CERT_SIZE] = sig0

        if args.copy_manifest_sig_to_cert0:
            if not args.sig_src:
                raise ValueError("--sig-src is required with --copy-manifest-sig-to-cert0")
            with open(args.sig_src, "rb") as f:
                src_bytes = f.read()
            donor_sig = src_bytes[MANIFEST_ECDSA_SIG_OFF:MANIFEST_ECDSA_SIG_OFF + CERT_SIG_SIZE]
            if len(donor_sig) != CERT_SIG_SIZE or not any(b != 0 for b in donor_sig):
                raise ValueError("Donor manifest ECDSA signature is missing or all-zero")
            c0 = cert_off(0)
            data[c0 + CERT_OFF_ISSUER_SIG:c0 + CERT_SIZE] = donor_sig

        if args.copy_cert0_sig_to_manifest:
            if not args.sig_src:
                raise ValueError("--sig-src is required with --copy-cert0-sig-to-manifest")
            with open(args.sig_src, "rb") as f:
                src_bytes = f.read()
            src_ext_id, src_dlgc_off = struct.unpack_from(
                "<II", src_bytes, MANIFEST_EXT_DLGC_ENTRY_OFF
            )
            if src_ext_id != EXT_ID_DLGC or src_dlgc_off == 0:
                raise ValueError("Donor --sig-src image is missing DLGC in entries[8]")
            src_c0 = src_dlgc_off + DLGC_HEADER_SIZE
            donor_sig = src_bytes[src_c0 + CERT_OFF_ISSUER_SIG:src_c0 + CERT_SIZE]
            if len(donor_sig) != CERT_SIG_SIZE or not any(b != 0 for b in donor_sig):
                raise ValueError("Donor certs[0] ECDSA signature is missing or all-zero")
            data[MANIFEST_ECDSA_SIG_OFF:MANIFEST_ECDSA_SIG_OFF + CERT_SIG_SIZE] = donor_sig

        if args.patch_cert0_type_no_resign is not None:
            struct.pack_into("<I", data, cert_off(0) + CERT_OFF_CERT_TYPE,
                             int(args.patch_cert0_type_no_resign, 0))

        if args.patch_cert0_issuer_id_from_key is not None:
            key_id = get_ecdsa_key_id(args.opentitantool,
                                      args.patch_cert0_issuer_id_from_key)
            struct.pack_into("<I", data, cert_off(0) + CERT_OFF_ISSUER_KEY_ID,
                             key_id)

        if args.corrupt_expiration_epoch_no_resign is not None:
            ct = cert_off(args.corrupt_expiration_epoch_no_resign)
            data[ct + CERT_OFF_EXPIRATION_EPOCH] ^= 0x01

        # When cert re-signing was skipped (e.g. --no-resign), still apply
        # requested cert ECDSA sig corruption/zeroing here.
        if args.no_resign or skip_cert_resign:
            if args.corrupt_cert_sig is not None:
                ct = cert_off(args.corrupt_cert_sig)
                data[ct + CERT_OFF_ISSUER_SIG] ^= 0x01
            if args.zero_cert_sig is not None:
                ct = cert_off(args.zero_cert_sig)
                data[ct + CERT_OFF_ISSUER_SIG:ct + CERT_SIZE] = b"\x00" * CERT_SIG_SIZE

        if not args.no_resign:
            if not args.leaf_key:
                raise ValueError("--leaf-key is required when re-signing payload")
            # Re-sign the outer payload (`manifest.ecdsa_signature`) with the real
            # leaf private key over `usage_constraints || digest_region`.
            selector_bits = struct.unpack_from("<I", data,
                                               MANIFEST_USAGE_CONSTRAINTS_OFF)[0]
            if selector_bits != 0 and args.set_manifest_selector_bits is None:
                raise ValueError(
                    f"Expected selector_bits == 0 for negative test image, got 0x{selector_bits:08x}"
                )
            signed_region = bytes(
                data[MANIFEST_USAGE_CONSTRAINTS_OFF:signed_region_end]
            )
            payload_digest = hashlib.sha256(signed_region).digest()
            payload_sig = sign_digest(args.opentitantool, args.leaf_key,
                                      payload_digest, tmpdir, "payload")
            data[MANIFEST_ECDSA_SIG_OFF:MANIFEST_ECDSA_SIG_OFF + CERT_SIG_SIZE] = (
                payload_sig
            )
            if args.leaf_spx_key:
                if not args.spx_domain:
                    raise ValueError("--spx-domain is required with --leaf-spx-key")
                ext1_id, spx_sig_off = struct.unpack_from(
                    "<II", data, MANIFEST_EXT_SPX_SIG_ENTRY_OFF
                )
                if ext1_id != EXT_ID_SPX_SIG or spx_sig_off == 0:
                    raise ValueError(
                        f"Input image missing spx_signature in entries[1] "
                        f"(id=0x{ext1_id:08x}, off=0x{spx_sig_off:x})"
                    )
                payload_spx_sig = sign_spx(
                    args.opentitantool, args.leaf_spx_key, signed_region,
                    args.spx_domain, tmpdir, "payload"
                )
                sig_start = spx_sig_off + SPX_SIG_HEADER_SIZE
                data[sig_start:sig_start + SPX_SIG_SIZE] = payload_spx_sig

        # Post-signing corruptions of unsigned signatures (outside
        # `signed_region_end`).
        if args.corrupt_dlgs_sig is not None:
            e = dlgs_entry_off(args.corrupt_dlgs_sig)
            data[e + SPX_KEY_SIZE] ^= 0x01
        if args.corrupt_manifest_ecdsa_sig:
            data[MANIFEST_ECDSA_SIG_OFF] ^= 0x01
        if args.corrupt_manifest_spx_sig:
            ext1_id, spx_sig_off = struct.unpack_from(
                "<II", data, MANIFEST_EXT_SPX_SIG_ENTRY_OFF
            )
            if ext1_id != EXT_ID_SPX_SIG or spx_sig_off == 0:
                raise ValueError(
                    f"Input image missing spx_signature in entries[1] "
                    f"(id=0x{ext1_id:08x}, off=0x{spx_sig_off:x})"
                )
            data[spx_sig_off + SPX_SIG_HEADER_SIZE] ^= 0x01

    with open(args.output, "wb") as f:
        f.write(data)


if __name__ == "__main__":
    main()
