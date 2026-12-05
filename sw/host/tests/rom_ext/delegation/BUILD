# Copyright lowRISC contributors (OpenTitan project).
# Licensed under the Apache License, Version 2.0, see LICENSE for details.
# SPDX-License-Identifier: Apache-2.0

load("@rules_rust//rust:defs.bzl", "rust_binary", "rust_library")

package(default_visibility = ["//visibility:public"])

rust_library(
    name = "delegation_rescue_lib",
    srcs = ["delegation_rescue_lib.rs"],
    deps = [
        "//sw/host/opentitanlib",
        "@crate_index//:anyhow",
        "@crate_index//:log",
        "@crate_index//:regex",
    ],
)

rust_binary(
    name = "keymgr_compare_test",
    srcs = ["keymgr_compare_test.rs"],
    deps = [
        "//sw/host/opentitanlib",
        "@crate_index//:anyhow",
        "@crate_index//:clap",
        "@crate_index//:humantime",
        "@crate_index//:log",
        "@crate_index//:regex",
    ],
)

rust_binary(
    name = "ab_rotation_test",
    srcs = ["ab_rotation_test.rs"],
    deps = [
        ":delegation_rescue_lib",
        "//sw/host/opentitanlib",
        "@crate_index//:anyhow",
        "@crate_index//:clap",
        "@crate_index//:humantime",
        "@crate_index//:log",
    ],
)

rust_binary(
    name = "leaf_revocation_test",
    srcs = ["leaf_revocation_test.rs"],
    deps = [
        ":delegation_rescue_lib",
        "//sw/host/opentitanlib",
        "@crate_index//:anyhow",
        "@crate_index//:clap",
        "@crate_index//:humantime",
        "@crate_index//:log",
    ],
)

rust_binary(
    name = "intermediate_revocation_test",
    srcs = ["intermediate_revocation_test.rs"],
    deps = [
        ":delegation_rescue_lib",
        "//sw/host/opentitanlib",
        "@crate_index//:anyhow",
        "@crate_index//:clap",
        "@crate_index//:humantime",
        "@crate_index//:log",
    ],
)

rust_binary(
    name = "mode_transition_test",
    srcs = ["mode_transition_test.rs"],
    deps = [
        ":delegation_rescue_lib",
        "//sw/host/opentitanlib",
        "@crate_index//:anyhow",
        "@crate_index//:clap",
        "@crate_index//:humantime",
        "@crate_index//:log",
    ],
)

rust_binary(
    name = "ownership_transfer_delegation_test",
    srcs = ["ownership_transfer_delegation_test.rs"],
    deps = [
        ":delegation_rescue_lib",
        "//sw/host/opentitanlib",
        "//sw/host/tests/ownership:transfer_lib",
        "@crate_index//:anyhow",
        "@crate_index//:clap",
        "@crate_index//:humantime",
        "@crate_index//:log",
    ],
)
