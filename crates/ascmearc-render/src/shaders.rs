//! The renderer's shaders: plain WGSL beside this file, embedded as text and joined here into the
//! modules the pipelines are built from (`pipelines.rs`). There is no import: a module is its parts
//! one after another, so a part names what the parts before it declare.
//!
//! The tests parse and validate every module with naga, the compiler wgpu uses, so a shader
//! that does not compile fails `cargo test` with no GPU.

/// Group 0 ([`FrameParams`](super::bytes::frame)) and `clip_from_pixels`.
const FRAME: &str = include_str!("frame.wgsl");
/// The vertex shader of everything that covers the screen.
const FULLSCREEN: &str = include_str!("fullscreen.wgsl");
/// What the GPU knows about a cell, as the client sends it: its planes and their accessors, with
/// the light flags' binding where every module but bloom's binds them (bloom.wgsl declares its
/// own).
pub(super) const FACTS: &str = concat!(
    include_str!("cell_facts.wgsl"),
    "@group(1) @binding(9) var<storage, read> flag_facts: WordPlane;\n",
);
const BLOOM_FACTS: &str = include_str!("cell_facts.wgsl");
/// The game's light as the client sends it: the table of lights, the lights' modulation, and a
/// light's way to a point.
const LIGHT_TABLE: &str = include_str!("light_table.wgsl");
/// [`SHAPE`]'s `ink_kept` for the shaders that light whole cells and specks (`stands` below 0),
/// which never ask it.
const WHOLE_CELLS: &str =
    "fn ink_kept(c: vec2<i32>, s: vec2<f32>, d: vec2<f32>, a: f32, b: f32) -> f32 {
    return 1.0;
}";
const LIGHTING: &str = include_str!("lighting.wgsl");
/// The compose pass: the lights' modulation and the map's light, made on the GPU.
const COMPOSE_LIGHT: &str = include_str!("compose_light.wgsl");
/// The solid field, made from the map's solid cells.
const SOLID: &str = include_str!("solid.wgsl");
/// The LOS mask, applied by the console, the glow, and bloom's screen pass.
const SIGHT: &str = include_str!("sight.wgsl");
/// How a slot of an atlas is read, its coverage or its distance to the ink.
const ATLAS: &str = include_str!("atlas.wgsl");
/// The air over the map, over the console's cells and the free glyphs alike.
const AIR: &str = include_str!("air.wgsl");
/// Shape light, read by the console and the free glyphs alike.
const SHAPE: &str = include_str!("shape.wgsl");
/// The glyphs' shadows, the sky's and the drop shadows: their profiles, and their quads into a
/// buffer.
const SKY_SHADOW: &str = include_str!("sky_shadow.wgsl");
/// The kept picture, burning away.
const PICTURE: &str = include_str!("picture.wgsl");
/// The map console's burn mask, read by the console.
const BURN: &str = include_str!("burn.wgsl");
/// The animation curves the console and the free glyphs share (`wave`, `pulse`).
const ANIM: &str = include_str!("anim.wgsl");
const NOISE: &str = include_str!("noise.wgsl");
const CONSOLE: &str = include_str!("console.wgsl");
const FREE_GLYPH: &str = include_str!("free_glyph.wgsl");
const GLOW: &str = include_str!("glow.wgsl");
const TINT: &str = include_str!("tint.wgsl");
const BLOOM: &str = include_str!("bloom.wgsl");
const FROST: &str = include_str!("frost.wgsl");
const PARTICLES: &str = include_str!("particles.wgsl");

/// A module's source: its parts in order.
fn join(parts: &[&str]) -> String {
    parts.join("\n")
}

/// The console (the map grid and the UI): `fullscreen` and `fragment`.
pub(super) fn console() -> String {
    #[cfg(test)]
    if FULL_BURN.get() {
        let burn = BURN.replace(
            "const BURN_SKIP: bool = true;",
            "const BURN_SKIP: bool = false;",
        );
        // A renamed or reworded switch would leave the skips on, and the test comparing nothing.
        assert_ne!(burn, BURN, "no `BURN_SKIP` switch in burn.wgsl");
        return join(&[
            FRAME,
            FULLSCREEN,
            FACTS,
            LIGHT_TABLE,
            LIGHTING,
            SIGHT,
            AIR,
            ATLAS,
            SHAPE,
            &burn,
            ANIM,
            NOISE,
            CONSOLE,
        ]);
    }
    join(&[
        FRAME,
        FULLSCREEN,
        FACTS,
        LIGHT_TABLE,
        LIGHTING,
        SIGHT,
        AIR,
        ATLAS,
        SHAPE,
        BURN,
        ANIM,
        NOISE,
        CONSOLE,
    ])
}

#[cfg(test)]
thread_local! {
    /// On in a test of this thread (`burn_tests.rs`): renderers made now draw the burn mask
    /// without its skips (`BURN_SKIP`), for pictures to hold against those with them.
    pub(super) static FULL_BURN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The free glyphs: `vertex` and `fragment`.
pub(super) fn free_glyph() -> String {
    join(&[
        FRAME,
        FACTS,
        LIGHT_TABLE,
        LIGHTING,
        AIR,
        ATLAS,
        SHAPE,
        ANIM,
        FREE_GLYPH,
    ])
}

/// The glyphs' shadows: `fullscreen` and `profile` (the glyphs' profiles), `shadow_vertex` and
/// `shadow_fragment` (the sky's shadows' quads), and `drop_vertex` and `drop_fragment` (the drop
/// shadows').
pub(super) fn sky_shadow() -> String {
    join(&[
        FRAME,
        FULLSCREEN,
        FACTS,
        LIGHT_TABLE,
        WHOLE_CELLS,
        NOISE,
        ATLAS,
        SKY_SHADOW,
    ])
}

/// The compose pass: `fullscreen`, and `modulate` and `compose`.
pub(super) fn compose_light() -> String {
    join(&[
        FRAME,
        FULLSCREEN,
        FACTS,
        LIGHT_TABLE,
        WHOLE_CELLS,
        NOISE,
        COMPOSE_LIGHT,
    ])
}

/// The solid field's pass: `fullscreen` and `field`.
pub(super) fn solid() -> String {
    join(&[FRAME, FULLSCREEN, FACTS, NOISE, SOLID])
}

/// The glow: `vertex`, `halo`, and `glints`.
pub(super) fn glow() -> String {
    join(&[FRAME, FACTS, SIGHT, ATLAS, GLOW])
}

/// The tint: `fullscreen` and `fragment`.
pub(super) fn tint() -> String {
    join(&[FRAME, FULLSCREEN, TINT])
}

/// The kept picture: `fullscreen` and `fragment`.
pub(super) fn picture() -> String {
    join(&[FRAME, FULLSCREEN, NOISE, PICTURE])
}

/// Bloom: `fullscreen`, and `bright`, `blur`, and `composite` (with the LOS mask, whose light
/// flags are its group 2's).
pub(super) fn bloom() -> String {
    join(&[FRAME, FULLSCREEN, BLOOM_FACTS, SIGHT, BLOOM])
}

/// The frost: `fullscreen` and `fragment`.
pub(super) fn frost() -> String {
    join(&[FRAME, FULLSCREEN, FROST])
}

/// The particles: `vertex` and `fragment`.
pub(super) fn particles() -> String {
    join(&[
        FRAME,
        FACTS,
        LIGHT_TABLE,
        WHOLE_CELLS,
        LIGHTING,
        NOISE,
        ATLAS,
        PARTICLES,
    ])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::{bloom::BLOOM_THRESHOLD, bytes, exposure};
    use super::*;
    use ascmearc_engine::{
        BurnParams, ConsoleParams, EmitterRow, FreeGlyphParams, Frost, GRID_ANIMS, GlowParams,
        GlyphLook, GridAnim, KindRow, ParticleDraw, ParticleParams, PictureParams, Tint,
    };
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    use std::collections::BTreeSet;

    fn modules() -> [(&'static str, String); 8] {
        [
            ("console", console()),
            ("free_glyph", free_glyph()),
            ("glow", glow()),
            ("tint", tint()),
            ("bloom", bloom()),
            ("frost", frost()),
            ("particles", particles()),
            ("picture", picture()),
        ]
    }

    /// Parses and validates a module as wgpu will, and gives it back for a look inside.
    pub(crate) fn compile(name: &str, source: &str) -> naga::Module {
        compile_with_info(name, source).0
    }

    /// [`compile`], with what the validator learnt of it (which globals each entry point uses).
    fn compile_with_info(name: &str, source: &str) -> (naga::Module, naga::valid::ModuleInfo) {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        (module, info)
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
                "console" => &[
                    "fullscreen",
                    "dab_vertex",
                    "dab_fragment",
                    "fragment",
                    "sheen_vertex",
                    "sheen_fragment",
                ],
                "tint" | "frost" | "picture" => &["fullscreen", "fragment"],
                "glow" => &["vertex", "halo", "glints"],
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

    #[test]
    fn the_sky_shadows_compile_with_their_entry_points() {
        let module = compile("sky_shadow", &sky_shadow());
        let wanted = [
            "fullscreen",
            "profile",
            "shadow_vertex",
            "shadow_fragment",
            "drop_vertex",
            "drop_fragment",
        ];
        assert_eq!(entry_points(&module), wanted);
    }

    /// Every bind group layout entry is visible to exactly the stages whose entry points read
    /// it (`pipelines.rs`): one too few fails at pipeline creation, one too many costs a binding
    /// a draw on Metal. Group 0 is every module's; group 1 its layer's, which the bloom passes
    /// all share; group 2 bloom's screen pass's LOS mask, or its compute steps' target.
    #[test]
    fn every_layout_entry_is_visible_to_the_stages_that_read_it() {
        use super::super::pipelines::{
            BLOOM_ENTRIES, CONSOLE_ENTRIES, FRAME_ENTRIES, FROST_ENTRIES, GLOW_ENTRIES,
            GLYPHS_ENTRIES, HALO_ENTRIES, PARTICLES_ENTRIES, PICTURE_ENTRIES, SIGHT_ENTRIES,
            TINT_ENTRIES,
        };
        use std::collections::BTreeMap;
        use wgpu::ShaderStages;
        let layers = [
            ("console", CONSOLE_ENTRIES),
            ("free_glyph", GLYPHS_ENTRIES),
            ("glow", GLOW_ENTRIES),
            ("tint", TINT_ENTRIES),
            ("bloom", BLOOM_ENTRIES),
            ("frost", FROST_ENTRIES),
            ("particles", PARTICLES_ENTRIES),
            ("picture", PICTURE_ENTRIES),
        ];
        let visible = |entries: &[wgpu::BindGroupLayoutEntry]| {
            (entries.iter())
                .map(|e| (e.binding, e.visibility))
                .collect::<BTreeMap<_, _>>()
        };
        let mut frame = BTreeMap::new();
        let mut sight: BTreeMap<_, _> = (SIGHT_ENTRIES.iter())
            .map(|e| (e.binding, ShaderStages::NONE))
            .collect();
        let mut halo = BTreeMap::new();
        for (name, source) in modules() {
            let (module, info) = compile_with_info(name, &source);
            // Every binding of the layout, with no stage until one reads it.
            let entries = layers.iter().find(|(n, _)| *n == name).expect("a layout").1;
            let mut layer: BTreeMap<_, _> = (entries.iter())
                .map(|e| (e.binding, ShaderStages::NONE))
                .collect();
            for (i, entry) in module.entry_points.iter().enumerate() {
                let stage = match entry.stage {
                    naga::ShaderStage::Vertex => ShaderStages::VERTEX,
                    naga::ShaderStage::Fragment => ShaderStages::FRAGMENT,
                    naga::ShaderStage::Compute => ShaderStages::COMPUTE,
                    other => panic!("{name}: a {other:?} stage"),
                };
                let uses = info.get_entry_point(i);
                for (handle, global) in module.global_variables.iter() {
                    let Some(at) = &global.binding else { continue };
                    if uses[handle].is_empty() {
                        continue;
                    }
                    let stages = match at.group {
                        0 => frame.entry(at.binding).or_insert(ShaderStages::NONE),
                        1 => (layer.get_mut(&at.binding)).unwrap_or_else(|| {
                            panic!("{name}: binding {} not laid out", at.binding)
                        }),
                        2 if stage == ShaderStages::COMPUTE => {
                            halo.entry(at.binding).or_insert(ShaderStages::NONE)
                        }
                        2 if name == "bloom" => (sight.get_mut(&at.binding)).unwrap_or_else(|| {
                            panic!("sight: binding {} not laid out", at.binding)
                        }),
                        group => panic!("{name}: group {group}"),
                    };
                    *stages |= stage;
                }
            }
            assert_eq!(visible(entries), layer, "{name}: (binding, stages)");
        }
        assert_eq!(visible(FRAME_ENTRIES), frame, "frame: (binding, stages)");
        assert_eq!(visible(SIGHT_ENTRIES), sight, "sight: (binding, stages)");
        assert_eq!(visible(HALO_ENTRIES), halo, "halo: (binding, stages)");
    }

    /// The compose pass's module (`compose_light.wgsl`): its two fragment stages each read
    /// exactly the bindings of their layout, and its parameters and the table of lights are
    /// packed as the shader lays them out.
    #[test]
    fn the_compose_pass_reads_its_layouts_and_its_structs_are_packed_as_laid_out() {
        use super::super::pipelines::{COMPOSE_ENTRIES, MODULATE_ENTRIES};
        use ascmearc_engine::LightParams;
        let source = compose_light();
        let (module, info) = compile_with_info("compose_light", &source);
        assert_eq!(
            entry_points(&module),
            ["fullscreen", "modulate", "compose", "compose_sky"]
        );
        for (i, entries) in [(1, MODULATE_ENTRIES), (2, COMPOSE_ENTRIES)] {
            let uses = info.get_entry_point(i);
            let mut read: Vec<u32> = (module.global_variables.iter())
                .filter(|(handle, _)| !uses[*handle].is_empty())
                .filter_map(|(_, global)| global.binding.as_ref())
                .filter(|at| at.group == 1)
                .map(|at| at.binding)
                .collect();
            read.sort_unstable();
            let laid: Vec<u32> = entries.iter().map(|e| e.binding).collect();
            assert_eq!(read, laid, "{}", module.entry_points[i].name);
        }
        let none = LightParams::default();
        let packed = bytes::compose(&none, [false; 2], 0);
        let (members, span) = layout(&module, "ComposeParams");
        let fields: Vec<_> = (packed.fields.iter())
            .map(|(name, at)| (name.to_string(), *at))
            .collect();
        assert_eq!((fields, packed.len()), (members, span));
        let (members, _) = layout(&module, "LightTable");
        assert_eq!(
            members.last().unwrap(),
            &("lights".to_string(), bytes::LIGHT_TABLE_HEAD)
        );
        let (members, span) = layout(&module, "PointLight");
        assert_eq!((members.len(), span), (5, bytes::LIGHT_ROW));
        let table = bytes::light_table(&none);
        assert_eq!(table.len(), bytes::LIGHT_TABLE_HEAD + bytes::LIGHT_ROW);
    }

    /// The solid field's pass (`solid.wgsl`) reads exactly its layout's bindings, and its
    /// parameters are packed as the shader lays them out.
    #[test]
    fn the_solid_field_pass_reads_its_layout_and_its_params_are_packed_as_laid_out() {
        use super::super::pipelines::SOLID_ENTRIES;
        let source = solid();
        let (module, info) = compile_with_info("solid", &source);
        assert_eq!(entry_points(&module), ["fullscreen", "spread", "field"]);
        let read = |i| -> BTreeSet<u32> {
            let uses = info.get_entry_point(i);
            (module.global_variables.iter())
                .filter(|(handle, _)| !uses[*handle].is_empty())
                .filter_map(|(_, global)| global.binding.as_ref())
                .filter(|at| at.group == 1)
                .map(|at| at.binding)
                .collect()
        };
        let laid: Vec<u32> = SOLID_ENTRIES.iter().map(|e| e.binding).collect();
        // The spread's layout is the field's first two; it reads only the cells of them.
        assert_eq!(read(1), BTreeSet::from([laid[1]]));
        assert_eq!(read(2), laid.into_iter().collect());
        let packed = bytes::solid([0.0; 2], [0; 2]);
        let (members, span) = layout(&module, "SolidParams");
        let fields: Vec<_> = (packed.fields.iter())
            .map(|(name, at)| (name.to_string(), *at))
            .collect();
        assert_eq!((fields, packed.len()), (members, span));
    }

    #[test]
    fn the_solid_constants_are_the_shaders() {
        let texels = super::super::solid::SOLID_TEXELS as f32;
        assert_eq!(shader_const(SOLID, "SOLID_TEXELS"), texels);
        let margin = ascmearc_engine::SOLID_MARGIN as f32;
        assert_eq!(shader_const(FACTS, "SOLID_MARGIN"), margin);
    }

    /// The members of the struct `name` in a module, each its name and offset, and the struct's
    /// size in bytes, as the shader lays it out.
    pub(crate) fn layout(module: &naga::Module, name: &str) -> (Vec<(String, usize)>, usize) {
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
        let [
            console,
            free_glyph,
            glow,
            tint,
            bloom,
            frost,
            particles,
            picture,
        ] = modules().map(|(name, source)| compile(name, &source));
        let none = Tint {
            clip: Default::default(),
            color: [0.0; 4],
            falloff: None,
        };
        let packed = [
            (&console, "FrameParams", bytes::frame([0.0; 2], 0.0)),
            (
                &console,
                "ConsoleParams",
                bytes::console(&ConsoleParams::default()),
            ),
            (&console, "GridAnim", bytes::anim(&GridAnim::default())),
            (&console, "BurnParams", bytes::burn(&BurnParams::default())),
            (
                &free_glyph,
                "FreeGlyphParams",
                bytes::glyphs(&FreeGlyphParams::default(), &Default::default()),
            ),
            (
                &free_glyph,
                "Look",
                bytes::glyph_look(&GlyphLook::default()),
            ),
            (
                &glow,
                "GlowParams",
                bytes::glow(&GlowParams::default(), &Default::default()),
            ),
            (&tint, "TintParams", bytes::tint(&none)),
            (
                &bloom,
                "SightParams",
                bytes::sight(&ConsoleParams::default()),
            ),
            (
                &bloom,
                "BloomParams",
                bytes::bloom([0.0; 2], [0.0; 2], (0.0, 0), [0.0; 2]),
            ),
            (
                &frost,
                "FrostParams",
                bytes::frost(
                    &Frost {
                        clip: Default::default(),
                        sigma: 0.0,
                        tint: [0.0; 4],
                    },
                    [0.0; 2],
                ),
            ),
            (
                &particles,
                "ParticleParams",
                bytes::particles(&ParticleParams::default(), &Default::default()),
            ),
            (
                &particles,
                "Draw",
                bytes::particle_draw(&ParticleDraw::default(), 0, 0),
            ),
            (
                &picture,
                "PictureParams",
                bytes::picture(&PictureParams::default()),
            ),
            (&particles, "Kind", bytes::kind(&KindRow::default())),
            (
                &particles,
                "Emitter",
                bytes::emitter(&EmitterRow::default()),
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

    /// The value of the shader's `const NAME: u32 = VALUE;` (decimal or hex).
    pub(crate) fn shader_uint(src: &str, name: &str) -> u32 {
        let prefix = format!("const {name}: u32 =");
        let line = (src.lines().map(str::trim))
            .find(|l| l.starts_with(&prefix))
            .unwrap_or_else(|| panic!("no `const {name}: u32`"));
        let value = line[prefix.len()..].trim().trim_end_matches(';');
        let value = value.trim_end_matches('u');
        match value.strip_prefix("0x") {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => value.parse(),
        }
        .expect("a number")
    }

    #[test]
    fn the_distance_field_constants_are_the_shaders() {
        assert_eq!(shader_const(ATLAS, "SDF_EDGE"), ascmearc_engine::SDF_EDGE);
        assert_eq!(shader_const(ATLAS, "SDF_RANGE"), ascmearc_engine::SDF_RANGE);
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
            ("EXPOSURE_KNEE", exposure::EXPOSURE_KNEE),
        ] {
            assert_eq!(shader_const(BLOOM, name), value, "{name}");
        }
    }
}
