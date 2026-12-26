//! Part of `cargo xtask hygiene` (`hygiene.rs`): every workspace member carries its license
//! files, so a crate copied out of the repository keeps its license and its notices
//! (`docs/dev/releases.md` "Licensing").
//!
//! A member is under one of two licenses, read from its `Cargo.toml`:
//!
//! - **GPL-3.0-only** (the workspace's `license`): it carries exact copies of the root's
//!   `LICENSE` and `NOTICE` (the GPL and its additional terms under section 7(b)).
//! - **MIT OR Apache-2.0** (its own `license`): it carries exact copies of the root's
//!   `LICENSE-MIT` and `LICENSE-APACHE`, and the root's `NOTICE-LIBRARIES` as its `NOTICE`, which
//!   names it; it carries no `LICENSE`, and none of its dependencies or build dependencies is a
//!   GPL member (a dev-dependency may be one: tests are not shipped with what uses the crate).
//!
//! Every member also has a `README.md` stating its copyright and license.

use std::path::Path;

/// The permissive members' license expression.
pub const PERMISSIVE: &str = "MIT OR Apache-2.0";

/// The license files a member carries, as (its file, the root's file it copies).
fn files(permissive: bool) -> &'static [(&'static str, &'static str)] {
    if permissive {
        &[
            ("LICENSE-MIT", "LICENSE-MIT"),
            ("LICENSE-APACHE", "LICENSE-APACHE"),
            ("NOTICE", "NOTICE-LIBRARIES"),
        ]
    } else {
        &[("LICENSE", "LICENSE"), ("NOTICE", "NOTICE")]
    }
}

struct Member {
    /// Its directory, relative to the root.
    dir: String,
    /// Its package name.
    name: String,
    permissive: bool,
    /// The package names of its dependencies and build dependencies (any target's).
    shipped_deps: Vec<String>,
}

/// What is wrong with the members' license files (see the module docs).
pub fn check(root: &Path) -> Result<Vec<String>, String> {
    let members = members(root)?;
    let libraries = std::fs::read_to_string(root.join("NOTICE-LIBRARIES"))
        .map_err(|e| format!("cannot read NOTICE-LIBRARIES: {e}"))?;
    let named: Vec<&str> = (libraries.lines().map(str::trim))
        .filter(|l| l.starts_with("ascmearc-") && !l.contains(' '))
        .collect();
    let mut problems = Vec::new();
    for member in &members {
        let dir = &member.dir;
        for (file, original) in files(member.permissive) {
            let want = std::fs::read(root.join(original))
                .map_err(|e| format!("cannot read {original}: {e}"))?;
            if std::fs::read(root.join(dir).join(file)).ok() != Some(want) {
                problems.push(format!(
                    "{dir}/{file}: not a copy of the root's {original}; run `cp {original} {dir}/{file}`"
                ));
            }
        }
        if !root.join(dir).join("README.md").is_file() {
            problems.push(format!(
                "{dir}/README.md: missing (the crate's copyright and license notice)"
            ));
        }
        if !member.permissive {
            continue;
        }
        if root.join(dir).join("LICENSE").exists() {
            problems.push(format!(
                "{dir}/LICENSE: a {PERMISSIVE} crate carries LICENSE-MIT and LICENSE-APACHE, not the GPL"
            ));
        }
        if !named.contains(&member.name.as_str()) {
            problems.push(format!(
                "NOTICE-LIBRARIES: does not name {}, a {PERMISSIVE} crate",
                member.name
            ));
        }
        for dep in &member.shipped_deps {
            if members.iter().any(|m| &m.name == dep && !m.permissive) {
                problems.push(format!(
                    "{dir}/Cargo.toml: the {PERMISSIVE} crate {} depends on {dep}, which is GPL-3.0-only",
                    member.name
                ));
            }
        }
    }
    for name in named {
        if !members.iter().any(|m| m.name == name && m.permissive) {
            problems.push(format!(
                "NOTICE-LIBRARIES: names {name}, which is not a {PERMISSIVE} member"
            ));
        }
    }
    Ok(problems)
}

/// The workspace members, read from their manifests.
fn members(root: &Path) -> Result<Vec<Member>, String> {
    let read = |path: &Path| -> Result<toml::Table, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        toml::from_str(&text).map_err(|e| format!("cannot parse {}: {e}", path.display()))
    };
    let manifest = read(&root.join("Cargo.toml"))?;
    let dirs = (manifest.get("workspace"))
        .and_then(|w| w.get("members"))
        .and_then(|m| m.as_array())
        .ok_or("Cargo.toml has no workspace members")?;
    let mut members = Vec::new();
    for dir in dirs.iter().filter_map(|m| m.as_str()) {
        let crate_manifest = read(&root.join(dir).join("Cargo.toml"))?;
        let package = crate_manifest.get("package");
        let name = package.and_then(|p| p.get("name")).and_then(|n| n.as_str());
        let license = package
            .and_then(|p| p.get("license"))
            .and_then(|l| l.as_str());
        members.push(Member {
            dir: dir.to_string(),
            name: name.unwrap_or(dir).to_string(),
            permissive: license == Some(PERMISSIVE),
            shipped_deps: shipped_deps(&crate_manifest),
        });
    }
    Ok(members)
}

/// The package names of a manifest's dependencies and build dependencies, its target-specific
/// ones too (a renamed one by its `package`).
fn shipped_deps(manifest: &toml::Table) -> Vec<String> {
    let mut owners: Vec<&toml::Table> = vec![manifest];
    if let Some(targets) = manifest.get("target").and_then(|t| t.as_table()) {
        owners.extend(targets.values().filter_map(|t| t.as_table()));
    }
    let tables = (owners.into_iter())
        .flat_map(|t| ["dependencies", "build-dependencies"].map(|key| t.get(key)))
        .flatten()
        .filter_map(|d| d.as_table());
    let mut names = Vec::new();
    for deps in tables {
        for (key, spec) in deps {
            let package = spec.get("package").and_then(|p| p.as_str());
            names.push(package.unwrap_or(key).to_string());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The repository as it is: the GPL members carry LICENSE and NOTICE, the seven libraries
    /// their MIT and Apache files, and no library ships a GPL member.
    #[test]
    fn the_workspace_carries_its_licence_files() {
        let root = crate::workspace_root();
        assert_eq!(check(&root), Ok(Vec::new()));
        let members = members(&root).expect("the members");
        let permissive: Vec<&str> = (members.iter())
            .filter(|m| m.permissive)
            .map(|m| m.name.as_str())
            .collect();
        assert_eq!(
            permissive,
            [
                "ascmearc-fi",
                "ascmearc-floors",
                "ascmearc-lang",
                "ascmearc-music",
                "ascmearc-neural",
                "ascmearc-score",
                "ascmearc-synth"
            ]
        );
    }

    #[test]
    fn a_dependency_is_read_by_its_package_name_on_any_target() {
        let manifest: toml::Table = toml::from_str(
            r#"
            [dependencies]
            a = "1"
            b = { package = "real-b", version = "1" }
            [build-dependencies]
            c = "1"
            [dev-dependencies]
            d = "1"
            [target.'cfg(windows)'.dependencies]
            e = "1"
            "#,
        )
        .expect("toml");
        let mut deps = shipped_deps(&manifest);
        deps.sort();
        assert_eq!(deps, ["a", "c", "e", "real-b"]);
    }
}
