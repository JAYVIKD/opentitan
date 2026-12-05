// Copyright lowRISC contributors (OpenTitan project).
// Licensed under the Apache License, Version 2.0, see LICENSE for details.
// SPDX-License-Identifier: Apache-2.0

//! Host harness comparing KeyMgr DPE CDI_1 Slot 0 (sealing) and Slot 1
//! (attestation) outputs across multiple signed BL0 images under the same
//! delegation-enabled ROM_EXT on CW340.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use clap::Parser;
use regex::Regex;

use opentitanlib::app::TransportWrapper;
use opentitanlib::image::image::ImageAssembler;
use opentitanlib::test_utils::init::InitializeTest;
use opentitanlib::uart::console::{ExitStatus, UartConsole};

/// Earlgrey CW340 RRAM image geometry (2 MiB, unmirrored).
const IMAGE_SIZE_BYTES: usize = 0x200000;
const ROM_EXT_SLOT_A_OFFSET: usize = 0x0;
const OWNER_SLOT_A_OFFSET: usize = 0x10000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExpectRel {
    Eq,
    Ne,
}

#[derive(Debug, Clone, Copy)]
struct PairAssertion {
    lhs: usize,
    rhs: usize,
    rel: ExpectRel,
}

fn parse_pair_assertion(spec: &str) -> Result<PairAssertion> {
    let parts: Vec<&str> = spec.split(':').collect();
    ensure!(
        parts.len() == 3,
        "Invalid pair assertion '{spec}'; expected '<i>:<j>:<eq|ne>'"
    );
    let lhs: usize = parts[0]
        .parse()
        .with_context(|| format!("Invalid lhs index in '{spec}'"))?;
    let rhs: usize = parts[1]
        .parse()
        .with_context(|| format!("Invalid rhs index in '{spec}'"))?;
    let rel = match parts[2] {
        "eq" => ExpectRel::Eq,
        "ne" => ExpectRel::Ne,
        other => bail!("Invalid relation '{other}' in '{spec}'; expected 'eq' or 'ne'"),
    };
    Ok(PairAssertion { lhs, rhs, rel })
}

#[derive(Debug, Parser)]
struct Opts {
    #[command(flatten)]
    init: InitializeTest,

    /// Signed ROM_EXT binary placed at Slot A (0x0).
    #[arg(long)]
    rom_ext: PathBuf,

    /// Signed BL0 binaries placed at Owner Slot A (0x10000), booted sequentially.
    #[arg(long = "bl0", required = true)]
    bl0: Vec<PathBuf>,

    /// Expected Slot 0 (sealing) key relationships: `i:j:eq` or `i:j:ne`.
    #[arg(long = "expect-seal-pair", value_parser = parse_pair_assertion)]
    expect_seal_pair: Vec<PairAssertion>,

    /// Expected Slot 1 (attestation) key relationships: `i:j:eq` or `i:j:ne`.
    #[arg(long = "expect-attest-pair", value_parser = parse_pair_assertion)]
    expect_attest_pair: Vec<PairAssertion>,

    /// Console receive timeout per boot.
    #[arg(long, value_parser = humantime::parse_duration, default_value = "30s")]
    timeout: Duration,
}

#[derive(Debug, Clone)]
struct BootKeys {
    seal: String,
    attest: String,
}

fn assemble_image(rom_ext: &Path, bl0: &Path, out_path: &Path) -> Result<()> {
    let mut assembler = ImageAssembler::with_params(IMAGE_SIZE_BYTES, false);
    let specs = [
        format!("{}@0x{:x}", rom_ext.display(), ROM_EXT_SLOT_A_OFFSET),
        format!("{}@0x{:x}", bl0.display(), OWNER_SLOT_A_OFFSET),
    ];
    assembler.parse(&specs)?;
    let bytes = assembler.assemble()?;
    std::fs::write(out_path, bytes)
        .with_context(|| format!("Failed to write assembled image {}", out_path.display()))?;
    Ok(())
}

fn boot_and_capture_keys(
    opts: &Opts,
    transport: &TransportWrapper,
    idx: usize,
    bl0_path: &Path,
) -> Result<BootKeys> {
    let tmp_path = std::env::temp_dir().join(format!(
        "keymgr_compare_{}_{}.img",
        std::process::id(),
        idx
    ));
    assemble_image(&opts.rom_ext, bl0_path, &tmp_path)?;

    log::info!(
        "=== Booting image [{idx}]: {} ===",
        bl0_path.display()
    );
    let load_res = opts.init.bootstrap.load(transport, &tmp_path);
    let _ = std::fs::remove_file(&tmp_path);
    load_res.with_context(|| format!("Bootstrap failed for image [{idx}]"))?;

    let uart = transport.uart("console").context("failed to get UART")?;
    let mut console = UartConsole::new(
        Some(opts.timeout),
        Some(Regex::new(
            r"(?s)KEYMGR_CDI1_SLOT0_SEAL: ([0-9a-f]{64}).*?KEYMGR_CDI1_SLOT1_ATTEST: ([0-9a-f]{64}).*?PASS!",
        )?),
        Some(Regex::new(r"(?:FAIL!|FAULT|BFV:[0-9a-fA-F]{8})")?),
    );
    let status = console.interact(&*uart, false)?;
    match status {
        ExitStatus::ExitSuccess => {
            let caps = console
                .captures(status)
                .ok_or_else(|| anyhow!("Missing regex captures for image [{idx}]"))?;
            let seal = caps.get(1).unwrap().as_str().to_string();
            let attest = caps.get(2).unwrap().as_str().to_string();
            let zero_key = "0".repeat(64);
            ensure!(
                seal != zero_key,
                "Image [{idx}] produced all-zero KEYMGR_CDI1_SLOT0_SEAL"
            );
            ensure!(
                attest != zero_key,
                "Image [{idx}] produced all-zero KEYMGR_CDI1_SLOT1_ATTEST"
            );
            ensure!(
                seal != attest,
                "Image [{idx}] produced identical SEAL and ATTEST keys ({seal})"
            );
            log::info!(
                "Image [{idx}] PASS! SEAL={seal} ATTEST={attest}"
            );
            Ok(BootKeys { seal, attest })
        }
        ExitStatus::ExitFailure => {
            let matched = console
                .captures(status)
                .and_then(|c| c.get(0))
                .map(|m| m.as_str().to_string())
                .unwrap_or_default();
            bail!("Image [{idx}] matched exit_failure: {matched:?}");
        }
        ExitStatus::Timeout => {
            bail!("Image [{idx}] timed out waiting for KeyMgr CDI_1 keys and PASS!");
        }
        other => bail!("Image [{idx}] unexpected console exit status: {other:?}"),
    }
}

fn check_pairs(label: &str, values: &[&str], pairs: &[PairAssertion]) -> Result<()> {
    for p in pairs {
        ensure!(
            p.lhs < values.len() && p.rhs < values.len(),
            "{label} pair {}:{} out of bounds for {} images",
            p.lhs,
            p.rhs,
            values.len()
        );
        let a = values[p.lhs];
        let b = values[p.rhs];
        match p.rel {
            ExpectRel::Eq => {
                ensure!(
                    a == b,
                    "Expected {label}[{}] == {label}[{}], got:\n  [{}]={a}\n  [{}]={b}",
                    p.lhs,
                    p.rhs,
                    p.lhs,
                    p.rhs
                );
                log::info!("ASSERT OK: {label}[{}] == {label}[{}] ({a})", p.lhs, p.rhs);
            }
            ExpectRel::Ne => {
                ensure!(
                    a != b,
                    "Expected {label}[{}] != {label}[{}], both were {a}",
                    p.lhs,
                    p.rhs
                );
                log::info!(
                    "ASSERT OK: {label}[{}] ({a}) != {label}[{}] ({b})",
                    p.lhs,
                    p.rhs
                );
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let opts = Opts::parse();
    opts.init.init_logging();

    ensure!(
        opts.bl0.len() >= 2,
        "At least 2 --bl0 images are required for comparison"
    );
    ensure!(
        !opts.expect_seal_pair.is_empty() || !opts.expect_attest_pair.is_empty(),
        "At least one --expect-seal-pair or --expect-attest-pair assertion is required"
    );

    let transport = opts.init.init_target()?;

    let mut results = Vec::with_capacity(opts.bl0.len());
    for (idx, bl0_path) in opts.bl0.iter().enumerate() {
        results.push(boot_and_capture_keys(&opts, &transport, idx, bl0_path)?);
    }

    let seals: Vec<&str> = results.iter().map(|k| k.seal.as_str()).collect();
    let attests: Vec<&str> = results.iter().map(|k| k.attest.as_str()).collect();
    check_pairs("KEYMGR_CDI1_SLOT0_SEAL", &seals, &opts.expect_seal_pair)?;
    check_pairs(
        "KEYMGR_CDI1_SLOT1_ATTEST",
        &attests,
        &opts.expect_attest_pair,
    )?;

    Ok(())
}
