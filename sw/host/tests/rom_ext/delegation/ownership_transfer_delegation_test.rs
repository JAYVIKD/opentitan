// Copyright lowRISC contributors (OpenTitan project).
// Licensed under the Apache License, Version 2.0, see LICENSE for details.
// SPDX-License-Identifier: Apache-2.0

//! CW340 E2E harness for `FPGA-18` (Ownership Transfer via `UnlockedAny` /
//! `UnlockedEndorsed` invalidates prior Owner's delegates and safely resets
//! `min_security_version_bl0`).

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, ensure};
use clap::Parser;

use delegation_rescue_lib::{
    BFV_OWNERSHIP_KEY_NOT_FOUND, flash_both_slots_and_reboot, set_min_bl0_sec_ver_and_verify,
    wait_for_bfv, wait_for_pass,
};
use opentitanlib::app::TransportWrapper;
use opentitanlib::chip::boot_svc::{BootSlot, UnlockMode};
use opentitanlib::ownership::{MinSecurityVersion, OwnershipKeyAlg};
use opentitanlib::rescue::RescueSerial;
use opentitanlib::test_utils::init::InitializeTest;
use transfer_lib::{HybridPair, OwnerConfigKind};

#[derive(Debug, Parser)]
struct Opts {
    #[command(flatten)]
    init: InitializeTest,

    /// Console receive timeout.
    #[arg(long, value_parser = humantime::parse_duration, default_value = "20s")]
    timeout: Duration,

    /// Ownership unlock mode (`Any` or `Endorsed`).
    #[arg(long, default_value = "Any")]
    unlock_mode: UnlockMode,

    /// Owner 0 unlock private key (ECDSA P-256).
    #[arg(long)]
    owner0_unlock_key: PathBuf,

    /// Owner 1 owner private key (ECDSA P-256).
    #[arg(long)]
    owner1_owner_key: PathBuf,

    /// Owner 1 owner public key (ECDSA P-256, used when `--unlock-mode=Endorsed`).
    #[arg(long)]
    owner1_owner_key_pub: PathBuf,

    /// Owner 1 activate private key (ECDSA P-256).
    #[arg(long)]
    owner1_activate_key: PathBuf,

    /// Owner 1 unlock private key (ECDSA P-256).
    #[arg(long)]
    owner1_unlock_key: PathBuf,

    /// Owner 1 application public key (ECDSA P-256).
    #[arg(long)]
    owner1_app_key_pub: PathBuf,

    /// Owner 0 delegated BL0 image (SVN=2, `usage_constraint = 0x7800`).
    #[arg(long)]
    img_owner0_dlg_svn2: PathBuf,

    /// Owner 1 delegated BL0 image (SVN=0).
    #[arg(long)]
    img_owner1_dlg_svn0: PathBuf,
}

fn ownership_transfer_delegation_test(opts: &Opts, transport: &TransportWrapper) -> Result<()> {
    ensure!(
        opts.unlock_mode == UnlockMode::Any || opts.unlock_mode == UnlockMode::Endorsed,
        "Unsupported unlock_mode {:?}; expected Any or Endorsed",
        opts.unlock_mode
    );

    let uart = transport.uart("console")?;
    let rescue = RescueSerial::new(uart.clone());

    // Step 1: Initial boot under Owner 0 with `img_owner0_dlg_svn2` in Slot A &
    // Slot B, then advance `min_security_version_bl0 = 2` via Rescue.
    log::info!(
        "=== Step 1: Initial Owner 0 boot (SVN=2) and floor advance to 2 (mode={:?}) ===",
        opts.unlock_mode
    );
    let init_boot = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        init_boot.ownership_state == "OWND",
        "Step 1 expected ownership_state=OWND, got {}",
        init_boot.ownership_state
    );
    ensure!(
        init_boot.ownership_transfers == 0,
        "Step 1 expected ownership_transfers=0, got {}",
        init_boot.ownership_transfers
    );

    set_min_bl0_sec_ver_and_verify(transport, &rescue, 2)?;
    let floor2_boot = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        floor2_boot.bl0_min_sec_ver == 2,
        "Step 1 expected bl0_min_sec_ver=2, got {}",
        floor2_boot.bl0_min_sec_ver
    );
    ensure!(
        floor2_boot.ownership_state == "OWND" && floor2_boot.ownership_transfers == 0,
        "Step 1 unexpected ownership state after floor advance: {floor2_boot:?}"
    );

    // Step 2: Perform Ownership Transfer (`Any` or `Endorsed`) from Owner 0
    // (`fake`) to Owner 1 (`dummy`) with `min_security_version_bl0 = 0`.
    log::info!(
        "=== Step 2: Ownership Transfer ({:?}) Owner 0 -> Owner 1 (reset floor -> 0) ===",
        opts.unlock_mode
    );
    let (boot_log, devid) = transfer_lib::get_device_info(transport, &rescue)?;
    transfer_lib::ownership_unlock(
        transport,
        &rescue,
        opts.unlock_mode,
        boot_log.rom_ext_nonce,
        devid.din,
        OwnershipKeyAlg::EcdsaP256,
        Some(opts.owner0_unlock_key.clone()),
        None,
        if opts.unlock_mode == UnlockMode::Endorsed {
            Some(opts.owner1_owner_key_pub.as_path())
        } else {
            None
        },
        None,
        false,
    )?;

    let (boot_log, _) = transfer_lib::get_device_info(transport, &rescue)?;
    transfer_lib::create_owner(
        transport,
        &rescue,
        boot_log.rom_ext_nonce,
        OwnershipKeyAlg::EcdsaP256,
        HybridPair::load(Some(opts.owner1_owner_key.as_path()), None)?,
        HybridPair::load(Some(opts.owner1_activate_key.as_path()), None)?,
        HybridPair::load(Some(opts.owner1_unlock_key.as_path()), None)?,
        &opts.owner1_app_key_pub,
        OwnerConfigKind::Basic,
        |owner| {
            owner.config_version = transfer_lib::TEST_OWNER_CONFIG_VERSION;
            owner.min_security_version_bl0 = MinSecurityVersion(0);
        },
    )?;

    let (boot_log, devid) = transfer_lib::get_device_info(transport, &rescue)?;
    transfer_lib::ownership_activate(
        transport,
        &rescue,
        boot_log.rom_ext_nonce,
        devid.din,
        OwnershipKeyAlg::EcdsaP256,
        Some(opts.owner1_activate_key.clone()),
        None,
        BootSlot::SlotA,
    )?;

    // Step 3: Flash Owner 1's delegated BL0 image (`SVN=0`) to Slot A & Slot B
    // and assert clean boot with `ownership_state=OWND`, `ownership_transfers=1`,
    // and `bl0_min_sec_ver=0` (safe counter reset proven).
    log::info!("=== Step 3: Flash Owner 1 delegated image (SVN=0) -> PASS & floor=0 ===");
    flash_both_slots_and_reboot(transport, &rescue, &opts.img_owner1_dlg_svn0)?;
    let owner1_boot = wait_for_pass(&*uart, opts.timeout)?;
    ensure!(
        owner1_boot.ownership_state == "OWND",
        "Step 3 expected ownership_state=OWND, got {}",
        owner1_boot.ownership_state
    );
    ensure!(
        owner1_boot.ownership_transfers == 1,
        "Step 3 expected ownership_transfers=1, got {}",
        owner1_boot.ownership_transfers
    );
    ensure!(
        owner1_boot.bl0_min_sec_ver == 0,
        "Step 3 expected bl0_min_sec_ver=0 after ownership transfer, got {}",
        owner1_boot.bl0_min_sec_ver
    );

    // Step 4: Flash prior Owner 0's delegated image (`SVN=2 >= 0`) to Slot A &
    // Slot B and verify cryptographic invalidation (`kErrorOwnershipKeyNotFound`).
    log::info!(
        "=== Step 4: Flash prior Owner 0 delegated image (SVN=2) -> BFV:0c4f5705 ==="
    );
    flash_both_slots_and_reboot(transport, &rescue, &opts.img_owner0_dlg_svn2)?;
    wait_for_bfv(&*uart, BFV_OWNERSHIP_KEY_NOT_FOUND, opts.timeout)?;

    log::info!(
        "FPGA-18 ({:?}) PASSED: Owner 1 SVN=0 booted with ownership_transfers=1 & floor=0; prior Owner 0 SVN=2 rejected with BFV:{:08x}",
        opts.unlock_mode,
        BFV_OWNERSHIP_KEY_NOT_FOUND
    );
    Ok(())
}

fn main() -> Result<()> {
    let opts = Opts::parse();
    opts.init.init_logging();
    let transport = opts.init.init_target()?;
    ownership_transfer_delegation_test(&opts, &transport)
}
