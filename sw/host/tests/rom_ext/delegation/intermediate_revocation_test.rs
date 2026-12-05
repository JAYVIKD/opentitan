// Copyright lowRISC contributors (OpenTitan project).
// Licensed under the Apache License, Version 2.0, see LICENSE for details.
// SPDX-License-Identifier: Apache-2.0

//! FPGA-16: Emergency Intermediate Key (Cert 1) Revocation Bound (`V + K + 1`).
//!
//! Compromised `Cert_1 [1..4]` (`V=1, K=3`, so `V+1=2`, `V+K+1=5`):
//! 1. Boot `Cert_1 [1..4] -> Cert_2 [1..1]` (SVN=1) -> PASS!, floor=0.
//! 2. Advance floor to `2` (`V+1`) via `img_legit_v2` + `MinBl0SecVer(2)`.
//! 3. Prove +1 bump is insufficient: compromised `Cert_1 [1..4]` mints rogue
//!    `Cert_2_evil [2..2]` (SVN=2) -> STILL BOOTS (`PASS!`).
//! 4. Deploy clean `img_clean_v5` (SVN=5) and advance floor to `5 = max(Cert_1)+1`
//!    -> PASS!, floor=5.
//! 5. Prove entire compromised subtree is revoked:
//!    - `img_rogue_minted_v2` -> `BFV:0342500d` (ROLLBACK)
//!    - `img_rogue_widened_v5` (`Cert_2 [5..5]` under `Cert_1 [1..4]`) ->
//!      `BFV:03444c03` (BAD_POLICY_SUBSETTING)
//!    - `img_rogue_inflated_v5` (`Cert_2 [4..4]` with manifest SVN=5) ->
//!      `BFV:05444c03` (BAD_VERSION)

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use anyhow::{Result, ensure};
use clap::Parser;

use delegation_rescue_lib::{
    BFV_BOOT_POLICY_ROLLBACK, BFV_DELEGATION_BAD_POLICY_SUBSETTING, BFV_DELEGATION_BAD_VERSION,
    flash_both_slots_and_reboot, reset_and_wait_pass, set_min_bl0_sec_ver_and_verify, wait_for_bfv,
    wait_for_pass,
};
use opentitanlib::rescue::RescueSerial;
use opentitanlib::test_utils::init::InitializeTest;

#[derive(Debug, Parser)]
struct Opts {
    #[command(flatten)]
    init: InitializeTest,

    #[arg(long)]
    img_legit_v2: PathBuf,

    #[arg(long)]
    img_rogue_minted_v2: PathBuf,

    #[arg(long)]
    img_clean_v5: PathBuf,

    #[arg(long)]
    img_rogue_widened_v5: PathBuf,

    #[arg(long)]
    img_rogue_inflated_v5: PathBuf,

    #[arg(long, value_parser = humantime::parse_duration, default_value = "30s")]
    timeout: Duration,
}

fn main() -> Result<()> {
    let opts = Opts::parse();
    opts.init.init_logging();

    let transport = opts.init.init_target()?;
    let uart = transport.uart("console")?;
    let rescue = RescueSerial::new(Rc::clone(&uart));

    log::info!("=== Step 1: Initial boot with compromised Cert_1 [1..4] -> Cert_2 [1..1] (SVN=1) ===");
    let boot0 = reset_and_wait_pass(&transport, &*uart, opts.timeout)?;
    ensure!(
        boot0.bl0_min_sec_ver == 0,
        "Expected initial bl0_min_sec_ver == 0, got {}",
        boot0.bl0_min_sec_ver
    );

    log::info!("=== Step 2: Advance AR floor to V+1 = 2 via clean img_legit_v2 ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_legit_v2)?;
    let _boot_v2 = wait_for_pass(&*uart, opts.timeout)?;
    set_min_bl0_sec_ver_and_verify(&transport, &rescue, 2)?;
    let boot_floor2 = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_floor2.bl0_min_sec_ver == 2,
        "Expected bl0_min_sec_ver == 2, got {}",
        boot_floor2.bl0_min_sec_ver
    );

    log::info!("=== Step 3: Prove +1 bump is insufficient (rogue Cert_2_evil [2..2] STILL BOOTS) ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_rogue_minted_v2)?;
    let boot_rogue = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_rogue.bl0_min_sec_ver == 2,
        "Expected rogue boot at bl0_min_sec_ver == 2, got {}",
        boot_rogue.bl0_min_sec_ver
    );

    log::info!("=== Step 4: Deploy clean replacement (SVN=5) & advance floor to V+K+1 = 5 ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_clean_v5)?;
    let _boot_v5 = wait_for_pass(&*uart, opts.timeout)?;
    set_min_bl0_sec_ver_and_verify(&transport, &rescue, 5)?;
    let boot_floor5 = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        boot_floor5.bl0_min_sec_ver == 5,
        "Expected bl0_min_sec_ver == 5, got {}",
        boot_floor5.bl0_min_sec_ver
    );

    log::info!("=== Step 5a: Subtree revoked - rogue SVN=2 rejected with ROLLBACK ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_rogue_minted_v2)?;
    wait_for_bfv(&*uart, BFV_BOOT_POLICY_ROLLBACK, opts.timeout)?;

    log::info!("=== Step 5b: Subtree revoked - widened Cert_2 [5..5] rejected with BAD_POLICY_SUBSETTING ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_rogue_widened_v5)?;
    wait_for_bfv(&*uart, BFV_DELEGATION_BAD_POLICY_SUBSETTING, opts.timeout)?;

    log::info!("=== Step 5c: Subtree revoked - Cert_2 [4..4] + inflated SVN=5 rejected with BAD_VERSION ===");
    flash_both_slots_and_reboot(&transport, &rescue, &opts.img_rogue_inflated_v5)?;
    wait_for_bfv(&*uart, BFV_DELEGATION_BAD_VERSION, opts.timeout)?;

    log::info!("=== FPGA-16 Emergency Intermediate Key Revocation Bound PASSED ===");
    Ok(())
}
