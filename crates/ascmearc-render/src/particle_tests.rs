//! The particle layer on a real device (the one the crate's tests share, `test_gpu.rs`): small
//! frames drawn into an [`Offscreen`], looked at pixel by pixel: where a particle is drawn, the
//! masks, the light, and the order of the layers. The kinds are written here (the engine names
//! no content: the built-in kinds are the client's to pack).

use super::test_gpu::SharedGpu;
use super::tests::{LightGrid, TestLight};
use super::*;
use ascmearc_engine::particles::{
    EMITTER_FIELD, EMITTER_MARKED, EMITTER_OVER, EMITTER_TRAIL, EMITTER_UNDIMMED, KIND_CLIP,
    KIND_COLORS_SHIFT, KIND_FOLLOW, KIND_LIT, KIND_PICK_LIFE, KIND_RING, KIND_SHEAR, KIND_TURN,
    MASK_MARKED, draws, emitter_flags,
};
use ascmearc_engine::{
    Atlas, Bitmap, CellMask, Cells, Console, ConsoleParams, EmitterRow, FIELD_LIGHT_SCALE,
    FreeGlyphParams, GLYPH_CRISP, GlyphInstance, KindRow, ParticleParams, Solid, field_light_bytes,
};

fn gpu() -> Option<SharedGpu> {
    super::test_gpu::shared()
}

/// A plain kind: 8 a second, living 0.7 to 1 s, one glyph (slot 1), white, fading in and out,
/// lit, standing still where its source is.
fn kind() -> KindRow {
    KindRow {
        emission: [8.0, 0.0, 0.7, 1.0],
        forces: [0.0, 0.0, 0.35, 1.0],
        shape: [0.0, 0.0, 1.0, 1.0],
        alpha_t: [0.0, 0.1, 0.5, 1.0],
        alpha_a: [0.0, 1.0, 1.0, 0.0],
        colors: [[1.0; 4]; 4],
        glyphs: [1, 0, 0, 0],
        flags: [looks(1, 1) | KIND_FOLLOW | KIND_LIT, 1, 0, 0],
        ..KindRow::default()
    }
}

/// The counts of a kind's flags.
fn looks(glyphs: u32, colors: u32) -> u32 {
    glyphs | colors << KIND_COLORS_SHIFT
}

/// `kind` as a burst of `count`.
fn burst(count: u32, kind: KindRow) -> KindRow {
    KindRow {
        emission: [0.0, count as f32, kind.emission[2], kind.emission[3]],
        ..kind
    }
}

/// An emitter of the kind in row `kind` at `origin`: upright, untinted, emitting for ever.
fn emitter(kind: u32, key: u64, origin: [f32; 2]) -> EmitterRow {
    EmitterRow {
        origin,
        to: origin,
        span: [f32::NEG_INFINITY, f32::INFINITY],
        down: [0.0, 1.0],
        tint: [1.0, 1.0, 1.0, 0.0],
        key: [key as u32, (key >> 32) as u32],
        kind,
        flags: emitter_flags(0, 0, 1.0),
        field: [origin[0], origin[1], 0.0, 0.0],
    }
}

/// A burst's emitter, going off at `start`.
fn burst_at(kind: u32, key: u64, origin: [f32; 2], start: f32) -> EmitterRow {
    EmitterRow {
        span: [start, start],
        ..emitter(kind, key, origin)
    }
}

/// The firework of the design's section 6 from row `first` on: a shell, four sparks at its
/// top, two embers where each spark burns out, a wisp of smoke where each ember dies.
fn firework(first: u32) -> [KindRow; 4] {
    let plain = KindRow {
        alpha_t: [0.0, 0.0, 1.0, 1.0],
        alpha_a: [1.0; 4],
        ..kind()
    };
    let shell = KindRow {
        emission: [0.0, 1.0, 0.6, 0.6],
        velocity: [0.0, -9.0, 0.0, 0.0],
        forces: [8.0, 0.0, 0.35, 1.0],
        flags: [plain.flags[0], 1, first + 2, 0],
        ..plain
    };
    let spark = KindRow {
        emission: [0.0, 4.0, 0.5, 0.7],
        ring: [0.1, 0.1, 3.0, 3.0],
        forces: [1.5, 2.0, 0.35, 1.0],
        look: [0.7, 0.0, 0.15, 0.0],
        glyphs: [1 | 2 << 16, 3, 0, 0],
        flags: [
            looks(3, 2) | KIND_FOLLOW | KIND_PICK_LIFE | KIND_RING,
            1,
            first + 3,
            0,
        ],
        colors: [
            [1.0, 0.7, 0.2, 1.0],
            [1.0, 0.1, 0.05, 1.0],
            [0.0; 4],
            [0.0; 4],
        ],
        ..plain
    };
    let ember = KindRow {
        emission: [0.0, 2.0, 0.4, 0.6],
        velocity: [0.0, 0.0, 0.3, 0.2],
        forces: [3.0, 0.0, 0.35, 1.0],
        look: [0.4, 0.0, 0.0, 0.1],
        shape: [0.0, 0.0, 0.5, 0.5],
        flags: [plain.flags[0], 1, first + 4, 0],
        ..plain
    };
    let smoke = KindRow {
        emission: [0.0, 1.0, 0.8, 1.2],
        velocity: [0.0, -0.3, 0.0, 0.0],
        shape: [0.1, 0.0, 0.8, 0.8],
        flags: [looks(1, 1) | KIND_FOLLOW, 1, 0, 0],
        ..plain
    };
    [shell, spark, ember, smoke]
}

/// Kinds that between them use every field of a kind row: the shapes of the design's own
/// examples. Row 5 to 8 are the firework's chain, 9 and 10 a drip and its ring.
fn kinds() -> Vec<KindRow> {
    let warm = [
        [1.0, 0.8, 0.4, 1.0],
        [1.0, 0.3, 0.03, 1.0],
        [0.2, 0.01, 0.0, 1.0],
        [0.0; 4],
    ];
    let sconce = KindRow {
        emission: [6.0, 0.0, 0.35, 0.5],
        spawn: [0.0, -0.35, 0.15, 0.0],
        velocity: [0.0, -1.2, 0.25, 0.3],
        forces: [0.4, 0.0, 0.35, 1.0],
        shape: [0.06, 0.0, 0.5, 0.5],
        look: [0.5, 0.0, 0.0, 0.0],
        colors: warm,
        glyphs: [3 | 4 << 16, 5, 0, 0],
        flags: [looks(3, 3) | KIND_FOLLOW | KIND_LIT, 1, 0, 0],
        ..kind()
    };
    let splash = KindRow {
        emission: [0.0, 5.0, 0.315, 0.45],
        spawn: [0.0, -0.1, 0.35, 0.1],
        velocity: [0.0, -2.6, 2.4, 0.8],
        forces: [10.0, 0.0, 0.35, 1.0],
        shape: [0.0, 0.0, 0.6, 0.6],
        alpha_t: [0.0, 0.1, 0.6, 1.0],
        colors: [
            [0.5, 0.7, 1.0, 1.0],
            [0.08, 0.27, 0.74, 1.0],
            [0.0; 4],
            [0.0; 4],
        ],
        glyphs: [3 | 4 << 16, 5 | 6 << 16, 0, 0],
        flags: [looks(4, 2) | KIND_FOLLOW | KIND_LIT, 1, 0, 0],
        ..kind()
    };
    let drop = KindRow {
        emission: [3.0, 0.0, 0.098, 0.14],
        spawn: [0.56, -2.24, 0.5, 0.5],
        velocity: [-4.0, 16.0, 0.3, 1.5],
        shape: [0.0, 0.0, 0.6, 0.6],
        alpha_t: [0.0, 0.1, 0.6, 1.0],
        alpha_a: [0.0, 0.35, 0.35, 0.0],
        flags: [looks(1, 1) | KIND_LIT | KIND_SHEAR | KIND_CLIP, 1 | 2, 0, 0],
        ..kind()
    };
    let mana = KindRow {
        emission: [0.0, 5.0, 0.15, 0.15],
        ring: [0.8, 1.1, -6.5, -6.5],
        look: [0.4, 0.5, 0.0, 0.1],
        shape: [0.0, 0.0, 0.5, 0.5],
        alpha_t: [0.0, 0.2, 0.7, 1.0],
        alpha_a: [0.0, 0.5, 0.5, 0.0],
        flags: [looks(1, 1) | KIND_FOLLOW | KIND_RING, 1, 0, 0],
        ..kind()
    };
    let breath = KindRow {
        emission: [2.8, 0.0, 0.56, 0.8],
        spawn: [0.2, -0.3, 0.0, 0.0],
        velocity: [0.1, -0.4, 0.0, 0.0],
        forces: [0.0, 2.0, 0.35, 0.3],
        shape: [0.0, 0.0, 0.4, 0.7],
        glyphs: [7 | 8 << 16, 9, 0, 0],
        flags: [
            looks(3, 1) | KIND_FOLLOW | KIND_LIT | KIND_PICK_LIFE,
            1,
            0,
            0,
        ],
        ..kind()
    };
    let [shell, spark, ember, smoke] = firework(5);
    let drip = KindRow {
        emission: [2.0, 0.0, 0.3, 0.3],
        spawn: [0.0, -0.5, 0.4, 0.0],
        forces: [11.0, 0.0, 0.35, 1.0],
        flags: [looks(1, 1) | KIND_FOLLOW | KIND_LIT, 1, 11, 0],
        ..kind()
    };
    let ring = KindRow {
        emission: [0.0, 1.0, 0.5, 0.5],
        shape: [0.0, 0.0, 0.4, 0.8],
        ..kind()
    };
    // A spark that arcs: turned along its own motion, its arm orbiting, drag and gravity on
    // it, wandering on both axes, a flicker for a fade, shaded, and left behind by its source.
    let arc = KindRow {
        emission: [5.0, 0.0, 0.6, 0.9],
        spawn: [0.1, 0.0, 0.3, 0.2],
        ring: [0.0, 0.0, 0.5, 1.5],
        velocity: [1.5, -2.0, 0.5, 0.5],
        forces: [6.0, 0.8, 0.5, 0.6],
        shape: [0.1, 0.07, 0.9, 0.3],
        look: [0.0, -0.7, 0.2, 0.0],
        alpha_t: [0.1, 0.3, 0.5, 0.9],
        alpha_a: [1.0, 0.3, 0.9, 0.0],
        colors: warm,
        flags: [looks(1, 3) | KIND_LIT | KIND_TURN, 1, 0, 0],
        ..kind()
    };
    vec![
        sconce, splash, drop, mana, breath, shell, spark, ember, smoke, drip, ring, arc,
    ]
}

fn seen(columns: u32, rows: u32) -> CellMask {
    CellMask {
        size: [columns, rows],
        bits: [0xff, 0xff].repeat((columns * rows) as usize),
    }
}

/// The value of `const NAME: u32 = VALUE;` in the particle shader.
fn shader_u32(name: &str) -> u32 {
    let source = shaders::particles();
    let prefix = format!("const {name}: u32 =");
    let line = (source.lines().map(str::trim))
        .find(|l| l.starts_with(&prefix))
        .unwrap_or_else(|| panic!("no `const {name}`"));
    let value = line[prefix.len()..].trim().trim_end_matches(';');
    let value = value.trim_end_matches('u');
    match value.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16).unwrap(),
        None => value.parse().unwrap(),
    }
}

#[test]
fn the_particle_constants_are_the_shaders() {
    use ascmearc_engine::particles as p;
    for (name, value) in [
        ("K_GLYPHS", p::KIND_GLYPHS),
        ("K_COLORS_SHIFT", p::KIND_COLORS_SHIFT),
        ("K_COLORS", p::KIND_COLORS),
        ("K_FOLLOW", KIND_FOLLOW),
        ("K_PICK_LIFE", KIND_PICK_LIFE),
        ("K_SHEAR", KIND_SHEAR),
        ("K_TURN", KIND_TURN),
        ("K_LIT", KIND_LIT),
        ("K_CLIP", KIND_CLIP),
        ("K_RING", KIND_RING),
        ("E_TRAIL", EMITTER_TRAIL),
        ("E_FIELD", EMITTER_FIELD),
        ("E_UNDIMMED", EMITTER_UNDIMMED),
        ("E_MARKED", EMITTER_MARKED),
        ("E_WHERE_SHIFT", p::EMITTER_WHERE_SHIFT),
        ("E_DENSITY_SHIFT", p::EMITTER_DENSITY_SHIFT),
        ("MASK_MARKED", MASK_MARKED),
        ("LEVELS", p::LEVELS as u32),
        ("FIELD_LIGHT_SCALE", FIELD_LIGHT_SCALE),
    ] {
        assert_eq!(shader_u32(name), value, "{name}");
    }
}

const SIZE: [u32; 2] = [16, 16];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];

#[test]
fn a_chain_is_drawn_level_by_level_and_cut_at_its_depth() {
    let kinds = firework(0);
    let e = burst_at(0, 8, [0.0; 2], 0.0);
    let levels: Vec<_> = (draws(&kinds, &[e], 3).iter())
        .map(|d| (d.level, d.counts, d.instances))
        .collect();
    assert_eq!(levels, [(0, 1, 1), (1, 4, 4), (2, 8, 8), (3, 8, 8)]);
    assert_eq!(draws(&kinds, &[e], 1).len(), 2);
}

// The title's tiles: fields of one kind and layer are one draw, as long as none has more cells
// than the run's first.
#[test]
fn a_run_of_emitters_is_one_draw() {
    let kinds = [kind(), burst(5, kind())];
    let field = |key, at: [f32; 2], size: [f32; 2]| EmitterRow {
        flags: emitter_flags(EMITTER_FIELD, 1, 1.0),
        field: [size[0], size[1], 0.0, f32::MAX],
        ..emitter(0, key, at)
    };
    let rows = [
        emitter(0, 1, [0.0; 2]),
        emitter(0, 2, [1.0, 0.0]),
        burst_at(1, 3, [0.0; 2], 0.0),
        field(4, [0.0, 0.0], [6.0, 4.0]),
        field(5, [6.0, 0.0], [1.0, 4.0]),
        // More cells than the run's first: a run of its own.
        field(6, [8.0, 0.0], [7.0, 4.0]),
        EmitterRow {
            flags: emitter_flags(EMITTER_OVER, 0, 1.0),
            ..emitter(0, 7, [0.0; 2])
        },
        // A row past the table draws nothing.
        emitter(9, 8, [0.0; 2]),
    ];
    let runs: Vec<_> = (draws(&kinds, &rows, 3).iter())
        .map(|d| (d.first, d.emitters, d.cells, d.slots, d.instances, d.over))
        .collect();
    // Eight a second for at most a second: nine slots.
    assert_eq!(
        runs,
        [
            (0, 2, 1, 9, 18, false),
            (2, 1, 1, 5, 5, false),
            (3, 2, 24, 9, 2 * 24 * 9, false),
            (5, 1, 28, 9, 28 * 9, false),
            (6, 1, 1, 9, 9, true),
        ]
    );
}

/// A map of four by four black cells of four pixels, an atlas of two slots (slot 1 all ink),
/// and no particles yet: their parameters, and a mask open over every cell.
fn frame() -> Frame {
    let bitmap = Bitmap {
        size: [8, 4],
        pixels: [0, 0, 0, 0, 255, 255, 255, 255].repeat(4),
    };
    let mut frame = Frame {
        atlas: Some(Atlas {
            crisp: bitmap.clone(),
            smooth: bitmap.clone(),
            sdf: bitmap,
            chars: Vec::new(),
        }),
        map: Console {
            params: ConsoleParams {
                cell_size: [4.0; 2],
                clip_max: [16.0; 2],
                grid_size: [4, 4],
                atlas_columns: 2,
                supersample: 1,
                time: 1.0,
                ..ConsoleParams::default()
            },
            cells: Some(Cells {
                size: [4, 4],
                glyphs: vec![0; 64],
                fg: BLACK.repeat(16),
                bg: BLACK.repeat(16),
                anims: vec![0; 64],
                snow: Vec::new(),
                shiny: Vec::new(),
            }),
        },
        ..Frame::default()
    };
    frame.glyphs.params = FreeGlyphParams {
        clip_max: [16.0; 2],
        cell_size: [4.0; 2],
        atlas_columns: 2,
        supersample: 1,
        ..FreeGlyphParams::default()
    };
    frame.particles.params = ParticleParams {
        clip_max: [16.0; 2],
        cell_size: [4.0; 2],
        atlas_columns: 2,
        supersample: 1,
        ..ParticleParams::default()
    };
    frame.particles.mask = Some(seen(4, 4));
    frame
}

/// A kind of one particle that stands on its source's cell for ten seconds: all ink, white,
/// drawn as written.
fn still() -> KindRow {
    KindRow {
        emission: [0.0, 1.0, 10.0, 10.0],
        alpha_t: [0.0, 0.0, 1.0, 1.0],
        alpha_a: [1.0; 4],
        flags: [looks(1, 1) | KIND_FOLLOW, 1, 0, 0],
        ..kind()
    }
}

/// The frame with one still particle of `kind` from `emitter`.
fn with(kind: KindRow, emitter: EmitterRow) -> Frame {
    let mut frame = frame();
    frame.particles.kinds = Some(vec![kind]);
    frame.particles.emitters = Some(vec![emitter]);
    frame
}

fn picture(gpu: &Gpu, frames: &[Frame]) -> Vec<[u8; 4]> {
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    for frame in frames {
        renderer.take(&mut frame.clone());
    }
    let target = Offscreen::new(gpu, SIZE);
    renderer.draw(target.view(), SIZE);
    target.read(gpu).unwrap().as_chunks::<4>().0.to_vec()
}

/// The pixel at the middle of cell (x, y) (a little off it, to the cell's top left).
fn cell(picture: &[[u8; 4]], x: usize, y: usize) -> [u8; 4] {
    picture[(y * 4 + 1) * SIZE[0] as usize + x * 4 + 1]
}

/// The cells of a picture that are not black, row by row.
fn cells(picture: &[[u8; 4]]) -> Vec<(usize, usize)> {
    (0..16)
        .map(|i| (i % 4, i / 4))
        .filter(|&(x, y)| cell(picture, x, y) != BLACK)
        .collect()
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_particle_is_drawn_over_its_cell() {
    let Some(gpu) = gpu() else { return };
    let shown = picture(&gpu, &[with(still(), burst_at(0, 1, [1.0, 2.0], 0.0))]);
    assert_eq!(cells(&shown), [(1, 2)]);
    // The whole cell, to its edges, and nothing past them.
    let at = |x: usize, y: usize| shown[y * 16 + x];
    assert_eq!((at(4, 8), at(7, 11)), (WHITE, WHITE));
    assert_eq!(
        (at(3, 8), at(8, 11), at(4, 7), at(7, 12)),
        (BLACK, BLACK, BLACK, BLACK)
    );
    // Half the size about the cell's centre: its middle two pixels each way.
    let small = KindRow {
        shape: [0.0, 0.0, 0.5, 0.5],
        ..still()
    };
    let shown = picture(&gpu, &[with(small, burst_at(0, 1, [1.0, 2.0], 0.0))]);
    let at = |x: usize, y: usize| shown[y * 16 + x];
    assert_eq!((at(5, 9), at(6, 10)), (WHITE, WHITE));
    assert_eq!(
        (at(4, 9), at(7, 10), at(5, 8), at(6, 11)),
        (BLACK, BLACK, BLACK, BLACK)
    );
    // Before it is born and after it has died there is nothing; nor of a kind past the table.
    let late = burst_at(0, 1, [1.0, 2.0], 2.0);
    assert!(cells(&picture(&gpu, &[with(still(), late)])).is_empty());
    let early = burst_at(0, 1, [1.0, 2.0], -20.0);
    assert!(cells(&picture(&gpu, &[with(still(), early)])).is_empty());
    let none = burst_at(3, 1, [1.0, 2.0], 0.0);
    assert!(cells(&picture(&gpu, &[with(still(), none)])).is_empty());
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_particle_shows_only_where_the_mask_lets_it() {
    let Some(gpu) = gpu() else { return };
    let e = burst_at(0, 1, [1.0, 2.0], 0.0);
    // The cell is not seen: nothing. An emitter of a spell shows over a marked cell.
    let mut unseen = with(still(), e);
    let mask = unseen.particles.mask.as_mut().unwrap();
    mask.bits[2 * (2 * 4 + 1)] = MASK_MARKED as u8;
    assert!(cells(&picture(&gpu, std::slice::from_ref(&unseen))).is_empty());
    let marked = EmitterRow {
        flags: e.flags | EMITTER_MARKED,
        ..e
    };
    unseen.particles.emitters = Some(vec![marked]);
    assert_eq!(cells(&picture(&gpu, &[unseen])), [(1, 2)]);
    // Outside the mask every bit is clear.
    let mut small = with(still(), e);
    small.particles.mask = Some(seen(1, 1));
    assert!(cells(&picture(&gpu, &[small])).is_empty());
    // A kind that needs two bits is not drawn where one is missing.
    let both = KindRow {
        flags: [still().flags[0], 1 | 2, 0, 0],
        ..still()
    };
    let mut one = with(both, e);
    one.particles.mask.as_mut().unwrap().bits[2 * (2 * 4 + 1)] = 1;
    assert!(cells(&picture(&gpu, std::slice::from_ref(&one))).is_empty());
    one.particles.mask.as_mut().unwrap().bits[2 * (2 * 4 + 1)] = 3;
    assert_eq!(cells(&picture(&gpu, &[one])), [(1, 2)]);
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_clipped_particle_is_cut_at_a_cells_edge() {
    let Some(gpu) = gpu() else { return };
    // Half a cell to the right of its source: its middle is on the edge of the next cell,
    // which is seen; the source's cell is not.
    let astride = KindRow {
        spawn: [0.5, 0.0, 0.0, 0.0],
        ..still()
    };
    let e = burst_at(0, 1, [1.0, 2.0], 0.0);
    let mut whole = with(astride, e);
    whole.particles.mask.as_mut().unwrap().bits[2 * (2 * 4 + 1)] = 0;
    let shown = picture(&gpu, std::slice::from_ref(&whole));
    let at = |x: usize| shown[9 * 16 + x];
    assert_eq!((at(5), at(6), at(9), at(10)), (BLACK, WHITE, WHITE, BLACK));
    let cut = KindRow {
        flags: [astride.flags[0] | KIND_CLIP, 1, 0, 0],
        ..astride
    };
    whole.particles.kinds = Some(vec![cut]);
    let shown = picture(&gpu, &[whole]);
    let at = |x: usize| shown[9 * 16 + x];
    assert_eq!((at(6), at(7), at(8), at(9)), (BLACK, BLACK, WHITE, WHITE));
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_particle_is_not_drawn_over_a_wall() {
    let Some(gpu) = gpu() else { return };
    // The grid's columns 0 and 1 solid (the solid cells reach two cells past the grid).
    let walled = |x: f32| {
        let mut frame = with(still(), burst_at(0, 1, [x, 2.0], 0.0));
        frame.solid = Some(Solid {
            size: [8, 8],
            cells: (0..64).map(|i| u8::from(i % 8 < 4)).collect(),
            ..Solid::default()
        });
        frame
    };
    assert!(cells(&picture(&gpu, &[walled(1.0)])).is_empty());
    assert_eq!(cells(&picture(&gpu, &[walled(2.0)])), [(2, 2)]);
}

/// A free glyph of solid red ink over cell (x, y).
fn glyph(x: f32, y: f32) -> Vec<GlyphInstance> {
    vec![GlyphInstance {
        min: [x * 4.0, y * 4.0],
        max: [x * 4.0 + 4.0, y * 4.0 + 4.0],
        turn: [1.0, 0.0],
        color: [1.0, 0.0, 0.0, 1.0],
        glyph: [1, GLYPH_CRISP, 0, 0],
        ..GlyphInstance::default()
    }]
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_particles_lie_about_the_free_glyphs_first_part() {
    let Some(gpu) = gpu() else { return };
    let e = burst_at(0, 1, [1.0, 2.0], 0.0);
    let over = EmitterRow {
        flags: e.flags | EMITTER_OVER,
        ..e
    };
    // Two free glyphs: one over the particle's cell in the first part, one beside it in the
    // second. Then the same with both in the second part.
    for (emitter, split, wanted) in [(e, 1, RED), (over, 1, WHITE), (over, 0, RED), (e, 0, RED)] {
        let mut frame = with(still(), emitter);
        frame.glyphs.instances = Some([glyph(1.0, 2.0), glyph(2.0, 2.0)].concat());
        frame.glyphs.split = split;
        let shown = picture(&gpu, &[frame]);
        assert_eq!(cell(&shown, 1, 2), wanted, "split {split}");
        assert_eq!(cell(&shown, 2, 2), RED);
    }
}

/// Light of `level` on the map's cells but for (1, 2), which has `there`, drawn and as the field
/// light alike; every cell takes its own light flat (as walls do).
fn light(level: f32, there: f32) -> TestLight {
    lights([level, there], [level, there])
}

/// [`light`] with the light drawn and the field light apart: each the first on the map's cells
/// but for (1, 2), which has the second.
fn lights(drawn: [f32; 2], field: [f32; 2]) -> TestLight {
    let (mut light, mut flags) = (Vec::new(), Vec::new());
    for y in 0..6 {
        for x in 0..6 {
            // The light's margin is one cell: the map's (1, 2) is its (2, 3).
            let i = usize::from((x, y) == (2, 3));
            let level = drawn[i];
            light.extend([level, level, level, 1.0].map(f32::to_ne_bytes).concat());
            let [low, high] = field_light_bytes(field[i]);
            flags.extend([1 | 2, 128, low, high]);
        }
    }
    TestLight::Grid(LightGrid {
        size: [6, 6],
        light,
        flags,
    })
}

#[test]
fn the_field_light_takes_two_bytes() {
    assert_eq!(field_light_bytes(0.0), [0, 0]);
    assert_eq!(field_light_bytes(1.0), [0, 4]);
    assert_eq!(field_light_bytes(0.9), [154, 3]);
    assert_eq!(field_light_bytes(-1.0), [0, 0]);
    assert_eq!(field_light_bytes(100.0), [255, 255]);
    assert_eq!(field_light_bytes(f32::NAN), [0, 0]);
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_lit_particle_is_shaded_and_a_glowing_one_is_not() {
    let Some(gpu) = gpu() else { return };
    let e = burst_at(0, 1, [1.0, 2.0], 0.0);
    let lit = KindRow {
        flags: [still().flags[0] | KIND_LIT, 1, 0, 0],
        ..still()
    };
    let glowing = KindRow {
        look: [0.5, 0.0, 0.0, 0.0],
        ..lit
    };
    let shown = |kind: KindRow, level: f32, dim: f32, emitter: EmitterRow| {
        let mut frame = with(kind, emitter);
        light(level, level).put(&mut frame);
        frame.particles.params.dim = dim;
        frame.particles.params.glow_gain = 1.0;
        cell(&picture(&gpu, &[frame]), 1, 2)
    };
    // In full light as written; in half light dimmer; overbright light never past white.
    assert_eq!(shown(lit, 1.0, 0.0, e), WHITE);
    let half = shown(lit, 0.5, 0.0, e);
    assert!((150..240).contains(&half[0]), "{half:?}");
    assert_eq!(shown(lit, 3.0, 0.0, e), WHITE);
    // One that glows is a light itself, and one drawn as written is not shaded either.
    assert_eq!(shown(glowing, 0.2, 0.0, e), WHITE);
    assert_eq!(shown(still(), 0.2, 0.0, e), WHITE);
    // A spell's darkening dims them, but not the spell's own particles.
    // Lavapipe rounds the half way down where Metal rounds it up: a unit either way.
    let dimmed = shown(still(), 1.0, 0.5, e);
    assert!(
        dimmed[..3].iter().all(|c| c.abs_diff(188) <= 1) && dimmed[3] == 255,
        "{dimmed:?}"
    );
    let own = EmitterRow {
        flags: e.flags | EMITTER_UNDIMMED,
        ..e
    };
    assert_eq!(shown(still(), 1.0, 0.5, own), WHITE);
    assert!(shown(lit, 0.5, 0.5, e)[0] < half[0]);
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_field_spawns_on_the_cells_its_mask_and_its_light_allow() {
    let Some(gpu) = gpu() else { return };
    // Many a second and long-lived, so every cell that spawns has one at any moment.
    let steady = KindRow {
        emission: [4.0, 0.0, 2.0, 2.0],
        ..still()
    };
    let field = |spawn: u16, light: [f32; 2]| EmitterRow {
        flags: emitter_flags(EMITTER_FIELD, spawn, 1.0),
        field: [4.0, 4.0, light[0], light[1]],
        ..emitter(0, 3, [0.0, 0.0])
    };
    let everywhere = [0.0, f32::MAX];
    let all = picture(&gpu, &[with(steady, field(1, everywhere))]);
    assert_eq!(cells(&all).len(), 16);
    // Only the cells with the second bit: (1, 2) and (3, 0).
    let mut some = with(steady, field(1 | 2, everywhere));
    let mask = some.particles.mask.as_mut().unwrap();
    mask.bits.fill(1);
    (mask.bits[2 * (2 * 4 + 1)], mask.bits[2 * 3]) = (3, 3);
    assert_eq!(cells(&picture(&gpu, &[some])), [(3, 0), (1, 2)]);
    // Only where the light is strong: one cell.
    let mut bright = with(steady, field(1, [0.9, f32::MAX]));
    light(0.4, 1.0).put(&mut bright);
    assert_eq!(
        cells(&picture(&gpu, std::slice::from_ref(&bright))),
        [(1, 2)]
    );
    bright.particles.emitters = Some(vec![field(1, [0.0, 0.5])]);
    assert_eq!(cells(&picture(&gpu, &[bright])).len(), 15);
    // A field narrower than the mask keeps to its own rectangle.
    let narrow = EmitterRow {
        field: [2.0, 1.0, 0.0, f32::MAX],
        ..field(1, everywhere)
    };
    let narrow = EmitterRow {
        origin: [1.0, 3.0],
        ..narrow
    };
    assert_eq!(
        cells(&picture(&gpu, &[with(steady, narrow)])),
        [(1, 3), (2, 3)]
    );
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_field_tests_the_field_light_not_the_drawn_light() {
    let Some(gpu) = gpu() else { return };
    let steady = KindRow {
        emission: [4.0, 0.0, 2.0, 2.0],
        ..still()
    };
    let field = EmitterRow {
        flags: emitter_flags(EMITTER_FIELD, 1, 1.0),
        field: [4.0, 4.0, 0.9, f32::MAX],
        ..emitter(0, 3, [0.0, 0.0])
    };
    // Bright as drawn everywhere, but the field light is bright at (1, 2) alone.
    // Fully lit, not overbright: overbright light leaves the test map's cells not black.
    let mut frame = with(steady, field);
    lights([1.0, 1.0], [0.5, 3.0]).put(&mut frame);
    assert_eq!(
        cells(&picture(&gpu, std::slice::from_ref(&frame))),
        [(1, 2)]
    );
    // Dim as drawn, and a bright field light everywhere.
    lights([0.2, 0.2], [3.0, 3.0]).put(&mut frame);
    assert_eq!(cells(&picture(&gpu, &[frame])).len(), 16);
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_lists_grow_and_what_a_frame_does_not_carry_stays() {
    let Some(gpu) = gpu() else { return };
    let first = with(still(), burst_at(0, 1, [1.0, 2.0], 0.0));
    // A frame with nothing new of the particles: they stay as they were.
    let mut idle = frame();
    idle.particles.mask = None;
    assert_eq!(
        cells(&picture(&gpu, &[first.clone(), idle.clone()])),
        [(1, 2)]
    );
    // Far more rows than the buffers held, and more kinds: the last emitter is of the last.
    let mut many = idle.clone();
    let mut rows: Vec<_> = (0..500).map(|i| burst_at(0, i, [9.0, 9.0], 0.0)).collect();
    rows.push(burst_at(39, 1, [3.0, 3.0], 0.0));
    many.particles.kinds = Some(vec![still(); 40]);
    many.particles.emitters = Some(rows);
    assert_eq!(
        cells(&picture(&gpu, &[first.clone(), many.clone()])),
        [(3, 3)]
    );
    // An empty list draws nothing.
    let mut none = idle;
    none.particles.emitters = Some(Vec::new());
    assert!(cells(&picture(&gpu, &[first, many, none])).is_empty());
}

#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_chain_is_drawn_level_by_level() {
    let Some(gpu) = gpu() else { return };
    // A drop that stands a second on its cell, then four rings a cell out, each on a side.
    let drop = KindRow {
        emission: [0.0, 1.0, 1.0, 1.0],
        flags: [still().flags[0], 1, 2, 0],
        ..still()
    };
    let ring = KindRow {
        emission: [0.0, 4.0, 10.0, 10.0],
        ring: [1.0, 1.0, 0.0, 0.0],
        shape: [0.0, 0.0, 0.25, 0.25],
        flags: [still().flags[0] | KIND_RING, 1, 0, 0],
        ..still()
    };
    let mut frame = frame();
    frame.particles.kinds = Some(vec![drop, ring]);
    frame.particles.emitters = Some(vec![burst_at(0, 6, [1.0, 1.0], 0.5)]);
    frame.particles.params.chain_depth = 1;
    // At 1.0 the drop is there; at 2.0 it is gone and its four small rings are about it.
    assert_eq!(
        cells(&picture(&gpu, std::slice::from_ref(&frame))),
        [(1, 1)]
    );
    frame.map.params.time = 2.0;
    let after = picture(&gpu, std::slice::from_ref(&frame));
    let lit = after.iter().filter(|p| **p != BLACK).count();
    // Four rings of one pixel each, anywhere on the pixel grid: each in up to four pixels.
    assert!((1..=16).contains(&lit), "{lit} pixels");
    assert_eq!(cell(&after, 1, 1), BLACK);
    // Cut at depth 0, the follow-ups are not drawn.
    frame.particles.params.chain_depth = 0;
    assert!(picture(&gpu, &[frame]).iter().all(|p| *p == BLACK));
}

/// The stress measurement of the design's sections 10 and 11, on whatever device the tests
/// have: frames of 1920 by 1080 (160 by 45 cells of 12 by 24 pixels, every glyph all ink, the
/// worst there is for fill), drawn sixty times and read back once. Not a test of anything:
/// `cargo test -p ascmearc-render --lib -- --ignored --nocapture particle_stress`
/// prints the table.
#[test]
#[ignore = "a measurement: run it by name"]
fn particle_stress() {
    let Some(gpu) = gpu() else { return };
    const VIEW: [u32; 2] = [160, 45];
    const CELL: [u32; 2] = [12, 24];
    const FRAMES: u32 = 60;
    let size = [VIEW[0] * CELL[0], VIEW[1] * CELL[1]];
    let pixels = size.map(|side| side as f32);
    let cells = VIEW[0] * VIEW[1];
    let ink = Bitmap {
        size: [CELL[0] * 2, CELL[1]],
        pixels: [vec![0; CELL[0] as usize], vec![255; CELL[0] as usize]]
            .concat()
            .repeat(CELL[1] as usize),
    };
    let base = || {
        let mut frame = Frame {
            atlas: Some(Atlas {
                crisp: ink.clone(),
                smooth: ink.clone(),
                sdf: ink.clone(),
                chars: Vec::new(),
            }),
            map: Console {
                params: ConsoleParams {
                    cell_size: CELL.map(|side| side as f32),
                    clip_max: pixels,
                    grid_size: VIEW,
                    atlas_columns: 2,
                    supersample: 1,
                    time: 100.0,
                    ..ConsoleParams::default()
                },
                cells: Some(Cells {
                    size: VIEW,
                    glyphs: vec![0; cells as usize * 4],
                    fg: BLACK.repeat(cells as usize),
                    bg: BLACK.repeat(cells as usize),
                    anims: vec![0; cells as usize * 4],
                    snow: Vec::new(),
                    shiny: Vec::new(),
                }),
            },
            ..Frame::default()
        };
        frame.particles.params = ParticleParams {
            clip_max: pixels,
            cell_size: CELL.map(|side| side as f32),
            atlas_columns: 2,
            supersample: 1,
            ..ParticleParams::default()
        };
        frame.particles.mask = Some(seen(VIEW[0], VIEW[1]));
        frame
    };
    // A field over the whole view: `alive` particles a cell at any moment, each a second
    // old at most, wandering in its cell, at `scale`.
    let field = |alive: f32, scale: f32, kind: u32, span: [f32; 2]| {
        let row = KindRow {
            emission: [alive, 0.0, 1.0, 1.0],
            spawn: [0.0, 0.0, 0.5, 0.5],
            shape: [0.3, 0.3, scale, scale],
            alpha_a: [0.0, 0.5, 0.5, 0.0],
            ..still()
        };
        let emitter = EmitterRow {
            span,
            flags: emitter_flags(EMITTER_FIELD, 1, 1.0),
            field: [VIEW[0] as f32, VIEW[1] as f32, 0.0, f32::MAX],
            ..emitter(kind, 3, [0.0, 0.0])
        };
        (row, emitter)
    };
    let always = [f32::NEG_INFINITY, f32::INFINITY];
    let per_cell = |particles: f32| particles / cells as f32;
    let time = |label: &str, fields: &[(KindRow, EmitterRow)]| {
        let mut frame = base();
        frame.particles.kinds = Some(fields.iter().map(|f| f.0).collect());
        frame.particles.emitters = Some(fields.iter().map(|f| f.1).collect());
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        renderer.take(&mut frame);
        let target = Offscreen::new(&gpu, size);
        // Once to warm up, read back so the device has finished.
        renderer.draw(target.view(), size);
        let shown = target.read(&gpu).unwrap();
        let lit = shown.as_chunks::<4>().0.iter().filter(|p| p[0] > 0).count();
        let start = std::time::Instant::now();
        for _ in 0..FRAMES {
            renderer.draw(target.view(), size);
        }
        target.read(&gpu).unwrap();
        let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES);
        let instances: u64 = (renderer.particles.list.iter())
            .map(|d| u64::from(d.instances))
            .sum();
        let share = lit as f64 / (size[0] * size[1]) as f64;
        println!(
            "{label:<44} {instances:>10} instances {ms:>8.2} ms/frame  ({share:.2} of the pixels inked)"
        );
    };
    println!(
        "particle stress, {}x{} offscreen, 4 samples a pixel:",
        size[0], size[1]
    );
    time("no particles", &[]);
    for (live, name) in [(100_000.0, "100 000 live"), (1_000_000.0, "1 000 000 live")] {
        for scale in [0.25, 1.0] {
            let label = format!("{name}, scale {scale}");
            time(&label, &[field(per_cell(live), scale, 0, always)]);
        }
    }
    // The shipped budgets of the limits file at the medium amount: 2 000 000 instances, of
    // which the live ones cover the view four times over (`fill = 4.0`); the rest are slots
    // of an emitter that stopped long ago, each a hash and a quad of no size.
    let dead = 2_000_000.0 - 5.0 * cells as f32;
    time(
        "the budget: 2 000 000 instances, fill 4.0",
        &[
            field(4.0, 1.0, 0, always),
            field(per_cell(dead) - 1.0, 1.0, 1, [-9.0, -8.0]),
        ],
    );
    time(
        "2 000 000 instances, none alive",
        &[field(per_cell(2_000_000.0) - 1.0, 1.0, 0, [-9.0, -8.0])],
    );
}

/// A picture of the pipeline for a reviewer, since nothing in the game draws through it yet:
/// with `ASCMEARC_PARTICLE_DEMO=DIR`, sixty frames (three seconds) of a made-up scene as PNGs
/// in DIR. Rain over open ground, cut at a roof's edge; under the roof two sconces and drips
/// with their rings; fireworks (a chain three deep), gathering mana, and arcing sparks.
/// `cargo test -p ascmearc-render --lib -- --ignored particle_demo`.
#[test]
#[ignore = "a picture for review: run it by name"]
fn particle_demo() {
    let Ok(dir) = std::env::var("ASCMEARC_PARTICLE_DEMO") else {
        return;
    };
    let Some(gpu) = gpu() else { return };
    const VIEW: [u32; 2] = [40, 16];
    const CELL: [u32; 2] = [12, 24];
    const ROOF: u32 = 28;
    const SKY: u8 = 2;
    const ROOFED: u8 = 16;
    let size = [VIEW[0] * CELL[0], VIEW[1] * CELL[1]];
    let pixels = size.map(|side| side as f32);
    let cells = (VIEW[0] * VIEW[1]) as usize;
    // Seven glyphs drawn by hand: nothing, a dot, a tick, a bar, a plus, a ring, a shade.
    let ink = |slot: u32, x: i32, y: i32| -> bool {
        let (dx, dy) = (x - 6, y - 12);
        match slot {
            1 => dx.abs() <= 1 && dy.abs() <= 1,
            2 => (0..2).contains(&dx) && (-8..-2).contains(&dy),
            3 => (0..2).contains(&dx),
            4 => (dx.abs() <= 3 && dy.abs() < 1) || (dx.abs() < 1 && dy.abs() <= 3),
            5 => (9..=20).contains(&(dx * dx + dy * dy)),
            6 => (x + y) % 3 == 0,
            _ => false,
        }
    };
    let mut atlas = Vec::new();
    for y in 0..CELL[1] as i32 {
        for slot in 0..7 {
            atlas.extend((0..CELL[0] as i32).map(|x| if ink(slot, x, y) { 255 } else { 0 }));
        }
    }
    let atlas = Bitmap {
        size: [CELL[0] * 7, CELL[1]],
        pixels: atlas,
    };
    let roofed = |i: usize| i as u32 % VIEW[0] >= ROOF;
    let ground: Vec<u8> = (0..cells)
        .flat_map(|i| {
            if roofed(i) {
                [38, 34, 30, 255]
            } else {
                [14, 20, 16, 255]
            }
        })
        .collect();
    let mut light = Vec::new();
    for i in 0..((VIEW[0] + 2) * (VIEW[1] + 2)) as usize {
        let level: f32 = if i as u32 % (VIEW[0] + 2) > ROOF {
            0.55
        } else {
            1.0
        };
        light.extend([level, level, level, 1.0].map(f32::to_ne_bytes).concat());
    }
    let all = kinds();
    let glyphs = |kind: KindRow, glyphs: [u32; 4]| KindRow { glyphs, ..kind };
    let hue = |kind: KindRow, rgb: [f32; 3]| KindRow {
        colors: [[rgb[0], rgb[1], rgb[2], 1.0]; 4],
        ..kind
    };
    let drop = KindRow {
        emission: [0.9, 0.0, 0.098, 0.14],
        ..hue(glyphs(all[2], [3, 0, 0, 0]), [0.36, 0.47, 0.58])
    };
    let drip = KindRow {
        emission: [0.15, 0.0, 0.3, 0.3],
        flags: [all[9].flags[0], 1, 11, 0],
        ..hue(glyphs(all[9], [2, 0, 0, 0]), [0.4, 0.55, 0.7])
    };
    let rows = vec![
        glyphs(all[0], [2 | 1 << 16, 1, 0, 0]),
        all[1],
        drop,
        hue(all[3], [0.6, 0.3, 1.0]),
        all[4],
        glyphs(all[5], [2, 0, 0, 0]),
        glyphs(all[6], [4 | 4 << 16, 1, 0, 0]),
        hue(all[7], [1.0, 0.5, 0.15]),
        hue(glyphs(all[8], [6, 0, 0, 0]), [0.3, 0.28, 0.26]),
        drip,
        hue(glyphs(all[10], [5, 0, 0, 0]), [0.4, 0.55, 0.7]),
        all[11],
    ];
    let field = |kind: u32, spawn: u8| EmitterRow {
        flags: emitter_flags(EMITTER_FIELD, u16::from(spawn), 1.0),
        field: [VIEW[0] as f32, VIEW[1] as f32, 0.0, f32::MAX],
        ..emitter(kind, u64::from(kind) + 90, [0.0, 0.0])
    };
    let mut emitters = vec![
        emitter(0, 1, [31.0, 5.0]),
        emitter(0, 2, [36.0, 5.0]),
        field(2, 1 | SKY),
        field(9, 1 | ROOFED),
        emitter(11, 3, [22.0, 12.0]),
    ];
    for i in 0..5 {
        let start = 0.2 + 0.5 * i as f32;
        emitters.push(burst_at(3, 40 + i, [33.0, 11.0], start));
        let at = [6.0 + 3.5 * i as f32, 13.0];
        emitters.push(burst_at(5, 60 + i, at, start));
    }
    emitters.sort_by_key(|e| e.kind);
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    let target = Offscreen::new(&gpu, size);
    std::fs::create_dir_all(&dir).unwrap();
    for step in 0..60 {
        let mut frame = Frame {
            atlas: (step == 0).then(|| Atlas {
                crisp: atlas.clone(),
                smooth: atlas.clone(),
                sdf: atlas.clone(),
                chars: Vec::new(),
            }),
            map: Console {
                params: ConsoleParams {
                    cell_size: CELL.map(|side| side as f32),
                    clip_max: pixels,
                    grid_size: VIEW,
                    atlas_columns: 7,
                    supersample: 1,
                    time: step as f32 / 20.0,
                    ..ConsoleParams::default()
                },
                cells: (step == 0).then(|| Cells {
                    size: VIEW,
                    glyphs: vec![0; cells * 4],
                    fg: ground.clone(),
                    bg: ground.clone(),
                    anims: vec![0; cells * 4],
                    snow: Vec::new(),
                    shiny: Vec::new(),
                }),
            },
            ..Frame::default()
        };
        if step == 0 {
            TestLight::Grid(LightGrid {
                size: [VIEW[0] + 2, VIEW[1] + 2],
                light: light.clone(),
                flags: [1, 128, 0, 0].repeat(light.len() / 16),
            })
            .put(&mut frame);
        }
        frame.post.bloom = true;
        frame.particles.params = ParticleParams {
            clip_max: pixels,
            cell_size: CELL.map(|side| side as f32),
            atlas_columns: 7,
            supersample: 1,
            glow_gain: 1.0,
            chain_depth: 3,
            ..ParticleParams::default()
        };
        // Everything but the parameters crosses once: after it the frames carry the time alone.
        if step == 0 {
            frame.particles.kinds = Some(rows.clone());
            frame.particles.emitters = Some(emitters.clone());
            frame.particles.mask = Some(CellMask {
                size: VIEW,
                bits: (0..cells)
                    .flat_map(|i| [1 | if roofed(i) { ROOFED } else { SKY }, 0])
                    .collect(),
            });
        }
        renderer.take(&mut frame);
        renderer.draw(target.view(), size);
        let path = std::path::Path::new(&dir).join(format!("frame-{step:04}.png"));
        let rgba = image::ExtendedColorType::Rgba8;
        image::save_buffer(path, &target.read(&gpu).unwrap(), size[0], size[1], rgba).unwrap();
    }
}
