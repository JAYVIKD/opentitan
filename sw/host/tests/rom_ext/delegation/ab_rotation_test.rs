// Copyright lowRISC contributors (OpenTitan project).
// Licensed under the Apache License, Version 2.0, see LICENSE for details.
// SPDX-License-Identifier: Apache-2.0

//! FPGA-14: 3-Step A/B Routine Key Rotation (Single-SVN Leaf Epoch V -> V+1).
//!
//! Verifies on physical CW340 silicon:
//! 0. Initial boot: Slot A (Key A, SVN=1), Slot B (Key B, SVN=2) -> SlotA, floor=0.
//! 1. Step 1 (Canary + Fallback): `NextBootBl0Slot(Unspecified, SlotB)` boots
//!    Slot B once; next POR automatically falls back to Slot A.
//! 2. Step 2 (Promote & Sync): `NextBootBl0Slot(SlotB, SlotB)` + sync Slot A
//!    with Key B SVN=2 -> boots Slot B.
//! 3. Step 3 (AR Ratchet): `MinBl0SecVer(2)` returns `Ok`, persists `bl0_min_sec_ver=2`.
//! 4. Revocation proof: flashing Key A SVN=1 fails with `BFV:0342500d` (ROLLBACK);
//!    flashing Key A inflated SVN=2 (above Cert_A max=1) fails with `BFV:05444c03`
//!    (BAD_VERSION).

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use anyhow::{Result, ensure};
use clap::Parser;

use delegation_rescue_lib::{
    BFV_BOOT_POLICY_ROLLBACK, BFV_DELEGATION_BAD_VERSION, flash_both_slots_and_reboot,
    reset_and_wait_pass, set_min_bl0_sec_ver_and_verify, set_next_bl0_slot_and_reboot,
    wait_for_bfv, wait_for_pass,
};
use opentitanlib::chip::boot_svc::BootSlot;
use opentitanlib::rescue::RescueSerial;
use opentitanlib::test_utils::init::InitializeTest;

#[derive(Debug, Parser)]
struct Opts {
    #[command(flatten)]
    init: InitializeTest,

    #[arg(long)]
    img_key_a_svn1: PathBuf,

    #[arg(long)]
    img_key_b_svn2: PathBuf,

    #[arg(long)]
    img_key_a_inflated_svn2: PathBuf,

    #[arg(long, value_parser = humantime::parse_duration, default_value = "30s")]
    timeout: Duration,
}

fn main() -> Result<()> {
    let opts = Opts::parse();
    opts.init.init_logging();

    let transport = opts.init.init_target()?;
    let uart = transport.uart("console")?;
    let rescue = RescueSerial::new(Rc::clone(&uart));

    log::info!("=== Step 0: Initial boot (Slot A = Key A SVN=1, Slot B = Key B SVN=2) ===");
    let boot0 = reset_and_wait_pass(&transport, &*uart, opts.timeout)?;
    ensure!(
        boot0.bl0_slot == BootSlot::SlotA,
        "Expected initial boot in SlotA, got {:?}",
        boot0.bl0_slot
    );
    ensure!(
        boot0.bl0_min_sec_ver == 0,
        "Expected initial bl0_min_sec_ver == 0, got {}",
        boot0.bl0_min_sec_ver
    );

    log::info!("=== Step 1a: Canary boot Slot B via NextBootBl0Slot(Unspecified, SlotB) ===");
    set_next_bl0_slot_and_reboot(
        &transport,
        &rescue,
        BootSlot::Unspecified,
        BootSlot::SlotB,
        None,
    )?;
    let boot_canary = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_canary.bl0_slot == BootSlot::SlotB,
        "Expected canary boot in SlotB, got {:?}",
        boot_canary.bl0_slot
    );
    ensure!(
        boot_canary.bl0_min_sec_ver == 0,
        "Expected canary bl0_min_sec_ver == 0, got {}",
        boot_canary.bl0_min_sec_ver
    );

    log::info!("=== Step 1b: Reset without promoting -> automatic fallback to Slot A ===");
    let boot_fallback = reset_and_wait_pass(&transport, &*uart, opts.timeout)?;
    ensure!(
        boot_fallback.bl0_slot == BootSlot::SlotA,
        "Expected fallback to SlotA, got {:?}",
        boot_fallback.bl0_slot
    );

    log::info!("=== Step 2: Promote Slot B as primary & sync Slot A with Key B SVN=2 ===");
    set_next_bl0_slot_and_reboot(
        &transport,
        &rescue,
        BootSlot::SlotB,
        BootSlot::SlotB,
        Some(&opts.img_key_b_svn2),
    )?;
    let boot_promoted = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_promoted.bl0_slot == BootSlot::SlotB,
        "Expected promoted boot in SlotB, got {:?}",
        boot_promoted.bl0_slot
    );

    log::info!("=== Step 3: Commit MinBl0SecVer(2) ratchet & verify response ===");
    set_min_bl0_sec_ver_and_verify(&transport, &rescue, 2)?;
    let boot_ratcheted = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_ratcheted.bl0_slot == BootSlot::SlotB,
        "Expected boot in SlotB after ratchet, got {:?}",
        boot_ratcheted.bl0_slot
    );
    ensure!(
        boot_ratcheted.bl0_min_sec_ver == 2,
        "Expected bl0_min_sec_ver == 2, got {}",
        boot_ratcheted.bl0_min_sec_ver
    );

    log::info!("=== Step 4a: Revocation proof - Key A SVN=1 rejected with ROLLBACK ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_key_a_svn1)?;
    wait_for_bfv(&*uart, BFV_BOOT_POLICY_ROLLBACK, opts.timeout)?;

    log::info!("=== Step 4b: Revocation proof - Key A inflated SVN=2 rejected with BAD_VERSION ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_key_a_inflated_svn2)?;
    wait_for_bfv(&*uart, BFV_DELEGATION_BAD_VERSION, opts.timeout)?;

    log::info!("=== FPGA-14 A/B Routine Key Rotation PASSED ===");
    Ok(())
}
