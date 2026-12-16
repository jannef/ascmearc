//! The frame's values as the bytes the GPU takes: the uniforms laid out as WGSL lays out their
//! structs (a test in `shaders.rs` holds each field's offset and each size against the
//! shader's own), and the free glyphs' instances and the glow's vertices field after field, as
//! their vertex buffer layouts name them (`pipelines.rs`; a test here holds the free glyphs'
//! against theirs). Written by hand: the seam's types are plain `std`, and the crate
//! has no `unsafe` but the Dock icon's one AppKit call (`host/dock.rs`), so nothing is cast.

use ascmearc_engine::{
    BURN_LOOKS, BurnLook, BurnMode, BurnParams, ConsoleParams, EmitterRow, Falloff,
    FreeGlyphParams, Frost, GlowParams, GlowVertex, GlyphInstance, GlyphLook, GridAnim, GridAnims,
    KindRow, LightMode, LightParams, MAX_LIGHTS, MAX_RINGS, ParticleDraw, ParticleParams,
    TITLE_CLOUDS, TITLE_FLASHES, Tint, TitleWash, Warp,
};

/// Bytes laid out by WGSL's rules: a scalar is aligned to 4 bytes, a vector of two to 8, of
/// four to 16, and a struct to its widest member. Each field is named as in the shader and its
/// offset kept, so a test can hold them against the shader's struct (`shaders.rs`).
#[derive(Default)]
struct Block {
    bytes: Vec<u8>,
    fields: Vec<(&'static str, usize)>,
}

impl Block {
    fn pad(&mut self, align: usize) {
        self.bytes
            .resize(self.bytes.len().next_multiple_of(align), 0);
    }

    /// One field: its words, aligned to `align`.
    fn field(
        mut self,
        name: &'static str,
        align: usize,
        words: impl IntoIterator<Item = [u8; 4]>,
    ) -> Self {
        self.pad(align);
        self.fields.push((name, self.bytes.len()));
        self.bytes.extend(words.into_iter().flatten());
        self
    }

    fn f32(self, name: &'static str, v: f32) -> Self {
        self.field(name, 4, [v.to_ne_bytes()])
    }

    fn u32(self, name: &'static str, v: u32) -> Self {
        self.field(name, 4, [v.to_ne_bytes()])
    }

    fn vec2(self, name: &'static str, v: [f32; 2]) -> Self {
        self.field(name, 8, v.map(f32::to_ne_bytes))
    }

    fn uvec2(self, name: &'static str, v: [u32; 2]) -> Self {
        self.field(name, 8, v.map(u32::to_ne_bytes))
    }

    fn ivec2(self, name: &'static str, v: [i32; 2]) -> Self {
        self.uvec2(name, v.map(i32::cast_unsigned))
    }

    fn vec4(self, name: &'static str, v: [f32; 4]) -> Self {
        self.field(name, 16, v.map(f32::to_ne_bytes))
    }

    /// An array of `vec4`s, one field.
    fn vec4s<const N: usize>(self, name: &'static str, v: [[f32; 4]; N]) -> Self {
        self.field(name, 16, v.into_iter().flatten().map(f32::to_ne_bytes))
    }

    fn uvec4(self, name: &'static str, v: [u32; 4]) -> Self {
        self.field(name, 16, v.map(u32::to_ne_bytes))
    }

    /// The struct, padded to its alignment.
    fn end(mut self, align: usize) -> Packed {
        self.pad(align);
        Packed {
            bytes: self.bytes,
            fields: self.fields,
        }
    }
}

/// A uniform struct's bytes, and each of its fields: its name and where it starts.
pub(super) struct Packed {
    bytes: Vec<u8>,
    #[cfg_attr(not(test), expect(dead_code, reason = "read by the layout test"))]
    pub(super) fields: Vec<(&'static str, usize)>,
}

impl std::ops::Deref for Packed {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

/// `FrameParams` in `frame.wgsl`.
pub(super) fn frame(screen: [f32; 2], time: f32) -> Packed {
    Block::default()
        .vec2("screen", screen)
        .f32("time", time)
        .end(8)
}

/// `ConsoleParams` in `console.wgsl`.
pub(super) fn console(p: &ConsoleParams) -> Packed {
    Block::default()
        .vec2("origin", p.origin)
        .vec2("cell_size", p.cell_size)
        .vec2("clip_min", p.clip_min)
        .vec2("clip_max", p.clip_max)
        .uvec2("grid_size", p.grid_size)
        .u32("atlas_columns", p.atlas_columns)
        .u32("supersample", p.supersample)
        .f32("time", p.time)
        .f32("glow_gain", p.glow_gain)
        .f32("haze_px", p.haze_px)
        .ivec2("level_origin", p.level_origin)
        .f32("dim", p.dim)
        .f32("blur_px", p.blur_px)
        .f32("shape_lean", p.shape_lean)
        .f32("shape_tilt", p.shape_tilt)
        .f32("shape_face_band", p.shape_face_band)
        .f32("shape_face_fall", p.shape_face_fall)
        .vec2("sdf_cell", p.sdf_cell)
        .f32("sdf_scale", p.sdf_scale)
        .f32("occlusion", p.occlusion)
        .f32("air_dim", p.air_dim)
        .f32("air_glow", p.air_glow)
        .f32("drop", p.drop)
        .vec4("air_color", rgb(p.air_color))
        .vec4("snow_color", rgb(p.snow_color))
        .vec4("snow_shade", rgb(p.snow_shade))
        .end(16)
}

/// `SolidParams` in `solid.wgsl`.
pub(super) fn solid(cell_size: [f32; 2], level_origin: [i32; 2]) -> Packed {
    (Block::default().vec2("cell_size", cell_size))
        .ivec2("level_origin", level_origin)
        .end(8)
}

/// `BurnParams` in `burn.wgsl`.
pub(super) fn burn(p: &BurnParams) -> Packed {
    Block::default()
        .vec2("origin", p.origin)
        .vec2("texel", p.texel)
        .f32("time", p.time)
        .f32("fray", p.fray)
        .f32("grain", p.grain)
        .u32("on", u32::from(p.on))
        .f32("scorch", p.scorch)
        .f32("flame", p.flame)
        .f32("cooling", p.cooling)
        .f32("ash", p.ash)
        .u32("tint_count", p.tint_count)
        .f32("embers", p.embers)
        .vec4("heat", rgb(p.heat))
        .vec4("charcoal", rgb(p.charcoal))
        .vec4("glow", rgb(p.glow))
        .vec4s("tints", p.tints.map(rgb))
        .u32("mode", matches!(p.mode, BurnMode::Map).into())
        .f32("settle", p.settle)
        .f32("flare", p.flare)
        .f32("warmth", p.warmth)
        .ivec2("level", p.level)
        .f32("edge", p.edge)
        .f32("body", p.body)
        .f32("apart", p.apart)
        .vec4s("looks", burn_looks(&p.looks))
        .end(16)
}

/// The map mode's looks as five `vec4`s each: the light char and the soot, the heavy char,
/// the paint and the glow, the hot colour, the flame.
fn burn_looks(looks: &[BurnLook; BURN_LOOKS]) -> [[f32; 4]; BURN_LOOKS * 5] {
    let mut out = [[0.0; 4]; BURN_LOOKS * 5];
    for (to, l) in out.as_chunks_mut::<5>().0.iter_mut().zip(looks) {
        let with = |[r, g, b]: [f32; 3], w: f32| [r, g, b, w];
        *to = [
            with(l.char_light, l.soot),
            with(l.char_heavy, 0.0),
            with(l.paint, l.glow),
            with(l.hot, 0.0),
            with(l.flame, 0.0),
        ];
    }
    out
}

/// A colour as a `vec4` (the last word unused).
fn rgb([r, g, b]: [f32; 3]) -> [f32; 4] {
    [r, g, b, 0.0]
}

/// Bytes of `LightTable`'s head in `light_table.wgsl`, and of one of its lights.
pub(super) const LIGHT_TABLE_HEAD: usize = 32;
pub(super) const LIGHT_ROW: usize = 80;

/// `LightTable` in `light_table.wgsl`: its head and the lights given (at most [`MAX_LIGHTS`]),
/// or one light of zeros when there are none (a buffer's array must have an element).
pub(super) fn light_table(params: &LightParams) -> Vec<u8> {
    let lights = &params.lights[..params.lights.len().min(MAX_LIGHTS)];
    let shadows = params.shadows.unwrap_or_default();
    let head = Block::default()
        .u32("count", lights.len() as u32)
        .u32("reached", params.reached.min(lights.len() as u32))
        .u32("casters", u32::from(params.shadows.is_some()))
        .vec4("shadow", [shadows.keep, shadows.reach, 0.0, 0.0])
        .end(16);
    let mut bytes = head.bytes;
    for l in lights {
        let f = &l.flicker;
        let kind = u32::from(l.soft) | (u32::from(l.bright) << 1);
        let floats = [
            [l.at[0], l.at[1], l.reach2, l.fade],
            [l.rgb[0], l.rgb[1], l.rgb[2], 0.0],
            [f.amount, f.speed, f.degrees, f.hue_speed],
            [f.dip_depth, f.dip_every, f.dip_length, 0.0],
        ];
        bytes.extend(floats.as_flattened().iter().flat_map(|v| v.to_ne_bytes()));
        bytes.extend([l.key, kind, 0, 0].iter().flat_map(|v| v.to_ne_bytes()));
    }
    bytes.resize(bytes.len().max(LIGHT_TABLE_HEAD + LIGHT_ROW), 0);
    bytes
}

/// Where `ComposeParams`'s `time` lies: the renderer writes the frame's there when it makes
/// the light (`compose.rs`), so that a frame that makes none writes nothing.
pub(super) const COMPOSE_TIME: usize = 28;

/// `ComposeParams` in `compose_light.wgsl` at time 0, with which of the light's layers there are (`sky`,
/// `ease`).
pub(super) fn compose(params: &LightParams, [sky, ease]: [bool; 2]) -> Packed {
    let clouds = params.clouds.filter(|_| sky);
    let ease = params.ease.filter(|_| ease);
    let dynamic = params.mode == LightMode::Dynamic;
    let switches = [
        params.flicker,
        dynamic,
        sky,
        ease.is_some(),
        clouds.is_some(),
        clouds.is_some_and(|c| c.moves),
        params.title.is_some(),
        params.title.as_ref().is_some_and(|t| t.drift),
    ];
    let switches =
        (switches.iter().enumerate()).fold(0, |all, (i, on)| all | (u32::from(*on) << i));
    let c = clouds.unwrap_or_default();
    let e = ease.unwrap_or_default();
    let s = params.shadows.unwrap_or_default();
    Block::default()
        .vec2("origin", params.origin.map(|v| v as f32))
        .f32("keep", params.keep)
        .f32("eyes", params.eyes)
        .f32("ease_start", e.start)
        .f32("ease_seconds", e.seconds)
        .u32("switches", switches)
        .f32("time", 0.0)
        .vec4("clouds", [c.size.max(1e-3), c.wind[0], c.wind[1], c.depth])
        .vec4("cloud_edge", [c.threshold, c.edge.max(1e-6), 0.0, 0.0])
        .vec4(
            "sky_shadow",
            [
                params.sky.step[0],
                params.sky.step[1],
                s.sky_steps as f32,
                params.sky.elevation,
            ],
        )
        .f32("sky_disc", params.sky.disc)
        .title(params.title.as_ref())
        .end(16)
}

impl Block {
    /// The title's wash (`TitleWash`), all zeros without one.
    fn title(self, title: Option<&TitleWash>) -> Self {
        let none = TitleWash::default();
        let t = title.unwrap_or(&none);
        let (clouds, flashes) = (
            t.clouds.len().min(TITLE_CLOUDS),
            t.flashes.len().min(TITLE_FLASHES),
        );
        let mut layers = [[0.0; 4]; 3 * TITLE_CLOUDS];
        let mut keys = [[0; 4]; TITLE_CLOUDS];
        for (i, c) in t.clouds.iter().take(clouds).enumerate() {
            layers[3 * i] = [c.band[0], c.band[1], c.wave[0], c.wave[1]];
            layers[3 * i + 1] = [c.threshold, c.soft.max(1e-6), c.wind, c.wrap as f32];
            layers[3 * i + 2] = [c.rgb[0], c.rgb[1], c.rgb[2], c.veil];
            keys[i] = c.keys;
        }
        let mut lit = [[0.0; 4]; 2 * TITLE_FLASHES];
        for (i, f) in t.flashes.iter().take(flashes).enumerate() {
            lit[2 * i] = [f.at[0], f.at[1], f.reach.max(1e-3), 0.0];
            lit[2 * i + 1] = [f.rgb[0], f.rgb[1], f.rgb[2], 0.0];
        }
        let [period, amount] = t.breathe;
        self.uvec2("title_count", [clouds as u32, flashes as u32])
            .vec4(
                "title_grid",
                [t.origin[0], t.origin[1], t.cell[0], t.cell[1]],
            )
            .vec4("title_calm", t.calm)
            .vec4("title_breath", [t.keep, period.max(1e-3), amount, 0.0])
            .vec4s("title_clouds", layers)
            .field(
                "title_keys",
                16,
                keys.into_iter().flatten().map(u32::to_ne_bytes),
            )
            .vec4s("title_flashes", lit)
    }
}

/// `GridAnimTable` in `console.wgsl`: its one field, an array of [`anim`]s.
pub(super) fn anims(table: &GridAnims) -> Vec<u8> {
    table.iter().flat_map(|a| anim(a).bytes).collect()
}

/// `GridAnim` in `console.wgsl`.
pub(super) fn anim(a: &GridAnim) -> Packed {
    Block::default()
        .u32("kind", a.kind)
        .f32("speed", a.speed)
        .f32("amount", a.amount)
        .u32("frame_count", a.frame_count)
        .vec4("color", a.color)
        .uvec4("frames", a.frames)
        .f32("glint", a.glint)
        .end(16)
}

/// `FreeGlyphParams` in `free_glyph.wgsl`.
pub(super) fn glyphs(p: &FreeGlyphParams) -> Packed {
    Block::default()
        .vec2("clip_min", p.clip_min)
        .vec2("clip_max", p.clip_max)
        .vec2("cell_size", p.cell_size)
        .u32("atlas_columns", p.atlas_columns)
        .u32("supersample", p.supersample)
        .vec2("ink", p.ink)
        .vec2("sky_origin", p.sky_origin)
        .vec2("sky_cell", p.sky_cell)
        .vec2("sdf_cell", p.sdf_cell)
        .f32("sdf_scale", p.sdf_scale)
        .vec2("grid_origin", p.grid_origin)
        .vec2("grid_cell", p.grid_cell)
        .f32("shape_lean", p.shape_lean)
        .f32("keep", p.keep)
        .f32("air_dim", p.air_dim)
        .f32("air_glow", p.air_glow)
        .vec4("air_color", rgb(p.air_color))
        .end(16)
}

/// `GlowParams` in `glow.wgsl`; `top` is the renderer's own (1: the pass over the free glyphs).
pub(super) fn glow(p: &GlowParams, top: u32) -> Packed {
    Block::default()
        .vec2("clip_min", p.clip_min)
        .vec2("clip_max", p.clip_max)
        .vec2("grid_origin", p.grid_origin)
        .vec2("cell_size", p.cell_size)
        .u32("glyph_slot", p.glyph_slot)
        .u32("glyph_pad", p.glyph_pad)
        .u32("columns", p.columns)
        .f32("glyph_square", p.glyph_square)
        .f32("bloom", p.bloom)
        .u32("top", top)
        .f32("time", p.time)
        .f32("motion", p.motion)
        .end(8)
}

/// `SightParams` in `bloom.wgsl`: the LOS mask's place, the map console's (`p`).
pub(super) fn sight(p: &ConsoleParams) -> Packed {
    Block::default()
        .vec2("clip_min", p.clip_min)
        .vec2("clip_max", p.clip_max)
        .vec2("origin", p.origin)
        .vec2("cell_size", p.cell_size)
        .end(8)
}

/// `TintParams` in `tint.wgsl`. A flat tint's factor is `ends` [1, 1], exactly 1 anywhere.
pub(super) fn tint(t: &Tint) -> Packed {
    let flat = Falloff {
        center: [0.0; 2],
        radius: [1.0; 2],
        inner: 0.0,
        ends: [1.0; 2],
    };
    let f = t.falloff.unwrap_or(flat);
    Block::default()
        .vec2("clip_min", t.clip.min)
        .vec2("clip_max", t.clip.max)
        .vec4("color", t.color)
        .vec2("center", f.center)
        .vec2("radius", f.radius)
        .vec2("ends", f.ends)
        .f32("inner", f.inner)
        .end(16)
}

/// `BloomParams` in `bloom.wgsl`: `gain` is the tight halo's and the wide one's; `rates` the
/// exposure's step (`exposure::rates`). No warp: only the screen pass reads one
/// ([`composite`]).
pub(super) fn bloom(
    texel: [f32; 2],
    step: [f32; 2],
    sigma: f32,
    reach: u32,
    gain: [f32; 2],
    rates: [f32; 2],
) -> Packed {
    composite(texel, step, sigma, reach, gain, rates, None)
}

/// `BloomParams` with the screen pass's warp (`None`: an empty clip, so nothing moves).
pub(super) fn composite(
    texel: [f32; 2],
    step: [f32; 2],
    sigma: f32,
    reach: u32,
    gain: [f32; 2],
    rates: [f32; 2],
    warp: Option<&Warp>,
) -> Packed {
    let none = Warp::default();
    let w = warp.unwrap_or(&none);
    let s = &w.sway;
    // 0: no wave, the clip moves as one (`Sway::wavelength`).
    let wave = if s.wavelength > 0.0 {
        std::f32::consts::TAU / s.wavelength
    } else {
        0.0
    };
    let mut rings = [[0.0; 4]; MAX_RINGS];
    let mut strengths = [0.0; MAX_RINGS];
    for (i, ring) in w.rings.iter().take(MAX_RINGS).enumerate() {
        let [x, y] = ring.center;
        rings[i] = [x, y, ring.radius, ring.width];
        strengths[i] = ring.strength;
    }
    Block::default()
        .vec2("texel", texel)
        .vec2("step", step)
        .f32("sigma", sigma)
        .u32("reach", reach)
        .f32("gain", gain[0])
        .f32("wide_gain", gain[1])
        .vec2("rates", rates)
        .vec2("clip_min", w.clip.min)
        .vec2("clip_max", w.clip.max)
        .vec4("sway", [s.amplitude[0], s.amplitude[1], s.phase, wave])
        .field(
            "rings",
            16,
            rings.into_iter().flatten().map(f32::to_ne_bytes),
        )
        .vec4("strengths", strengths)
        .end(16)
}

/// `FrostParams` in `frost.wgsl`: `texel` is one framebuffer pixel in the blurred target's uv.
pub(super) fn frost(f: &Frost, texel: [f32; 2]) -> Packed {
    Block::default()
        .vec2("clip_min", f.clip.min)
        .vec2("clip_max", f.clip.max)
        .vec4("tint", f.tint)
        .vec2("texel", texel)
        .end(16)
}

/// `ParticleParams` in `particles.wgsl`.
pub(super) fn particles(p: &ParticleParams) -> Packed {
    Block::default()
        .vec2("clip_min", p.clip_min)
        .vec2("clip_max", p.clip_max)
        .vec2("origin", p.origin)
        .vec2("cell_size", p.cell_size)
        .ivec2("level_origin", p.level_origin)
        .ivec2("mask_origin", p.mask_origin)
        .u32("atlas_columns", p.atlas_columns)
        .u32("supersample", p.supersample)
        .f32("glow_gain", p.glow_gain)
        .f32("dim", p.dim)
        .u32("chain_depth", p.chain_depth)
        .end(8)
}

/// `Draw` in `particles.wgsl`: one of the frame's draws, and the rows in the two tables.
pub(super) fn particle_draw(d: &ParticleDraw, kind_rows: u32, emitter_rows: u32) -> Packed {
    Block::default()
        .u32("first", d.first)
        .u32("cells", d.cells)
        .u32("slots", d.slots)
        .u32("level", d.level)
        .u32("counts", d.counts)
        .u32("kind_rows", kind_rows)
        .u32("emitter_rows", emitter_rows)
        .end(4)
}

/// `Kind` in `particles.wgsl`: one row of the kinds table.
pub(super) fn kind(k: &KindRow) -> Packed {
    let colors = k.colors.into_iter().flatten().map(f32::to_ne_bytes);
    Block::default()
        .vec4("emission", k.emission)
        .vec4("spawn", k.spawn)
        .vec4("ring", k.ring)
        .vec4("velocity", k.velocity)
        .vec4("forces", k.forces)
        .vec4("shape", k.shape)
        .vec4("look", k.look)
        .vec4("alpha_t", k.alpha_t)
        .vec4("alpha_a", k.alpha_a)
        .field("colors", 16, colors)
        .uvec4("glyphs", k.glyphs)
        .uvec4("flags", k.flags)
        .end(16)
}

/// `Emitter` in `particles.wgsl`: one row of the emitter list.
pub(super) fn emitter(e: &EmitterRow) -> Packed {
    Block::default()
        .vec2("origin", e.origin)
        .vec2("to", e.to)
        .vec2("span", e.span)
        .vec2("down", e.down)
        .vec4("tint", e.tint)
        .uvec2("key", e.key)
        .u32("kind", e.kind)
        .u32("flags", e.flags)
        .vec4("field", e.field)
        .end(16)
}

/// Bytes of one [`KindRow`] and of one [`EmitterRow`] in their tables.
pub(super) const KIND_ROW: usize = 240;
pub(super) const EMITTER_ROW: usize = 80;
/// Bytes of one [`ParticleDraw`] in the draws' table.
pub(super) const DRAW_ROW: usize = 28;

/// The kinds table.
pub(super) fn kinds(rows: &[KindRow]) -> Vec<u8> {
    rows.iter().flat_map(|k| kind(k).bytes).collect()
}

/// The draws' table: each [`ParticleDraw`] with the rows in the two tables.
pub(super) fn particle_draws(list: &[ParticleDraw], kind_rows: u32, emitter_rows: u32) -> Vec<u8> {
    (list.iter())
        .flat_map(|d| particle_draw(d, kind_rows, emitter_rows).bytes)
        .collect()
}

/// The emitter list.
pub(super) fn emitters(rows: &[EmitterRow]) -> Vec<u8> {
    rows.iter().flat_map(|e| emitter(e).bytes).collect()
}

/// Bytes of one [`GlyphInstance`] in the free glyphs' instance buffer.
pub(super) const GLYPH_INSTANCE: usize = 156;

/// Bytes of one [`GlyphLook`] in the free glyphs' looks table.
pub(super) const GLYPH_LOOK: usize = 112;

/// `Look` in `free_glyph.wgsl`: one row of the free glyphs' looks.
pub(super) fn glyph_look(l: &GlyphLook) -> Packed {
    let rgb = |[r, g, b]: [f32; 3]| [r, g, b, 0.0];
    Block::default()
        .vec4s("far", l.far.map(rgb))
        .vec4("tint", rgb(l.tint))
        .uvec4("frames", l.frames)
        .f32("phase", l.phase)
        .f32("rate", l.rate)
        .u32("count", l.count)
        .end(16)
}

/// The free glyphs' looks table.
pub(super) fn glyph_looks(rows: &[GlyphLook]) -> Vec<u8> {
    rows.iter().flat_map(|l| glyph_look(l).bytes).collect()
}

/// Bytes of one [`GlowVertex`] in the glow's vertex buffer.
pub(super) const GLOW_VERTEX: usize = 52;

fn floats(bytes: &mut Vec<u8>, values: &[f32]) {
    values
        .iter()
        .for_each(|v| bytes.extend_from_slice(&v.to_ne_bytes()));
}

/// The free glyphs, one instance each: the corners, the turn, the colour, the glyph, the three
/// bands, the morph, the shape light's tilt, the shine, and the facets, the curve, the light's point and
/// home, and the floor and gain (`pipelines.rs::GLYPH_ATTRIBUTES`).
pub(super) fn glyph_instances(glyphs: &[GlyphInstance]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(glyphs.len() * GLYPH_INSTANCE);
    for g in glyphs {
        bytes.extend_from_slice(&glyph_instance(g));
    }
    bytes
}

/// One free glyph's bytes, gathered as words and written in one go (a title has some 15,000).
fn glyph_instance(g: &GlyphInstance) -> [u8; GLYPH_INSTANCE] {
    let f = f32::to_bits;
    let [band1, band2, band3] = g.bands;
    let words: [u32; GLYPH_INSTANCE / 4] = [
        f(g.min[0]),
        f(g.min[1]),
        f(g.max[0]),
        f(g.max[1]),
        f(g.turn[0]),
        f(g.turn[1]),
        f(g.color[0]),
        f(g.color[1]),
        f(g.color[2]),
        f(g.color[3]),
        g.glyph[0],
        g.glyph[1],
        g.glyph[2],
        g.glyph[3],
        f(band1[0]),
        f(band1[1]),
        f(band1[2]),
        f(band2[0]),
        f(band2[1]),
        f(band2[2]),
        f(band3[0]),
        f(band3[1]),
        f(band3[2]),
        g.morph[0],
        g.morph[1],
        f(g.tilt[0]),
        f(g.tilt[1]),
        f(g.tilt[2]),
        f(g.tilt[3]),
        g.curve[0],
        g.curve[1],
        g.curve[2],
        g.curve[3],
        f(g.light[0]),
        f(g.light[1]),
        f(g.light[2]),
        f(g.light[3]),
        f(g.shade[0]),
        f(g.shade[1]),
    ];
    let mut bytes = [0; GLYPH_INSTANCE];
    for (at, word) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *at = word.to_ne_bytes();
    }
    bytes
}

/// The glow's vertices: position, local, cell, colour, and glyph.
pub(super) fn glow_vertices(vertices: &[GlowVertex]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vertices.len() * GLOW_VERTEX);
    for v in vertices {
        floats(&mut bytes, &v.position);
        floats(&mut bytes, &v.local);
        floats(&mut bytes, &v.cell);
        floats(&mut bytes, &v.color);
        floats(&mut bytes, &[v.glyph]);
    }
    bytes
}

/// The indices of `quads` glow quads: each the triangles `0 1 2` and `0 2 3` of its four
/// corners (`frontend/quads.rs`).
pub(super) fn quad_indices(quads: u32) -> Vec<u8> {
    (0..quads)
        .flat_map(|quad| [0, 1, 2, 0, 2, 3].map(|corner| quad * 4 + corner))
        .flat_map(u32::to_ne_bytes)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertices_are_as_long_as_their_layouts_say() {
        assert_eq!(
            glyph_instances(&[GlyphInstance::default(); 3]).len(),
            3 * GLYPH_INSTANCE
        );
        assert_eq!(
            glow_vertices(&[GlowVertex::default(); 3]).len(),
            3 * GLOW_VERTEX
        );
        assert_eq!(
            glyph_looks(&[GlyphLook::default(); 3]).len(),
            3 * GLYPH_LOOK
        );
    }

    /// Every field of a free glyph lies where the pipeline's attribute of its shader location
    /// reads it (`pipelines.rs::GLYPH_ATTRIBUTES`; the pipeline holds the attributes' formats
    /// against `free_glyph.wgsl`'s `Instance`), and the attributes fill the instance.
    #[test]
    fn a_glyph_instance_is_laid_out_as_its_attributes_read_it() {
        // Each word its own number, in the order of the fields: the n-th word is n + 1.
        let instance = GlyphInstance {
            min: [1.0, 2.0],
            max: [3.0, 4.0],
            turn: [5.0, 6.0],
            color: [7.0, 8.0, 9.0, 10.0],
            glyph: [11, 12, 13, 14],
            bands: [[15.0, 16.0, 17.0], [18.0, 19.0, 20.0], [21.0, 22.0, 23.0]],
            morph: [24, 25],
            tilt: [26.0, 27.0, 28.0, 29.0],
            curve: [30, 31, 32, 33],
            light: [34.0, 35.0, 36.0, 37.0],
            shade: [38.0, 39.0],
        };
        let bytes = glyph_instances(&[instance]);
        let word = |at: usize| u32::from_ne_bytes(bytes[at..at + 4].try_into().unwrap());
        let mut words = 0;
        for (location, attribute) in super::super::pipelines::GLYPH_ATTRIBUTES.iter().enumerate() {
            assert_eq!(attribute.shader_location as usize, location);
            let size = attribute.format.size() as usize;
            let at = attribute.offset as usize;
            let integer = matches!(
                attribute.format,
                wgpu::VertexFormat::Uint32x2 | wgpu::VertexFormat::Uint32x4
            );
            for i in 0..size / 4 {
                let n = (at / 4 + i + 1) as u32;
                let wanted = if integer { n } else { (n as f32).to_bits() };
                assert_eq!(word(at + 4 * i), wanted, "location {location}, word {i}");
            }
            assert_eq!(at, 4 * words, "location {location} follows the one before");
            words += size / 4;
        }
        assert_eq!(4 * words, GLYPH_INSTANCE);
    }

    #[test]
    fn particle_rows_are_as_long_as_the_design_says() {
        assert_eq!(kinds(&[KindRow::default(); 3]).len(), 3 * KIND_ROW);
        assert_eq!(emitters(&[EmitterRow::default(); 3]).len(), 3 * EMITTER_ROW);
        let draws = particle_draws(&[ParticleDraw::default(); 3], 0, 0);
        assert_eq!(draws.len(), 3 * DRAW_ROW);
    }

    #[test]
    fn a_quad_is_two_triangles() {
        let indices: Vec<u32> = quad_indices(2)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_ne_bytes(*b))
            .collect();
        assert_eq!(indices, [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
    }

    /// A vector of two starts on a multiple of 8 bytes: `level_origin` follows three scalars.
    #[test]
    fn the_console_params_pad_before_the_level_origin() {
        let p = ConsoleParams {
            level_origin: [-2, 7],
            ..ConsoleParams::default()
        };
        let bytes = console(&p);
        assert_eq!(bytes.len(), 176);
        assert_eq!(bytes[64..68], (-2i32).to_ne_bytes());
        assert_eq!(bytes[68..72], 7i32.to_ne_bytes());
    }
}
