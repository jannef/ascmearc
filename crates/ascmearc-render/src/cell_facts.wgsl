// What the GPU knows about a cell: the raw perceived facts the CPU sends, read exactly at a cell
// or its neighbours (`cell_facts.rs` packs these structs and holds them against this file). One
// plane for each grid the CPU sends over, each a storage buffer with its size in front: the
// console's cells, the map's light over the grid and a cell round it (its flags apart, as they
// are sent more often and read alone most), its solid cells over the grid and `SOLID_MARGIN`
// round it, and the particles' mask over its own. Every shader reads them
// through the accessors here, which name every word and bit; off a plane every fact is 0. What
// spreads or is read between cells is a texture a pass makes from these (docs/dev/rendering.md,
// "Cell facts").

// The console's cells (`Cells`), the map's and the UI's.
struct DrawFacts {
    // The atlas slot, running water's flow, and the depth blur.
    glyph: u32,
    // The glyph's and the background's sRGB colour, and their alpha.
    fg: u32,
    bg: u32,
    // The animation table's entry plus one (0 still), its phase, the glow, and the heat haze.
    anim: u32,
    // The snow's depth and what it does to the glyph, then the glyph's and the background's
    // noise profile plus one, the glyph's with `PETALS`.
    ground: u32,
}

struct DrawPlane {
    size: vec2<u32>,
    cells: array<DrawFacts>,
}

// The lights of the map's light's table that reach a cell (a bit each) and the shares it takes
// (`LightCells::reach`), apart from the rest as the lights read them for every pixel.
struct ReachPlane {
    size: vec2<u32>,
    cells: array<array<u32, 4>>,
}

// The rest of the map's light (`LightCells`), which the compose pass and the highlights read.
struct LightFacts {
    // The steady light, and the sky's (its alpha: the GPU shades it).
    base: array<f32, 3>,
    sky: array<f32, 4>,
    // The share of the steady light a running ease starts from, unorm.
    ease: u32,
}

struct LightPlane {
    size: vec2<u32>,
    cells: array<LightFacts>,
}

// The map's solid cells (`Solid`).
struct SolidFacts {
    // Solid, the cell's own air, and the air a terrain gives (`air_word`).
    cell: u32,
    // The creature's glyph, what the grid's glyph casts, and where in the cell the creature is.
    stands: u32,
}

struct SolidPlane {
    size: vec2<u32>,
    cells: array<SolidFacts>,
}

// A word a cell: the map's light's flags (`Light::flags`: the flags of `light_table.wgsl`, the
// colour saturation, and the field light), and the particles' cell mask (`CellMask`, 16 bits).
struct WordPlane {
    size: vec2<u32>,
    cells: array<u32>,
}

@group(1) @binding(9) var<storage, read> flag_facts: WordPlane;
@group(1) @binding(14) var<storage, read> solid_facts: SolidPlane;
@group(1) @binding(15) var<storage, read> draw_facts: DrawPlane;
@group(1) @binding(17) var<storage, read> mask_facts: WordPlane;
@group(1) @binding(18) var<storage, read> light_facts: LightPlane;
// The sRGB standard's decode of every byte, correctly rounded (`cell_facts.rs`'s `srgb_table`).
@group(1) @binding(19) var<storage, read> srgb_table: array<f32, 256>;
@group(1) @binding(20) var<storage, read> reach_facts: ReachPlane;

const BYTE: u32 = 0xffu;
const SLOT_BITS: u32 = 0xffffu;
const FLOW_SHIFT: u32 = 16u;
const BLUR_SHIFT: u32 = 24u;
const PHASE_SHIFT: u32 = 8u;
const GLOW_SHIFT: u32 = 16u;
const HAZE_SHIFT: u32 = 24u;
const SNOW_MODE_SHIFT: u32 = 8u;
const GLYPH_NOISE_SHIFT: u32 = 16u;
const BG_NOISE_SHIFT: u32 = 24u;
// The glyph's profile byte's flag for petals (`ui::PETALS`), and the profile below it.
const PETALS: u32 = 0x80u;
const NOISE_BITS: u32 = 0x7fu;
const SATURATION_SHIFT: u32 = 8u;
const FIELD_SHIFT: u32 = 16u;
const SOLID_BIT: u32 = 1u;
const OWN_AIR_SHIFT: u32 = 8u;
const AIR_WORD_SHIFT: u32 = 16u;
const CASTS_SHIFT: u32 = 16u;
const PLACE_SHIFT: u32 = 24u;
// The casts byte (`Solid::casts`): how tall it stands in quarter cells, its join group
// (`CAST_JOIN` times it), and a drop shadow.
const CAST_HEIGHT: u32 = 31u;
const CAST_JOIN: u32 = 96u;
const CAST_DROP: u32 = 128u;

// Cell `c`'s index in a plane of `size` cells, or -1 off it.
fn facts_index(size: vec2<u32>, c: vec2<i32>) -> i32 {
    // A cell left of or above the plane is past its end as unsigned.
    return select(-1, c.y * i32(size.x) + c.x, all(vec2<u32>(c) < size));
}

// An 8-bit sRGB colour as the sRGB standard decodes it (an `Rgba8UnormSrgb` texel's decode,
// which hardware may approximate): linear colour, alpha as is.
fn srgb_texel(word: u32) -> vec4<f32> {
    let rgb = vec3(word, word >> 8u, word >> 16u) & vec3(BYTE);
    let c = vec3(srgb_table[rgb.r], srgb_table[rgb.g], srgb_table[rgb.b]);
    return vec4(c, unpack4x8unorm(word).a);
}

// --- The console's cells ---

fn draw_size() -> vec2<i32> {
    return vec2<i32>(draw_facts.size);
}

// Console grid cell `c`, read once for all its facts (each of the accessors below); none off
// the grid.
fn draw_cell(c: vec2<i32>) -> DrawFacts {
    let i = facts_index(draw_facts.size, c);
    if i < 0 {
        return DrawFacts();
    }
    return draw_facts.cells[i];
}

// The atlas slot, running water's flow byte (`flow_byte` in water.rs), and the depth blur's
// steps.
fn cell_slot(d: DrawFacts) -> u32 {
    return d.glyph & SLOT_BITS;
}

fn cell_flow(d: DrawFacts) -> u32 {
    return (d.glyph >> FLOW_SHIFT) & BYTE;
}

fn cell_blur(d: DrawFacts) -> u32 {
    return d.glyph >> BLUR_SHIFT;
}

// The glyph's and the background's colour, linear, and their alpha.
fn cell_fg(d: DrawFacts) -> vec4<f32> {
    return srgb_texel(d.fg);
}

fn cell_bg(d: DrawFacts) -> vec4<f32> {
    return srgb_texel(d.bg);
}

// The animation table's entry plus one (0 still), and its phase in 1/256 cycles.
fn cell_anim(d: DrawFacts) -> u32 {
    return d.anim & BYTE;
}

fn cell_phase(d: DrawFacts) -> u32 {
    return (d.anim >> PHASE_SHIFT) & BYTE;
}

// How much the glyph glows, and the heat haze's strength, 0 to 1.
fn cell_glow(d: DrawFacts) -> f32 {
    return f32((d.anim >> GLOW_SHIFT) & BYTE) / 255.0;
}

fn cell_haze(d: DrawFacts) -> f32 {
    return f32(d.anim >> HAZE_SHIFT) / 255.0;
}

// The snow's depth in 2 mm, and what it does to the glyph (`Cells::ground`).
fn cell_snow(d: DrawFacts) -> vec2<u32> {
    return vec2(d.ground & BYTE, (d.ground >> SNOW_MODE_SHIFT) & BYTE);
}

// The glyph's noise profile plus one (0 none), whether it is petals', and the background's.
fn cell_glyph_noise(d: DrawFacts) -> u32 {
    return (d.ground >> GLYPH_NOISE_SHIFT) & NOISE_BITS;
}

fn cell_petals(d: DrawFacts) -> bool {
    return ((d.ground >> GLYPH_NOISE_SHIFT) & PETALS) != 0u;
}

fn cell_bg_noise(d: DrawFacts) -> u32 {
    return d.ground >> BG_NOISE_SHIFT;
}

// --- The map's light (light grid cell `t`) ---

fn light_size() -> vec2<i32> {
    return vec2<i32>(flag_facts.size);
}

fn light_word(t: vec2<i32>) -> u32 {
    let i = facts_index(flag_facts.size, t);
    return select(0u, flag_facts.cells[max(i, 0)], i >= 0);
}

// The flags (`LIT`, `OPAQUE`, ... in `light_table.wgsl`).
fn light_flags(t: vec2<i32>) -> u32 {
    return light_word(t) & BYTE;
}

// The colour saturation, 0 to 1.
fn light_saturation(t: vec2<i32>) -> f32 {
    return f32((light_word(t) >> SATURATION_SHIFT) & BYTE) / 255.0;
}

// The field light, in steps of `FIELD_LIGHT_SCALE`.
fn light_field(t: vec2<i32>) -> u32 {
    return light_word(t) >> FIELD_SHIFT;
}

// The lights that reach the cell, a bit each in x, y, and z, and their shares in w
// (`reach_shares`).
fn light_reach(t: vec2<i32>) -> vec4<u32> {
    let i = facts_index(reach_facts.size, t);
    if i < 0 {
        return vec4(0u);
    }
    let r = reach_facts.cells[i];
    return vec4(r[0], r[1], r[2], r[3]);
}

fn reached(reach: vec4<u32>, i: u32) -> bool {
    return (reach[i >> 5u] & (1u << (i & 31u))) != 0u;
}

// The share of the lights' red, green, and blue the cell takes, and of a free light's light
// (alpha): a byte each, over 128.
fn reach_shares(reach: vec4<u32>) -> vec4<f32> {
    return unpack4x8unorm(reach.w) * (255.0 / 128.0);
}

fn light_base(t: vec2<i32>) -> vec3<f32> {
    let i = facts_index(light_facts.size, t);
    if i < 0 {
        return vec3(0.0);
    }
    let b = light_facts.cells[i].base;
    return vec3(b[0], b[1], b[2]);
}

fn light_sky(t: vec2<i32>) -> vec4<f32> {
    let i = facts_index(light_facts.size, t);
    if i < 0 {
        return vec4(0.0);
    }
    let s = light_facts.cells[i].sky;
    return vec4(s[0], s[1], s[2], s[3]);
}

fn light_ease(t: vec2<i32>) -> vec3<f32> {
    let i = facts_index(light_facts.size, t);
    return unpack4x8unorm(select(0u, light_facts.cells[max(i, 0)].ease, i >= 0)).rgb;
}

// --- The map's solid cells (solid grid cell `s`) ---

fn solid_size() -> vec2<i32> {
    return vec2<i32>(solid_facts.size);
}

fn solid_word(s: vec2<i32>) -> u32 {
    let i = facts_index(solid_facts.size, s);
    return select(0u, solid_facts.cells[max(i, 0)].cell, i >= 0);
}

fn stands_word(s: vec2<i32>) -> u32 {
    let i = facts_index(solid_facts.size, s);
    return select(0u, solid_facts.cells[max(i, 0)].stands, i >= 0);
}

fn is_solid(s: vec2<i32>) -> bool {
    return (solid_word(s) & SOLID_BIT) != 0u;
}

// The cell's own air, 0 to 1.
fn own_air(s: vec2<i32>) -> f32 {
    return f32((solid_word(s) >> OWN_AIR_SHIFT) & BYTE) / 255.0;
}

// The air a terrain gives there (`air_word`); 0 off the plane: a shut cell out of sight.
fn air_word(s: vec2<i32>) -> u32 {
    return solid_word(s) >> AIR_WORD_SHIFT;
}

// How tall what the grid's glyph there stands for the sky's shadows, in quarter cells.
fn cast_height(s: vec2<i32>) -> u32 {
    return (stands_word(s) >> CASTS_SHIFT) & CAST_HEIGHT;
}

// The join group of its shadows times `Solid`'s `CAST_JOIN` (0 for none).
fn cast_join(s: vec2<i32>) -> u32 {
    return (stands_word(s) >> CASTS_SHIFT) & CAST_JOIN;
}

// It stands on an open cell and casts a drop shadow.
fn casts_drop(s: vec2<i32>) -> bool {
    return ((stands_word(s) >> CASTS_SHIFT) & CAST_DROP) != 0u;
}

// The glyph of the creature there (or of a caster out of sight), and where in the cell the
// creature stands, a nibble each way (x the low one; 0 for none).
fn creature_glyph(s: vec2<i32>) -> u32 {
    return stands_word(s) & SLOT_BITS;
}

fn creature_place(s: vec2<i32>) -> u32 {
    return stands_word(s) >> PLACE_SHIFT;
}

// --- The particles' mask (mask cell `m`) ---

fn mask_bits(m: vec2<i32>) -> u32 {
    let i = facts_index(mask_facts.size, m);
    return select(0u, mask_facts.cells[max(i, 0)], i >= 0);
}
