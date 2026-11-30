//! The renderer's shaders: plain WGSL beside this file, embedded as text and joined here into
//! the five modules the pipelines are built from (`pipelines.rs`). There is no import: a module
//! is its parts one after another, so a part names what the parts before it declare.
//!
//! `console`, `lighting`, `free_glyph`, `glow`, and `tint` are ported from the Bevy host's WESL
//! (`crates/ascmearc/src/host/`): the same uniforms and the same fragment code, word for word,
//! with Bevy's imports gone, the material's bind group written as group 1, and our own vertex
//! shaders. Until the Bevy host is deleted the two must stay alike, and a test here reads both.
//!
//! The tests parse and validate every module with naga, the compiler wgpu uses, so a shader
//! that does not compile fails `cargo test` with no GPU.

/// Group 0 ([`FrameParams`](super::bytes::frame)) and `clip_from_pixels`.
const FRAME: &str = include_str!("frame.wgsl");
/// The vertex shader of everything that covers the screen.
const FULLSCREEN: &str = include_str!("fullscreen.wgsl");
const LIGHTING: &str = include_str!("lighting.wgsl");
const CONSOLE: &str = include_str!("console.wgsl");
const FREE_GLYPH: &str = include_str!("free_glyph.wgsl");
const GLOW: &str = include_str!("glow.wgsl");
const TINT: &str = include_str!("tint.wgsl");
const BLOOM: &str = include_str!("bloom.wgsl");

/// A module's source: its parts in order.
fn join(parts: &[&str]) -> String {
    parts.join("\n")
}

/// The console (the map grid and the UI): `fullscreen` and `fragment`.
pub(super) fn console() -> String {
    join(&[FRAME, FULLSCREEN, LIGHTING, CONSOLE])
}

/// The free glyphs: `vertex` and `fragment`.
pub(super) fn free_glyph() -> String {
    join(&[FRAME, FREE_GLYPH])
}

/// The glow: `vertex` and `fragment`.
pub(super) fn glow() -> String {
    join(&[FRAME, GLOW])
}

/// The tint: `fullscreen` and `fragment`.
pub(super) fn tint() -> String {
    join(&[FRAME, FULLSCREEN, TINT])
}

/// Bloom: `fullscreen`, and `bright`, `blur`, and `composite`.
pub(super) fn bloom() -> String {
    join(&[FRAME, FULLSCREEN, BLOOM])
}

#[cfg(test)]
mod tests {
    use super::super::{bloom::BLOOM_THRESHOLD, bytes, exposure};
    use super::*;
    use crate::frontend::{ConsoleParams, FreeGlyphParams, GRID_ANIMS, GlowParams, GridAnim, Tint};
    use naga::valid::{Capabilities, ValidationFlags, Validator};

    fn modules() -> [(&'static str, String); 5] {
        [
            ("console", console()),
            ("free_glyph", free_glyph()),
            ("glow", glow()),
            ("tint", tint()),
            ("bloom", bloom()),
        ]
    }

    /// Parses and validates a module as wgpu will, and gives it back for a look inside.
    fn compile(name: &str, source: &str) -> naga::Module {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        module
    }

    /// The entry points of a module, by name.
    fn entry_points(module: &naga::Module) -> Vec<&str> {
        (module.entry_points.iter())
            .map(|e| e.name.as_str())
            .collect()
    }

    #[test]
    fn every_shader_compiles_and_has_its_entry_points() {
        for (name, source) in modules() {
            let module = compile(name, &source);
            let wanted: &[&str] = match name {
                "console" | "tint" => &["fullscreen", "fragment"],
                "bloom" => &[
                    "fullscreen",
                    "bright",
                    "blur",
                    "reduce",
                    "adapt",
                    "composite",
                    "present",
                ],
                _ => &["vertex", "fragment"],
            };
            assert_eq!(entry_points(&module), wanted, "{name}");
        }
    }

    /// The members of the struct `name` in a module, each its name and offset, and the struct's
    /// size in bytes, as the shader lays it out.
    fn layout(module: &naga::Module, name: &str) -> (Vec<(String, usize)>, usize) {
        let (_, ty) = (module.types.iter())
            .find(|(_, ty)| ty.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("no struct `{name}`"));
        match &ty.inner {
            naga::TypeInner::Struct { members, span } => (
                (members.iter())
                    .map(|m| (m.name.clone().unwrap_or_default(), m.offset as usize))
                    .collect(),
                *span as usize,
            ),
            _ => panic!("`{name}` is not a struct"),
        }
    }

    /// The uniforms are packed by hand (`bytes.rs`): field by field, each has the name and the
    /// offset of the shader struct's member, and the whole is as long as the struct, so a field
    /// added, dropped, or moved on one side alone fails here.
    #[test]
    fn the_uniforms_are_laid_out_as_their_structs() {
        let [console, free_glyph, glow, tint, bloom] =
            modules().map(|(name, source)| compile(name, &source));
        let none = Tint {
            clip: Default::default(),
            color: [0.0; 4],
        };
        let packed = [
            (&console, "FrameParams", bytes::frame([0.0; 2], 0.0)),
            (
                &console,
                "ConsoleParams",
                bytes::console(&ConsoleParams::default()),
            ),
            (&console, "GridAnim", bytes::anim(&GridAnim::default())),
            (
                &free_glyph,
                "FreeGlyphParams",
                bytes::glyphs(&FreeGlyphParams::default()),
            ),
            (&glow, "GlowParams", bytes::glow(&GlowParams::default(), 0)),
            (&tint, "TintParams", bytes::tint(&none)),
            (
                &bloom,
                "BloomParams",
                bytes::bloom([0.0; 2], [0.0; 2], 0.0, 0, [0.0; 2], [0.0; 2]),
            ),
        ];
        for (module, name, packed) in packed {
            let (members, span) = layout(module, name);
            let fields: Vec<(String, usize)> = (packed.fields.iter())
                .map(|&(field, offset)| (field.to_string(), offset))
                .collect();
            assert_eq!(fields, members, "{name}: the fields");
            assert_eq!(packed.len(), span, "{name}: the size");
        }
        let table = bytes::anims(&[GridAnim::default(); GRID_ANIMS]);
        assert_eq!(table.len(), layout(&console, "GridAnimTable").1);
    }

    /// The value of `const NAME: T = VALUE;` in a shader's source.
    fn shader_const(src: &str, name: &str) -> f32 {
        let prefix = format!("const {name}:");
        let line = (src.lines().map(str::trim))
            .find(|l| l.starts_with(&prefix))
            .unwrap_or_else(|| panic!("no `const {name}`"));
        let value = line.split('=').nth(1).expect("a value");
        value
            .trim()
            .trim_end_matches(';')
            .parse()
            .expect("a number")
    }

    #[test]
    fn the_bloom_threshold_is_the_shaders() {
        assert_eq!(shader_const(BLOOM, "THRESHOLD"), BLOOM_THRESHOLD);
    }

    #[test]
    fn the_exposure_constants_are_the_shaders() {
        for (name, value) in [
            ("EXPOSURE_FLOOR", exposure::EXPOSURE_FLOOR),
            ("EXPOSURE_STRENGTH", exposure::EXPOSURE_STRENGTH),
            ("EXPOSURE_MIN", exposure::EXPOSURE_MIN),
            ("EXPOSURE_SNAP", exposure::EXPOSURE_SNAP),
        ] {
            assert_eq!(shader_const(BLOOM, name), value, "{name}");
        }
    }

    /// The top-level `const` lines, and the `fn` and `struct` items whole (from their first line
    /// to the closing brace in the first column), of a shader's source.
    fn items(src: &str) -> Vec<String> {
        let mut items = Vec::new();
        let mut open: Option<String> = None;
        for line in src.lines() {
            if let Some(item) = open.as_mut() {
                item.push('\n');
                item.push_str(line);
                if line.starts_with('}') {
                    items.extend(open.take());
                }
            } else if line.starts_with("const ") {
                items.push(line.to_string());
            } else if line.starts_with("fn ") || line.starts_with("struct ") {
                open = Some(line.to_string());
            }
        }
        items
    }

    /// The ports stay alike: every constant, function, and struct of the Bevy host's WESL is in
    /// its WGSL word for word, but for the vertex shader and its input, which are our own. (The
    /// constants the shaders share with the client's Rust are checked there against both.)
    #[test]
    fn the_ports_have_what_the_bevy_hosts_shaders_have() {
        let host = |file: &str| {
            let path = format!(
                "{}/../ascmearc/src/host/{file}.wesl",
                env!("CARGO_MANIFEST_DIR")
            );
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
        };
        for (file, port) in [
            ("console", CONSOLE),
            ("lighting", LIGHTING),
            ("free_glyph", FREE_GLYPH),
            ("glow", GLOW),
            ("tint", TINT),
        ] {
            let ours = items(port);
            let theirs = items(&host(file));
            assert!(theirs.len() > 1, "{file}: nothing read");
            for item in theirs {
                let head = item.lines().next().unwrap_or_default();
                if head.starts_with("fn vertex(") || head.starts_with("struct Vertex {") {
                    continue;
                }
                assert!(ours.contains(&item), "{file}.wgsl differs at `{head}`");
            }
        }
    }

    #[test]
    fn items_are_read_whole() {
        let src = "const A: f32 = 1.0;\n// note\nfn f() {\n    if x {\n    }\n}\nstruct S {\n}\n";
        assert_eq!(
            items(src),
            [
                "const A: f32 = 1.0;",
                "fn f() {\n    if x {\n    }\n}",
                "struct S {\n}"
            ]
        );
    }
}
