# Copyright lowRISC contributors (OpenTitan project).
# Licensed under the Apache License, Version 2.0, see LICENSE for details.
# SPDX-License-Identifier: Apache-2.0

"""Test-only Bazel rule for mutating & re-signing delegated BL0 binaries."""

load("@opentitan_signing_infra//signing:defs.bzl", "KeySetInfo")
load("//rules/opentitan:toolchain.bzl", "LOCALTOOLS_TOOLCHAIN")

def _resolve_key(key_dict, attr_name):
    if not key_dict:
        return None
    if len(key_dict) != 1:
        fail("Expected exactly one {{keyset: name}} pair for {}".format(attr_name))
    target, name = key_dict.items()[0]
    if KeySetInfo in target:
        ksi = target[KeySetInfo]
        if name not in ksi.keys:
            fail("Key '{}' not found in {} (available: {})".format(name, target.label, ksi.keys.keys()))
        return ksi.keys[name]
    files = target[DefaultInfo].files.to_list()
    if len(files) != 1:
        fail("Expected single key file for {}".format(attr_name))
    return files[0]

def _mutate_bl0_delegated_image_impl(ctx):
    opentitantool = ctx.toolchains[LOCALTOOLS_TOOLCHAIN].tools.opentitantool
    issuer0 = _resolve_key(ctx.attr.issuer0_key, "issuer0_key")
    issuer1 = _resolve_key(ctx.attr.issuer1_key, "issuer1_key")
    leaf = _resolve_key(ctx.attr.leaf_key, "leaf_key")
    issuer0_spx = _resolve_key(ctx.attr.issuer0_spx_key, "issuer0_spx_key")
    issuer1_spx = _resolve_key(ctx.attr.issuer1_spx_key, "issuer1_spx_key")
    leaf_spx = _resolve_key(ctx.attr.leaf_spx_key, "leaf_spx_key")
    patch_issuer_key = _resolve_key(
        ctx.attr.patch_cert0_issuer_id_from_key,
        "patch_cert0_issuer_id_from_key",
    )
    swap_dlgs_pk_key = _resolve_key(
        ctx.attr.swap_dlgs_pk_key,
        "swap_dlgs_pk_key",
    )

    skip_cert_resign = (
        bool(ctx.attr.patch_cert0_type_no_resign) or
        bool(patch_issuer_key) or
        ctx.attr.corrupt_expiration_epoch_no_resign >= 0 or
        ctx.attr.copy_manifest_sig_to_cert0 or
        ctx.attr.strip_dlgs or
        bool(swap_dlgs_pk_key) or
        ctx.attr.allow_no_dlgc
    )
    if ctx.attr.resign_dlgs_only:
        if not issuer0_spx or not ctx.attr.spx_domain:
            fail("resign_dlgs_only requires issuer0_spx_key and spx_domain")
    elif not ctx.attr.no_resign:
        if not leaf:
            fail("leaf_key is required unless no_resign = True")
        if (not skip_cert_resign or ctx.attr.resign_cert0_ecdsa_over_swapped_pk) and not issuer0:
            fail("issuer0_key is required unless no_resign = True or cert re-signing is skipped")

    out = ctx.actions.declare_file("{}.signed.bin".format(ctx.attr.name))
    inputs = [ctx.file.src]
    args = [
        "--opentitantool={}".format(opentitantool.executable.path),
        "--input={}".format(ctx.file.src.path),
        "--output={}".format(out.path),
    ]
    if issuer0:
        inputs.append(issuer0)
        args.append("--issuer0-key={}".format(issuer0.path))
    if issuer1:
        inputs.append(issuer1)
        args.append("--issuer1-key={}".format(issuer1.path))
    if leaf:
        inputs.append(leaf)
        args.append("--leaf-key={}".format(leaf.path))
    if issuer0_spx:
        inputs.append(issuer0_spx)
        args.append("--issuer0-spx-key={}".format(issuer0_spx.path))
    if issuer1_spx:
        inputs.append(issuer1_spx)
        args.append("--issuer1-spx-key={}".format(issuer1_spx.path))
    if leaf_spx:
        inputs.append(leaf_spx)
        args.append("--leaf-spx-key={}".format(leaf_spx.path))
    if ctx.attr.spx_domain:
        args.append("--spx-domain={}".format(ctx.attr.spx_domain))

    for spec in ctx.attr.set_cert_type:
        args.append("--set-cert-type={}".format(spec))
    for spec in ctx.attr.set_issuer_key_id:
        args.append("--set-issuer-key-id={}".format(spec))
    for spec in ctx.attr.set_delegate_key_alg:
        args.append("--set-delegate-key-alg={}".format(spec))
    for spec in ctx.attr.set_target_id:
        args.append("--set-target-id={}".format(spec))
    for spec in ctx.attr.set_min_secver:
        args.append("--set-min-secver={}".format(spec))
    for spec in ctx.attr.set_max_secver:
        args.append("--set-max-secver={}".format(spec))
    for spec in ctx.attr.set_allowed_slots:
        args.append("--set-allowed-slots={}".format(spec))
    for spec in ctx.attr.set_key_domain:
        args.append("--set-key-domain={}".format(spec))
    if ctx.attr.set_manifest_secver:
        args.append("--set-manifest-secver={}".format(ctx.attr.set_manifest_secver))
    if ctx.attr.set_manifest_version_major:
        args.append("--set-manifest-version-major={}".format(ctx.attr.set_manifest_version_major))
    if ctx.attr.corrupt_cert_sig >= 0:
        args.append("--corrupt-cert-sig={}".format(ctx.attr.corrupt_cert_sig))
    if ctx.attr.zero_cert_sig >= 0:
        args.append("--zero-cert-sig={}".format(ctx.attr.zero_cert_sig))
    if ctx.attr.corrupt_dlgs_sig >= 0:
        args.append("--corrupt-dlgs-sig={}".format(ctx.attr.corrupt_dlgs_sig))
    if ctx.attr.corrupt_manifest_ecdsa_sig:
        args.append("--corrupt-manifest-ecdsa-sig")
    if ctx.attr.corrupt_manifest_spx_sig:
        args.append("--corrupt-manifest-spx-sig")
    if ctx.attr.corrupt_expiration_epoch_no_resign >= 0:
        args.append("--corrupt-expiration-epoch-no-resign={}".format(
            ctx.attr.corrupt_expiration_epoch_no_resign,
        ))
    if ctx.attr.strip_tier >= 0:
        args.append("--strip-tier={}".format(ctx.attr.strip_tier))
    if ctx.attr.patch_cert0_type_no_resign:
        args.append("--patch-cert0-type-no-resign={}".format(ctx.attr.patch_cert0_type_no_resign))
    if patch_issuer_key:
        inputs.append(patch_issuer_key)
        args.append("--patch-cert0-issuer-id-from-key={}".format(patch_issuer_key.path))
    if ctx.attr.resign_cert0_only:
        args.append("--resign-cert0-only")
    if ctx.attr.no_resign:
        args.append("--no-resign")
    if ctx.file.sig_src:
        inputs.append(ctx.file.sig_src)
        args.append("--sig-src={}".format(ctx.file.sig_src.path))
    if ctx.attr.allow_no_dlgc:
        args.append("--allow-no-dlgc")
    if ctx.attr.set_manifest_selector_bits:
        args.append("--set-manifest-selector-bits={}".format(ctx.attr.set_manifest_selector_bits))
    if ctx.attr.copy_manifest_sig_to_cert0:
        args.append("--copy-manifest-sig-to-cert0")
    if ctx.attr.copy_cert0_sig_to_manifest:
        args.append("--copy-cert0-sig-to-manifest")
    if ctx.attr.strip_dlgs:
        args.append("--strip-dlgs")
    if swap_dlgs_pk_key:
        if ctx.attr.swap_dlgs_pk_tier < 0:
            fail("swap_dlgs_pk_tier must be >= 0 when swap_dlgs_pk_key is set")
        inputs.append(swap_dlgs_pk_key)
        args.append("--swap-dlgs-pk={}:{}".format(
            ctx.attr.swap_dlgs_pk_tier,
            swap_dlgs_pk_key.path,
        ))
    if ctx.attr.resign_cert0_ecdsa_over_swapped_pk:
        args.append("--resign-cert0-ecdsa-over-swapped-pk")
    if ctx.attr.resign_dlgs_only:
        args.append("--resign-dlgs-only")

    ctx.actions.run(
        outputs = [out],
        inputs = inputs,
        tools = [opentitantool],
        executable = ctx.executable._mutator,
        arguments = args,
        mnemonic = "MutateBl0DelegatedImage",
    )
    return [DefaultInfo(files = depset([out]), data_runfiles = ctx.runfiles(files = [out]))]

_mutate_bl0_delegated_image = rule(
    implementation = _mutate_bl0_delegated_image_impl,
    attrs = {
        "src": attr.label(allow_single_file = True, mandatory = True),
        "issuer0_key": attr.label_keyed_string_dict(
            providers = [[KeySetInfo], [DefaultInfo]],
            allow_files = True,
        ),
        "issuer1_key": attr.label_keyed_string_dict(
            providers = [[KeySetInfo], [DefaultInfo]],
            allow_files = True,
        ),
        "leaf_key": attr.label_keyed_string_dict(
            providers = [[KeySetInfo], [DefaultInfo]],
            allow_files = True,
        ),
        "issuer0_spx_key": attr.label_keyed_string_dict(
            providers = [[KeySetInfo], [DefaultInfo]],
            allow_files = True,
        ),
        "issuer1_spx_key": attr.label_keyed_string_dict(
            providers = [[KeySetInfo], [DefaultInfo]],
            allow_files = True,
        ),
        "leaf_spx_key": attr.label_keyed_string_dict(
            providers = [[KeySetInfo], [DefaultInfo]],
            allow_files = True,
        ),
        "spx_domain": attr.string(),
        "set_cert_type": attr.string_list(),
        "set_issuer_key_id": attr.string_list(),
        "set_delegate_key_alg": attr.string_list(),
        "set_target_id": attr.string_list(),
        "set_min_secver": attr.string_list(),
        "set_max_secver": attr.string_list(),
        "set_allowed_slots": attr.string_list(),
        "set_key_domain": attr.string_list(),
        "set_manifest_secver": attr.string(),
        "set_manifest_version_major": attr.string(),
        "corrupt_cert_sig": attr.int(default = -1),
        "zero_cert_sig": attr.int(default = -1),
        "corrupt_dlgs_sig": attr.int(default = -1),
        "corrupt_manifest_ecdsa_sig": attr.bool(default = False),
        "corrupt_manifest_spx_sig": attr.bool(default = False),
        "corrupt_expiration_epoch_no_resign": attr.int(default = -1),
        "strip_tier": attr.int(default = -1),
        "patch_cert0_type_no_resign": attr.string(),
        "patch_cert0_issuer_id_from_key": attr.label_keyed_string_dict(
            providers = [[KeySetInfo], [DefaultInfo]],
            allow_files = True,
        ),
        "resign_cert0_only": attr.bool(default = False),
        "no_resign": attr.bool(default = False),
        "sig_src": attr.label(allow_single_file = True),
        "allow_no_dlgc": attr.bool(default = False),
        "set_manifest_selector_bits": attr.string(),
        "copy_manifest_sig_to_cert0": attr.bool(default = False),
        "copy_cert0_sig_to_manifest": attr.bool(default = False),
        "strip_dlgs": attr.bool(default = False),
        "swap_dlgs_pk_tier": attr.int(default = -1),
        "swap_dlgs_pk_key": attr.label_keyed_string_dict(
            providers = [[KeySetInfo], [DefaultInfo]],
            allow_files = True,
        ),
        "resign_cert0_ecdsa_over_swapped_pk": attr.bool(default = False),
        "resign_dlgs_only": attr.bool(default = False),
        "_mutator": attr.label(
            default = Label("//sw/device/silicon_creator/rom_ext/e2e/delegation:mutate_bl0_delegated_image_tool"),
            executable = True,
            cfg = "exec",
        ),
    },
    toolchains = [LOCALTOOLS_TOOLCHAIN],
)

def mutate_bl0_delegated_image(testonly = True, **kwargs):
    _mutate_bl0_delegated_image(testonly = testonly, **kwargs)
