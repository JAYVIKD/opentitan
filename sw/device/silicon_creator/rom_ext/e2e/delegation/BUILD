# Copyright lowRISC contributors (OpenTitan project).
# Licensed under the Apache License, Version 2.0, see LICENSE for details.
# SPDX-License-Identifier: Apache-2.0

load("@rules_python//python:defs.bzl", "py_binary")
load("//rules:const.bzl", "CONST", "hex", "hex_digits")
load(
    "//rules:manifest.bzl",
    "delegation_cert",
    "delegation_chain",
    "delegation_chain_spx",
    "delegation_spx_entry",
    "manifest",
)
load(
    "//rules:otp.bzl",
    "STD_OTP_OVERLAYS",
    "otp_hex",
    "otp_image",
    "otp_json",
    "otp_partition",
)
load("//rules:signing.bzl", "sign_bin")
load(
    "//rules/opentitan:defs.bzl",
    "DEFAULT_TEST_FAILURE_MSG",
    "DEFAULT_TEST_SUCCESS_MSG",
    "fpga_params",
    "opentitan_binary",
    "opentitan_test",
)
load("//sw/device/silicon_creator/rom_ext:defs.bzl", "ROM_EXT_VERSION")
load(":mutate.bzl", "mutate_bl0_delegated_image")

package(default_visibility = ["//visibility:public"])

# ---------------------------------------------------------------------------
# Strictly Distinct Keypairs Across Every Tier
# ---------------------------------------------------------------------------
# BL0 Delegation Keys (ROM_EXT -> BL0):
# - Tier-0 Roots exist in `test_owner.c`'s APPK keyring:
#   * Key 2 (`ECDS`, Prod): `ownership/app_prod_0`
#   * Key 3 (`H+Pu`, Prod): `ownership/app_prod_0` (ECDSA + SPX Pure)
#   * Key 4 (`H+S2`, Dev):  `ownership/app_dev_0`  (ECDSA + SPX Prehash)
# - Tier-1 Intermediates & Tier-2 Leaves come from `rom/keys/fake/...` and are
#   ABSENT from `test_owner.c`'s APPK keyring (zero accidental Direct Boot).
_OWNER_ROOT_PROD_ECDSA = {"//sw/device/silicon_creator/lib/ownership/keys/fake:ecdsa_keyset": "app_prod_0"}

_OWNER_ROOT_PROD_SPX = {"//sw/device/silicon_creator/lib/ownership/keys/fake:spx_keyset": "app_prod_0"}

_OWNER_ROOT_DEV_ECDSA = {"//sw/device/silicon_creator/lib/ownership/keys/fake:ecdsa_keyset": "app_dev_0"}

_OWNER_ROOT_DEV_SPX = {"//sw/device/silicon_creator/lib/ownership/keys/fake:spx_keyset": "app_dev_0"}

_BL0_INTERM_ECDSA = {"//sw/device/silicon_creator/rom/keys/fake/ecdsa:ecdsa_keyset": "prod_key_1"}

_BL0_LEAF_ECDSA = {"//sw/device/silicon_creator/rom/keys/fake/ecdsa:ecdsa_keyset": "dev_key_0"}

_BL0_LEAF_SPX_PURE = {"//sw/device/silicon_creator/rom/keys/fake/spx:spx_keyset": "dev_key_0"}

# Hybrid SPX Prehash distinct chain (`app_dev_0 -> rom/prod_key_0 -> rom/prod_key_1`).
# Note `rom/keys/fake/spx:spx_keyset` configures `prod_key_1` with `:domain=PreHashedSha256`.
_BL0_PREHASH_INTERM_ECDSA = {"//sw/device/silicon_creator/rom/keys/fake/ecdsa:ecdsa_keyset": "prod_key_0"}

_BL0_PREHASH_INTERM_SPX = {"//sw/device/silicon_creator/rom/keys/fake/spx:spx_keyset": "prod_key_0"}

_BL0_PREHASH_LEAF_ECDSA = {"//sw/device/silicon_creator/rom/keys/fake/ecdsa:ecdsa_keyset": "prod_key_1"}

_BL0_PREHASH_LEAF_SPX = {"//sw/device/silicon_creator/rom/keys/fake/spx:spx_keyset": "prod_key_1"}

# Mask ROM Delegation Keys (ROM -> ROM_EXT) for the 2-stage showstopper test:
# - Tier-0 Root (`rom/prod_key_0`): provisioned in unified 52 B OTP Slot 2.
# - Tier-1 Intermediate (`ownership/app_dev_0`): ABSENT from Mask ROM OTP.
# - Tier-2 Leaf (`ownership/app_prod_0`): ABSENT from Mask ROM OTP.
_ROM_ROOT_ECDSA = {"//sw/device/silicon_creator/rom/keys/fake/ecdsa:ecdsa_keyset": "prod_key_0"}

_ROM_INTERM_ECDSA = {"//sw/device/silicon_creator/lib/ownership/keys/fake:ecdsa_keyset": "app_dev_0"}

_ROM_LEAF_ECDSA = {"//sw/device/silicon_creator/lib/ownership/keys/fake:ecdsa_keyset": "app_prod_0"}

# Decision D9 delegation-enabled ROM_EXT (`OT_ROM_EXT_DELEGATION_ENABLE=1`).
_ROM_EXT_DELEGATION = "//sw/device/silicon_creator/rom_ext:rom_ext_dice_x509_slot_a_delegation"

# RMA OTP with SECRET2 locked and UDS root key load lock enabled.
_OTP_DELEGATION = "//sw/device/silicon_creator/rom/e2e/delegation:otp_img_delegation_rma"

# Default ROM_EXT (`OT_ROM_EXT_DELEGATION_ENABLE=0`) for fail-closed negative test.
_ROM_EXT_DISABLED = "//sw/device/silicon_creator/rom_ext:rom_ext_dice_x509_slot_a"

_SHARED_BINDING_VALUE = [
    "0x21212121",
    "0x32323232",
    "0x43434343",
    "0x54545454",
    "0x65656565",
    "0x76767676",
    "0x87878787",
    "0x98989898",
]

_COMMON_DEPS = [
    "//hw/top:keymgr_dpe_c_regs",
    "//hw/top:rv_dm_c_regs",
    "//hw/top:top_lib",
    "//sw/device/lib/base:abs_mmio",
    "//sw/device/lib/base:bitfield",
    "//sw/device/lib/base:csr",
    "//sw/device/lib/base:hardened",
    "//sw/device/lib/base:mmio",
    "//sw/device/lib/base:multibits",
    "//sw/device/lib/dif:keymgr_dpe",
    "//sw/device/lib/runtime:log",
    "//sw/device/lib/testing:keymgr_dpe_testutils",
    "//sw/device/lib/testing/test_framework:check",
    "//sw/device/lib/testing/test_framework:ottf_main",
    "//sw/device/silicon_creator/lib:boot_data",
    "//sw/device/silicon_creator/lib:boot_log",
    "//sw/device/silicon_creator/lib:error",
    "//sw/device/silicon_creator/lib:manifest",
    "//sw/device/silicon_creator/lib:manifest_def",
    "//sw/device/silicon_creator/lib/boot_svc:boot_svc_header",
    "//sw/device/silicon_creator/lib/boot_svc:boot_svc_min_bl0_sec_ver",
    "//sw/device/silicon_creator/lib/boot_svc:boot_svc_msg",
    "//sw/device/silicon_creator/lib/boot_svc:boot_svc_ownership_activate",
    "//sw/device/silicon_creator/lib/boot_svc:boot_svc_ownership_unlock",
    "//sw/device/silicon_creator/lib/drivers:keymgr_dpe",
    "//sw/device/silicon_creator/lib/drivers:retention_sram",
    "//sw/device/silicon_creator/lib/drivers:rstmgr",
    "//sw/device/silicon_creator/lib/ownership:datatypes",
]

py_binary(
    name = "mutate_bl0_delegated_image_tool",
    testonly = True,
    srcs = ["mutate_bl0_delegated_image.py"],
    main = "mutate_bl0_delegated_image.py",
)

# ---------------------------------------------------------------------------
# BL0 Manifests (Direct, Tier-1, Tier-2, Hybrid SPX, Bits 11..14, Slot B)
# ---------------------------------------------------------------------------

manifest(d = {
    "name": "manifest_bl0_direct_baseline",
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
})

# Tier-1 LEAF ECDSA Prod pass-through (`usage_constraint = 0x7800`,
# `key_domain = Prod`, `key_diversifier = {0}`).
manifest(d = {
    "name": "manifest_bl0_tier1_prod",
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

# Tier-2 INTR -> LEAF ECDSA Dev with Bit 12 (`allow_debug = 0`) and
# Bit 13 (`allow_production_attestation = 0`), plus custom `key_diversifier`.
# Bits 11 (0x0800) + 14 (0x4000) = 0x4800.
manifest(d = {
    "name": "manifest_bl0_tier2_dev_no_debug_no_attest",
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [
        _BL0_INTERM_ECDSA,
        _BL0_LEAF_ECDSA,
    ],
    "issuer_ecdsa_keys": [
        _OWNER_ROOT_PROD_ECDSA,
        _BL0_INTERM_ECDSA,
    ],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "INTR",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 10,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_A,
            cert_type = "LEAF",
            key_diversifier = [
                0xdead0001,
                0xdead0002,
                0xdead0003,
                0xdead0004,
                0xdead0005,
                0xdead0006,
                0xdead0007,
            ],
            key_domain = "Dev",
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = 0x4800,
        ),
    ]),
})

# Tier-1 LEAF Hybrid SPX Pure (`H+Pu`, `DLGC` + `DLGS`).
manifest(d = {
    "name": "manifest_bl0_tier1_hybrid_spx_pure",
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "root_spx_key": _OWNER_ROOT_PROD_SPX,
    "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
    "delegate_spx_keys": [_BL0_LEAF_SPX_PURE],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "issuer_spx_keys": [_OWNER_ROOT_PROD_SPX],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            delegate_key_alg = "HybridSpxPure",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
    "delegation_chain_spx": delegation_chain_spx([
        delegation_spx_entry(),
    ]),
})

# Tier-2 INTR -> LEAF Hybrid SPX Prehash (`H+S2`, `DLGC` + `DLGS`).
# Tier-0 Root is `test_owner` Key 4 (`app_dev_0`, `Dev`), so domain stays `Dev`.
manifest(d = {
    "name": "manifest_bl0_tier2_hybrid_spx_prehash",
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_DEV_ECDSA,
    "root_spx_key": _OWNER_ROOT_DEV_SPX,
    "delegate_ecdsa_keys": [
        _BL0_PREHASH_INTERM_ECDSA,
        _BL0_PREHASH_LEAF_ECDSA,
    ],
    "delegate_spx_keys": [
        _BL0_PREHASH_INTERM_SPX,
        _BL0_PREHASH_LEAF_SPX,
    ],
    "issuer_ecdsa_keys": [
        _OWNER_ROOT_DEV_ECDSA,
        _BL0_PREHASH_INTERM_ECDSA,
    ],
    "issuer_spx_keys": [
        _OWNER_ROOT_DEV_SPX,
        _BL0_PREHASH_INTERM_SPX,
    ],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "INTR",
            delegate_key_alg = "HybridSpxPrehash",
            key_diversifier = [0] * 7,
            key_domain = "Dev",
            max_security_version = 10,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_A,
            cert_type = "LEAF",
            delegate_key_alg = "HybridSpxPrehash",
            key_diversifier = [0] * 7,
            key_domain = "Dev",
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
    "delegation_chain_spx": delegation_chain_spx([
        delegation_spx_entry(),
        delegation_spx_entry(),
    ]),
})

# Slot-B-only valid Tier-1 delegated manifest (for soft-fallback & neg_bad_slot).
manifest(d = {
    "name": "manifest_bl0_tier1_slot_b_only",
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_B,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

# Bit 11 (`allow_ownership_transfer = 0`): bits 12..14 = 1 -> 0x7000.
manifest(d = {
    "name": "manifest_bl0_tier1_bit11_denied",
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = 0x7000,
        ),
    ]),
})

# Bit 14 (`allow_secver_ratchet = 0`): bits 11..13 = 1 -> 0x3800; manifest
# security_version = 4 so requesting min_bl0_sec_ver = 2 would succeed if
# Bit 14 were allowed.
manifest(d = {
    "name": "manifest_bl0_tier1_bit14_denied",
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "4",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = 0x3800,
        ),
    ]),
})

# ---------------------------------------------------------------------------
# Showstopper: Mask ROM Tier-2 Delegated ROM_EXT (`ROM -> ROM_EXT -> BL0`)
# ---------------------------------------------------------------------------

filegroup(
    name = "rom_ext_delegation_unsigned_bin",
    testonly = True,
    srcs = [_ROM_EXT_DELEGATION],
    output_group = "fpga_cw340_binary",
)

manifest(d = {
    "name": "manifest_rom_ext_tier2_delegated",
    "identifier": hex(CONST.ROM_EXT),
    "version_major": ROM_EXT_VERSION.MAJOR,
    "version_minor": ROM_EXT_VERSION.MINOR,
    "security_version": ROM_EXT_VERSION.SECURITY,
    "root_ecdsa_key": _ROM_ROOT_ECDSA,
    "delegate_ecdsa_keys": [
        _ROM_INTERM_ECDSA,
        _ROM_LEAF_ECDSA,
    ],
    "issuer_ecdsa_keys": [
        _ROM_ROOT_ECDSA,
        _ROM_INTERM_ECDSA,
    ],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "INTR",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 10,
            min_security_version = 0,
            target_identifier = "OTRE",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_A,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 0,
            target_identifier = "OTRE",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

sign_bin(
    name = "rom_ext_tier2_delegated_signed_bin",
    testonly = True,
    bin = ":rom_ext_delegation_unsigned_bin",
    ecdsa_key = _ROM_LEAF_ECDSA,
    issuer_ecdsa_keys = [
        _ROM_ROOT_ECDSA,
        _ROM_INTERM_ECDSA,
    ],
    manifest = ":manifest_rom_ext_tier2_delegated",
    root_ecdsa_key = _ROM_ROOT_ECDSA,
)

# ---------------------------------------------------------------------------
# Positive CW340 FPGA E2E Tests (9 Tests)
# ---------------------------------------------------------------------------

opentitan_test(
    name = "bl0_direct_boot_baseline",
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _OWNER_ROOT_PROD_ECDSA,
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
    manifest = ":manifest_bl0_direct_baseline",
    deps = _COMMON_DEPS,
)

opentitan_test(
    name = "bl0_tier1_ecdsa_prod",
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
    manifest = ":manifest_bl0_tier1_prod",
    deps = _COMMON_DEPS,
)

opentitan_test(
    name = "bl0_tier2_ecdsa_dev",
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=1",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
    manifest = ":manifest_bl0_tier2_dev_no_debug_no_attest",
    deps = _COMMON_DEPS,
)

opentitan_test(
    name = "bl0_tier1_hybrid_spx_pure",
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
    manifest = ":manifest_bl0_tier1_hybrid_spx_pure",
    spx_key = _BL0_LEAF_SPX_PURE,
    deps = _COMMON_DEPS,
)

opentitan_test(
    name = "bl0_tier2_hybrid_spx_prehash",
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_PREHASH_LEAF_ECDSA,
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
    manifest = ":manifest_bl0_tier2_hybrid_spx_prehash",
    spx_key = _BL0_PREHASH_LEAF_SPX,
    deps = _COMMON_DEPS,
)

opentitan_test(
    name = "bl0_bit11_ownership_transfer_denied",
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=1",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
    manifest = ":manifest_bl0_tier1_bit11_denied",
    deps = _COMMON_DEPS,
)

opentitan_test(
    name = "bl0_bit14_secver_ratchet_denied",
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=2",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
    manifest = ":manifest_bl0_tier1_bit14_denied",
    deps = _COMMON_DEPS,
)

# Showstopper full 2-stage test:
# Mask ROM verifies Tier-2 delegated ROM_EXT (`rom_ext_tier2_delegated_signed_bin`,
# `~62.2 KiB < 64 KiB`), which then verifies Tier-2 delegated BL0 (with Bit 12
# RV_DM lock & Bit 13 KeyMgr isolation).
opentitan_test(
    name = "full_two_stage_rom_and_rom_ext_delegation",
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=2u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=1",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        assemble = "{romext_tier2}@{rom_ext_slot_a} {firmware}@{owner_slot_a}",
        binaries = {
            ":rom_ext_tier2_delegated_signed_bin": "romext_tier2",
        },
        testopt_clear_before_test = "True",
    ),
    manifest = ":manifest_bl0_tier2_dev_no_debug_no_attest",
    deps = _COMMON_DEPS,
)

# ---------------------------------------------------------------------------
# Signed BL0 Binaries Used for Dual-Slot & Negative Mutation Tests
# ---------------------------------------------------------------------------

opentitan_binary(
    name = "bin_bl0_tier1_prod_slot_a",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=0",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
    manifest = ":manifest_bl0_tier1_prod",
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_bl0_tier1_prod_slot_a_signed_bin",
    testonly = True,
    srcs = [":bin_bl0_tier1_prod_slot_a"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

opentitan_binary(
    name = "bin_bl0_tier2_dev_slot_a",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=0",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
    manifest = ":manifest_bl0_tier2_dev_no_debug_no_attest",
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_bl0_tier2_dev_slot_a_signed_bin",
    testonly = True,
    srcs = [":bin_bl0_tier2_dev_slot_a"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

opentitan_binary(
    name = "bin_bl0_tier1_slot_b_only_for_slot_a",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=0",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
    manifest = ":manifest_bl0_tier1_slot_b_only",
    deps = _COMMON_DEPS,
)

opentitan_binary(
    name = "bin_bl0_tier1_slot_b_valid",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotB",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_b",
    manifest = ":manifest_bl0_tier1_slot_b_only",
    deps = _COMMON_DEPS,
)

# Soft-error fallback test: Slot A (primary) fails with SOFT
# `kErrorDelegationBadSlot` (`allowed_slots == 0x2`), and ROM_EXT cleanly
# falls back to Slot B (`PASS!`).
opentitan_test(
    name = "bl0_slot_b_soft_fallback",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a} {slot_b}@{owner_slot_b}",
        binaries = {
            ":bin_bl0_tier1_slot_b_only_for_slot_a": "slot_a",
            ":bin_bl0_tier1_slot_b_valid": "slot_b",
        },
        exit_failure = DEFAULT_TEST_FAILURE_MSG,
        exit_success = DEFAULT_TEST_SUCCESS_MSG,
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
)

# ---------------------------------------------------------------------------
# Negative Exact-BFV Mutated Artifacts & CW340 FPGA E2E Tests (10 Tests)
# ---------------------------------------------------------------------------

mutate_bl0_delegated_image(
    name = "img_neg_bl0_bad_cert_type",
    src = ":bin_bl0_tier1_prod_slot_a_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    set_cert_type = ["0:{}".format(hex(CONST.DELEGATION.CERT_TYPE_INTERMEDIATE))],
)

mutate_bl0_delegated_image(
    name = "img_neg_bl0_bad_policy_subsetting",
    src = ":bin_bl0_tier2_dev_slot_a_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    issuer1_key = _BL0_INTERM_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    # Tier-1 parent has max_security_version=10; widen Tier-2 child to 20.
    set_max_secver = ["1:20"],
)

mutate_bl0_delegated_image(
    name = "img_neg_bl0_bad_identifier",
    src = ":bin_bl0_tier1_prod_slot_a_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    # Wrong stage target_identifier ('OTRE' instead of 'OTB0').
    set_target_id = ["0:{}".format(hex(CONST.ROM_EXT))],
)

mutate_bl0_delegated_image(
    name = "img_neg_bl0_bad_version",
    src = ":bin_bl0_tier1_prod_slot_a_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    # Leaf cert ceiling is 5; set manifest.security_version to 6.
    set_manifest_secver = "6",
)

mutate_bl0_delegated_image(
    name = "img_neg_bl0_bad_constraint_unrevocable",
    src = ":bin_bl0_tier1_prod_slot_a_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    set_max_secver = ["0:0xffffffff"],
)

mutate_bl0_delegated_image(
    name = "img_neg_bl0_bad_cert_signature",
    src = ":bin_bl0_tier1_prod_slot_a_signed_bin",
    corrupt_cert_sig = 0,
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
)

mutate_bl0_delegated_image(
    name = "img_neg_bl0_empty_cert_signature",
    src = ":bin_bl0_tier1_prod_slot_a_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    zero_cert_sig = 0,
)

_SINGLE_SLOT_NEG_TESTS = [
    {
        "name": "neg_bl0_bad_cert_type",
        "bin": ":img_neg_bl0_bad_cert_type",
        "rom_ext": _ROM_EXT_DELEGATION,
        "bfv": CONST.BFV.DELEGATION.BAD_CERT_TYPE,
    },
    {
        "name": "neg_bl0_bad_policy_subsetting",
        "bin": ":img_neg_bl0_bad_policy_subsetting",
        "rom_ext": _ROM_EXT_DELEGATION,
        "bfv": CONST.BFV.DELEGATION.BAD_POLICY_SUBSETTING,
    },
    {
        "name": "neg_bl0_bad_identifier",
        "bin": ":img_neg_bl0_bad_identifier",
        "rom_ext": _ROM_EXT_DELEGATION,
        "bfv": CONST.BFV.DELEGATION.BAD_IDENTIFIER,
    },
    {
        "name": "neg_bl0_bad_version",
        "bin": ":img_neg_bl0_bad_version",
        "rom_ext": _ROM_EXT_DELEGATION,
        "bfv": CONST.BFV.DELEGATION.BAD_VERSION,
    },
    {
        "name": "neg_bl0_bad_slot",
        "bin": ":bin_bl0_tier1_slot_b_only_for_slot_a",
        "rom_ext": _ROM_EXT_DELEGATION,
        "bfv": CONST.BFV.DELEGATION.BAD_SLOT,
    },
    {
        "name": "neg_bl0_bad_constraint_unrevocable",
        "bin": ":img_neg_bl0_bad_constraint_unrevocable",
        "rom_ext": _ROM_EXT_DELEGATION,
        "bfv": CONST.BFV.DELEGATION.BAD_CONSTRAINT,
    },
    {
        "name": "neg_bl0_bad_cert_signature",
        "bin": ":img_neg_bl0_bad_cert_signature",
        "rom_ext": _ROM_EXT_DELEGATION,
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
    {
        "name": "neg_bl0_empty_cert_signature_rejected",
        "bin": ":img_neg_bl0_empty_cert_signature",
        "rom_ext": _ROM_EXT_DELEGATION,
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
    {
        "name": "neg_bl0_disabled_rom_ext_rejects_delegated",
        "bin": ":bin_bl0_tier1_prod_slot_a",
        "rom_ext": _ROM_EXT_DISABLED,
        # With OT_ROM_EXT_DELEGATION_ENABLE=0, DLGC is ignored; manifest.pub_key
        # holds Tier-0 Root (`app_prod_0`) while manifest.ecdsa_signature is
        # signed by Leaf (`rom/dev_key_0`), failing Direct Boot signature check.
        "bfv": CONST.BFV.SIGVERIFY.BAD_ECDSA_SIGNATURE,
    },
]

[
    opentitan_test(
        name = t["name"],
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a}",
            binaries = {
                t["bin"]: "slot_a",
            },
            exit_failure = "PASS|FAIL|FAULT|BFV:.{8}",
            exit_success = "BFV:{}".format(hex_digits(t["bfv"])),
            rom_ext = t["rom_ext"],
            testopt_clear_before_test = "True",
        ),
    )
    for t in _SINGLE_SLOT_NEG_TESTS
]

# Hard-error no-fallback test (Base RFC Section 4.3.5): Slot A has Tier-2
# `BadPolicySubsetting` (HARD error `BFV:03444c03`) and Slot B has a valid
# signed delegated BL0. ROM_EXT MUST halt immediately with `BFV:03444c03`
# without ever attempting Slot B.
opentitan_test(
    name = "neg_bl0_hard_fail_no_fallback",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a} {slot_b}@{owner_slot_b}",
        binaries = {
            ":img_neg_bl0_bad_policy_subsetting": "slot_a",
            ":bin_bl0_tier1_slot_b_valid": "slot_b",
        },
        exit_failure = "PASS|FAIL|FAULT|BFV:.{8}",
        exit_success = "BFV:{}".format(
            hex_digits(CONST.BFV.DELEGATION.BAD_POLICY_SUBSETTING),
        ),
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
)

test_suite(
    name = "rom_ext_delegation_e2e_suite",
    tests = [
        ":bl0_bit11_ownership_transfer_denied",
        ":bl0_bit14_secver_ratchet_denied",
        ":bl0_direct_boot_baseline",
        ":bl0_slot_b_soft_fallback",
        ":bl0_tier1_ecdsa_prod",
        ":bl0_tier1_hybrid_spx_pure",
        ":bl0_tier2_ecdsa_dev",
        ":bl0_tier2_hybrid_spx_prehash",
        ":full_two_stage_rom_and_rom_ext_delegation",
        ":neg_bl0_hard_fail_no_fallback",
    ] + [":" + t["name"] for t in _SINGLE_SLOT_NEG_TESTS],
)

# ---------------------------------------------------------------------------
# FPGA-01: Tier-Stripping Attack Tests (5 Sub-Cases)
# ---------------------------------------------------------------------------

# `kErrorOwnershipKeyNotFound` = ERROR_(12, kModuleOwnership ('OW'), kNotFound (5)).
_BFV_OWNERSHIP_KEY_NOT_FOUND = 0x0c4f5705

mutate_bl0_delegated_image(
    name = "img_fpga01_strip_cert2_raw",
    src = ":bin_bl0_tier2_dev_slot_a_signed_bin",
    no_resign = True,
    strip_tier = 1,
)

mutate_bl0_delegated_image(
    name = "img_fpga01_strip_cert2_forged_leaf_type",
    src = ":bin_bl0_tier2_dev_slot_a_signed_bin",
    leaf_key = _BL0_LEAF_ECDSA,
    patch_cert0_type_no_resign = hex(CONST.DELEGATION.CERT_TYPE_LEAF),
    strip_tier = 1,
)

mutate_bl0_delegated_image(
    name = "img_fpga01_strip_cert2_del1_leaf_vs_del2_payload",
    src = ":bin_bl0_tier2_dev_slot_a_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    set_cert_type = ["0:{}".format(hex(CONST.DELEGATION.CERT_TYPE_LEAF))],
    strip_tier = 1,
)

mutate_bl0_delegated_image(
    name = "img_fpga01_strip_cert1_raw",
    src = ":bin_bl0_tier2_dev_slot_a_signed_bin",
    no_resign = True,
    strip_tier = 0,
)

mutate_bl0_delegated_image(
    name = "img_fpga01_strip_cert1_forged_root_issuer",
    src = ":bin_bl0_tier2_dev_slot_a_signed_bin",
    leaf_key = _BL0_LEAF_ECDSA,
    patch_cert0_issuer_id_from_key = _OWNER_ROOT_PROD_ECDSA,
    strip_tier = 0,
)

_FPGA01_TESTS = [
    {
        "name": "fpga01_strip_cert2_raw",
        "bin": ":img_fpga01_strip_cert2_raw",
        "bfv": CONST.BFV.DELEGATION.BAD_CERT_TYPE,
    },
    {
        "name": "fpga01_strip_cert2_forged_leaf_type",
        "bin": ":img_fpga01_strip_cert2_forged_leaf_type",
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
    {
        "name": "fpga01_strip_cert2_del1_leaf_vs_del2_payload",
        "bin": ":img_fpga01_strip_cert2_del1_leaf_vs_del2_payload",
        "bfv": CONST.BFV.SIGVERIFY.BAD_ECDSA_SIGNATURE,
    },
    {
        "name": "fpga01_strip_cert1_raw",
        "bin": ":img_fpga01_strip_cert1_raw",
        "bfv": _BFV_OWNERSHIP_KEY_NOT_FOUND,
    },
    {
        "name": "fpga01_strip_cert1_forged_root_issuer",
        "bin": ":img_fpga01_strip_cert1_forged_root_issuer",
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
]

[
    opentitan_test(
        name = t["name"],
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a}",
            binaries = {
                t["bin"]: "slot_a",
            },
            exit_failure = "PASS|FAIL|FAULT|BFV:.{8}",
            exit_success = "BFV:{}".format(hex_digits(t["bfv"])),
            rom_ext = _ROM_EXT_DELEGATION,
            testopt_clear_before_test = "True",
        ),
    )
    for t in _FPGA01_TESTS
]

test_suite(
    name = "fpga01_tier_stripping_suite",
    tests = [":" + t["name"] for t in _FPGA01_TESTS],
)

# ---------------------------------------------------------------------------
# FPGA-02: Tier-2 Preimage Chain Binding (`SHA256(certs[0])`)
# ---------------------------------------------------------------------------

# Replace `Cert1_A` (max_security_version=10) with a valid Root-signed `Cert1_B`
# (max_security_version=20) sharing the identical Delegate 1 public key while
# leaving `Cert2` (signed over `SHA256(Cert1_A)`) untouched. Strict policy
# containment still holds (5 <= 20); only `SHA256(Cert1_B) != SHA256(Cert1_A)`
# causes `Cert2` verification to fail with `kErrorDelegationBadSignature`.
mutate_bl0_delegated_image(
    name = "img_fpga02_tier2_preimage_chain_binding",
    src = ":bin_bl0_tier2_dev_slot_a_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    resign_cert0_only = True,
    set_max_secver = ["0:20"],
)

opentitan_test(
    name = "fpga02_tier2_preimage_chain_binding",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a}",
        binaries = {
            ":img_fpga02_tier2_preimage_chain_binding": "slot_a",
        },
        exit_failure = "PASS|FAIL|FAULT|BFV:.{8}",
        exit_success = "BFV:{}".format(
            hex_digits(CONST.BFV.DELEGATION.BAD_SIGNATURE),
        ),
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
)

# ---------------------------------------------------------------------------
# FPGA-03: Cross-Protocol Domain Separation Tests (3 Sub-Cases)
# ---------------------------------------------------------------------------

# Direct-signed BL0 baseline binary (signed by `_OWNER_ROOT_PROD_ECDSA` with
# `CHECK_KEYMGR_CDI1=1`, also reusable in FPGA-12 sealing continuity tests).
opentitan_binary(
    name = "bin_bl0_direct_baseline",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _OWNER_ROOT_PROD_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
    manifest = ":manifest_bl0_direct_baseline",
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_bl0_direct_baseline_signed_bin",
    testonly = True,
    srcs = [":bin_bl0_direct_baseline"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

# (a) Direct Boot manifest with `selector_bits = 0x442d544f` (ASCII "OT-D",
# non-zero bits 11..31) -> `manifest_check` rejects with `BAD_CONSTRAINT`.
mutate_bl0_delegated_image(
    name = "img_fpga03_manifest_selector_bits_ot_dlgc_prefix",
    src = ":bin_bl0_direct_baseline_signed_bin",
    allow_no_dlgc = True,
    no_resign = True,
    set_manifest_selector_bits = "0x442d544f",
)

# (b) Replay genuine Root-signed Direct Boot `manifest.ecdsa_signature` into
# `certs[0].issuer_signature` (same Root Key `_OWNER_ROOT_PROD_ECDSA`), keeping
# outer BL0 payload validly signed by `_BL0_LEAF_ECDSA` -> `BAD_SIGNATURE`.
mutate_bl0_delegated_image(
    name = "img_fpga03_replay_manifest_sig_as_dlgc",
    src = ":bin_bl0_tier1_prod_slot_a_signed_bin",
    copy_manifest_sig_to_cert0 = True,
    leaf_key = _BL0_LEAF_ECDSA,
    sig_src = ":bin_bl0_direct_baseline_signed_bin",
)

# (c) Replay genuine Root-signed `certs[0].issuer_signature` into Direct Boot
# `manifest.ecdsa_signature` (same Root Key `_OWNER_ROOT_PROD_ECDSA`) ->
# `BAD_ECDSA_SIGNATURE`.
mutate_bl0_delegated_image(
    name = "img_fpga03_replay_dlgc_sig_as_manifest",
    src = ":bin_bl0_direct_baseline_signed_bin",
    allow_no_dlgc = True,
    copy_cert0_sig_to_manifest = True,
    no_resign = True,
    sig_src = ":bin_bl0_tier1_prod_slot_a_signed_bin",
)

_FPGA03_TESTS = [
    {
        "name": "fpga03_manifest_selector_bits_ot_dlgc_prefix",
        "bin": ":img_fpga03_manifest_selector_bits_ot_dlgc_prefix",
        "bfv": CONST.BFV.DELEGATION.BAD_CONSTRAINT,
    },
    {
        "name": "fpga03_replay_manifest_sig_as_dlgc",
        "bin": ":img_fpga03_replay_manifest_sig_as_dlgc",
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
    {
        "name": "fpga03_replay_dlgc_sig_as_manifest",
        "bin": ":img_fpga03_replay_dlgc_sig_as_manifest",
        "bfv": CONST.BFV.SIGVERIFY.BAD_ECDSA_SIGNATURE,
    },
]

[
    opentitan_test(
        name = t["name"],
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a}",
            binaries = {
                t["bin"]: "slot_a",
            },
            exit_failure = "PASS|FAIL|FAULT|BFV:.{8}",
            exit_success = "BFV:{}".format(hex_digits(t["bfv"])),
            rom_ext = _ROM_EXT_DELEGATION,
            testopt_clear_before_test = "True",
        ),
    )
    for t in _FPGA03_TESTS
]

test_suite(
    name = "fpga03_domain_separation_suite",
    tests = [":" + t["name"] for t in _FPGA03_TESTS],
)

# ---------------------------------------------------------------------------
# FPGA-04: `issuer_key_id` Mismatch Tests (2 Sub-Cases)
# ---------------------------------------------------------------------------

# Tier 1 `issuer_key_id` mutated to unknown Root ID (`0xdeadbeef`) and validly
# re-signed -> Step 1 keyring lookup rejects with `kErrorOwnershipKeyNotFound`.
mutate_bl0_delegated_image(
    name = "img_fpga04_tier1_unknown_root_key_id",
    src = ":bin_bl0_tier1_prod_slot_a_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    set_issuer_key_id = ["0:0xdeadbeef"],
)

# Tier 2 `issuer_key_id` mutated to `0xdeadbeef` (!= Cert1.delegate_pk.x[0])
# and validly re-signed across both cert tiers and outer payload -> Step 4
# rejects with `kErrorDelegationBadSignature`.
mutate_bl0_delegated_image(
    name = "img_fpga04_tier2_issuer_key_id_mismatch",
    src = ":bin_bl0_tier2_dev_slot_a_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    issuer1_key = _BL0_INTERM_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    set_issuer_key_id = ["1:0xdeadbeef"],
)

_FPGA04_TESTS = [
    {
        "name": "fpga04_tier1_unknown_root_key_id",
        "bin": ":img_fpga04_tier1_unknown_root_key_id",
        "bfv": _BFV_OWNERSHIP_KEY_NOT_FOUND,
    },
    {
        "name": "fpga04_tier2_issuer_key_id_mismatch",
        "bin": ":img_fpga04_tier2_issuer_key_id_mismatch",
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
]

[
    opentitan_test(
        name = t["name"],
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a}",
            binaries = {
                t["bin"]: "slot_a",
            },
            exit_failure = "PASS|FAIL|FAULT|BFV:.{8}",
            exit_success = "BFV:{}".format(hex_digits(t["bfv"])),
            rom_ext = _ROM_EXT_DELEGATION,
            testopt_clear_before_test = "True",
        ),
    )
    for t in _FPGA04_TESTS
]

test_suite(
    name = "fpga04_issuer_key_id_suite",
    tests = [":" + t["name"] for t in _FPGA04_TESTS],
)

# ---------------------------------------------------------------------------
# FPGA-05: Hybrid-to-ECDSA Downgrade Attack Tests (3 Sub-Cases)
# ---------------------------------------------------------------------------

# Reusable Hybrid SPX Pure & Prehash signed BL0 binaries (with CHECK_KEYMGR_CDI1=1
# so FPGA-06, FPGA-07, and FPGA-13 can reuse them directly).
opentitan_binary(
    name = "bin_bl0_tier1_hybrid_spx_pure",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
    manifest = ":manifest_bl0_tier1_hybrid_spx_pure",
    spx_key = _BL0_LEAF_SPX_PURE,
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_bl0_tier1_hybrid_spx_pure_signed_bin",
    testonly = True,
    srcs = [":bin_bl0_tier1_hybrid_spx_pure"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

opentitan_binary(
    name = "bin_bl0_tier2_hybrid_spx_prehash",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_PREHASH_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
    manifest = ":manifest_bl0_tier2_hybrid_spx_prehash",
    spx_key = _BL0_PREHASH_LEAF_SPX,
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_bl0_tier2_hybrid_spx_prehash_signed_bin",
    testonly = True,
    srcs = [":bin_bl0_tier2_hybrid_spx_prehash"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

# (1) Hybrid Root (`app_prod_0`, HybridSpxPure) with `certs[0].delegate_key_alg`
# downgraded to `EcdsaP256` -> `kErrorDelegationBadAlgorithm` (0x0c444c03).
mutate_bl0_delegated_image(
    name = "img_fpga05_hybrid_root_ecdsa_cert1",
    src = ":bin_bl0_tier1_hybrid_spx_pure_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    issuer0_spx_key = _OWNER_ROOT_PROD_SPX,
    leaf_key = _BL0_LEAF_ECDSA,
    leaf_spx_key = _BL0_LEAF_SPX_PURE,
    set_delegate_key_alg = ["0:{}".format(hex(CONST.DELEGATION.KEY_ALG.ECDSA_P256))],
    spx_domain = "Pure",
)

# (2) Hybrid Cert 1 (`HybridSpxPrehash`) with `certs[1].delegate_key_alg`
# downgraded to `EcdsaP256` -> `kErrorDelegationBadPolicySubsetting` (0x03444c03).
mutate_bl0_delegated_image(
    name = "img_fpga05_hybrid_cert1_ecdsa_cert2",
    src = ":bin_bl0_tier2_hybrid_spx_prehash_signed_bin",
    issuer0_key = _OWNER_ROOT_DEV_ECDSA,
    issuer0_spx_key = _OWNER_ROOT_DEV_SPX,
    issuer1_key = _BL0_PREHASH_INTERM_ECDSA,
    issuer1_spx_key = _BL0_PREHASH_INTERM_SPX,
    leaf_key = _BL0_PREHASH_LEAF_ECDSA,
    leaf_spx_key = _BL0_PREHASH_LEAF_SPX,
    set_delegate_key_alg = ["1:{}".format(hex(CONST.DELEGATION.KEY_ALG.ECDSA_P256))],
    spx_domain = "PreHashedSha256",
)

# (3) Hybrid Root + Hybrid Cert 1 (`HybridSpxPure`) with `entries[9]` (`DLGS`)
# stripped -> `kErrorManifestBadExtension` (0x044d410d).
mutate_bl0_delegated_image(
    name = "img_fpga05_hybrid_missing_dlgs_entries9",
    src = ":bin_bl0_tier1_hybrid_spx_pure_signed_bin",
    leaf_key = _BL0_LEAF_ECDSA,
    leaf_spx_key = _BL0_LEAF_SPX_PURE,
    spx_domain = "Pure",
    strip_dlgs = True,
)

_FPGA05_TESTS = [
    {
        "name": "fpga05_hybrid_root_ecdsa_cert1",
        "bin": ":img_fpga05_hybrid_root_ecdsa_cert1",
        "bfv": CONST.BFV.DELEGATION.BAD_ALGORITHM,
    },
    {
        "name": "fpga05_hybrid_cert1_ecdsa_cert2",
        "bin": ":img_fpga05_hybrid_cert1_ecdsa_cert2",
        "bfv": CONST.BFV.DELEGATION.BAD_POLICY_SUBSETTING,
    },
    {
        "name": "fpga05_hybrid_missing_dlgs_entries9",
        "bin": ":img_fpga05_hybrid_missing_dlgs_entries9",
        "bfv": CONST.BFV.MANIFEST.BAD_EXTENSION,
    },
]

[
    opentitan_test(
        name = t["name"],
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a}",
            binaries = {
                t["bin"]: "slot_a",
            },
            exit_failure = "PASS|FAIL|FAULT|BFV:.{8}",
            exit_success = "BFV:{}".format(hex_digits(t["bfv"])),
            rom_ext = _ROM_EXT_DELEGATION,
            testopt_clear_before_test = "True",
        ),
    )
    for t in _FPGA05_TESTS
]

test_suite(
    name = "fpga05_hybrid_downgrade_suite",
    tests = [":" + t["name"] for t in _FPGA05_TESTS],
)

# ---------------------------------------------------------------------------
# FPGA-06: Hybrid Partial-Failure Tests (6 Combinations)
# ---------------------------------------------------------------------------

# (1) Tier 1 ECDSA corrupted, Tier 1 SPX valid; downstream Tier 2 & BL0 validly
# re-signed -> `kErrorDelegationBadSignature` (0x0d444c03).
mutate_bl0_delegated_image(
    name = "img_fpga06_t1_bad_ecdsa_good_spx",
    src = ":bin_bl0_tier2_hybrid_spx_prehash_signed_bin",
    corrupt_cert_sig = 0,
    issuer0_key = _OWNER_ROOT_DEV_ECDSA,
    issuer0_spx_key = _OWNER_ROOT_DEV_SPX,
    issuer1_key = _BL0_PREHASH_INTERM_ECDSA,
    issuer1_spx_key = _BL0_PREHASH_INTERM_SPX,
    leaf_key = _BL0_PREHASH_LEAF_ECDSA,
    leaf_spx_key = _BL0_PREHASH_LEAF_SPX,
    spx_domain = "PreHashedSha256",
)

# (2) Tier 1 ECDSA valid, Tier 1 SPX corrupted (outside signed_region_end) ->
# `kErrorDelegationBadSignature` (0x0d444c03).
mutate_bl0_delegated_image(
    name = "img_fpga06_t1_good_ecdsa_bad_spx",
    src = ":bin_bl0_tier2_hybrid_spx_prehash_signed_bin",
    corrupt_dlgs_sig = 0,
    no_resign = True,
)

# (3) Tier 1 ECDSA+SPX valid, Tier 2 ECDSA corrupted, Tier 2 SPX valid, outer
# BL0 ECDSA+SPX validly re-signed -> `kErrorDelegationBadSignature` (0x0d444c03).
mutate_bl0_delegated_image(
    name = "img_fpga06_t2_bad_ecdsa_good_spx",
    src = ":bin_bl0_tier2_hybrid_spx_prehash_signed_bin",
    corrupt_cert_sig = 1,
    issuer0_key = _OWNER_ROOT_DEV_ECDSA,
    issuer0_spx_key = _OWNER_ROOT_DEV_SPX,
    issuer1_key = _BL0_PREHASH_INTERM_ECDSA,
    issuer1_spx_key = _BL0_PREHASH_INTERM_SPX,
    leaf_key = _BL0_PREHASH_LEAF_ECDSA,
    leaf_spx_key = _BL0_PREHASH_LEAF_SPX,
    spx_domain = "PreHashedSha256",
)

# (4) Tier 1 ECDSA+SPX valid, Tier 2 ECDSA valid, Tier 2 SPX corrupted ->
# `kErrorDelegationBadSignature` (0x0d444c03).
mutate_bl0_delegated_image(
    name = "img_fpga06_t2_good_ecdsa_bad_spx",
    src = ":bin_bl0_tier2_hybrid_spx_prehash_signed_bin",
    corrupt_dlgs_sig = 1,
    no_resign = True,
)

# (5) Both cert tiers valid, BL0 payload ECDSA corrupted, BL0 payload SPX valid
# -> `kErrorSigverifyBadEcdsaSignature` (0x07535603).
mutate_bl0_delegated_image(
    name = "img_fpga06_bl0_bad_ecdsa_good_spx",
    src = ":bin_bl0_tier2_hybrid_spx_prehash_signed_bin",
    corrupt_manifest_ecdsa_sig = True,
    no_resign = True,
)

# (6) Both cert tiers valid, BL0 payload ECDSA valid, BL0 payload SPX corrupted
# -> `kErrorSigverifyBadSpxSignature` (0x02535603).
mutate_bl0_delegated_image(
    name = "img_fpga06_bl0_good_ecdsa_bad_spx",
    src = ":bin_bl0_tier2_hybrid_spx_prehash_signed_bin",
    corrupt_manifest_spx_sig = True,
    no_resign = True,
)

_FPGA06_TESTS = [
    {
        "name": "fpga06_t1_bad_ecdsa_good_spx",
        "bin": ":img_fpga06_t1_bad_ecdsa_good_spx",
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
    {
        "name": "fpga06_t1_good_ecdsa_bad_spx",
        "bin": ":img_fpga06_t1_good_ecdsa_bad_spx",
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
    {
        "name": "fpga06_t2_bad_ecdsa_good_spx",
        "bin": ":img_fpga06_t2_bad_ecdsa_good_spx",
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
    {
        "name": "fpga06_t2_good_ecdsa_bad_spx",
        "bin": ":img_fpga06_t2_good_ecdsa_bad_spx",
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
    {
        "name": "fpga06_bl0_bad_ecdsa_good_spx",
        "bin": ":img_fpga06_bl0_bad_ecdsa_good_spx",
        "bfv": CONST.BFV.SIGVERIFY.BAD_ECDSA_SIGNATURE,
    },
    {
        "name": "fpga06_bl0_good_ecdsa_bad_spx",
        "bin": ":img_fpga06_bl0_good_ecdsa_bad_spx",
        "bfv": CONST.BFV.SIGVERIFY.BAD_SPX_SIGNATURE,
    },
]

[
    opentitan_test(
        name = t["name"],
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a}",
            binaries = {
                t["bin"]: "slot_a",
            },
            exit_failure = "PASS|FAIL|FAULT|BFV:.{8}",
            exit_success = "BFV:{}".format(hex_digits(t["bfv"])),
            rom_ext = _ROM_EXT_DELEGATION,
            testopt_clear_before_test = "True",
        ),
    )
    for t in _FPGA06_TESTS
]

test_suite(
    name = "fpga06_hybrid_partial_failure_suite",
    tests = [":" + t["name"] for t in _FPGA06_TESTS],
)

# ---------------------------------------------------------------------------
# FPGA-07: PQ Key Substitution Attack in Unsigned `entries[9]` (`DLGS`)
# ---------------------------------------------------------------------------

_ATTACKER_SPX_KEY = {"//sw/device/silicon_creator/rom/keys/fake/spx:spx_keyset": "test_key_0"}

# (1) Swap `DLGS.entries[0].delegate_spx_key` with attacker SPX key and re-sign
# outer BL0 payload (ECDSA + attacker SPX) while leaving Tier-1 ECDSA + SPX
# untouched -> Tier-1 ECDSA catches substitution with `BAD_SIGNATURE`.
mutate_bl0_delegated_image(
    name = "img_fpga07_pq_key_sub_caught_by_ecdsa",
    src = ":bin_bl0_tier1_hybrid_spx_pure_signed_bin",
    leaf_key = _BL0_LEAF_ECDSA,
    leaf_spx_key = _ATTACKER_SPX_KEY,
    spx_domain = "Pure",
    swap_dlgs_pk_key = _ATTACKER_SPX_KEY,
    swap_dlgs_pk_tier = 0,
)

# (2) Same PQ key swap + re-sign ONLY Tier-1 ECDSA with Root ECDSA over the
# substituted PQ key (leaving Tier-1 SPX untouched), then re-sign BOTH outer BL0
# payload ECDSA and outer BL0 payload SPX (with attacker SPX key) -> Tier-1 ECDSA
# passes and Tier-1 SPX catches substitution with `BAD_SIGNATURE`.
mutate_bl0_delegated_image(
    name = "img_fpga07_pq_key_sub_caught_by_spx",
    src = ":bin_bl0_tier1_hybrid_spx_pure_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    leaf_spx_key = _ATTACKER_SPX_KEY,
    resign_cert0_ecdsa_over_swapped_pk = True,
    spx_domain = "Pure",
    swap_dlgs_pk_key = _ATTACKER_SPX_KEY,
    swap_dlgs_pk_tier = 0,
)

_FPGA07_TESTS = [
    {
        "name": "fpga07_pq_key_sub_caught_by_ecdsa",
        "bin": ":img_fpga07_pq_key_sub_caught_by_ecdsa",
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
    {
        "name": "fpga07_pq_key_sub_caught_by_spx",
        "bin": ":img_fpga07_pq_key_sub_caught_by_spx",
        "bfv": CONST.BFV.DELEGATION.BAD_SIGNATURE,
    },
]

[
    opentitan_test(
        name = t["name"],
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a}",
            binaries = {
                t["bin"]: "slot_a",
            },
            exit_failure = "PASS|FAIL|FAULT|BFV:.{8}",
            exit_success = "BFV:{}".format(hex_digits(t["bfv"])),
            rom_ext = _ROM_EXT_DELEGATION,
            testopt_clear_before_test = "True",
        ),
    )
    for t in _FPGA07_TESTS
]

test_suite(
    name = "fpga07_pq_key_substitution_suite",
    tests = [":" + t["name"] for t in _FPGA07_TESTS],
)

# ---------------------------------------------------------------------------
# FPGA-08: `device_id` Selector Bits (`0..7`) Constraint Tests (5 Sub-Cases)
# ---------------------------------------------------------------------------

# Little-endian 32-bit words of `HW_CFG0.DEVICE_ID` in `_OTP_DELEGATION`
# (`DEVICE_ID = "0000000011111111222222223333333344444444555555556666666600010001"`).
_OTP_DEVICE_ID_WORDS = [
    0x00010001,
    0x66666666,
    0x55555555,
    0x44444444,
    0x33333333,
    0x22222222,
    0x11111111,
    0x00000000,
]

_FPGA08_CASES = [
    {
        "name": "fpga08_device_id_fleet_wide_0x00",
        "usage_constraint": 0x7800,
        "device_id": [0xdeadbeef] * 8,
        "bfv": None,
    },
    {
        "name": "fpga08_device_id_sku_masked_0x03_match",
        "usage_constraint": 0x7803,
        "device_id": _OTP_DEVICE_ID_WORDS[:2] + [0xdeadbeef] * 6,
        "bfv": None,
    },
    {
        "name": "fpga08_device_id_full_nodelock_0xff_match",
        "usage_constraint": 0x78ff,
        "device_id": _OTP_DEVICE_ID_WORDS,
        "bfv": None,
    },
    {
        "name": "fpga08_device_id_sku_masked_word1_mismatch",
        "usage_constraint": 0x7803,
        "device_id": [0x00010001, 0x66666667] + [0xdeadbeef] * 6,
        "bfv": CONST.BFV.DELEGATION.BAD_DEVICE_ID,
    },
    {
        "name": "fpga08_device_id_full_nodelock_word5_mismatch",
        "usage_constraint": 0x78ff,
        "device_id": _OTP_DEVICE_ID_WORDS[:5] + [0x22222223] + _OTP_DEVICE_ID_WORDS[6:],
        "bfv": CONST.BFV.DELEGATION.BAD_DEVICE_ID,
    },
]

[
    manifest(d = {
        "name": "manifest_{}".format(c["name"]),
        "identifier": hex(CONST.OWNER),
        "version_major": "1",
        "version_minor": "0",
        "security_version": "1",
        "max_key_version": "1",
        "binding_value": _SHARED_BINDING_VALUE,
        "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
        "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
        "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
        "delegation_chain": delegation_chain([
            delegation_cert(
                allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
                cert_type = "LEAF",
                device_id = c["device_id"],
                key_diversifier = [0] * 7,
                key_domain = "Prod",
                max_security_version = 5,
                min_security_version = 1,
                target_identifier = "OTB0",
                usage_constraint = c["usage_constraint"],
            ),
        ]),
    })
    for c in _FPGA08_CASES
]

[
    opentitan_test(
        name = c["name"],
        srcs = ["rom_ext_delegation_e2e_test.c"],
        defines = [
            "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
            "EXPECTED_ROM_DELEGATION_DEPTH=0u",
            "EXPECTED_BL0_SLOT=kBootSlotA",
            "CHECK_KEYMGR_CDI1=0",
            "CHECK_DEBUG_LOCKED=0",
            "BOOT_SVC_DENIAL_MODE=0",
        ],
        ecdsa_key = _BL0_LEAF_ECDSA,
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            exit_failure = "PASS|FAIL|FAULT|BFV:.{8}" if c["bfv"] else DEFAULT_TEST_FAILURE_MSG,
            exit_success = "BFV:{}".format(hex_digits(c["bfv"])) if c["bfv"] else DEFAULT_TEST_SUCCESS_MSG,
            otp = _OTP_DELEGATION,
            rom_ext = _ROM_EXT_DELEGATION,
            testopt_clear_before_test = "True",
        ),
        manifest = ":manifest_{}".format(c["name"]),
        deps = _COMMON_DEPS,
    )
    for c in _FPGA08_CASES
]

test_suite(
    name = "fpga08_device_id_suite",
    tests = [":" + c["name"] for c in _FPGA08_CASES],
)

# ---------------------------------------------------------------------------
# FPGA-09: `manuf_state_creator` (Bit 8) & `manuf_state_owner` (Bit 9) Tests
# ---------------------------------------------------------------------------

otp_json(
    name = "otp_json_delegation_manuf_state",
    testonly = True,
    partitions = [
        otp_partition(
            name = "CREATOR_SW_CFG",
            items = {
                "CREATOR_SW_CFG_MANUF_STATE": otp_hex(0xfedcba98),
            },
        ),
        otp_partition(
            name = "OWNER_SW_CFG",
            items = {
                "OWNER_SW_CFG_MANUF_STATE": otp_hex(0x12345678),
            },
        ),
    ],
)

otp_image(
    name = "otp_img_delegation_manuf_state_rma",
    testonly = True,
    src = "//hw/top_earlgrey/data/otp:otp_json_rma",
    overlays = STD_OTP_OVERLAYS + [
        "//sw/device/silicon_creator/rom_ext/e2e:otp_json_secret2_locked",
        "//sw/device/silicon_creator/rom/e2e/delegation:otp_json_keymgr_otp_meas_en",
        ":otp_json_delegation_manuf_state",
    ],
)

_FPGA09_CASES = [
    {
        "name": "fpga09_manuf_state_creator_match",
        "usage_constraint": 0x7900,
        "manuf_state_creator": 0xfedcba98,
        "manuf_state_owner": 0xdeadbeef,
        "bfv": None,
    },
    {
        "name": "fpga09_manuf_state_creator_mismatch",
        "usage_constraint": 0x7900,
        "manuf_state_creator": 0xfedcba99,
        "manuf_state_owner": 0x12345678,
        "bfv": CONST.BFV.DELEGATION.BAD_CREATOR_MANUF_STATE,
    },
    {
        "name": "fpga09_manuf_state_owner_match",
        "usage_constraint": 0x7a00,
        "manuf_state_creator": 0xdeadbeef,
        "manuf_state_owner": 0x12345678,
        "bfv": None,
    },
    {
        "name": "fpga09_manuf_state_owner_mismatch",
        "usage_constraint": 0x7a00,
        "manuf_state_creator": 0xfedcba98,
        "manuf_state_owner": 0x12345679,
        "bfv": CONST.BFV.DELEGATION.BAD_OWNER_MANUF_STATE,
    },
]

[
    manifest(d = {
        "name": "manifest_{}".format(c["name"]),
        "identifier": hex(CONST.OWNER),
        "version_major": "1",
        "version_minor": "0",
        "security_version": "1",
        "max_key_version": "1",
        "binding_value": _SHARED_BINDING_VALUE,
        "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
        "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
        "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
        "delegation_chain": delegation_chain([
            delegation_cert(
                allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
                cert_type = "LEAF",
                key_diversifier = [0] * 7,
                key_domain = "Prod",
                manuf_state_creator = c["manuf_state_creator"],
                manuf_state_owner = c["manuf_state_owner"],
                max_security_version = 5,
                min_security_version = 1,
                target_identifier = "OTB0",
                usage_constraint = c["usage_constraint"],
            ),
        ]),
    })
    for c in _FPGA09_CASES
]

[
    opentitan_test(
        name = c["name"],
        srcs = ["rom_ext_delegation_e2e_test.c"],
        defines = [
            "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
            "EXPECTED_ROM_DELEGATION_DEPTH=0u",
            "EXPECTED_BL0_SLOT=kBootSlotA",
            "CHECK_KEYMGR_CDI1=0",
            "CHECK_DEBUG_LOCKED=0",
            "BOOT_SVC_DENIAL_MODE=0",
        ],
        ecdsa_key = _BL0_LEAF_ECDSA,
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            exit_failure = "PASS|FAIL|FAULT|BFV:.{8}" if c["bfv"] else DEFAULT_TEST_FAILURE_MSG,
            exit_success = "BFV:{}".format(hex_digits(c["bfv"])) if c["bfv"] else DEFAULT_TEST_SUCCESS_MSG,
            otp = ":otp_img_delegation_manuf_state_rma",
            rom_ext = _ROM_EXT_DELEGATION,
            testopt_clear_before_test = "True",
        ),
        manifest = ":manifest_{}".format(c["name"]),
        deps = _COMMON_DEPS,
    )
    for c in _FPGA09_CASES
]

test_suite(
    name = "fpga09_manuf_state_suite",
    tests = [":" + c["name"] for c in _FPGA09_CASES],
)

# ---------------------------------------------------------------------------
# FPGA-10: `life_cycle_state` Bitmask (Bit 10) Across DEV/PROD/PROD_END/RMA
# (TEST_UNLOCKED0 is verified in `//sw/device/silicon_creator/rom/e2e/delegation`
# because RTL disables `lc_keymgr_en_o` in TEST_UNLOCKED0..7.)
# ---------------------------------------------------------------------------

[
    otp_image(
        name = "otp_img_delegation_{}".format(lc),
        testonly = True,
        src = "//hw/top_earlgrey/data/otp:otp_json_{}".format(lc),
        overlays = STD_OTP_OVERLAYS + [
            "//sw/device/silicon_creator/rom_ext/e2e:otp_json_secret2_locked",
            "//sw/device/silicon_creator/rom/e2e/delegation:otp_json_keymgr_otp_meas_en",
        ],
    )
    for lc in [
        "dev",
        "prod",
        "prod_end",
    ]
]

_FPGA10_LC_STATES = [
    ("dev", 0x02, ":otp_img_delegation_dev"),
    ("prod", 0x04, ":otp_img_delegation_prod"),
    ("prod_end", 0x08, ":otp_img_delegation_prod_end"),
    ("rma", 0x10, _OTP_DELEGATION),
]

_FPGA10_ROM_EXT_CASES = [
    {
        "name": "fpga10_lc_{}_{}".format(lc_name, "match" if is_match else "mismatch"),
        "lc_mask": lc_bit if is_match else (0x1f ^ lc_bit),
        "otp": otp_img,
        "bfv": None if is_match else CONST.BFV.DELEGATION.BAD_LIFECYCLE,
    }
    for (lc_name, lc_bit, otp_img) in _FPGA10_LC_STATES
    for is_match in [
        True,
        False,
    ]
]

[
    manifest(d = {
        "name": "manifest_{}".format(c["name"]),
        "identifier": hex(CONST.OWNER),
        "version_major": "1",
        "version_minor": "0",
        "security_version": "1",
        "max_key_version": "1",
        "binding_value": _SHARED_BINDING_VALUE,
        "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
        "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
        "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
        "delegation_chain": delegation_chain([
            delegation_cert(
                allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
                cert_type = "LEAF",
                key_diversifier = [0] * 7,
                key_domain = "Prod",
                life_cycle_state = c["lc_mask"],
                max_security_version = 5,
                min_security_version = 1,
                target_identifier = "OTB0",
                # Capabilities (0x7800) | Bit 10 life_cycle_state (0x0400) = 0x7c00.
                usage_constraint = 0x7c00,
            ),
        ]),
    })
    for c in _FPGA10_ROM_EXT_CASES
]

[
    opentitan_test(
        name = c["name"],
        srcs = ["rom_ext_delegation_e2e_test.c"],
        defines = [
            "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
            "EXPECTED_ROM_DELEGATION_DEPTH=0u",
            "EXPECTED_BL0_SLOT=kBootSlotA",
            "CHECK_KEYMGR_CDI1=0",
            "CHECK_DEBUG_LOCKED=0",
            "BOOT_SVC_DENIAL_MODE=0",
        ],
        ecdsa_key = _BL0_LEAF_ECDSA,
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            exit_failure = "PASS|FAIL|FAULT|BFV:.{8}" if c["bfv"] else DEFAULT_TEST_FAILURE_MSG,
            exit_success = "BFV:{}".format(hex_digits(c["bfv"])) if c["bfv"] else DEFAULT_TEST_SUCCESS_MSG,
            otp = c["otp"],
            rom_ext = _ROM_EXT_DELEGATION,
            testopt_clear_before_test = "True",
        ),
        manifest = ":manifest_{}".format(c["name"]),
        deps = _COMMON_DEPS,
    )
    for c in _FPGA10_ROM_EXT_CASES
]

test_suite(
    name = "fpga10_lifecycle_rom_ext_suite",
    tests = [":" + c["name"] for c in _FPGA10_ROM_EXT_CASES],
)

# ---------------------------------------------------------------------------
# FPGA-11: Multi-Tenant Sealing Isolation Under a Single Root Key
# ---------------------------------------------------------------------------

filegroup(
    name = "rom_ext_delegation_signed_bin",
    testonly = True,
    srcs = [_ROM_EXT_DELEGATION],
    output_group = "fpga_cw340_signed_bin",
)

_FPGA11_TENANTS = [
    (
        "team_a",
        [
            0x11110001,
            0x11110002,
            0x11110003,
            0x11110004,
            0x11110005,
            0x11110006,
            0x11110007,
        ],
    ),
    (
        "team_b",
        [
            0x22220001,
            0x22220002,
            0x22220003,
            0x22220004,
            0x22220005,
            0x22220006,
            0x22220007,
        ],
    ),
]

[
    manifest(d = {
        "name": "manifest_fpga11_{}".format(team),
        "identifier": hex(CONST.OWNER),
        "version_major": "1",
        "version_minor": "0",
        "security_version": "1",
        "max_key_version": "1",
        "binding_value": _SHARED_BINDING_VALUE,
        "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
        "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
        "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
        "delegation_chain": delegation_chain([
            delegation_cert(
                allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
                cert_type = "LEAF",
                key_diversifier = diversifier,
                key_domain = "Prod",
                max_security_version = 5,
                min_security_version = 1,
                target_identifier = "OTB0",
                usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
            ),
        ]),
    })
    for (team, diversifier) in _FPGA11_TENANTS
]

[
    opentitan_binary(
        name = "bin_fpga11_{}".format(team),
        testonly = True,
        srcs = ["rom_ext_delegation_e2e_test.c"],
        defines = [
            "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
            "EXPECTED_ROM_DELEGATION_DEPTH=0u",
            "EXPECTED_BL0_SLOT=kBootSlotA",
            "CHECK_KEYMGR_CDI1=1",
            "CHECK_DEBUG_LOCKED=0",
            "BOOT_SVC_DENIAL_MODE=0",
        ],
        ecdsa_key = _BL0_LEAF_ECDSA,
        exec_env = [
            "//hw/top_earlgrey:fpga_cw340_rom_ext",
        ],
        linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
        manifest = ":manifest_fpga11_{}".format(team),
        deps = _COMMON_DEPS,
    )
    for (team, _) in _FPGA11_TENANTS
]

[
    filegroup(
        name = "bin_fpga11_{}_signed_bin".format(team),
        testonly = True,
        srcs = [":bin_fpga11_{}".format(team)],
        output_group = "fpga_cw340_rom_ext_signed_bin",
    )
    for (team, _) in _FPGA11_TENANTS
]

opentitan_test(
    name = "fpga11_multi_tenant_sealing_isolation",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_with_fake_keys": None,
    },
    fpga = fpga_params(
        data = [
            ":rom_ext_delegation_signed_bin",
            ":bin_fpga11_team_a_signed_bin",
            ":bin_fpga11_team_b_signed_bin",
        ],
        otp = _OTP_DELEGATION,
        test_cmd = """
            --rom-ext=$(rootpath :rom_ext_delegation_signed_bin)
            --bl0=$(rootpath :bin_fpga11_team_a_signed_bin)
            --bl0=$(rootpath :bin_fpga11_team_b_signed_bin)
            --expect-seal-pair=0:1:ne
        """,
        test_harness = "//sw/host/tests/rom_ext/delegation:keymgr_compare_test",
        testopt_bootstrap = "False",
        testopt_clear_before_test = "True",
    ),
)

# ---------------------------------------------------------------------------
# FPGA-12: Direct <-> Delegated Sealing Key Continuity
# ---------------------------------------------------------------------------

# Tier-1 LEAF ECDSA with wildcard `key_domain = 0`, `key_diversifier = {0}`,
# `usage_constraint = 0x7800` (inherits `root_key->raw_diversifier = {Prod, 0..0}`).
manifest(d = {
    "name": "manifest_fpga12_delegated_wildcard_domain",
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = 0,
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

opentitan_binary(
    name = "bin_fpga12_delegated_explicit_prod",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
    manifest = ":manifest_bl0_tier1_prod",
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_fpga12_delegated_explicit_prod_signed_bin",
    testonly = True,
    srcs = [":bin_fpga12_delegated_explicit_prod"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

opentitan_binary(
    name = "bin_fpga12_delegated_wildcard_domain",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
    manifest = ":manifest_fpga12_delegated_wildcard_domain",
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_fpga12_delegated_wildcard_domain_signed_bin",
    testonly = True,
    srcs = [":bin_fpga12_delegated_wildcard_domain"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

opentitan_test(
    name = "fpga12_direct_delegated_sealing_continuity",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_with_fake_keys": None,
    },
    fpga = fpga_params(
        data = [
            ":rom_ext_delegation_signed_bin",
            ":bin_bl0_direct_baseline_signed_bin",
            ":bin_fpga12_delegated_explicit_prod_signed_bin",
            ":bin_fpga12_delegated_wildcard_domain_signed_bin",
        ],
        otp = _OTP_DELEGATION,
        test_cmd = """
            --rom-ext=$(rootpath :rom_ext_delegation_signed_bin)
            --bl0=$(rootpath :bin_bl0_direct_baseline_signed_bin)
            --bl0=$(rootpath :bin_fpga12_delegated_explicit_prod_signed_bin)
            --bl0=$(rootpath :bin_fpga12_delegated_wildcard_domain_signed_bin)
            --expect-seal-pair=0:1:eq
            --expect-seal-pair=0:2:eq
            --expect-attest-pair=0:1:ne
            --expect-attest-pair=0:2:ne
        """,
        test_harness = "//sw/host/tests/rom_ext/delegation:keymgr_compare_test",
        testopt_bootstrap = "False",
        testopt_clear_before_test = "True",
    ),
)

# ---------------------------------------------------------------------------
# FPGA-13: `DLGC` Included in BL0 Measurement / DICE CDI_1; `DLGS` Excluded
# ---------------------------------------------------------------------------

# Identical to `manifest_bl0_tier1_hybrid_spx_pure` except `expiration_epoch`
# inside `DLGC` (`entries[8]`) is changed from `[0, 0]` to `[1, 0]`.
manifest(d = {
    "name": "manifest_fpga13_dlgc_changed",
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "root_spx_key": _OWNER_ROOT_PROD_SPX,
    "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
    "delegate_spx_keys": [_BL0_LEAF_SPX_PURE],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "issuer_spx_keys": [_OWNER_ROOT_PROD_SPX],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            delegate_key_alg = "HybridSpxPure",
            expiration_epoch = [1, 0],
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
    "delegation_chain_spx": delegation_chain_spx([
        delegation_spx_entry(),
    ]),
})

opentitan_binary(
    name = "bin_fpga13_dlgc_changed",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = [
        "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
        "EXPECTED_ROM_DELEGATION_DEPTH=0u",
        "EXPECTED_BL0_SLOT=kBootSlotA",
        "CHECK_KEYMGR_CDI1=1",
        "CHECK_DEBUG_LOCKED=0",
        "BOOT_SVC_DENIAL_MODE=0",
    ],
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
    manifest = ":manifest_fpga13_dlgc_changed",
    spx_key = _BL0_LEAF_SPX_PURE,
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_fpga13_dlgc_changed_signed_bin",
    testonly = True,
    srcs = [":bin_fpga13_dlgc_changed"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

# Byte-for-byte identical `[0..signed_region_end)` to Image 0, with ONLY
# `DLGS.entries[0].signature` (`entries[9]`) re-signed with fresh randomized
# SPHINCS+ (mutator enforces new signature strictly differs from input).
mutate_bl0_delegated_image(
    name = "img_fpga13_dlgs_resigned",
    src = ":bin_bl0_tier1_hybrid_spx_pure_signed_bin",
    issuer0_spx_key = _OWNER_ROOT_PROD_SPX,
    resign_dlgs_only = True,
    spx_domain = "Pure",
)

opentitan_test(
    name = "fpga13_dice_dlgc_vs_dlgs_measurement",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_with_fake_keys": None,
    },
    fpga = fpga_params(
        data = [
            ":rom_ext_delegation_signed_bin",
            ":bin_bl0_tier1_hybrid_spx_pure_signed_bin",
            ":bin_fpga13_dlgc_changed_signed_bin",
            ":img_fpga13_dlgs_resigned",
        ],
        otp = _OTP_DELEGATION,
        test_cmd = """
            --rom-ext=$(rootpath :rom_ext_delegation_signed_bin)
            --bl0=$(rootpath :bin_bl0_tier1_hybrid_spx_pure_signed_bin)
            --bl0=$(rootpath :bin_fpga13_dlgc_changed_signed_bin)
            --bl0=$(rootpath :img_fpga13_dlgs_resigned)
            --expect-attest-pair=0:1:ne
            --expect-attest-pair=0:2:eq
            --expect-seal-pair=0:1:eq
            --expect-seal-pair=0:2:eq
        """,
        test_harness = "//sw/host/tests/rom_ext/delegation:keymgr_compare_test",
        testopt_bootstrap = "False",
        testopt_clear_before_test = "True",
    ),
)

# ---------------------------------------------------------------------------
# FPGA-14: 3-Step A/B Routine Key Rotation (Single-SVN Leaf Epoch V -> V+1)
# ---------------------------------------------------------------------------

_VIRTUAL_AB_DEFINES = [
    "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
    "EXPECTED_ROM_DELEGATION_DEPTH=0u",
    "EXPECTED_BL0_SLOT=0",
    "CHECK_KEYMGR_CDI1=1",
    "CHECK_DEBUG_LOCKED=0",
    "BOOT_SVC_DENIAL_MODE=0",
]

manifest(d = {
    "name": "manifest_fpga14_key_a_svn1",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 1,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

manifest(d = {
    "name": "manifest_fpga14_key_b_svn2",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "2",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_INTERM_ECDSA],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 2,
            min_security_version = 2,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

opentitan_binary(
    name = "bin_fpga14_key_a_svn1",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = _VIRTUAL_AB_DEFINES,
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_virtual",
    manifest = ":manifest_fpga14_key_a_svn1",
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_fpga14_key_a_svn1_signed_bin",
    testonly = True,
    srcs = [":bin_fpga14_key_a_svn1"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

opentitan_binary(
    name = "bin_fpga14_key_b_svn2",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = _VIRTUAL_AB_DEFINES,
    ecdsa_key = _BL0_INTERM_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_virtual",
    manifest = ":manifest_fpga14_key_b_svn2",
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_fpga14_key_b_svn2_signed_bin",
    testonly = True,
    srcs = [":bin_fpga14_key_b_svn2"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

mutate_bl0_delegated_image(
    name = "img_fpga14_key_a_inflated_svn2",
    src = ":bin_fpga14_key_a_svn1_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    set_manifest_secver = "2",
)

opentitan_test(
    name = "fpga14_ab_routine_key_rotation",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a} {slot_b}@{owner_slot_b}",
        binaries = {
            ":bin_fpga14_key_a_svn1": "slot_a",
            ":bin_fpga14_key_b_svn2": "slot_b",
        },
        data = [
            ":bin_fpga14_key_a_svn1_signed_bin",
            ":bin_fpga14_key_b_svn2_signed_bin",
            ":img_fpga14_key_a_inflated_svn2",
        ],
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        test_cmd = """
            --img-key-a-svn1=$(rootpath :bin_fpga14_key_a_svn1_signed_bin)
            --img-key-b-svn2=$(rootpath :bin_fpga14_key_b_svn2_signed_bin)
            --img-key-a-inflated-svn2=$(rootpath :img_fpga14_key_a_inflated_svn2)
        """,
        test_harness = "//sw/host/tests/rom_ext/delegation:ab_rotation_test",
        testopt_clear_before_test = "True",
        timeout = "moderate",
    ),
)

# ---------------------------------------------------------------------------
# FPGA-15: Emergency Leaf Key (Cert 2) Revocation via +1 AR Bump
# ---------------------------------------------------------------------------

_BL0_LEAF_ALT_ECDSA = {"//sw/device/silicon_creator/rom/keys/fake/ecdsa:ecdsa_keyset": "test_key_0"}

manifest(d = {
    "name": "manifest_fpga15_t2_leaf2a_svn1",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [
        _BL0_INTERM_ECDSA,
        _BL0_LEAF_ECDSA,
    ],
    "issuer_ecdsa_keys": [
        _OWNER_ROOT_PROD_ECDSA,
        _BL0_INTERM_ECDSA,
    ],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "INTR",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 1,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

manifest(d = {
    "name": "manifest_fpga15_t2_leaf2b_svn2",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "2",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [
        _BL0_INTERM_ECDSA,
        _BL0_LEAF_ALT_ECDSA,
    ],
    "issuer_ecdsa_keys": [
        _OWNER_ROOT_PROD_ECDSA,
        _BL0_INTERM_ECDSA,
    ],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "INTR",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 2,
            min_security_version = 2,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

opentitan_binary(
    name = "bin_fpga15_t2_leaf2a_svn1",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = _VIRTUAL_AB_DEFINES,
    ecdsa_key = _BL0_LEAF_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_virtual",
    manifest = ":manifest_fpga15_t2_leaf2a_svn1",
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_fpga15_t2_leaf2a_svn1_signed_bin",
    testonly = True,
    srcs = [":bin_fpga15_t2_leaf2a_svn1"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

opentitan_binary(
    name = "bin_fpga15_t2_leaf2b_svn2",
    testonly = True,
    srcs = ["rom_ext_delegation_e2e_test.c"],
    defines = _VIRTUAL_AB_DEFINES,
    ecdsa_key = _BL0_LEAF_ALT_ECDSA,
    exec_env = [
        "//hw/top_earlgrey:fpga_cw340_rom_ext",
    ],
    linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_virtual",
    manifest = ":manifest_fpga15_t2_leaf2b_svn2",
    deps = _COMMON_DEPS,
)

filegroup(
    name = "bin_fpga15_t2_leaf2b_svn2_signed_bin",
    testonly = True,
    srcs = [":bin_fpga15_t2_leaf2b_svn2"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

mutate_bl0_delegated_image(
    name = "img_fpga15_t2_leaf2a_inflated_svn2",
    src = ":bin_fpga15_t2_leaf2a_svn1_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    issuer1_key = _BL0_INTERM_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    set_manifest_secver = "2",
)

opentitan_test(
    name = "fpga15_emergency_leaf_revocation",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a} {slot_a}@{owner_slot_b}",
        binaries = {
            ":bin_fpga15_t2_leaf2a_svn1": "slot_a",
        },
        data = [
            ":bin_fpga15_t2_leaf2a_svn1_signed_bin",
            ":bin_fpga15_t2_leaf2b_svn2_signed_bin",
            ":img_fpga15_t2_leaf2a_inflated_svn2",
        ],
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        test_cmd = """
            --img-t2-leaf2a-svn1=$(rootpath :bin_fpga15_t2_leaf2a_svn1_signed_bin)
            --img-t2-leaf2b-svn2=$(rootpath :bin_fpga15_t2_leaf2b_svn2_signed_bin)
            --img-t2-leaf2a-inflated-svn2=$(rootpath :img_fpga15_t2_leaf2a_inflated_svn2)
        """,
        test_harness = "//sw/host/tests/rom_ext/delegation:leaf_revocation_test",
        testopt_clear_before_test = "True",
        timeout = "moderate",
    ),
)

# ---------------------------------------------------------------------------
# FPGA-16: Emergency Intermediate Key (Cert 1) Revocation Bound (`V + K + 1`)
# ---------------------------------------------------------------------------

# Compromised `Cert_1 [1..4]` (`_BL0_INTERM_ECDSA`) -> `Cert_2 [1..1]` (`_BL0_LEAF_ECDSA`), SVN=1.
manifest(d = {
    "name": "manifest_fpga16_interm_v1",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [
        _BL0_INTERM_ECDSA,
        _BL0_LEAF_ECDSA,
    ],
    "issuer_ecdsa_keys": [
        _OWNER_ROOT_PROD_ECDSA,
        _BL0_INTERM_ECDSA,
    ],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "INTR",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 4,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 1,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

# Clean image at SVN=2 under replacement intermediate `_BL0_PREHASH_INTERM_ECDSA`.
manifest(d = {
    "name": "manifest_fpga16_legit_v2",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "2",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [
        _BL0_PREHASH_INTERM_ECDSA,
        _BL0_LEAF_ECDSA,
    ],
    "issuer_ecdsa_keys": [
        _OWNER_ROOT_PROD_ECDSA,
        _BL0_PREHASH_INTERM_ECDSA,
    ],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "INTR",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 8,
            min_security_version = 2,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 2,
            min_security_version = 2,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

# Compromised `Cert_1 [1..4]` mints rogue leaf `Cert_2_evil [2..2]` (`_BL0_LEAF_ALT_ECDSA`), SVN=2.
manifest(d = {
    "name": "manifest_fpga16_rogue_minted_v2",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "2",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [
        _BL0_INTERM_ECDSA,
        _BL0_LEAF_ALT_ECDSA,
    ],
    "issuer_ecdsa_keys": [
        _OWNER_ROOT_PROD_ECDSA,
        _BL0_INTERM_ECDSA,
    ],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "INTR",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 4,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 2,
            min_security_version = 2,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

# Clean replacement image at `V+K+1 = 5`: `Cert_1_new [5..8] -> Cert_2_new [5..5]`.
manifest(d = {
    "name": "manifest_fpga16_clean_v5",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "5",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [
        _BL0_PREHASH_INTERM_ECDSA,
        _BL0_LEAF_ECDSA,
    ],
    "issuer_ecdsa_keys": [
        _OWNER_ROOT_PROD_ECDSA,
        _BL0_PREHASH_INTERM_ECDSA,
    ],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "INTR",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 8,
            min_security_version = 5,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 5,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

_FPGA16_BINS = [
    ("interm_v1", _BL0_LEAF_ECDSA),
    ("legit_v2", _BL0_LEAF_ECDSA),
    ("rogue_minted_v2", _BL0_LEAF_ALT_ECDSA),
    ("clean_v5", _BL0_LEAF_ECDSA),
]

[
    opentitan_binary(
        name = "bin_fpga16_{}".format(name),
        testonly = True,
        srcs = ["rom_ext_delegation_e2e_test.c"],
        defines = _VIRTUAL_AB_DEFINES,
        ecdsa_key = leaf_key,
        exec_env = [
            "//hw/top_earlgrey:fpga_cw340_rom_ext",
        ],
        linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_virtual",
        manifest = ":manifest_fpga16_{}".format(name),
        deps = _COMMON_DEPS,
    )
    for (name, leaf_key) in _FPGA16_BINS
]

[
    filegroup(
        name = "bin_fpga16_{}_signed_bin".format(name),
        testonly = True,
        srcs = [":bin_fpga16_{}".format(name)],
        output_group = "fpga_cw340_rom_ext_signed_bin",
    )
    for (name, _) in _FPGA16_BINS
]

# Compromised `Cert_1 [1..4]` signs widened `Cert_2_evil [5..5]` at SVN=5 ->
# `BAD_POLICY_SUBSETTING` (0x03444c03).
mutate_bl0_delegated_image(
    name = "img_fpga16_rogue_widened_v5",
    src = ":bin_fpga16_rogue_minted_v2_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    issuer1_key = _BL0_INTERM_ECDSA,
    leaf_key = _BL0_LEAF_ALT_ECDSA,
    set_manifest_secver = "5",
    set_max_secver = ["1:5"],
    set_min_secver = ["1:5"],
)

# Compromised `Cert_1 [1..4]` signs valid-containment `Cert_2_evil [4..4]` with
# inflated `manifest.security_version = 5` -> `BAD_VERSION` (0x05444c03).
mutate_bl0_delegated_image(
    name = "img_fpga16_rogue_inflated_v5",
    src = ":bin_fpga16_rogue_minted_v2_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    issuer1_key = _BL0_INTERM_ECDSA,
    leaf_key = _BL0_LEAF_ALT_ECDSA,
    set_manifest_secver = "5",
    set_max_secver = ["1:4"],
    set_min_secver = ["1:4"],
)

opentitan_test(
    name = "fpga16_emergency_intermediate_revocation_bound",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a} {slot_a}@{owner_slot_b}",
        binaries = {
            ":bin_fpga16_interm_v1": "slot_a",
        },
        data = [
            ":bin_fpga16_legit_v2_signed_bin",
            ":bin_fpga16_rogue_minted_v2_signed_bin",
            ":bin_fpga16_clean_v5_signed_bin",
            ":img_fpga16_rogue_widened_v5",
            ":img_fpga16_rogue_inflated_v5",
        ],
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        test_cmd = """
            --img-legit-v2=$(rootpath :bin_fpga16_legit_v2_signed_bin)
            --img-rogue-minted-v2=$(rootpath :bin_fpga16_rogue_minted_v2_signed_bin)
            --img-clean-v5=$(rootpath :bin_fpga16_clean_v5_signed_bin)
            --img-rogue-widened-v5=$(rootpath :img_fpga16_rogue_widened_v5)
            --img-rogue-inflated-v5=$(rootpath :img_fpga16_rogue_inflated_v5)
        """,
        test_harness = "//sw/host/tests/rom_ext/delegation:intermediate_revocation_test",
        testopt_clear_before_test = "True",
        timeout = "moderate",
    ),
)

test_suite(
    name = "fpga16_intermediate_revocation_bound",
    tests = [":fpga16_emergency_intermediate_revocation_bound"],
)

# ---------------------------------------------------------------------------
# FPGA-17: Bidirectional Transition (Delegated -> Direct & Direct -> Delegated)
# ---------------------------------------------------------------------------

manifest(d = {
    "name": "manifest_fpga17_dlg_a_svn1",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "1",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 3,
            min_security_version = 1,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

manifest(d = {
    "name": "manifest_fpga17_direct_svn4",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "4",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
})

manifest(d = {
    "name": "manifest_fpga17_dlg_b_svn5",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "5",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_INTERM_ECDSA],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 5,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

_FPGA17_BINS = [
    ("dlg_a_svn1", _BL0_LEAF_ECDSA),
    ("direct_svn4", _OWNER_ROOT_PROD_ECDSA),
    ("dlg_b_svn5", _BL0_INTERM_ECDSA),
]

[
    opentitan_binary(
        name = "bin_fpga17_{}".format(name),
        testonly = True,
        srcs = ["rom_ext_delegation_e2e_test.c"],
        defines = _VIRTUAL_AB_DEFINES,
        ecdsa_key = sign_key,
        exec_env = [
            "//hw/top_earlgrey:fpga_cw340_rom_ext",
        ],
        linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_virtual",
        manifest = ":manifest_fpga17_{}".format(name),
        deps = _COMMON_DEPS,
    )
    for (name, sign_key) in _FPGA17_BINS
]

[
    filegroup(
        name = "bin_fpga17_{}_signed_bin".format(name),
        testonly = True,
        srcs = [":bin_fpga17_{}".format(name)],
        output_group = "fpga_cw340_rom_ext_signed_bin",
    )
    for (name, _) in _FPGA17_BINS
]

mutate_bl0_delegated_image(
    name = "img_fpga17_dlg_a_inflated_svn4",
    src = ":bin_fpga17_dlg_a_svn1_signed_bin",
    issuer0_key = _OWNER_ROOT_PROD_ECDSA,
    leaf_key = _BL0_LEAF_ECDSA,
    set_manifest_secver = "4",
)

opentitan_test(
    name = "fpga17_bidirectional_mode_transition",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a} {slot_a}@{owner_slot_b}",
        binaries = {
            ":bin_fpga17_dlg_a_svn1": "slot_a",
        },
        data = [
            ":bin_fpga17_dlg_a_svn1_signed_bin",
            ":img_fpga17_dlg_a_inflated_svn4",
            ":bin_fpga17_direct_svn4_signed_bin",
            ":bin_fpga17_dlg_b_svn5_signed_bin",
        ],
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        test_cmd = """
            --img-dlg-a-svn1=$(rootpath :bin_fpga17_dlg_a_svn1_signed_bin)
            --img-dlg-a-inflated-svn4=$(rootpath :img_fpga17_dlg_a_inflated_svn4)
            --img-direct-svn4=$(rootpath :bin_fpga17_direct_svn4_signed_bin)
            --img-dlg-b-svn5=$(rootpath :bin_fpga17_dlg_b_svn5_signed_bin)
        """,
        test_harness = "//sw/host/tests/rom_ext/delegation:mode_transition_test",
        testopt_clear_before_test = "True",
        timeout = "moderate",
    ),
)

# ---------------------------------------------------------------------------
# FPGA-18: Ownership Transfer (`UnlockedAny` / `UnlockedEndorsed`) Invalidates
#          Prior Owner's Delegates & Resets Counter
# ---------------------------------------------------------------------------

_OWNER1_ROOT_PROD_ECDSA = {"//sw/device/silicon_creator/lib/ownership/keys/dummy:ecdsa_keyset": "app_prod_0"}

# Owner 0 (`fake:app_prod_0` -> `rom/dev_key_0`), SVN=2, `usage_constraint = 0x7800`.
manifest(d = {
    "name": "manifest_fpga18_owner0_dlg_svn2",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "2",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
    "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 0,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

# Owner 1 (`dummy:app_prod_0` -> `rom/prod_key_1`), SVN=0!
manifest(d = {
    "name": "manifest_fpga18_owner1_dlg_svn0",
    "address_translation": hex(CONST.HARDENED_TRUE),
    "identifier": hex(CONST.OWNER),
    "version_major": "1",
    "version_minor": "0",
    "security_version": "0",
    "max_key_version": "1",
    "binding_value": _SHARED_BINDING_VALUE,
    "root_ecdsa_key": _OWNER1_ROOT_PROD_ECDSA,
    "delegate_ecdsa_keys": [_BL0_INTERM_ECDSA],
    "issuer_ecdsa_keys": [_OWNER1_ROOT_PROD_ECDSA],
    "delegation_chain": delegation_chain([
        delegation_cert(
            allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
            cert_type = "LEAF",
            key_diversifier = [0] * 7,
            key_domain = "Prod",
            max_security_version = 5,
            min_security_version = 0,
            target_identifier = "OTB0",
            usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
        ),
    ]),
})

_FPGA18_BINS = [
    ("owner0_dlg_svn2", _BL0_LEAF_ECDSA),
    ("owner1_dlg_svn0", _BL0_INTERM_ECDSA),
]

[
    opentitan_binary(
        name = "bin_fpga18_{}".format(name),
        testonly = True,
        srcs = ["rom_ext_delegation_e2e_test.c"],
        defines = _VIRTUAL_AB_DEFINES,
        ecdsa_key = sign_key,
        exec_env = [
            "//hw/top_earlgrey:fpga_cw340_rom_ext",
        ],
        linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_virtual",
        manifest = ":manifest_fpga18_{}".format(name),
        deps = _COMMON_DEPS,
    )
    for (name, sign_key) in _FPGA18_BINS
]

[
    filegroup(
        name = "bin_fpga18_{}_signed_bin".format(name),
        testonly = True,
        srcs = [":bin_fpga18_{}".format(name)],
        output_group = "fpga_cw340_rom_ext_signed_bin",
    )
    for (name, _) in _FPGA18_BINS
]

[
    opentitan_test(
        name = "fpga18_ownership_transfer_{}".format(mode_suffix),
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a} {slot_a}@{owner_slot_b}",
            binaries = {
                ":bin_fpga18_owner0_dlg_svn2": "slot_a",
            },
            data = [
                ":bin_fpga18_owner0_dlg_svn2_signed_bin",
                ":bin_fpga18_owner1_dlg_svn0_signed_bin",
                "//sw/device/silicon_creator/lib/ownership/keys/fake:unlock_key",
                "//sw/device/silicon_creator/lib/ownership/keys/dummy:owner_key",
                "//sw/device/silicon_creator/lib/ownership/keys/dummy:owner_key_pub",
                "//sw/device/silicon_creator/lib/ownership/keys/dummy:activate_key",
                "//sw/device/silicon_creator/lib/ownership/keys/dummy:unlock_key",
                "//sw/device/silicon_creator/lib/ownership/keys/dummy:app_prod_ecdsa_pub",
            ],
            otp = _OTP_DELEGATION,
            rom_ext = _ROM_EXT_DELEGATION,
            test_cmd = """
                --unlock-mode={unlock_mode}
                --owner0-unlock-key=$(rootpath //sw/device/silicon_creator/lib/ownership/keys/fake:unlock_key)
                --owner1-owner-key=$(rootpath //sw/device/silicon_creator/lib/ownership/keys/dummy:owner_key)
                --owner1-owner-key-pub=$(rootpath //sw/device/silicon_creator/lib/ownership/keys/dummy:owner_key_pub)
                --owner1-activate-key=$(rootpath //sw/device/silicon_creator/lib/ownership/keys/dummy:activate_key)
                --owner1-unlock-key=$(rootpath //sw/device/silicon_creator/lib/ownership/keys/dummy:unlock_key)
                --owner1-app-key-pub=$(rootpath //sw/device/silicon_creator/lib/ownership/keys/dummy:app_prod_ecdsa_pub)
                --img-owner0-dlg-svn2=$(rootpath :bin_fpga18_owner0_dlg_svn2_signed_bin)
                --img-owner1-dlg-svn0=$(rootpath :bin_fpga18_owner1_dlg_svn0_signed_bin)
            """.format(unlock_mode = unlock_mode),
            test_harness = "//sw/host/tests/rom_ext/delegation:ownership_transfer_delegation_test",
            testopt_clear_before_test = "True",
            timeout = "moderate",
        ),
    )
    for (mode_suffix, unlock_mode) in [
        ("any", "Any"),
        ("endorsed", "Endorsed"),
    ]
]

test_suite(
    name = "fpga18_ownership_transfer_suite",
    tests = [
        ":fpga18_ownership_transfer_any",
        ":fpga18_ownership_transfer_endorsed",
    ],
)

# ---------------------------------------------------------------------------
# FPGA-20: `expiration_epoch` Ignored During Early Boot & Covered by Issuer
#          Signature
# ---------------------------------------------------------------------------

_FPGA20_POSITIVE_CASES = [
    ("zero", [0, 0]),
    ("past", [1, 0]),
    ("future", [0xffffffff, 0xffffffff]),
]

[
    manifest(d = {
        "name": "manifest_fpga20_expiration_epoch_{}".format(name),
        "identifier": hex(CONST.OWNER),
        "version_major": "1",
        "version_minor": "0",
        "security_version": "1",
        "max_key_version": "1",
        "binding_value": _SHARED_BINDING_VALUE,
        "root_ecdsa_key": _OWNER_ROOT_PROD_ECDSA,
        "delegate_ecdsa_keys": [_BL0_LEAF_ECDSA],
        "issuer_ecdsa_keys": [_OWNER_ROOT_PROD_ECDSA],
        "delegation_chain": delegation_chain([
            delegation_cert(
                allowed_slots = CONST.DELEGATION.ALLOWED_SLOTS_BOTH,
                cert_type = "LEAF",
                expiration_epoch = epoch,
                key_diversifier = [0] * 7,
                key_domain = "Prod",
                max_security_version = 5,
                min_security_version = 1,
                target_identifier = "OTB0",
                usage_constraint = CONST.DELEGATION.USAGE_CONSTRAINT_CAPABILITY_MASK,
            ),
        ]),
    })
    for (name, epoch) in _FPGA20_POSITIVE_CASES
]

[
    opentitan_binary(
        name = "bin_fpga20_expiration_epoch_{}".format(name),
        testonly = True,
        srcs = ["rom_ext_delegation_e2e_test.c"],
        defines = [
            "EXPECTED_ROM_EXT_SLOT=kBootSlotA",
            "EXPECTED_ROM_DELEGATION_DEPTH=0u",
            "EXPECTED_BL0_SLOT=kBootSlotA",
            "CHECK_KEYMGR_CDI1=1",
            "CHECK_DEBUG_LOCKED=0",
            "BOOT_SVC_DENIAL_MODE=0",
        ],
        ecdsa_key = _BL0_LEAF_ECDSA,
        exec_env = [
            "//hw/top_earlgrey:fpga_cw340_rom_ext",
        ],
        linker_script = "//sw/device/lib/testing/test_framework:ottf_ld_silicon_owner_slot_a",
        manifest = ":manifest_fpga20_expiration_epoch_{}".format(name),
        deps = _COMMON_DEPS,
    )
    for (name, _) in _FPGA20_POSITIVE_CASES
]

filegroup(
    name = "bin_fpga20_expiration_epoch_past_signed_bin",
    testonly = True,
    srcs = [":bin_fpga20_expiration_epoch_past"],
    output_group = "fpga_cw340_rom_ext_signed_bin",
)

[
    opentitan_test(
        name = "fpga20_expiration_epoch_{}".format(name),
        exec_env = {
            "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
        },
        fpga = fpga_params(
            assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a}",
            binaries = {
                ":bin_fpga20_expiration_epoch_{}".format(name): "slot_a",
            },
            otp = _OTP_DELEGATION,
            rom_ext = _ROM_EXT_DELEGATION,
            testopt_clear_before_test = "True",
        ),
    )
    for (name, _) in _FPGA20_POSITIVE_CASES
]

# Flip 1 bit in `certs[0].constraints.expiration_epoch` (offset 96) WITHOUT
# re-signing `certs[0].issuer_signature`, while validly re-signing the outer
# BL0 payload with `_BL0_LEAF_ECDSA`. Proves `expiration_epoch` is strictly
# covered by `certs[0].issuer_signature` (`kErrorDelegationBadSignature`).
mutate_bl0_delegated_image(
    name = "img_fpga20_expiration_epoch_tampered",
    src = ":bin_fpga20_expiration_epoch_past_signed_bin",
    corrupt_expiration_epoch_no_resign = 0,
    leaf_key = _BL0_LEAF_ECDSA,
)

opentitan_test(
    name = "fpga20_expiration_epoch_tampered_no_resign",
    exec_env = {
        "//hw/top_earlgrey:fpga_cw340_rom_ext": None,
    },
    fpga = fpga_params(
        assemble = "{rom_ext}@{rom_ext_slot_a} {slot_a}@{owner_slot_a}",
        binaries = {
            ":img_fpga20_expiration_epoch_tampered": "slot_a",
        },
        exit_failure = "PASS|FAIL|FAULT|BFV:.{8}",
        exit_success = "BFV:{}".format(
            hex_digits(CONST.BFV.DELEGATION.BAD_SIGNATURE),
        ),
        otp = _OTP_DELEGATION,
        rom_ext = _ROM_EXT_DELEGATION,
        testopt_clear_before_test = "True",
    ),
)

test_suite(
    name = "fpga20_expiration_epoch_suite",
    tests = [
        ":fpga20_expiration_epoch_zero",
        ":fpga20_expiration_epoch_past",
        ":fpga20_expiration_epoch_future",
        ":fpga20_expiration_epoch_tampered_no_resign",
    ],
)
