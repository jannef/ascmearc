//! The Credits screen's generated part (`src/ui/credits_screen.rs`; `docs/dev/screens.md`
//! "Credits"), written by the build script to `OUT_DIR/credits.rs`, never committed:
//!
//! - `THIRD_PARTY`: the Rust crates the game ships, read from the committed
//!   `THIRD_PARTY_LICENSES.html` (`cargo xtask licenses`, cargo-about): one entry per licence
//!   text that names a copyright holder (its licence, its copyright lines, the crates under it),
//!   and one per licence for the crates whose text names none.
//! - `LIBRARIES_NOTICE`: the root's `NOTICE-LIBRARIES`, the notice of the crates under MIT OR
//!   Apache-2.0 (four of which the game is built from).
//! - `MUSIC`: every score under `assets/music/` that names its printed source (`S:`): its title
//!   (`T:`), its composer (`C:`), and that source. Our own pieces name none.
//!
//! The scan needs no dependency: the HTML is the template `about.hbs`'s, a `<section
//! class="license">` per licence text with its name in `<h3>`, its crates in `<li>`, and its text
//! in `<pre>`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// Writes `credits.rs` into `out`.
pub fn write(root: &Path, out: &Path) {
    let html = root.join("THIRD_PARTY_LICENSES.html");
    let music = root.join("assets/music");
    println!("cargo:rerun-if-changed={}", html.display());
    println!("cargo:rerun-if-changed={}", music.display());
    let html = std::fs::read_to_string(&html).expect("read THIRD_PARTY_LICENSES.html");

    let mut code = String::from(
        "/// The Rust crates the game ships: (licence, copyright lines, crates).\n\
         pub const THIRD_PARTY: &[(&str, &[&str], &str)] = &[\n",
    );
    for notice in notices(&html) {
        writeln!(
            code,
            "    ({:?}, &{:?}, {:?}),",
            notice.licence,
            notice.copyrights,
            notice.crates.join(", ")
        )
        .expect("writing to a String cannot fail");
    }
    let libraries = root.join("NOTICE-LIBRARIES");
    println!("cargo:rerun-if-changed={}", libraries.display());
    let libraries = libraries.canonicalize().expect("NOTICE-LIBRARIES");
    write!(
        code,
        "];\n\n/// The notice of the crates under MIT OR Apache-2.0.\n\
         pub const LIBRARIES_NOTICE: &str = include_str!({:?});\n\n",
        libraries.display().to_string()
    )
    .expect("writing to a String cannot fail");
    code.push_str(
        "/// The music's printed sources: (title, composer, source).\n\
         pub const MUSIC: &[(&str, &str, &str)] = &[\n",
    );
    let mut scores: Vec<_> = std::fs::read_dir(&music)
        .expect("read assets/music")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "abc"))
        .collect();
    scores.sort();
    for path in scores {
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path).expect("read a score");
        let field = |name: &str| {
            (text.lines())
                .find_map(|l| l.strip_prefix(name))
                .map(str::trim)
        };
        if let (Some(title), Some(composer), Some(source)) = (field("T:"), field("C:"), field("S:"))
        {
            writeln!(code, "    ({title:?}, {composer:?}, {source:?}),")
                .expect("writing to a String cannot fail");
        }
    }
    code.push_str("];\n");
    std::fs::write(out.join("credits.rs"), code).expect("write credits.rs");
}

#[derive(Debug, Default)]
struct Notice {
    licence: String,
    copyrights: Vec<String>,
    crates: Vec<String>,
}

/// The notices of `html`, sorted by licence, then by their first crate; the sections without a
/// copyright line merged by licence.
fn notices(html: &str) -> Vec<Notice> {
    let mut named = Vec::new();
    let mut unnamed: BTreeMap<String, Notice> = BTreeMap::new();
    for section in html.split("<section class=\"license\"").skip(1) {
        let licence = unescape(between(section, "<h3>", "</h3>").unwrap_or(""));
        let mut crates: Vec<String> = (section.split("<li>").skip(1))
            .map(|li| unescape(&strip_tags(li.split("</li>").next().unwrap_or(""))))
            .collect();
        let text = unescape(between(section, "<pre>", "</pre>").unwrap_or(""));
        let mut copyrights: Vec<String> = Vec::new();
        for line in text.lines().filter_map(copyright) {
            if !copyrights.contains(&line) {
                copyrights.push(line);
            }
        }
        if copyrights.is_empty() {
            let notice = unnamed.entry(licence.clone()).or_default();
            notice.licence = licence;
            notice.crates.append(&mut crates);
        } else {
            named.push(Notice {
                licence,
                copyrights,
                crates,
            });
        }
    }
    let mut all: Vec<Notice> = named.into_iter().chain(unnamed.into_values()).collect();
    for notice in &mut all {
        notice.crates.sort();
        notice.crates.dedup();
    }
    all.sort_by(|a, b| (&a.licence, &a.crates).cmp(&(&b.licence, &b.crates)));
    all
}

/// The line as a copyright notice, its spaces collapsed, if it is one: it starts with
/// "Copyright", has a year, and is not a licence's template ("Copyright [yyyy] [name of copyright
/// owner]").
fn copyright(line: &str) -> Option<String> {
    let line = line.trim();
    let template = ["yyyy", "name of copyright", "<year>", "copyright holders>"];
    (line.starts_with("Copyright")
        && line.chars().any(|c| c.is_ascii_digit())
        && !template.iter().any(|t| line.contains(t)))
    .then(|| line.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let to = text[from..].find(end)? + from;
    Some(&text[from..to])
}

/// `text` without its HTML tags.
fn strip_tags(text: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in text.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// `text` with the entities Handlebars writes decoded.
fn unescape(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#x3D;", "=")
        .replace("&#x60;", "`")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
