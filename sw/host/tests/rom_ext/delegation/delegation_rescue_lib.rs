// Copyright lowRISC contributors (OpenTitan project).
// Licensed under the Apache License, Version 2.0, see LICENSE for details.
// SPDX-License-Identifier: Apache-2.0

//! Shared Rescue / BootSvc / UART capture helpers for ROM_EXT delegation
//! lifecycle E2E tests (`FPGA-14`..`FPGA-18`).

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use regex::Regex;

use opentitanlib::app::{TransportWrapper, UartRx};
use opentitanlib::chip::boot_svc::{BootSlot, Message};
use opentitanlib::chip::rom_error::RomError;
use opentitanlib::io::uart::Uart;
use opentitanlib::rescue::{EntryMode, Rescue, RescueSerial};
use opentitanlib::uart::console::{ExitStatus, UartConsole};

/// Exact BFV constants verified against `sw/device/silicon_creator/lib/error.h`.
pub const BFV_BOOT_POLICY_ROLLBACK: u32 = 0x0342_500d;
pub const BFV_DELEGATION_BAD_POLICY_SUBSETTING: u32 = 0x0344_4c03;
pub const BFV_DELEGATION_BAD_VERSION: u32 = 0x0544_4c03;
pub const BFV_OWNERSHIP_KEY_NOT_FOUND: u32 = 0x0c4f_5705;

#[derive(Debug, Clone)]
pub struct BootOutcome {
    pub bl0_slot: BootSlot,
    pub bl0_min_sec_ver: u32,
    pub ownership_state: String,
    pub ownership_transfers: u32,
    pub seal_key: String,
    pub attest_key: String,
}

fn parse_boot_slot_hex(hex: &str) -> Result<BootSlot> {
    let raw = u32::from_str_radix(hex, 16)
        .with_context(|| format!("Invalid bl0_slot hex '{hex}'"))?;
    let slot = BootSlot(raw);
    ensure!(
        slot == BootSlot::SlotA || slot == BootSlot::SlotB,
        "Unexpected bl0_slot 0x{raw:08x}"
    );
    Ok(slot)
}

/// Wait for a full passing BL0 boot (`rom_ext_delegation_e2e_test.c` with
/// `CHECK_KEYMGR_CDI1=1`), tolerating a single benign `BFV:00000000`
/// write-bootdata-and-reboot cycle if ROM_EXT persists `boot_data`.
pub fn wait_for_pass(uart: &dyn Uart, timeout: Duration) -> Result<BootOutcome> {
    let success_re = Regex::new(
        r"(?s)DELEGATION_BL0_BOOT_LOG: rom_ext_slot=0x[0-9a-f]{8} bl0_slot=0x([0-9a-f]{8}) .*?DELEGATION_BL0_OWNERSHIP: bl0_min_sec_ver=(\d+) ownership_state=(\S+) ownership_transfers=(\d+).*?KEYMGR_CDI1_SLOT0_SEAL: ([0-9a-f]{64}).*?KEYMGR_CDI1_SLOT1_ATTEST: ([0-9a-f]{64}).*?PASS!",
    )?;
    let failure_re = Regex::new(r"(?:FAIL!|FAULT|BFV:([0-9a-fA-F]{8}))")?;

    for attempt in 0..2 {
        let mut console = UartConsole::new(
            Some(timeout),
            Some(success_re.clone()),
            Some(failure_re.clone()),
        );
        let status = console.interact(uart, false)?;
        match status {
            ExitStatus::ExitSuccess => {
                let caps = console
                    .captures(status)
                    .ok_or_else(|| anyhow!("Missing regex captures on PASS!"))?;
                let bl0_slot = parse_boot_slot_hex(caps.get(1).unwrap().as_str())?;
                let bl0_min_sec_ver: u32 = caps.get(2).unwrap().as_str().parse()?;
                let ownership_state = caps.get(3).unwrap().as_str().to_string();
                let ownership_transfers: u32 = caps.get(4).unwrap().as_str().parse()?;
                let seal_key = caps.get(5).unwrap().as_str().to_string();
                let attest_key = caps.get(6).unwrap().as_str().to_string();

                let zero_key = "0".repeat(64);
                ensure!(seal_key != zero_key, "Observed all-zero KEYMGR_CDI1_SLOT0_SEAL");
                ensure!(
                    attest_key != zero_key,
                    "Observed all-zero KEYMGR_CDI1_SLOT1_ATTEST"
                );
                let out = BootOutcome {
                    bl0_slot,
                    bl0_min_sec_ver,
                    ownership_state,
                    ownership_transfers,
                    seal_key,
                    attest_key,
                };
                log::info!("Boot PASS: {out:?}");
                return Ok(out);
            }
            ExitStatus::ExitFailure => {
                let caps = console.captures(status);
                if let Some(bfv_m) = caps.as_ref().and_then(|c| c.get(1)) {
                    let bfv_val = u32::from_str_radix(bfv_m.as_str(), 16)?;
                    if bfv_val == 0 && attempt == 0 {
                        log::info!(
                            "Observed benign write-and-reboot BFV:00000000; waiting for next boot..."
                        );
                        continue;
                    }
                }
                let matched = caps
                    .and_then(|c| c.get(0))
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_default();
                bail!("Expected PASS! but observed failure: {matched:?}");
            }
            ExitStatus::Timeout => bail!("Timed out waiting for passing BL0 boot"),
        }
    }
    bail!("Exceeded write-and-reboot retry limit waiting for PASS!");
}

/// Wait for an exact 32-bit `BFV:` error code, failing immediately on `PASS!`,
/// `FAIL!`, `FAULT`, or any other `BFV:` value.
pub fn wait_for_bfv(uart: &dyn Uart, expected_bfv: u32, timeout: Duration) -> Result<()> {
    let expected = format!(r"(?i)BFV:{expected_bfv:08x}");
    let mut console = UartConsole::new(
        Some(timeout),
        Some(Regex::new(&expected)?),
        Some(Regex::new(r"(?:PASS!|FAIL!|FAULT|BFV:[0-9a-fA-F]{8})")?),
    );
    let status = console.interact(uart, false)?;
    match status {
        ExitStatus::ExitSuccess => {
            log::info!("Observed expected BFV:{expected_bfv:08x}");
            Ok(())
        }
        ExitStatus::ExitFailure => {
            let matched = console
                .captures(status)
                .and_then(|c| c.get(0))
                .map(|m| m.as_str().to_string())
                .unwrap_or_default();
            bail!("Expected BFV:{expected_bfv:08x} but observed: {matched:?}");
        }
        ExitStatus::Timeout => bail!("Timed out waiting for BFV:{expected_bfv:08x}"),
    }
}

/// Reset the chip via POR with cleared UART RX and wait for a passing boot.
pub fn reset_and_wait_pass(
    transport: &TransportWrapper,
    uart: &dyn Uart,
    timeout: Duration,
) -> Result<BootOutcome> {
    transport.reset_with_delay(UartRx::Clear, Duration::from_millis(50))?;
    wait_for_pass(uart, timeout)
}

/// Flash a single BL0 slot via Rescue and reboot into normal boot.
pub fn flash_slot_and_reboot(
    transport: &TransportWrapper,
    rescue: &RescueSerial,
    slot: BootSlot,
    image_path: &Path,
) -> Result<()> {
    let data = std::fs::read(image_path)
        .with_context(|| format!("Failed to read {}", image_path.display()))?;
    log::info!(
        "Flashing {:?} ({} bytes) from {}",
        slot,
        data.len(),
        image_path.display()
    );
    rescue.enter(transport, EntryMode::Reset)?;
    rescue.update_firmware(slot, &data)?;
    rescue.reboot()?;
    Ok(())
}

/// Flash both BL0 Slot A and Slot B with the same image via Rescue and reboot.
pub fn flash_both_slots_and_reboot(
    transport: &TransportWrapper,
    rescue: &RescueSerial,
    image_path: &Path,
) -> Result<()> {
    let data = std::fs::read(image_path)
        .with_context(|| format!("Failed to read {}", image_path.display()))?;
    log::info!(
        "Flashing SlotA & SlotB ({} bytes) from {}",
        data.len(),
        image_path.display()
    );
    rescue.enter(transport, EntryMode::Reset)?;
    rescue.update_firmware(BootSlot::SlotA, &data)?;
    rescue.update_firmware(BootSlot::SlotB, &data)?;
    rescue.reboot()?;
    Ok(())
}

/// Flash Slot A and Slot B with distinct images via Rescue and reboot.
pub fn flash_ab_slots_and_reboot(
    transport: &TransportWrapper,
    rescue: &RescueSerial,
    slot_a_path: &Path,
    slot_b_path: &Path,
) -> Result<()> {
    let data_a = std::fs::read(slot_a_path)
        .with_context(|| format!("Failed to read {}", slot_a_path.display()))?;
    let data_b = std::fs::read(slot_b_path)
        .with_context(|| format!("Failed to read {}", slot_b_path.display()))?;
    log::info!(
        "Flashing SlotA ({}) & SlotB ({})",
        slot_a_path.display(),
        slot_b_path.display()
    );
    rescue.enter(transport, EntryMode::Reset)?;
    rescue.update_firmware(BootSlot::SlotA, &data_a)?;
    rescue.update_firmware(BootSlot::SlotB, &data_b)?;
    rescue.reboot()?;
    Ok(())
}

/// Optionally flash Slot A, issue `NextBootBl0Slot(primary, next)` via Rescue,
/// and reboot directly into normal boot.
pub fn set_next_bl0_slot_and_reboot(
    transport: &TransportWrapper,
    rescue: &RescueSerial,
    primary: BootSlot,
    next: BootSlot,
    sync_slot_a: Option<&Path>,
) -> Result<()> {
    log::info!(
        "Rescue set_next_bl0_slot(primary={primary:?}, next={next:?}, sync_slot_a={})",
        sync_slot_a
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "None".into())
    );
    rescue.enter(transport, EntryMode::Reset)?;
    if let Some(path) = sync_slot_a {
        let data = std::fs::read(path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        rescue.update_firmware(BootSlot::SlotA, &data)?;
    }
    rescue.set_next_bl0_slot(primary, next)?;
    rescue.reboot()?;
    Ok(())
}

/// Issue `MinBl0SecVer(target_ver)` via Rescue, soft-reboot back into Rescue
/// to verify `BootSvc::MinBl0SecVerResponse { status: Ok, ver: target_ver }`,
/// then reboot into normal boot.
pub fn set_min_bl0_sec_ver_and_verify(
    transport: &TransportWrapper,
    rescue: &RescueSerial,
    target_ver: u32,
) -> Result<()> {
    log::info!("Rescue set_min_bl0_sec_ver({target_ver})");
    rescue.enter(transport, EntryMode::Reset)?;
    rescue.set_min_bl0_sec_ver(target_ver)?;
    rescue.enter(transport, EntryMode::Reboot)?;
    let rsp = rescue.get_boot_svc()?;
    match rsp.message {
        Message::MinBl0SecVerResponse(r) => {
            log::info!(
                "MinBl0SecVerResponse: status={:?} ver={}",
                r.status,
                r.ver
            );
            ensure!(
                r.status == RomError::Ok,
                "MinBl0SecVer({target_ver}) failed with status {:?}",
                r.status
            );
            ensure!(
                r.ver == target_ver,
                "Expected MinBl0SecVerResponse.ver == {target_ver}, got {}",
                r.ver
            );
        }
        other => bail!("Unexpected BootSvc response to MinBl0SecVer: {other:x?}"),
    }
    rescue.reboot()?;
    Ok(())
}
