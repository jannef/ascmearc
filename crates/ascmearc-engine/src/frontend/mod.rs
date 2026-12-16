//! The seam between the client and whatever hosts it: what a host hands the client each frame
//! ([`InputEvent`]) and what the client hands back ([`Frame`]). `docs/dev/client.md` has the
//! whole picture and the plan (#2227).
//!
//! **Nothing here may name anything but `std` and the module itself**: no
//! `ascmearc-core`, no other crate, nothing else of this crate (the test below reads the sources
//! and lets every path start at `std`, `core`, `self`, `super` inside the module, its
//! submodules, or its own macros, and nowhere else). The rule is the module's, not the crate's:
//! the engine's own code beside it may use winit and wgpu, the seam may not. The engine's host names these types and nothing else of the
//! client's; the client names them as `crate::frontend`, a re-export of this module.

pub mod audio;
pub mod frame;
pub mod input;
pub mod layers;
pub mod particles;
pub mod quads;

pub use audio::{
    Audio, AudioParams, BUS_ALERTS, BUS_AMBIENCE, BUS_COMBAT, BUS_INTERFACE, BUS_MAGIC, BUS_MUSIC,
    BUS_WORLD, BUSES, Buffer, BufferMaker, Mark, MixParams, Play, RenderAhead, SoundSet, Speakers,
    Step, Stream, StreamCommand, StreamMaker,
};
pub use frame::{
    CaptureRequest, Falloff, Frame, Frost, MAX_RINGS, Multisampling, Post, Rect, Ring, Sway, Tint,
    Warp,
};
pub use input::{ButtonState, FILL_PROBE, GpuInfo, GpuKind, InputEvent, Key, KeyCode, KeyInput};
pub use layers::{
    Atlas, BURN_LOOKS, BURN_TINTS, Bitmap, Burn, BurnField, BurnLook, BurnMode, BurnParams, Cells,
    CloudShadows, Console, ConsoleParams, CreatureShadows, FIELD_LIGHT_SCALE, Flicker, GRID_ANIMS,
    GridAnim, GridAnims, Light, LightCells, LightEase, LightMode, LightParams, MAP_SPAN_MOST,
    MAX_LIGHTS, MapTexel, PointLight, SDF_EDGE, SDF_RANGE, SOLID_MARGIN, SkyShadow, Solid,
    TILTED_ALPHA, creature_byte, field_light_bytes,
};
pub use particles::{CellMask, EmitterRow, KindRow, ParticleDraw, ParticleParams, Particles};
pub use quads::{
    CURVE_PULSE, CURVE_STILL, CURVE_WAVE, FreeGlyphParams, FreeGlyphs, GLYPH_BREATH, GLYPH_CRISP,
    GLYPH_CYCLE, GLYPH_GLOW, GLYPH_LIGHT, GLYPH_LIT, GLYPH_LOOKS, GLYPH_MORPH, GLYPH_SHAPED,
    GLYPH_SHIMMER, GLYPH_SKY, GLYPH_SWAY, Glow, GlowAtlas, GlowParams, GlowVertex, GlyphInstance,
    GlyphLook, NO_GLYPH,
};

#[cfg(test)]
mod tests {
    /// The seam's sources, each with what its paths may start at: `std` and `core`, the file
    /// itself, and the rest of the module (from `mod.rs` its submodules; from a submodule
    /// `super`, which is `mod.rs`).
    const SOURCES: [(&str, &str, &[&str]); 7] = [
        (
            "mod.rs",
            include_str!("mod.rs"),
            &[
                "std",
                "core",
                "self",
                "Self",
                "audio",
                "frame",
                "input",
                "layers",
                "particles",
                "quads",
            ],
        ),
        (
            "audio.rs",
            include_str!("audio.rs"),
            &["std", "core", "self", "Self", "super"],
        ),
        (
            "frame.rs",
            include_str!("frame.rs"),
            &["std", "core", "self", "Self", "super"],
        ),
        (
            "input.rs",
            include_str!("input.rs"),
            &["std", "core", "self", "Self", "super"],
        ),
        (
            "layers.rs",
            include_str!("layers.rs"),
            &["std", "core", "self", "Self", "super"],
        ),
        (
            "particles.rs",
            include_str!("particles.rs"),
            // And the prelude's names its arithmetic uses.
            &[
                "std", "core", "self", "Self", "super", "Vec", "f32", "u32", "u64",
            ],
        ),
        (
            "quads.rs",
            include_str!("quads.rs"),
            &["std", "core", "self", "Self", "super"],
        ),
    ];

    /// The first segment of every path in a line of code: of a `use`, and of each path
    /// qualified inline (`a::b::c` gives `a`; a leading `::` gives `""`, which no list has).
    fn path_roots(line: &str) -> Vec<&str> {
        let mut roots = Vec::new();
        let after_use = ["use ", "pub use ", "pub(crate) use ", "pub(super) use "]
            .iter()
            .find_map(|prefix| line.strip_prefix(prefix));
        if let Some(path) = after_use {
            let path = path.trim_start_matches('{');
            let end = path
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(path.len());
            roots.push(&path[..end]);
        }
        if line.starts_with("extern crate") {
            roots.push("extern crate");
        }
        let bytes = line.as_bytes();
        let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        for (at, _) in line.match_indices("::") {
            let start = (0..at)
                .rev()
                .find(|&i| !is_ident(bytes[i]))
                .map_or(0, |i| i + 1);
            match start.checked_sub(1).map(|i| bytes[i]) {
                // Mid-path (`a::b::`), or a qualified self type (`<T as U>::`).
                Some(b':' | b'>') => {}
                // A macro's `$crate`.
                Some(b'$') => roots.push("$crate"),
                _ => roots.push(&line[start..at]),
            }
        }
        roots
    }

    /// An allow list, so a dependency of any name fails here, not only the ones foreseen.
    #[test]
    fn the_seam_names_nothing_but_std_and_itself() {
        for (file, source, allowed) in SOURCES {
            // This test's own words are in a test module, which is not checked.
            let code = source.split("#[cfg(test)]").next().unwrap();
            // A file's own macros, which it may export (`pub use key_codes;`).
            let macros: Vec<&str> = code
                .lines()
                .filter_map(|line| line.trim().strip_prefix("macro_rules! "))
                .map(|rest| rest.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_'))
                .collect();
            for line in code.lines().map(str::trim) {
                let line = line.split("//").next().unwrap();
                for root in path_roots(line) {
                    assert!(
                        allowed.contains(&root) || macros.contains(&root),
                        "frontend/{file} names `{root}`: {line}"
                    );
                }
                assert!(
                    !line.contains("super::super"),
                    "frontend/{file} leaves the module: {line}"
                );
            }
        }
    }

    /// A new seam file (or folder) fails here until it joins `SOURCES`, so none escapes the check.
    #[test]
    fn the_check_reads_every_file_of_the_seam() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/frontend");
        let mut on_disk: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        on_disk.sort();
        let mut checked: Vec<&str> = SOURCES.iter().map(|(file, ..)| *file).collect();
        checked.sort();
        assert_eq!(on_disk, checked);
    }

    #[test]
    fn the_check_sees_every_root() {
        for (line, roots) in [
            ("use std::path::PathBuf;", vec!["std", "std"]),
            ("pub use frame::{Frame, Post};", vec!["frame", "frame"]),
            ("use smol_str::SmolStr;", vec!["smol_str", "smol_str"]),
            ("use wgpu;", vec!["wgpu"]),
            ("let v = glam::Vec2::ZERO;", vec!["glam"]),
            ("x: ::winit::Key,", vec![""]),
            ("$crate::Key", vec!["$crate"]),
            ("<T as Tr>::f(crate::a::b)", vec!["crate"]),
        ] {
            assert_eq!(path_roots(line), roots, "{line}");
        }
    }

    /// docs/design/music.md §11.1: the streams' commands are plain data, so a frame keeps its
    /// derives, and two loads are equal when their bytes are.
    #[test]
    fn a_frame_with_stream_commands_keeps_its_derives() {
        fn derives<T: Clone + std::fmt::Debug + Default + PartialEq + Send + 'static>() {}
        derives::<super::Frame>();
        let load = |bytes: Vec<u8>| super::StreamCommand::Load {
            piece: 1,
            kind: 2,
            bytes: bytes.into(),
        };
        let mut frame = super::Frame::default();
        frame.audio.streams = vec![
            load(vec![1, 2, 3]),
            super::StreamCommand::Play {
                slot: 0,
                piece: 1,
                bus: super::BUS_MUSIC,
                gain: 1.0,
                fade: 0.0,
                at: None,
            },
        ];
        let copy = frame.clone();
        assert_eq!(copy, frame);
        frame.audio.streams[0] = load(vec![1, 2, 4]);
        assert_ne!(copy, frame);
    }
}
