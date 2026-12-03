//! `cargo xtask no-std [--install]`: each library crate (the `MIT OR Apache-2.0` ones,
//! `msrv.rs`) builds without the standard library, `#![no_std]` with `alloc`, for a target that
//! has none (#2445; docs/dev/releases.md "Without the standard library").
//!
//! Each crate is built with no default features (its `std` off), and with every feature but
//! `std`, for [`TARGET`], a Cortex-M4F: a target with no `std` at all, so that a dependency
//! that needs it fails to build rather than slipping through, as it would on
//! `wasm32-unknown-unknown`. The target comes from rustup; `--install` adds it (`rustup target
//! add`).

use crate::msrv::{Library, libraries};
use crate::workspace_root;
use std::process::Command;

/// A target without the standard library, with atomics (`toml` needs `Arc`).
pub const TARGET: &str = "thumbv7em-none-eabihf";

pub fn run(args: &[String]) -> Result<(), String> {
    let install = match args {
        [] => false,
        [flag] if flag == "--install" => true,
        _ => return Err("usage: cargo xtask no-std [--install]".into()),
    };
    target(install)?;
    let mut failed = Vec::new();
    for lib in libraries()? {
        for features in passes(&lib) {
            let shown = if features.is_empty() {
                "no default features".to_string()
            } else {
                format!("`{}`", features.join(","))
            };
            println!("no-std: {} for {TARGET}, {shown}", lib.name);
            let status = Command::new(env!("CARGO"))
                .current_dir(workspace_root())
                .args(["build", "--quiet", "--locked", "--package", &lib.name])
                .args(["--no-default-features", "--target", TARGET])
                .args(["--features", &features.join(",")])
                .status()
                .map_err(|e| format!("failed to run cargo: {e}"))?;
            if !status.success() {
                failed.push(format!("{} ({shown})", lib.name));
            }
        }
    }
    if failed.is_empty() {
        println!("no-std ok: every library crate builds without the standard library");
        Ok(())
    } else {
        Err(format!(
            "not built without the standard library: {}; use `core::` and `alloc::`, or gate \
             what needs `std` behind the crate's `std` feature (docs/dev/releases.md)",
            failed.join(", ")
        ))
    }
}

/// The feature sets a library is built with: none, and every feature but `std` (when it has
/// any).
fn passes(lib: &Library) -> Vec<Vec<String>> {
    let rest: Vec<String> = (lib.features.iter())
        .filter(|f| *f != "std")
        .cloned()
        .collect();
    if rest.is_empty() {
        vec![Vec::new()]
    } else {
        vec![Vec::new(), rest]
    }
}

/// Makes sure rustup has the target, adding it when asked.
fn target(install: bool) -> Result<(), String> {
    let output = Command::new("rustup")
        .current_dir(workspace_root())
        .args(["target", "list", "--installed"])
        .output()
        .map_err(|e| format!("failed to run rustup: {e}"))?;
    if String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line.trim() == TARGET)
    {
        return Ok(());
    }
    if !install {
        return Err(format!(
            "the {TARGET} target is not installed: `rustup target add {TARGET}`, or run with \
             --install"
        ));
    }
    let status = Command::new("rustup")
        .current_dir(workspace_root())
        .args(["target", "add", TARGET])
        .status()
        .map_err(|e| format!("failed to run rustup: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("rustup could not add {TARGET}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn std_is_off_in_every_pass() {
        let lib = Library {
            name: "ascmearc-lang".into(),
            dir: "/repo/crates/ascmearc-lang".into(),
            rust_version: "1.88".into(),
            features: vec!["serde".into(), "std".into(), "toml".into()],
        };
        assert_eq!(
            passes(&lib),
            [vec![], vec!["serde".to_string(), "toml".to_string()]]
        );
        let bare = Library {
            features: vec!["std".into()],
            ..lib
        };
        assert_eq!(passes(&bare), [Vec::<String>::new()]);
    }

    #[test]
    fn every_library_has_a_default_std_feature() {
        for lib in libraries().unwrap() {
            assert!(
                lib.features.iter().any(|f| f == "std"),
                "{} has no `std` feature",
                lib.name
            );
            let manifest = Path::new(&lib.dir).join("Cargo.toml");
            let text = std::fs::read_to_string(&manifest).unwrap();
            let table: toml::Table = toml::from_str(&text).unwrap();
            let default = table["features"]["default"].as_array().unwrap();
            assert!(
                default.iter().any(|f| f.as_str() == Some("std")),
                "{}: `std` is not a default feature",
                lib.name
            );
            let lib_rs = std::fs::read_to_string(Path::new(&lib.dir).join("src/lib.rs")).unwrap();
            assert!(
                lib_rs.contains("#![cfg_attr(not(feature = \"std\"), no_std)]"),
                "{}: its src/lib.rs is not `no_std` without `std`",
                lib.name
            );
        }
    }
}
