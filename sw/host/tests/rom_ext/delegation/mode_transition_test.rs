// Copyright lowRISC contributors (OpenTitan project).
// Licensed under the Apache License, Version 2.0, see LICENSE for details.
// SPDX-License-Identifier: Apache-2.0

//! FPGA-17: Bidirectional Transition (Delegated -> Direct & Direct -> Delegated)
//! with continuous KeyMgr CDI_1 sealing key continuity and AR ratchet lockouts,
//! using zero `owner_block_t` updates.
//!
//! 1. Boot Delegated `Cert_A [1..3]` (SVN=1) -> record `seal_dlg_a`.
//! 2. Delegated -> Direct (SVN=4): flash `img_direct_svn4` to Slot B, canary
//!    boot Slot B (`PASS!`, `seal_direct == seal_dlg_a`), promote Slot B + sync
//!    Slot A, ratchet `MinBl0SecVer(4)` -> `bl0_min_sec_ver == 4`.
//! 3. Historical `Cert_A` locked out: `img_dlg_a_svn1` -> `BFV:0342500d`
//!    (ROLLBACK); `img_dlg_a_inflated_svn4` -> `BFV:05444c03` (BAD_VERSION).
//! 4. Direct -> Delegated (SVN=5): restore Direct SVN=4 in Slot A (`primary=SlotA`)
//!    and flash `img_dlg_b_svn5` (`Cert_B [5..5]`) to Slot B, canary boot Slot B
//!    (`PASS!`, `seal_dlg_b == seal_direct`), promote Slot B + sync Slot A,
//!    ratchet `MinBl0SecVer(5)` -> `bl0_min_sec_ver == 5`.
//! 5. Retired Direct SVN=4 locked out: `img_direct_svn4` -> `BFV:0342500d`
//!    (ROLLBACK).

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use anyhow::{Result, ensure};
use clap::Parser;

use delegation_rescue_lib::{
    BFV_BOOT_POLICY_ROLLBACK, BFV_DELEGATION_BAD_VERSION, flash_ab_slots_and_reboot,
    flash_both_slots_and_reboot, flash_slot_and_reboot, reset_and_wait_pass,
    set_min_bl0_sec_ver_and_verify, set_next_bl0_slot_and_reboot, wait_for_bfv, wait_for_pass,
};
use opentitanlib::chip::boot_svc::BootSlot;
use opentitanlib::rescue::RescueSerial;
use opentitanlib::test_utils::init::InitializeTest;

#[derive(Debug, Parser)]
struct Opts {
    #[command(flatten)]
    init: InitializeTest,

    #[arg(long)]
    img_dlg_a_svn1: PathBuf,

    #[arg(long)]
    img_dlg_a_inflated_svn4: PathBuf,

    #[arg(long)]
    img_direct_svn4: PathBuf,

    #[arg(long)]
    img_dlg_b_svn5: PathBuf,

    #[arg(long, value_parser = humantime::parse_duration, default_value = "30s")]
    timeout: Duration,
}

fn main() -> Result<()> {
    let opts = Opts::parse();
    opts.init.init_logging();

    let transport = opts.init.init_target()?;
    let uart = transport.uart("console")?;
    let rescue = RescueSerial::new(Rc::clone(&uart));

    log::info!("=== Step 1: Initial boot with Delegated Cert_A [1..3] (SVN=1) ===");
    let boot_dlg_a = reset_and_wait_pass(&transport, &*uart, opts.timeout)?;
    ensure!(
        boot_dlg_a.bl0_slot == BootSlot::SlotA,
        "Expected initial boot in SlotA, got {:?}",
        boot_dlg_a.bl0_slot
    );
    ensure!(
        boot_dlg_a.bl0_min_sec_ver == 0,
        "Expected initial bl0_min_sec_ver == 0, got {}",
        boot_dlg_a.bl0_min_sec_ver
    );
    let seal_dlg_a = boot_dlg_a.seal_key.clone();
    log::info!("Recorded Delegated Cert_A SEAL={seal_dlg_a}");

    log::info!("=== Step 2: Delegated -> Direct (SVN=4) canary, promote, sync, ratchet to 4 ===");
    flash_slot_and_reboot(&transport, &rescue, BootSlot::SlotB, &opts.img_direct_svn4)?;
    let _boot_still_a = wait_for_pass(&*uart, opts.timeout)?;
    set_next_bl0_slot_and_reboot(
        &transport,
        &rescue,
        BootSlot::Unspecified,
        BootSlot::SlotB,
        None,
    )?;
    let boot_direct = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_direct.bl0_slot == BootSlot::SlotB,
        "Expected Direct canary boot in SlotB, got {:?}",
        boot_direct.bl0_slot
    );
    ensure!(
        boot_direct.seal_key == seal_dlg_a,
        "Sealing continuity broken on Delegated -> Direct:\n  dlg_a={seal_dlg_a}\n  direct={}",
        boot_direct.seal_key
    );
    ensure!(
        boot_direct.attest_key != boot_dlg_a.attest_key,
        "Expected distinct ATTEST between Delegated Cert_A and Direct SVN=4"
    );
    log::info!("ASSERT OK: SEAL(Direct) == SEAL(Delegated Cert_A) ({seal_dlg_a})");

    set_next_bl0_slot_and_reboot(
        &transport,
        &rescue,
        BootSlot::SlotB,
        BootSlot::SlotB,
        Some(&opts.img_direct_svn4),
    )?;
    let boot_direct_promoted = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_direct_promoted.bl0_slot == BootSlot::SlotB,
        "Expected promoted Direct boot in SlotB, got {:?}",
        boot_direct_promoted.bl0_slot
    );

    set_min_bl0_sec_ver_and_verify(&transport, &rescue, 4)?;
    let boot_floor4 = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_floor4.bl0_min_sec_ver == 4,
        "Expected bl0_min_sec_ver == 4, got {}",
        boot_floor4.bl0_min_sec_ver
    );
    ensure!(
        boot_floor4.seal_key == seal_dlg_a,
        "Sealing continuity broken after floor=4 ratchet"
    );

    log::info!("=== Step 3: Historical Cert_A locked out (ROLLBACK & BAD_VERSION) ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_dlg_a_svn1)?;
    wait_for_bfv(&*uart, BFV_BOOT_POLICY_ROLLBACK, opts.timeout)?;

    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_dlg_a_inflated_svn4)?;
    wait_for_bfv(&*uart, BFV_DELEGATION_BAD_VERSION, opts.timeout)?;

    log::info!("=== Step 4: Direct -> Delegated Cert_B [5..5] (SVN=5) canary, promote, sync, ratchet to 5 ===");
    // Restore Slot A = Direct SVN=4 and Slot B = Delegated Cert_B SVN=5, with primary = SlotA.
    flash_ab_slots_and_reboot(&transport, &rescue, &opts.img_direct_svn4, &opts.img_dlg_b_svn5)?;
    let _boot_after_ab = wait_for_pass(&*uart, opts.timeout)?;
    set_next_bl0_slot_and_reboot(&transport, &rescue, BootSlot::SlotA, BootSlot::SlotA, None)?;
    let boot_direct_a = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_direct_a.bl0_slot == BootSlot::SlotA,
        "Expected Direct SVN=4 active in SlotA before canary, got {:?}",
        boot_direct_a.bl0_slot
    );

    set_next_bl0_slot_and_reboot(
        &transport,
        &rescue,
        BootSlot::Unspecified,
        BootSlot::SlotB,
        None,
    )?;
    let boot_dlg_b = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_dlg_b.bl0_slot == BootSlot::SlotB,
        "Expected Delegated Cert_B canary boot in SlotB, got {:?}",
        boot_dlg_b.bl0_slot
    );
    ensure!(
        boot_dlg_b.seal_key == seal_dlg_a,
        "Sealing continuity broken on Direct -> Delegated:\n  direct={seal_dlg_a}\n  dlg_b={}",
        boot_dlg_b.seal_key
    );
    ensure!(
        boot_dlg_b.attest_key != boot_direct.attest_key,
        "Expected distinct ATTEST between Direct SVN=4 and Delegated Cert_B SVN=5"
    );
    log::info!("ASSERT OK: SEAL(Delegated Cert_B) == SEAL(Direct) == SEAL(Delegated Cert_A) ({seal_dlg_a})");

    set_next_bl0_slot_and_reboot(
        &transport,
        &rescue,
        BootSlot::SlotB,
        BootSlot::SlotB,
        Some(&opts.img_dlg_b_svn5),
    )?;
    let _boot_dlg_b_promoted = wait_for_pass(&*uart, opts.timeout)?;

    set_min_bl0_sec_ver_and_verify(&transport, &rescue, 5)?;
    let boot_floor5 = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_floor5.bl0_min_sec_ver == 5,
        "Expected bl0_min_sec_ver == 5, got {}",
        boot_floor5.bl0_min_sec_ver
    );
    ensure!(
        boot_floor5.seal_key == seal_dlg_a,
        "Sealing continuity broken after floor=5 ratchet"
    );

    log::info!("=== Step 5: Retired Direct SVN=4 locked out with ROLLBACK ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_direct_svn4)?;
    wait_for_bfv(&*uart, BFV_BOOT_POLICY_ROLLBACK, opts.timeout)?;

    log::info!("=== FPGA-17 Bidirectional Delegated <-> Direct Transition PASSED ===");
    Ok(())
}
