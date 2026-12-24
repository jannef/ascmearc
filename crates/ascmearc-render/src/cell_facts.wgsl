// What the GPU knows about a cell: the raw perceived facts the CPU sends, read exactly at a cell
// or its neighbours (`cell_facts.rs` packs these structs and holds them against this file). One
// plane for each grid the CPU sends over, each a storage buffer with its size in front, and how
// many of its columns and rows come before the console's first (said by the light's flags and the
// solid cells, 0 in the others): the console's cells, the map's light over the grid and a margin round it (its flags apart, as they
// are sent more often and read alone most), its solid cells over the grid and as far round it as
// shadows come from (`Solid`), and the particles' mask over its own. Every shader reads them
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
    // The animation table's entry plus one (0 still), its phase, the glow, and `HIDDEN`.
    anim: u32,
    // The snow's depth and what it does to the glyph, then the glyph's and the background's
    // noise profile plus one, the glyph's with `PETALS`.
    ground: u32,
    // How far the snow is packed, unorm, and the quarters where its ground meets another, and
    // how damp it is, unorm; the last byte none.
    tread: u32,
    // The blood or char on it: its sRGB colour, and how much of the ground it hides.
    stain: u32,
}

struct DrawPlane {
    size: vec2<u32>,
    before: vec2<u32>,
    cells: array<DrawFacts>,
}

// The lights of the map's light's table that reach a cell (a bit each) and the shares it takes
// (`LightCells::reach`), apart from the rest as the lights read them for every pixel.
struct ReachPlane {
    size: vec2<u32>,
    before: vec2<u32>,
    cells: array<array<u32, 4>>,
}

// The rest of the map's light (`LightCells`), which the compose pass and the highlights read.
struct LightFacts {
    // The steady light, and the sky's (its alpha whether the game shades it: `LightCells::sky`).
    base: array<f32, 3>,
    sky: array<f32, 4>,
    // The share of the steady light a running ease starts from, unorm.
    ease: u32,
}

struct LightPlane {
    size: vec2<u32>,
    before: vec2<u32>,
    cells: array<LightFacts>,
}

// The map's solid cells (`Solid`).
struct SolidFacts {
    // Solid, how many percent its cast height varies (`Solid::height_noise`, 0 to 100), the
    // cell's own air, and the air a terrain gives (`air_word`).
    cell: u32,
    // The creature's glyph, what the grid's glyph casts, and where in the cell the creature is.
    stands: u32,
    // How hot the cell is in sight, a byte (`Solid::heat`), and the glyph that casts there where
    // the console draws none (`Solid::cast_glyphs`).
    heat: u32,
}

struct SolidPlane {
    size: vec2<u32>,
    before: vec2<u32>,
    cells: array<SolidFacts>,
}

// The map's light's flags (`Light::flags`: `LIT` and the rest, the colour saturation, and the
// field light), a word a cell; and the particles' cell mask (`CellMask`), a
// half word a cell, the first cell's lowest. A module declares the flags' binding,
// `flag_facts` (`shaders.rs`).
struct WordPlane {
    size: vec2<u32>,
    before: vec2<u32>,
    cells: array<u32>,
}

@group(1) @binding(14) var<storage, read> solid_facts: SolidPlane;
@group(1) @binding(15) var<storage, read> draw_facts: DrawPlane;
@group(1) @binding(17) var<storage, read> mask_facts: WordPlane;
@group(1) @binding(18) var<storage, read> light_facts: LightPlane;
// The sRGB standard's decode of every byte, correctly rounded (`cell_facts.rs`'s `srgb_table`).
@group(1) @binding(19) var<storage, read> srgb_table: array<f32, 256>;
@group(1) @binding(20) var<storage, read> reach_facts: ReachPlane;

const BYTE: u32 = 0xffu;
const HALF_WORD: u32 = 0xffffu;
const SLOT_BITS: u32 = 0xffffu;
const FLOW_SHIFT: u32 = 16u;
const BLUR_SHIFT: u32 = 24u;
const PHASE_SHIFT: u32 = 8u;
const GLOW_SHIFT: u32 = 16u;
const HIDDEN_SHIFT: u32 = 24u;
// The glyph is not drawn (`HIDDEN` in the engine's `layers.rs`).
const HIDDEN: u32 = 1u;
const SNOW_MODE_SHIFT: u32 = 8u;
const GLYPH_NOISE_SHIFT: u32 = 16u;
const BG_NOISE_SHIFT: u32 = 24u;
const MEETS_SHIFT: u32 = 8u;
const DAMP_SHIFT: u32 = 16u;
const STAIN_SHARE_SHIFT: u32 = 24u;
// The glyph's profile byte's flag for petals (`ui::PETALS`), and the profile below it.
const PETALS: u32 = 0x80u;
const NOISE_BITS: u32 = 0x7fu;
// The map's light's flags (`render/lighting.rs` in the client): the cell is in sight; it is a wall
// or as opaque; another glyph is on it; it is terrain the player knows to stop light; it is a
// solid feature set in a wall (a wall torch), whose background is lit as the wall is; it is out of
// sight, seen in the dark by a spell effect or a burning missile over it this frame; a creature
// stands there, shown or not, and shades the light behind it; a thing the player knows stands
// there whose glyph's ink casts its shadow. `IN_WALL` on a cell not lit: open, and remembered.
const LIT: u32 = 1u;
const OPAQUE: u32 = 2u;
const OCCUPIED: u32 = 4u;
const BLOCKS: u32 = 8u;
const IN_WALL: u32 = 16u;
const MARKED: u32 = 32u;
const CASTER: u32 = 64u;
const FOOTPRINT: u32 = 128u;
const SATURATION_SHIFT: u32 = 8u;
const FIELD_SHIFT: u32 = 16u;
const SOLID_BIT: u32 = 1u;
const HEIGHT_NOISE_SHIFT: u32 = 1u;
const HEIGHT_NOISE_BITS: u32 = 0x7fu;
const OWN_AIR_SHIFT: u32 = 8u;
const AIR_WORD_SHIFT: u32 = 16u;
const CASTS_SHIFT: u32 = 16u;
const PLACE_SHIFT: u32 = 24u;
const CAST_GLYPH_SHIFT: u32 = 16u;
const NIBBLE: u32 = 15u;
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

// The atlas slot of the glyph as it is drawn (a hidden one's is slot 0, the blank), and of the
// one that stands there, hidden or not.
fn cell_slot(d: DrawFacts) -> u32 {
    let hidden = ((d.anim >> HIDDEN_SHIFT) & HIDDEN) != 0u;
    return select(standing_slot(d), 0u, hidden);
}

fn standing_slot(d: DrawFacts) -> u32 {
    return d.glyph & SLOT_BITS;
}

// Running water's flow byte (`flow_byte` in water.rs), and the depth blur's steps.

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

// How much the glyph glows, 0 to 1.
fn cell_glow(d: DrawFacts) -> f32 {
    return f32((d.anim >> GLOW_SHIFT) & BYTE) / 255.0;
}

// The snow's depth in 2 mm, and what it does to the glyph (`Cells::ground`).
fn cell_snow(d: DrawFacts) -> vec2<u32> {
    return vec2(d.ground & BYTE, (d.ground >> SNOW_MODE_SHIFT) & BYTE);
}

// How far the snow is packed, from as it fell (0) to trodden firm (1).
fn cell_trodden(d: DrawFacts) -> f32 {
    return f32(d.tread & BYTE) / 255.0;
}

// The quarters of it that touch another ground its own blends with, a bit each: left and right,
// then the lower two.
fn cell_meets(d: DrawFacts) -> u32 {
    return (d.tread >> MEETS_SHIFT) & BYTE;
}

// How damp the ground is after rain or a thaw, dry (0) to soaked (1).
fn cell_damp(d: DrawFacts) -> f32 {
    return f32((d.tread >> DAMP_SHIFT) & BYTE) / 255.0;
}

// The stain's colour, linear, and the share of the ground it hides (0 none).
fn cell_stain(d: DrawFacts) -> vec4<f32> {
    return srgb_texel(d.stain);
}

fn cell_stained(d: DrawFacts) -> bool {
    return d.stain >> STAIN_SHARE_SHIFT != 0u;
}

// Whether snow lies there, or lay: a stained ground's was melted by the fire that charred it, and
// what lies beside it runs in over the edge. (A stain under a roof has 0 for its glyph.)
fn cell_snowy(d: DrawFacts) -> bool {
    let snow = cell_snow(d);
    return snow.r > 0u || (snow.g > 0u && cell_stained(d));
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

// The light grid cell of the console's cell (0, 0).
fn light_first() -> vec2<i32> {
    return vec2<i32>(flag_facts.before);
}

fn light_word(t: vec2<i32>) -> u32 {
    let i = facts_index(flag_facts.size, t);
    return select(0u, flag_facts.cells[max(i, 0)], i >= 0);
}

// The flags (`LIT`, `OPAQUE`, ...).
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

// The share of the lights' red, green, and blue the cell takes: a byte each, over 128.
fn reach_shares(reach: vec4<u32>) -> vec3<f32> {
    return unpack4x8unorm(reach.w).rgb * (255.0 / 128.0);
}

// Light grid cell `t`'s steady light, its sky's, and the share an ease starts from.
fn light_cell(t: vec2<i32>) -> LightFacts {
    let i = facts_index(light_facts.size, t);
    if i < 0 {
        return LightFacts();
    }
    return light_facts.cells[i];
}

fn light_base(t: vec2<i32>) -> vec3<f32> {
    let b = light_cell(t).base;
    return vec3(b[0], b[1], b[2]);
}

fn light_sky(t: vec2<i32>) -> vec4<f32> {
    let s = light_cell(t).sky;
    return vec4(s[0], s[1], s[2], s[3]);
}

fn light_ease(t: vec2<i32>) -> vec3<f32> {
    return unpack4x8unorm(light_cell(t).ease).rgb;
}

// --- The map's solid cells (solid grid cell `s`) ---

fn solid_size() -> vec2<i32> {
    return vec2<i32>(solid_facts.size);
}

// The solid grid cell of the console's cell (0, 0).
fn solid_first() -> vec2<i32> {
    return vec2<i32>(solid_facts.before);
}

fn solid_cell(s: vec2<i32>) -> SolidFacts {
    let i = facts_index(solid_facts.size, s);
    if i < 0 {
        return SolidFacts();
    }
    return solid_facts.cells[i];
}

fn is_solid(s: vec2<i32>) -> bool {
    return (solid_cell(s).cell & SOLID_BIT) != 0u;
}

// The cell's own air, 0 to 1.
fn own_air(s: vec2<i32>) -> f32 {
    return f32((solid_cell(s).cell >> OWN_AIR_SHIFT) & BYTE) / 255.0;
}

// How hot the cell in sight is, 0 to 1.
fn cell_heat(s: vec2<i32>) -> f32 {
    return f32(solid_cell(s).heat & BYTE) / 255.0;
}

// The air a terrain gives there (`air_word`); 0 off the plane: a shut cell out of sight.
fn air_word(s: vec2<i32>) -> u32 {
    return solid_cell(s).cell >> AIR_WORD_SHIFT;
}

// How tall what the grid's glyph there stands for the sky's shadows, in quarter cells, and the
// share that varies either way over the land.
fn cast_quarters(s: vec2<i32>) -> u32 {
    return (solid_cell(s).stands >> CASTS_SHIFT) & CAST_HEIGHT;
}

fn height_noise(s: vec2<i32>) -> f32 {
    return f32((solid_cell(s).cell >> HEIGHT_NOISE_SHIFT) & HEIGHT_NOISE_BITS) / 100.0;
}

// The join group of its shadows times `Solid`'s `CAST_JOIN` (0 for none).
fn cast_join(s: vec2<i32>) -> u32 {
    return (solid_cell(s).stands >> CASTS_SHIFT) & CAST_JOIN;
}

// It stands on an open cell and casts a drop shadow.
fn casts_drop(s: vec2<i32>) -> bool {
    return ((solid_cell(s).stands >> CASTS_SHIFT) & CAST_DROP) != 0u;
}

// The glyph of the creature there, and where in the cell the creature stands, in sixteenths of a
// cell each way (8 its middle; both 0 for none).
fn creature_glyph(s: vec2<i32>) -> u32 {
    return solid_cell(s).stands & SLOT_BITS;
}

fn creature_place(s: vec2<i32>) -> vec2<u32> {
    let place = solid_cell(s).stands >> PLACE_SHIFT;
    return vec2(place & NIBBLE, place >> 4u);
}

// The slot of the glyph whose ink the cell casts by: the console's there, or that of a caster the
// console does not draw.
fn cast_slot(s: vec2<i32>) -> u32 {
    let given = solid_cell(s).heat >> CAST_GLYPH_SHIFT;
    return select(given, standing_slot(draw_cell(s - solid_first())), given == 0u);
}

// --- The particles' mask (mask cell `m`) ---

fn mask_bits(m: vec2<i32>) -> u32 {
    let i = facts_index(mask_facts.size, m);
    let word = select(0u, mask_facts.cells[max(i, 0) / 2], i >= 0);
    return (word >> (16u * u32(i & 1))) & HALF_WORD;
}
