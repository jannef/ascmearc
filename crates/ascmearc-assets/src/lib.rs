// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The content under `assets/` for the binaries: `build.rs` embeds it here, and ascmearc-simulation
//! takes it as input, [`ContentFiles`], so a data edit rebuilds this crate and the binaries above
//! it, never the core. The game, the CLI, and xtask load the built-in copy with [`files`] (or
//! [`content`]) and a content directory (`--content-dir`) with [`from_dir`]; the desktop's mods
//! are laid over either ([`mods`]).

use ascmearc_simulation::content::{Content, ContentError, ContentFiles};
use std::path::Path;

/// Built for the web too (the Mods screen's types compile there), but never called there.
pub mod mods;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/builtin_assets.rs"));
}

/// The music packed by the build script (`packed_music.rs`).
#[cfg(feature = "packed-music")]
mod packed {
    include!(concat!(env!("OUT_DIR"), "/packed_music.rs"));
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

/// The files of the networks that sing and play the music, by their names, for
/// `ascmearc_sfx::files::Sounds::cast` (`data/sounds/artists.toml`).
pub const NETWORKS: &[(&str, &[u8])] = &[
    (
        "singers_voice.net",
        include_bytes!("../../../assets/music/networks/singers_voice.net"),
    ),
    (
        "singers_performer.net",
        include_bytes!("../../../assets/music/networks/singers_performer.net"),
    ),
    (
        "singers_mouth.net",
        include_bytes!("../../../assets/music/networks/singers_mouth.net"),
    ),
    (
        "singers_lengths.net",
        include_bytes!("../../../assets/music/networks/singers_lengths.net"),
    ),
    (
        "singers_moves.net",
        include_bytes!("../../../assets/music/networks/singers_moves.net"),
    ),
    (
        "violins_voice.net",
        include_bytes!("../../../assets/music/networks/violins_voice.net"),
    ),
    (
        "violins_performer.net",
        include_bytes!("../../../assets/music/networks/violins_performer.net"),
    ),
    (
        "low_strings_voice.net",
        include_bytes!("../../../assets/music/networks/low_strings_voice.net"),
    ),
    (
        "basses_voice.net",
        include_bytes!("../../../assets/music/networks/basses_voice.net"),
    ),
    (
        "clarinet_voice.net",
        include_bytes!("../../../assets/music/networks/clarinet_voice.net"),
    ),
    (
        "bass_clarinet_voice.net",
        include_bytes!("../../../assets/music/networks/bass_clarinet_voice.net"),
    ),
    (
        "flute_voice.net",
        include_bytes!("../../../assets/music/networks/flute_voice.net"),
    ),
    (
        "oboe_voice.net",
        include_bytes!("../../../assets/music/networks/oboe_voice.net"),
    ),
    (
        "bassoon_voice.net",
        include_bytes!("../../../assets/music/networks/bassoon_voice.net"),
    ),
    (
        "horn_voice.net",
        include_bytes!("../../../assets/music/networks/horn_voice.net"),
    ),
    (
        "horn_performer.net",
        include_bytes!("../../../assets/music/networks/horn_performer.net"),
    ),
    (
        "brass_performer.net",
        include_bytes!("../../../assets/music/networks/brass_performer.net"),
    ),
    (
        "trumpet_voice.net",
        include_bytes!("../../../assets/music/networks/trumpet_voice.net"),
    ),
    (
        "trombone_voice.net",
        include_bytes!("../../../assets/music/networks/trombone_voice.net"),
    ),
    (
        "tuba_voice.net",
        include_bytes!("../../../assets/music/networks/tuba_voice.net"),
    ),
    (
        "trumpet_performer.net",
        include_bytes!("../../../assets/music/networks/trumpet_performer.net"),
    ),
    (
        "winds_performer.net",
        include_bytes!("../../../assets/music/networks/winds_performer.net"),
    ),
];

/// The content compiled into the binary from `assets/`, its texts borrowed from the binary.
pub fn files() -> ContentFiles {
    let mut files = ContentFiles::default();
    for (path, text) in embedded::FILES {
        files.insert_static(path, text);
    }
    files
}

/// The embedded music, packed at build time, for `ascmearc_sfx::files::music::Pieces::load`.
#[cfg(feature = "packed-music")]
pub use packed::packed_music;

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

    /// Each of [`NETWORKS`] is the file of its name, and no file is missing.
    #[test]
    fn the_networks_are_the_folder() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/music/networks");
        for (name, bytes) in NETWORKS {
            assert!(
                std::fs::read(folder.join(name)).expect("reads") == *bytes,
                "{name}"
            );
        }
        let files = std::fs::read_dir(folder).expect("the folder").count();
        assert_eq!(files, NETWORKS.len());
    }

    #[test]
    fn the_built_in_content_loads() {
        content().expect("the built-in content loads");
    }

    /// The pieces packed at build time are what the load packs from the same files, each with
    /// the hash of those files' texts (so the load takes it).
    #[cfg(feature = "packed-music")]
    #[test]
    fn the_music_packed_at_build_time_is_the_loads() {
        let files = files();
        let sounds = ascmearc_sfx::files::Sounds::load(files.table("sounds")).expect("they load");
        let music = files.under("music/");
        let at_load = ascmearc_sfx::files::music::prepack(music, &sounds).expect("packs");
        assert!(!at_load.is_empty());
        assert_eq!(packed_music(), at_load);
    }
}
