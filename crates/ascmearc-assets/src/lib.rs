// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The content under `assets/` for the binaries (#1587): `build.rs` embeds it here, and
//! ascmearc-core takes it as input, [`ContentFiles`], so a data edit rebuilds this crate and the
//! binaries above it, never the core. The game, the CLI, and xtask load the built-in copy with
//! [`files`] (or [`content`]) and a content directory (`--content-dir`) with [`from_dir`]; the
//! desktop's mods are laid over either ([`mods`], #1731).

use ascmearc_core::content::{Content, ContentError, ContentFiles};
use std::path::Path;

/// Built for the web too (the Mods screen's types compile there), but never called there.
pub mod mods;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/builtin_assets.rs"));
}

/// Whether this build holds the test world, `campaigns/showcase/` (the `showcase` feature: never
/// in a release; docs/dev/campaign.md).
pub const SHOWCASE: bool = cfg!(feature = "showcase");

/// The game's font, JuliaMono Medium, whole (3.3 MB).
pub const FULL_FONT: &[u8] = include_bytes!("../../../assets/fonts/JuliaMono-Medium.ttf");

/// The font's license, the SIL Open Font License 1.1 with JuliaMono's copyright notice: the
/// Credits screen shows it, as the license asks of a program that carries the font.
pub const FONT_LICENSE: &str = include_str!("../../../assets/fonts/JuliaMono-OFL.txt");

/// The font the game draws with: with the `font-subset` feature (the web build) the build
/// script's subset of [`FULL_FONT`], holding the characters the sources and assets use and a
/// safety set (about 200 kB; docs/dev/rendering.md, "The font"); else [`FULL_FONT`].
#[cfg(feature = "font-subset")]
pub const FONT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/font-subset.ttf"));
#[cfg(not(feature = "font-subset"))]
pub const FONT: &[u8] = FULL_FONT;

/// The content compiled into the binary from `assets/`, its texts borrowed from the binary.
pub fn files() -> ContentFiles {
    let mut files = ContentFiles::default();
    for (path, text) in embedded::FILES {
        files.insert_static(path, text);
    }
    files
}

/// Loads the built-in content.
pub fn content() -> Result<Content, ContentError> {
    Content::load(&files())
}

/// Reads the content under `root` (`--content-dir`): the same set, under the same paths, as
/// [`files`] embeds from `assets/`, the test world left out without the `showcase` feature (so
/// `--content-dir assets` on a release build has none either).
pub fn from_dir(root: &Path) -> std::io::Result<ContentFiles> {
    ContentFiles::from_dir(root, SHOWCASE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The embedded set is exactly what is on disk under `assets/` (with the `showcase` feature
    /// or without): the same paths, each with the same text.
    #[test]
    fn the_embedded_copy_is_the_assets_directory() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let on_disk = from_dir(&assets).expect("read assets/");
        let embedded: Vec<&str> = embedded::FILES.iter().map(|(p, _)| *p).collect();
        assert_eq!(on_disk.paths().collect::<Vec<_>>(), embedded);
        for (path, text) in embedded::FILES {
            let disk = std::fs::read_to_string(assets.join(path)).expect("read");
            assert_eq!(disk, *text, "{path}");
        }
    }

    #[test]
    fn the_built_in_content_loads() {
        content().expect("the built-in content loads");
    }
}
