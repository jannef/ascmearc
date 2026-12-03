// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! The crate builds without its optional features: with none (no `serde`, no `toml`), and with
//! `serde` alone. Cargo unifies features across the workspace, so no other build sees these two;
//! this test checks them with a `cargo check` of its own, in a target directory of its own (the
//! crate and `ascmearc-fi`, no other dependency: seconds once built). Warnings fail it, as clippy
//! fails the default build: a feature-gated item left unused shows here.

use std::process::Command;

fn check(features: &[&str]) {
    let target = concat!(env!("CARGO_TARGET_TMPDIR"), "/no-default-features");
    let mut cargo = Command::new(env!("CARGO"));
    cargo
        .args([
            "check",
            "--quiet",
            "--offline",
            "--package",
            "ascmearc-lang",
        ])
        .args(["--no-default-features", "--target-dir", target])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("RUSTFLAGS", "-D warnings");
    if !features.is_empty() {
        cargo.args(["--features", &features.join(",")]);
    }
    let out = cargo.output().expect("cargo runs");
    assert!(
        out.status.success(),
        "`cargo check -p ascmearc-lang --no-default-features --features {features:?}` failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_crate_builds_without_its_features() {
    check(&[]);
    check(&["serde"]);
}
