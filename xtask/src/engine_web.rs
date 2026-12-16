//! `cargo xtask engine-web` and `engine-web-smoke`: the engine's web host (#2227;
//! `docs/dev/client.md`, "The engine's web host") on a page of its own, with a stand-in for
//! the client (`crates/ascmearc-host/examples/web-host.rs`), and that page loaded in headless
//! Chromium (`xtask/engine-web-smoke.mjs`). The game's own web build is `cargo xtask web`;
//! this is built as that is (the `web` profile, `wasm-bindgen`,
//! `wasm-opt`), so its size is what the host costs a page.

use crate::{
    bindgen, file_size, optimize_wasm, require_wasm_bindgen, sizes, target_dir, wasm_check,
    workspace_root,
};
use std::process::Command;

/// The example, and the name of its files in the site.
const EXAMPLE: &str = "web-host";
/// The site, under Cargo's target directory.
const SITE: &str = "engine-web";

/// Builds the example for wasm32 into `target/engine-web` (serve that directory over HTTP)
/// and prints the module's size: as wasm-bindgen leaves it, after `wasm-opt`, and gzipped.
pub fn build() -> Result<(), String> {
    let root = workspace_root();
    require_wasm_bindgen()?;
    let status = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args(["build", "--profile", "web", "--locked"])
        .args(["--package", "ascmearc-host"])
        .args(["--example", EXAMPLE])
        .args(["--target", "wasm32-unknown-unknown"])
        .status()
        .map_err(|e| format!("failed to run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("wasm build failed: {status}"));
    }

    let target = target_dir()?;
    let out = target.join(SITE);
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    let built = target.join(format!(
        "wasm32-unknown-unknown/web/examples/{EXAMPLE}.wasm"
    ));
    bindgen(&built, &out, EXAMPLE)?;
    let wasm = out.join(format!("{EXAMPLE}_bg.wasm"));
    let raw = file_size(&wasm);
    optimize_wasm(&wasm)?;
    wasm_check::check(&wasm)?;
    let page = root.join(format!("crates/ascmearc-host/examples/{EXAMPLE}.html"));
    std::fs::copy(&page, out.join("index.html"))
        .map_err(|e| format!("cannot copy {}: {e}", page.display()))?;
    // The host's module imports the page's sound script (`web_sound.rs`); the example makes no
    // sound, so the script is loaded and never called.
    let script = root.join("crates/ascmearc-worklet/js/audio.js");
    std::fs::copy(&script, out.join("audio.js"))
        .map_err(|e| format!("cannot copy {}: {e}", script.display()))?;
    println!("engine-web ok: {}\n{}", out.display(), sizes(&wasm, raw));
    Ok(())
}

/// Loads `target/engine-web` in headless Chromium (WebGPU) and checks what the host does
/// there (`xtask/engine-web-smoke.mjs`).
pub fn smoke(chrome: Option<&String>) -> Result<(), String> {
    let site = target_dir()?.join(SITE);
    if !site.join(format!("{EXAMPLE}_bg.wasm")).exists() {
        return Err(format!(
            "{} is missing; run `cargo xtask engine-web` first",
            site.display()
        ));
    }
    let out = crate::drive_chromium("engine-web-smoke", "engine-web-smoke", chrome, &site, None)?;
    println!("engine-web-smoke ok: look at {}", out.display());
    Ok(())
}
