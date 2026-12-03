//! `cargo xtask msrv [--install]`: each library crate (the `MIT OR Apache-2.0` ones,
//! `licence_files::PERMISSIVE`) builds on the Rust version its manifest declares
//! (`rust-version`), as another program uses it (#2446; docs/dev/releases.md "Minimum Rust
//! versions").
//!
//! The crate is checked as a path dependency of a throwaway package under
//! `target/xtask/msrv/`, not inside the workspace: Cargo loads the whole workspace for any
//! command in it, and the game's members need the pinned toolchain. Each crate is checked
//! twice, with no default features and with all its features, with the workspace's
//! `Cargo.lock`, so the dependencies are the versions the game builds with; Cargo itself
//! refuses a dependency whose own `rust-version` is newer. Only the library is checked: its
//! tests need the workspace (their floor is in the docs, measured by hand).
//!
//! The toolchains come from rustup (`rustup run VERSION cargo`); `--install` installs a
//! missing one (`rustup toolchain install VERSION --profile minimal`).

use crate::licence_files::PERMISSIVE;
use crate::{target_dir, workspace_root};
use std::path::Path;
use std::process::Command;

/// A library crate to check: its name, directory, declared version, and features.
#[derive(Debug)]
struct Library {
    name: String,
    dir: String,
    rust_version: String,
    features: Vec<String>,
}

pub fn run(args: &[String]) -> Result<(), String> {
    let install = match args {
        [] => false,
        [flag] if flag == "--install" => true,
        _ => return Err("usage: cargo xtask msrv [--install]".into()),
    };
    let libraries = libraries()?;
    if libraries.is_empty() {
        return Err(format!("no workspace member is licensed {PERMISSIVE}"));
    }
    let work = target_dir()?.join("xtask").join("msrv");
    let lock = workspace_root().join("Cargo.lock");
    let mut failed = Vec::new();
    for lib in &libraries {
        toolchain(&lib.rust_version, install)?;
        for all_features in [false, true] {
            let pass = if all_features {
                "all features"
            } else {
                "no default features"
            };
            println!("msrv: {} on {}, {pass}", lib.name, lib.rust_version);
            let dir = work.join(format!("{}-{}", lib.name, u8::from(all_features)));
            std::fs::create_dir_all(dir.join("src"))
                .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
            write(&dir.join("src/lib.rs"), "")?;
            write(&dir.join("Cargo.toml"), &consumer(lib, all_features))?;
            std::fs::copy(&lock, dir.join("Cargo.lock"))
                .map_err(|e| format!("cannot copy Cargo.lock: {e}"))?;
            let status = Command::new("rustup")
                .current_dir(&dir)
                .args(["run", &lib.rust_version, "cargo", "check", "--quiet"])
                .env("CARGO_TARGET_DIR", work.join("target"))
                .status()
                .map_err(|e| format!("failed to run rustup: {e}"))?;
            if !status.success() {
                failed.push(format!("{} on {} ({pass})", lib.name, lib.rust_version));
            }
        }
    }
    if failed.is_empty() {
        println!("msrv ok: every library crate builds on its rust-version");
        Ok(())
    } else {
        Err(format!(
            "not built on the declared rust-version: {}; raise the crate's `rust-version` to \
             what it now needs, or keep the code within it (docs/dev/releases.md)",
            failed.join(", ")
        ))
    }
}

/// The permissive members, from `cargo metadata`.
fn libraries() -> Result<Vec<Library>, String> {
    let output = Command::new(env!("CARGO"))
        .current_dir(workspace_root())
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .map_err(|e| format!("failed to run cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata failed: {}", output.status));
    }
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("cannot read cargo metadata: {e}"))?;
    let packages = metadata["packages"]
        .as_array()
        .ok_or("cargo metadata has no packages")?;
    let mut libraries = Vec::new();
    for package in packages {
        if package["license"].as_str() != Some(PERMISSIVE) {
            continue;
        }
        let name = package["name"].as_str().unwrap_or_default().to_string();
        let manifest = package["manifest_path"].as_str().unwrap_or_default();
        let dir = Path::new(manifest)
            .parent()
            .ok_or("a manifest without a directory")?;
        let rust_version = (package["rust_version"].as_str())
            .ok_or_else(|| format!("{name} declares no rust-version"))?
            .to_string();
        let features = (package["features"].as_object())
            .map(|f| f.keys().filter(|k| *k != "default").cloned().collect())
            .unwrap_or_default();
        libraries.push(Library {
            name,
            dir: dir.to_string_lossy().into_owned(),
            rust_version,
            features,
        });
    }
    libraries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(libraries)
}

/// The throwaway package's manifest: the library as a path dependency.
fn consumer(lib: &Library, all_features: bool) -> String {
    let features = if all_features {
        let list: Vec<String> = lib.features.iter().map(|f| format!("{f:?}")).collect();
        format!("features = [{}]", list.join(", "))
    } else {
        "default-features = false".to_string()
    };
    format!(
        "[package]\nname = \"msrv-check\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\
         publish = false\n\n[dependencies]\n{} = {{ path = {:?}, {features} }}\n\n[workspace]\n",
        lib.name, lib.dir
    )
}

/// Makes sure rustup has the toolchain, installing it when asked.
fn toolchain(version: &str, install: bool) -> Result<(), String> {
    let present = Command::new("rustup")
        .args(["run", version, "rustc", "--version"])
        .output()
        .map_err(|e| format!("failed to run rustup: {e}"))?
        .status
        .success();
    if present {
        return Ok(());
    }
    if !install {
        return Err(format!(
            "Rust {version} is not installed: `rustup toolchain install {version} --profile \
             minimal`, or run with --install"
        ));
    }
    let status = Command::new("rustup")
        .args(["toolchain", "install", version, "--profile", "minimal"])
        .status()
        .map_err(|e| format!("failed to run rustup: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("rustup could not install {version}"))
    }
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_consumer_names_the_library_with_its_features() {
        let lib = Library {
            name: "ascmearc-synth".into(),
            dir: "/repo/crates/ascmearc-synth".into(),
            rust_version: "1.88".into(),
            features: vec!["serde".into()],
        };
        let all: toml::Table = toml::from_str(&consumer(&lib, true)).unwrap();
        let dep = &all["dependencies"]["ascmearc-synth"];
        assert_eq!(dep["path"].as_str(), Some("/repo/crates/ascmearc-synth"));
        assert_eq!(dep["features"].as_array().map(Vec::len), Some(1));
        let none: toml::Table = toml::from_str(&consumer(&lib, false)).unwrap();
        let dep = &none["dependencies"]["ascmearc-synth"];
        assert_eq!(dep["default-features"].as_bool(), Some(false));
    }

    #[test]
    fn every_library_declares_its_own_rust_version() {
        let text = std::fs::read_to_string(workspace_root().join("Cargo.toml")).unwrap();
        let root: toml::Table = toml::from_str(&text).unwrap();
        let game = root["workspace"]["package"]["rust-version"].as_str();
        for lib in libraries().unwrap() {
            assert_ne!(
                Some(lib.rust_version.as_str()),
                game,
                "{} inherits the game's rust-version: declare the measured one \
                 (docs/dev/releases.md \"Minimum Rust versions\")",
                lib.name
            );
        }
    }
}
