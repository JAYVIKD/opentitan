// Copyright lowRISC contributors (OpenTitan project).
// Licensed under the Apache License, Version 2.0, see LICENSE for details.
// SPDX-License-Identifier: Apache-2.0

//! FPGA-15: Emergency Leaf Key (Cert 2) Revocation via +1 AR Bump.
//!
//! 2-tier chain (`Cert_1 [1..5]`):
//! 1. Boot `Cert_1 [1..5] -> Cert_2A [1..1]` (SVN=1) -> PASS!, floor=0.
//! 2. Deploy `Cert_1 [1..5] -> Cert_2B [2..2]` (SVN=2) to Slot A & Slot B,
//!    ratchet `min_security_version_bl0 = 2` -> PASS!, floor=2.
//! 3. Flash compromised `Cert_2A` (SVN=1) -> `BFV:0342500d` (ROLLBACK).
//! 4. Flash compromised `Cert_2A` with inflated `security_version = 2` ->
//!    `BFV:05444c03` (BAD_VERSION).

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use anyhow::{Result, ensure};
use clap::Parser;

use delegation_rescue_lib::{
    BFV_BOOT_POLICY_ROLLBACK, BFV_DELEGATION_BAD_VERSION, flash_both_slots_and_reboot,
    reset_and_wait_pass, set_min_bl0_sec_ver_and_verify, wait_for_bfv, wait_for_pass,
};
use opentitanlib::rescue::RescueSerial;
use opentitanlib::test_utils::init::InitializeTest;

#[derive(Debug, Parser)]
struct Opts {
    #[command(flatten)]
    init: InitializeTest,

    #[arg(long)]
    img_t2_leaf2a_svn1: PathBuf,

    #[arg(long)]
    img_t2_leaf2b_svn2: PathBuf,

    #[arg(long)]
    img_t2_leaf2a_inflated_svn2: PathBuf,

    #[arg(long, value_parser = humantime::parse_duration, default_value = "30s")]
    timeout: Duration,
}

fn main() -> Result<()> {
    let opts = Opts::parse();
    opts.init.init_logging();

    let transport = opts.init.init_target()?;
    let uart = transport.uart("console")?;
    let rescue = RescueSerial::new(Rc::clone(&uart));

    log::info!("=== Step 1: Initial boot with Tier-2 Cert_2A (SVN=1) ===");
    let boot0 = reset_and_wait_pass(&transport, &*uart, opts.timeout)?;
    ensure!(
        boot0.bl0_min_sec_ver == 0,
        "Expected initial bl0_min_sec_ver == 0, got {}",
        boot0.bl0_min_sec_ver
    );

    log::info!("=== Step 2: Deploy replacement Tier-2 Cert_2B (SVN=2) & ratchet AR floor to 2 ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_t2_leaf2b_svn2)?;
    let _boot_2b = wait_for_pass(&*uart, opts.timeout)?;
    set_min_bl0_sec_ver_and_verify(&transport, &rescue, 2)?;
    let boot_ratcheted = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_ratcheted.bl0_min_sec_ver == 2,
        "Expected bl0_min_sec_ver == 2 after ratchet, got {}",
        boot_ratcheted.bl0_min_sec_ver
    );

    log::info!("=== Step 3: Compromised Cert_2A (SVN=1) rejected with ROLLBACK ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_t2_leaf2a_svn1)?;
    wait_for_bfv(&*uart, BFV_BOOT_POLICY_ROLLBACK, opts.timeout)?;

    log::info!("=== Step 4: Compromised Cert_2A (inflated SVN=2) rejected with BAD_VERSION ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_t2_leaf2a_inflated_svn2)?;
    wait_for_bfv(&*uart, BFV_DELEGATION_BAD_VERSION, opts.timeout)?;

    log::info!("=== FPGA-15 Emergency Leaf Key Revocation PASSED ===");
    Ok(())
}
