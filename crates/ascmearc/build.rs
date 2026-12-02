//! Generates the UI text ids (`docs/design/localization.md` §12, `docs/dev/localization.md` "UI
//! text"): for every `assets/lang/en/ui/<module>.toml`, a module `<module>` of constants, one per
//! entry (`[title]` in `abilities_screen.toml` → `ui::text::abilities_screen::TITLE`, the id
//! `ui.abilities_screen.title`), and `ALL`, every id with the roles its English text names, for
//! the test that holds the scan to the parser (the app is a binary: nothing else could read it).
//! A typo in an id is then a compile error. The text has no width: the screen that places it
//! fits it to its container (`docs/design/localization.md` §12, amended 2026-11-20).
//! Written to `OUT_DIR/ui_text_ids.rs`, never committed; `src/ui/text.rs` includes it.
//!
//! As core's `build.rs` does for the message ids, the script reads only the ids and the roles,
//! with a scan of the lines that needs no dependency: every entry is a table `[name]` (a UI file
//! has no shorthand), and `{role:form}` (or `{role}`) in its text and a `by = "role.feature"` name its roles
//! (`key`, the host's keys, is none). The text itself is loaded at run time from the content, and a test (`text.rs`)
//! checks that the runtime parser finds the same ids and roles.
//!
//! It also writes the Credits screen's generated part, `OUT_DIR/credits.rs`: the third-party
//! notices and the music's sources (`credits_notices.rs`).
//!
//! Building on Windows for Windows it also draws the app icon as `OUT_DIR/ascmearc.ico`
//! (`ascmearc-icon`, from `assets/icon.toml`) and embeds it in the game's `.exe` as its
//! icon resource, which Explorer and the taskbar's pins show (`docs/dev/icon.md`, "Windows").
//! Its dependencies are Windows hosts' alone, so no other build compiles them; a cross build
//! from another system gets no resource (the run-time window icon is there all the same).

mod credits_notices;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let dir = manifest.join("../../assets/lang/en/ui");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|entries| {
            (entries.filter_map(Result::ok))
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "toml"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();

    let mut modules = String::new();
    let mut all = String::from("#[cfg(test)]\npub const ALL: &[(&str, &[&str])] = &[\n");
    for path in &files {
        println!("cargo:rerun-if-changed={}", path.display());
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        assert!(ident(stem), "{}: not a Rust name", path.display());
        let text = std::fs::read_to_string(path).expect("read a UI text file");
        // A raw name, so a module named as a keyword is one (`mod.toml`, `ui/mod.rs`'s). The web
        // build lacks the desktop's file commands (`--export-keys`, `--import-keys`), so the ids
        // only they say are unused there: the desktop build still finds an id nothing says.
        writeln!(
            modules,
            "#[cfg_attr(target_arch = \"wasm32\", allow(dead_code))]\npub mod r#{stem} {{\n    use super::UiText;"
        )
            .expect("writing to a String cannot fail");
        for Entry { name, roles } in entries(path, &text) {
            let id = format!("ui.{stem}.{name}");
            let constant = name.to_uppercase();
            writeln!(
                modules,
                "    pub const {constant}: UiText = UiText::new({id:?});"
            )
            .expect("writing to a String cannot fail");
            writeln!(all, "    ({id:?}, &{roles:?}),").expect("writing to a String cannot fail");
        }
        modules.push_str("}\n");
    }
    all.push_str("];\n");

    let out = PathBuf::from(std::env::var("OUT_DIR").expect("set by cargo"));
    std::fs::write(out.join("ui_text_ids.rs"), modules + &all).expect("write ui_text_ids.rs");
    credits_notices::write(&manifest.join("../.."), &out);

    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_icon(&manifest, &out);
    }
}

/// Draws the icon at an `.ico`'s sizes and makes it the binaries' icon resource. A failure
/// fails the build: a release must not ship without its icon unnoticed.
#[cfg(windows)]
fn windows_icon(manifest: &Path, out: &Path) {
    use ascmearc_icon::{Generator, ICO_SIZES, Shape};
    let assets = manifest.join("../../assets");
    let (spec, font) = (
        assets.join("icon.toml"),
        assets.join("fonts/JuliaMono-Medium.ttf"),
    );
    for input in [&spec, &font] {
        println!("cargo:rerun-if-changed={}", input.display());
    }
    let spec = std::fs::read_to_string(&spec).expect("read assets/icon.toml");
    let font = std::fs::read(&font).expect("read the font");
    let icon = Generator::new(&spec, &font).expect("the app icon");
    let ico = ascmearc_icon::ico(&icon.set(&ICO_SIZES, Shape::Rounded)).expect("an .ico");
    let file = out.join("ascmearc.ico");
    std::fs::write(&file, ico).expect("write ascmearc.ico");
    winresource::WindowsResource::new()
        .set_icon(file.to_str().expect("a UTF-8 OUT_DIR"))
        .compile()
        .expect("embed the icon resource");
}

struct Entry {
    name: String,
    roles: Vec<String>,
}

/// Each entry of a UI text file, in file order, with the roles it names in order of first use.
/// A line outside every entry fails the build.
fn entries(path: &Path, text: &str) -> Vec<Entry> {
    let mut entries: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        let at_start = !line.starts_with(char::is_whitespace);
        if at_start && let Some(header) = trimmed.strip_prefix('[') {
            let name = header.split(']').next().unwrap_or("").trim();
            // A nested table (`[count.you]`) belongs to its entry.
            if !name.contains('.') {
                entries.push((name.to_string(), Vec::new()));
            }
            continue;
        }
        let Some((_, roles)) = entries.last_mut() else {
            panic!(
                "{}: `{trimmed}` is outside an entry: every UI entry is a table",
                path.display()
            );
        };
        let key = trimmed.split('=').next().unwrap_or("").trim();
        let value = trimmed.split_once('=').map_or("", |(_, v)| v.trim());
        if key == "by"
            && let Some(role) = value.split('"').nth(1).and_then(|v| v.split('.').next())
        {
            add(roles, role);
        }
        for role in slots(trimmed) {
            add(roles, role);
        }
    }
    (entries.into_iter())
        .map(|(name, roles)| {
            assert!(
                ident(&name),
                "{}: `{name}` is not a Rust name",
                path.display()
            );
            Entry { name, roles }
        })
        .collect()
}

/// The roles of the placeholders in `text`, as `Line::parse` finds them: `{role:form}`, or
/// `{role}` (the form `bare`); `{{` and `}}` are literal braces.
fn slots(text: &str) -> Vec<&str> {
    let plain =
        |s: &str| !s.is_empty() && !s.contains(|c: char| c.is_whitespace() || c == '{' || c == ':');
    let mut roles = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find(['{', '}']) {
        let from = &rest[open..];
        if from.starts_with("{{") || from.starts_with("}}") {
            rest = &from[2..];
            continue;
        }
        rest = &from[1..];
        if from.starts_with('}') {
            continue;
        }
        let Some(close) = rest.find('}') else { break };
        let inner = &rest[..close];
        let (role, form) = inner.split_once(':').unwrap_or((inner, "bare"));
        if ident(role) && plain(form) {
            roles.push(role);
            rest = &rest[close + 1..];
        }
    }
    roles
}

fn add(roles: &mut Vec<String>, role: &str) {
    if role != "key" && !roles.iter().any(|r| r == role) {
        roles.push(role.to_string());
    }
}

/// A lower-case Rust name: `a-z`, `0-9`, `_`, not starting with a digit.
fn ident(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}
