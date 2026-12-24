// Console grid renderer (the grid layer and the UI layer). `frame.wgsl`, `fullscreen.wgsl`,
// `lighting.wgsl`, `sight.wgsl` (the LOS mask), `air.wgsl`, `atlas.wgsl`, `shape.wgsl`,
// `burn.wgsl` (the map's burn mask: fire on the ground), `anim.wgsl` (the
// curves it shares with the free glyphs: `PI`, `TAU`, `wave_offset`), and `noise.wgsl` are joined
// before it.
//
// A console is one triangle that covers the screen. Each fragment finds its cell from its
// framebuffer position, looks up the cell's glyph, colors, and animation in its cell facts
// (`cell_facts.wgsl`), and reads glyph coverage from the atlas with integer texel addressing — so
// still glyphs are drawn 1:1, crisp, with no filtering.
//
// In-cell animation is evaluated here from visual time: `wave` bobs the glyph inside its cell
// (sampling the supersampled atlas with linear filtering), `flow` moves it downstream along the
// cell's flow (running water), `shimmer` moves the foreground toward a color, `cycle` steps through
// glyph frames. Water may also glint in the color of the light on it. The curves are
// `anim.wgsl`'s; the water's mirror `render/water.rs`.
//
// Effects: `glow` brightens a glyph past 1 so bloom picks it up, and heat haze distorts glyphs over
// hot cells by shifting where their coverage is read. The glow comes from a per-cell byte next to
// the animation data, the haze from the solid field; both are off on the UI console and with
// reduced effects, and on a map cell out of sight (the LOS mask, `sight.wgsl`). The depth blur
// softens a glyph seen far below (a tower's window view, one step per storey) and pulls it toward
// its background; it is off with haze (the `distortion` switch).
//
// Cells nothing was drawn into are transparent (background alpha 0), so layers below show through.
//
// Visual lighting lights the map grid's terrain per pixel; see `lighting.wgsl`. Shape light
// (`shape.wgsl`) lights a lit object's glyph from the sides its cell's light comes from
// (`light_sides`): a cell whose foreground alpha is below 1 (`TILTED_ALPHA`, an object: an item,
// a feature), from all four. A wall (`is_wall`, a solid surface) in basic light is lit by its
// open neighbours instead, each face by its own, its body dim (`wall_light`); in dynamic light
// it tilts only toward the sides its neighbour is open. Either way a wall row is lit along its
// open face as one; never a floor's, whose glyphs make one surface lit apart. Off (0) on the UI
// console.


struct ConsoleParams {
    // Framebuffer position (physical pixels) of cell (0, 0)'s top-left corner.
    origin: vec2<f32>,
    // Cell size in physical pixels.
    cell_size: vec2<f32>,
    // Console size in cells.
    grid_size: vec2<u32>,
    // Atlas slots per row.
    atlas_columns: u32,
    // Linear size of the smooth atlas relative to the 1:1 atlas.
    supersample: u32,
    // HDR gain of glowing glyphs; 0 turns glow off.
    glow_gain: f32,
    // Largest heat-haze displacement in pixels; 0 turns haze off.
    haze_px: f32,
    // Level position of cell (0, 0) (map grid).
    level_origin: vec2<i32>,
    // How much a spell effect darkens the map (0 on the UI): the readability floor and cells
    // drawn unlit are scaled by 1 - dim; the light itself comes darkened from `lighting.rs`.
    dim: f32,
    // Depth blur radius per blur step in pixels; 0 turns the blur off.
    blur_px: f32,
    // Shape light: the share at which a side lights its half fully (`light_sides`), and how
    // much a half gains at most (`shape_gain`); with the tilt 0 it is off.
    shape_lean: f32,
    shape_tilt: f32,
    // A wall's face in basic light (`wall_light`): the band of cells it lights fully, and the
    // cells over which it then falls off to none.
    shape_face_band: f32,
    shape_face_fall: f32,
    // A slot of the atlas's distance field in texels, and its texels a pixel of a cell.
    sdf_cell: vec2<f32>,
    sdf_scale: f32,
    // Ambient occlusion: the share of its colour an open pixel shut in all round loses; 0 off.
    occlusion: f32,
    // The air (`through_air`): how much air of density 1 dims what lies in it (by e^-air_dim), and
    // how much of the point lights' light it gives back, in `air_color` (linear); 0 off.
    air_dim: f32,
    air_glow: f32,
    air_color: vec4<f32>,
    // The snow on the ground (`snow_white`): its linear colour in full light and in shade.
    snow_color: vec4<f32>,
    snow_shade: vec4<f32>,
    // The ground's noise profiles (`ground_noise`), two rows each.
    ground: array<vec4<f32>, 32>,
}

// A cell whose foreground alpha is below this is an object, lit by shape light
// (`frontend::TILTED_ALPHA`).
const TILTED_ALPHA: f32 = 0.998;

// One grid animation (`GridAnim` in anim.rs).
struct GridAnim {
    kind: u32,
    speed: f32,
    amount: f32,
    frame_count: u32,
    color: vec4<f32>,
    frames: vec4<u32>,
    glint: f32,
}

struct GridAnimTable {
    entries: array<GridAnim, 32>,
}

const KIND_WAVE: u32 = 1u;
const KIND_SHIMMER: u32 = 2u;
const KIND_CYCLE: u32 = 3u;
const KIND_FLOW: u32 = 4u;
// Constants of `glint` and `flow_byte` in water.rs.
const GLINT_PERIOD: f32 = 9.0;
const GLINT_CHANCE: f32 = 0.4;
const GLINT_LENGTH: f32 = 0.9;
const FLOW_SPEED_STEPS: f32 = 8.0;
// The strongest blur byte (`BLUR_MAX` in console.rs), and how far each step pulls the glyph's
// color toward the background.
const BLUR_MAX: f32 = 8.0;
const BLUR_PULL: f32 = 0.08;
// How much a full glint adds to the glyph, times the (modulated) light on it.
const GLINT_GAIN: f32 = 0.5;

@group(1) @binding(0) var<uniform> params: ConsoleParams;
@group(1) @binding(1) var atlas: texture_2d<f32>;
@group(1) @binding(2) var smooth_atlas: texture_2d<f32>;
@group(1) @binding(3) var smooth_sampler: sampler;
@group(1) @binding(4) var<uniform> anim_table: GridAnimTable;
// Bindings 5 and 6 are the burn's; 8 and 10 to 13 the light's (`lighting.wgsl`); 9, 14, 15, and
// 17 the cell facts' (`cell_facts.wgsl`).
// The atlas's distance field (the smooth atlas's slots, `sdf_cell` texels each): the painted
// highlights' (`sheen_vertex`), which the console's own draw reads nothing of.
@group(1) @binding(7) var sdf: texture_2d<f32>;
// The glyphs' shadows (`sky_shadow.wgsl`), a texel a pixel of the target: the light each pixel
// keeps of the sky's shadows, each channel's (red, green, blue; none on the ink of a thing as
// tall as the shadow there or taller), and what the ground keeps under the drop shadows (alpha).
@group(1) @binding(16) var sky_shadows: texture_2d<f32>;

// The snow on the ground, drawn over a cell from its depth: below `SNOW_WHOLE` cm it lies in
// patches with the ground between, thicker as it deepens; then whole. White in full light,
// blue-white in shade (`snow_white`), its surface a little uneven. The flat cell's rule and these
// constants are the terminal's too (`ascmearc-tui`'s `host/snow.rs`): change both together.
const SNOW_WHOLE: f32 = 4.0;
// The snow's glyph byte: 0 the glyph stands out of the snow, 255 it is left as it is.
const SNOW_KEEP: u32 = 255u;
// What of the ground's own colour the deepest snow leaves on its glyph: a faint trace, so the
// land reads as what it is (furrows, grass, a road).
const SNOW_TRACE: f32 = 0.3;
// A glyph the snow does not bury turns dark on it when its luminance passes `SNOW_CONTRAST` of
// the snow's (from 0.8 of that, smoothly), to `SNOW_INK` of the snow's.
const SNOW_CONTRAST: f32 = 0.4;
const SNOW_INK: f32 = 0.12;
// Snow trodden firm (`cell_trodden`) takes its colour times `TRODDEN_TINT`, greyer, a little
// bluer, and darker, as it packs; and it covers the ground as its water would fresh, up to
// `TRODDEN_COVER` times its depth, so a thin trail still reads as snow.
const TRODDEN_TINT: vec3<f32> = vec3(0.70, 0.74, 0.82);
const TRODDEN_COVER: f32 = 4.5;
// Snow drifts toward the solid: it is drawn deeper by this times the corner shadow there
// (`occlusion`), in proportion, so a dusting stays one; none where no corner shadow is drawn. The
// terminal draws none.
const SNOW_DRIFT: f32 = 1.1;

// Ground damp after rain or a thaw (`cell_damp`) lies in patches a few cells wide, darker by
// `DAMP_DARK`, with drier ground between them. It gathers about the solid (the field's alpha, by `DAMP_DRIFT`), where
// the last of it dries. The terminal draws none.
const DAMP_DARK: f32 = 0.45;
const DAMP_DRIFT: f32 = 25.0;

// The ground's noise (`TerrainDef::noise`): two value-noise fields over the level, shared by every
// profile so neighbouring ground varies together: a broad one in patches about `GROUND_BROAD`
// cells across and a fine one about `GROUND_FINE`, each turned off the grid's axes so no row or
// column shows. Profile `k` (plus one) reads their blend, drawn apart into patches, as a point
// between its two rows' factors.
const GROUND_BROAD: f32 = 8.0;

fn ground_noise(at: vec2<f32>, k: u32) -> vec3<f32> {
    return ground_varied(ground_fields(at), k);
}

// The two fields at level point `at`, broad and fine, and what profile `k` makes of them.
fn ground_fields(at: vec2<f32>) -> vec2<f32> {
    return vec2(level_noise(GROUND_TURN * at / GROUND_BROAD), fine_noise(at));
}

fn ground_varied(fields: vec2<f32>, k: u32) -> vec3<f32> {
    let low = params.ground[2u * k - 2u];
    let n = smoothstep(0.3, 0.7, mix(fields.x, fields.y, low.a));
    return mix(low.rgb, params.ground[2u * k - 1u].rgb, n);
}

// A terrain's background as its remembered cells have it (`ui::remembered`): its sRGB colour half
// greyed, and this share of it; linear.
const REMEMBERED_SHARE: f32 = 0.35;
fn remembered_bg(d: DrawFacts) -> vec3<f32> {
    let c = unpack4x8unorm(d.bg).rgb;
    let dim = (c + dot(c, LUMA)) * 0.5 * REMEMBERED_SHARE;
    return srgb_texel(pack4x8unorm(vec4(dim, 1.0))).rgb;
}

// Snow of the linear colour `c`, and what it buries, as remembered: about what `ui::remembered`
// makes of so pale a colour.
fn remembered_snow(c: vec3<f32>) -> vec3<f32> {
    return mix(vec3(dot(c, LUMA)), c, 0.5) * 0.1;
}

// The snow's colour at level point `at` (in cells) under `light`: white in full light,
// blue-white in shade; on a cell out of sight as remembered terrain is.
fn snow_white(at: vec2<f32>, light: CellLight) -> vec3<f32> {
    let uneven = 0.96 + 0.08 * level_noise(at * 4.0);
    if !light.lit {
        return remembered_snow(params.snow_shade.rgb) * uneven;
    }
    let full = smoothstep(0.0, 0.25, dot(light.rgb, LUMA));
    return mix(params.snow_shade.rgb, params.snow_color.rgb, full) * uneven;
}

// The four cells round a point, to blend what lies on them: the first's place (the others right of
// it, below it, and both: `corner_of`) and the weight of each, which sum to 1 but for those out of
// reach. A cell in sight blends with none out of it, nor one out of it with one in it.
struct Around {
    first: vec2<i32>,
    weight: vec4<f32>,
}

fn corner_of(k: i32) -> vec2<i32> {
    return vec2(k & 1, k >> 1);
}

// Those round the point `p` cells from the middle of `cell`, which has the share `t` each way of
// the cells right of and below the first.
fn around(cell: vec2<i32>, p: vec2<f32>, t: vec2<f32>) -> Around {
    let first = cell + vec2<i32>(floor(p));
    var weight = vec4((1.0 - t.x) * (1.0 - t.y), t.x * (1.0 - t.y), (1.0 - t.x) * t.y, t.x * t.y);
    let lit = light_flags(cell + light_first()) & LIT;
    for (var k = 0; k < 4; k++) {
        if weight[k] > 0.0 && (light_flags(first + corner_of(k) + light_first()) & LIT) != lit {
            weight[k] = 0.0;
        }
    }
    return Around(first, weight);
}

// The share there of a cell alone in its middle, which passes into the next within `rim` (in
// cells) of their side.
fn past_rim(p: vec2<f32>, rim: vec2<f32>) -> vec2<f32> {
    return smoothstep(0.5 - rim, 0.5 + rim, fract(p));
}

// The background at `at` of `cell`, whose ground lies beside another it blends with
// (`cell_meets`), before the light: over a narrow rim, which `waver` (-0.5 to 0.5) shifts, the
// other's, each varied by the noise `fields` there as its own profile has it. Alpha 0 where the
// point is moved into a cell that blends with none: its own ground lies there.
const GROUND_RIM: f32 = 0.08;
const GROUND_WAVER: f32 = 0.4;
fn ground_laid(cell: vec2<i32>, at: vec2<f32>, fields: vec2<f32>, tall: f32, waver: f32) -> vec4<f32> {
    let wide = vec2(1.0, tall);
    let p = at - 0.5 + waver * GROUND_WAVER / wide;
    let near = around(cell, p, past_rim(p, GROUND_RIM / wide));
    var laid = vec4(0.0);
    for (var k = 0; k < 4; k++) {
        if near.weight[k] > 0.0 {
            let d = draw_cell(near.first + corner_of(k));
            if cell_meets(d) != 0u {
                laid += near.weight[k] * vec4(cell_bg(d).rgb * ground_varied(fields, cell_bg_noise(d)), 1.0);
            }
        }
    }
    return laid;
}

// The snow at `at` of `cell` (0 to 1 each way): its depth in cm and how far it is packed, its
// cell's own but within `SNOW_RIM` cell widths of a side, where it blends into the neighbours'
// over a rim that `waver` (-0.5 to 0.5) shifts; none with a cell without snow.
const SNOW_RIM: f32 = 0.25;
const SNOW_WAVER: f32 = 0.4;
fn snow_laid(cell: vec2<i32>, at: vec2<f32>, tall: f32, waver: f32) -> vec2<f32> {
    let wide = vec2(1.0, tall);
    let p = at - 0.5 + waver * SNOW_WAVER / wide;
    let near = around(cell, p, past_rim(p, SNOW_RIM / wide));
    // The last the weights' sum: the cells left out give theirs to the rest, so two cells beside
    // one agree along their edge. The cell's own is never 0, as the waver is less than the rim.
    var laid = vec3(0.0);
    for (var k = 0; k < 4; k++) {
        let d = draw_cell(near.first + corner_of(k));
        if cell_snowy(d) {
            laid += near.weight[k] * vec3(f32(cell_snow(d).r) * 0.2, cell_trodden(d), 1.0);
        }
    }
    return laid.xy / laid.z;
}

// A stain (`cell_stain`) of `share` over `under`, mixed as their sRGB colours nearly would.
fn stained(under: vec3<f32>, stain: vec4<f32>) -> vec3<f32> {
    let c = mix(sqrt(under), sqrt(stain.rgb), stain.a);
    return c * c;
}

// The blood and char at `at` of `cell` (0 to 1 each way), which has some: a blot that ends within
// its cell, ragged by `bite` (0 to 1), and runs on into a stained neighbour, over whose side its
// colour and amount blend as the snow's do (`snow_laid`), in sight with those in sight alone.
const STAIN_SOFT: f32 = 0.3;
const STAIN_BITE: f32 = 0.35;
fn stain_laid(cell: vec2<i32>, at: vec2<f32>, bite: f32) -> vec4<f32> {
    // How near its side each way: 0 in the cell's middle, 1 on its edge.
    let near = abs(at - 0.5) * 2.0;
    let share = 0.5 * smoothstep(vec2(0.0), vec2(1.0), near);
    let blend = around(cell, at - 0.5, select(share, 1.0 - share, at < vec2(0.5)));
    var laid = vec4(0.0);
    var weight = 0.0;
    // How near the sides that no stain lies past, and the corner.
    var bare = vec2(0.0);
    var corner = 0.0;
    for (var k = 0; k < 4; k++) {
        let c = blend.first + corner_of(k);
        let d = draw_cell(c);
        if cell_stained(d) {
            let stain = cell_stain(d);
            laid += blend.weight[k] * vec4(stain.rgb * stain.a, stain.a);
            weight += blend.weight[k];
        } else if all(c != cell) {
            corner = min(near.x, near.y);
        } else {
            bare += near * vec2<f32>(c != cell);
        }
    }
    let inside = 1.0 - max(length(bare), corner) - STAIN_BITE * bite;
    return vec4(laid.rgb / laid.a, laid.a / weight * smoothstep(0.0, STAIN_SOFT, inside));
}

// The walls' edges at pixel `px` of solid grid cell `cell`, as a share of the colour to add: along
// its sides toward open cells in sight, a dark contact line on the cell's edge (`EDGE_LINE`) and a
// lighter rim just within it (`EDGE_RIM`, `EDGE_INSET` cell widths in), each a Gaussian of
// `EDGE_WIDTH` cell widths. The distance is to the nearest of the eight neighbours open and in
// sight, by its box, so an outer corner rounds and an inner one meets. A solid cell with no solid
// neighbour on a side (a lone tree, a pillar) takes none: the edge belongs to a wall's run, not a
// box round one cell.
const EDGE_WIDTH: f32 = 0.07;
const EDGE_INSET: f32 = 0.16;
const EDGE_LINE: f32 = -0.7;
const EDGE_RIM: f32 = 1.0;
fn edge_at(px: vec2<f32>, cell: vec2<i32>) -> f32 {
    let home = cell + solid_first();
    let at = px / params.cell_size + vec2<f32>(solid_first());
    var nearest = 1.0;
    var run = false;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let other = home + vec2(dx, dy);
            let solid = is_solid(other);
            run = run || (solid && dx * dy == 0 && dx + dy != 0);
            if !solid && in_sight(cell + vec2(dx, dy)) {
                let box = vec2<f32>(other);
                let off = (at - clamp(at, box, box + 1.0)) * params.cell_size;
                nearest = min(nearest, length(off) / params.cell_size.x);
            }
        }
    }
    if !run {
        return 0.0;
    }
    let line = nearest / EDGE_WIDTH;
    let rim = (nearest - EDGE_INSET) / EDGE_WIDTH;
    return EDGE_LINE * exp(-line * line) + EDGE_RIM * exp(-rim * rim);
}

// Coverage of glyph `index` at whole-pixel position `local` inside the cell (1:1 atlas).
fn coverage_crisp(index: u32, local: vec2<i32>) -> f32 {
    let texel = vec2<i32>(slot_of(index, params.atlas_columns)) * vec2<i32>(params.cell_size) + local;
    return textureLoad(atlas, texel, 0).r;
}

// Coverage of glyph `index` at sub-pixel position `local` inside the cell (smooth atlas). Ink
// moved outside the cell is cut off, so the glyph stays inside its cell.
fn coverage_smooth(index: u32, local: vec2<f32>) -> f32 {
    if any(local < vec2(0.0)) || any(local >= params.cell_size) {
        return 0.0;
    }
    let ss = f32(params.supersample);
    let slot = slot_of(index, params.atlas_columns);
    return slot_level(smooth_atlas, smooth_sampler, slot, params.cell_size * ss, local * ss);
}

// `cycle_frame`, returning the frame's atlas slot.
fn cycle_glyph(anim: GridAnim, t: f32, phase: f32) -> u32 {
    return cycle_slot(anim.frames, cycle_frame(t, anim.speed, phase, anim.frame_count));
}

// --- Water -------------------------------------------------------------------------

// `glint` in water.rs: how bright a glint is on the cell with hash `h`, 0 to 1.
fn glint(t: f32, h: u32) -> f32 {
    let period = GLINT_PERIOD * (0.75 + 0.5 * hash_phase(h));
    let cycles = t / period + hash_phase(scramble(h ^ 0x68e31da4u));
    let n = floor(cycles);
    let roll = scramble(h ^ (u32(n) * 0x9e3779b9u));
    if hash_phase(roll) >= GLINT_CHANCE {
        return 0.0;
    }
    let start = hash_phase(scramble(roll)) * (period - GLINT_LENGTH);
    let x = ((cycles - n) * period - start) / GLINT_LENGTH;
    if x < 0.0 || x >= 1.0 {
        return 0.0;
    }
    let s = sin(PI * x);
    return s * s;
}

// The step (each axis -1, 0, or 1; y down) of a flow byte's direction: `Dir::ALL` runs
// clockwise from N in steps of 45 degrees (`unpack_flow` in water.rs).
fn flow_step(code: u32) -> vec2<f32> {
    let a = f32(code & 7u) * (PI / 4.0);
    return round(vec2(sin(a), -cos(a)));
}

// `flow_shift` in water.rs: how far the glyph pattern has moved, in pixels within one cell.
fn flow_shift(t: f32, speed: f32, step: vec2<f32>, cell: vec2<f32>) -> vec2<f32> {
    let cycles = vec2(t * speed) * cell.x / cell;
    return step * (cycles - floor(cycles)) * cell;
}

// Coverage of a running-water glyph: the glyph repeats every cell and the pattern moves
// downstream, so ripples leave the cell on one side and come back in on the other, and
// neighbors with the same flow line up into one moving surface.
fn flow_coverage(index: u32, local: vec2<f32>, anim: GridAnim, code: u32) -> f32 {
    let speed = anim.speed * f32(code >> 3u) / FLOW_SPEED_STEPS;
    if speed <= 0.0 {
        return coverage_smooth(index, local);
    }
    let p = local - flow_shift(frame.time, speed, flow_step(code), params.cell_size);
    return coverage_smooth(index, p - floor(p / params.cell_size) * params.cell_size);
}

// -----------------------------------------------------------------------------------------------

// Coverage of glyph `index` at `local`: 1:1 unless the pixel was moved off the pixel grid or the
// glyph is blurred by `blur` pixels.
fn coverage_at(index: u32, local: vec2<f32>, smooth_sample: bool, blur: f32) -> f32 {
    if blur > 0.0 {
        return blurred_coverage(index, local, blur);
    }
    if smooth_sample {
        return coverage_smooth(index, local);
    }
    return coverage_crisp(index, vec2<i32>(floor(local)));
}

// --- Depth blur --------------------------------------------------------------------

// Coverage of glyph `index` at `local`, softened by a radius of `r` pixels: a tent of nine taps,
// the center, four at half the radius straight around it, and four at the full radius on the
// diagonals (a few taps on one ring would show a small glyph as ghosts on that ring rather than
// soft). Each tap stays inside the cell (`coverage_smooth`), so the blur never bleeds into a
// neighbor: the glyph reads out of focus, not smeared.
fn blurred_coverage(index: u32, local: vec2<f32>, r: f32) -> f32 {
    let h = 0.5 * r;
    let d = 0.70710678 * r;
    let inner = coverage_smooth(index, local + vec2(h, 0.0))
        + coverage_smooth(index, local - vec2(h, 0.0))
        + coverage_smooth(index, local + vec2(0.0, h))
        + coverage_smooth(index, local - vec2(0.0, h));
    let outer = coverage_smooth(index, local + vec2(d, d))
        + coverage_smooth(index, local - vec2(d, d))
        + coverage_smooth(index, local + vec2(d, -d))
        + coverage_smooth(index, local + vec2(-d, d));
    return 0.25 * coverage_smooth(index, local) + 0.125 * inner + 0.0625 * outer;
}

// --- Heat haze ---------------------------------------------------------------------

// Haze displacement at `p` (in cells) at time `t`, at most about 1: mostly sideways ripples that
// rise, like air over a fire. A glyph pixel at `p` shows the glyph moved by minus this.
fn haze_offset(p: vec2<f32>, t: f32) -> vec2<f32> {
    let rise = TAU * (p.y * 1.4 + t * 0.9) + 1.7 * sin(TAU * (p.x * 0.6 + t * 0.3));
    let x = 0.7 * sin(rise) + 0.3 * sin(TAU * (p.y * 3.1 + p.x * 0.8 + t * 1.9));
    let y = 0.35 * sin(TAU * (p.x * 1.2 - p.y * 0.5 + t * 0.7));
    return vec2(x, y);
}

// -----------------------------------------------------------------------------------------------

// The map's console into the scene that bloom, a frost, or a kept picture reads: the first layer
// there, over nothing, so its alpha is free to carry how much of the pixel is ink (`picture.wgsl`).
override INK_ALPHA: bool = false;

// Glyph over background over whatever is below (non-premultiplied output for alpha blending).
fn compose(fg: vec3<f32>, coverage: f32, bg: vec4<f32>) -> vec4<f32> {
    let alpha = coverage + bg.a * (1.0 - coverage);
    if alpha <= 0.0 {
        return vec4(0.0);
    }
    let over = fg * coverage + bg.rgb * bg.a * (1.0 - coverage);
    if INK_ALPHA {
        return vec4(over, coverage);
    }
    return vec4(over / alpha, alpha);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let frag = in.position.xy;
    let px = frag - params.origin;
    let grid_px = vec2<f32>(params.grid_size) * params.cell_size;
    if any(px < vec2(0.0)) || any(px >= grid_px) {
        return vec4(0.0);
    }
    // How the map burns there (`burn.wgsl`; never on the UI).
    let burning = burn_stage(frag);
    let cell = vec2<i32>(floor(px / params.cell_size));
    let local = px - vec2<f32>(cell) * params.cell_size;
    // The LOS mask (`sight.wgsl`): a cell out of sight takes neither haze nor glow.
    let seen = in_sight(cell);
    // The solid field here, read once, and only while something shows it (never the UI's): how
    // shut in the pixel is and the air over it, none on a solid cell, and the heat haze.
    let airy = params.air_dim > 0.0 || params.air_glow > 0.0;
    var solid = false;
    var field = vec4(0.0);
    if params.occlusion > 0.0 || airy || params.haze_px > 0.0 {
        solid = is_solid(cell + solid_first());
        field = field_at(px / params.cell_size) * select(vec4(1.0), vec4(0.0, 0.0, 1.0, 0.0), solid);
    }
    // Heat haze: glyphs read their coverage from a slightly moved position (sub-pixel, so sampled
    // smoothly). Backgrounds and light stay put, so cell edges stay straight.
    let haze = select(0.0, field.b, seen && params.haze_px > 0.0);
    let hazed = haze > 0.0;
    var glyph_local = local;
    if hazed {
        glyph_local += haze_offset(px / params.cell_size, frame.time) * haze * params.haze_px;
    }

    let facts = draw_cell(cell);
    var index = cell_slot(facts);
    let fg_texel = cell_fg(facts);
    var fg = fg_texel.rgb;
    var bg = cell_bg(facts);
    let entry = cell_anim(facts);
    // In cell widths across and down from the level's origin, so patches are round on the screen.
    let aspect = vec2(1.0, params.cell_size.y / params.cell_size.x);
    let at = (px / params.cell_size + vec2<f32>(params.level_origin)) * aspect;
    // A glyph varies with its ground as one colour, the noise at its cell's middle; petals
    // (`PETALS`) only lighten or darken, so a flower keeps its hue in a dry patch.
    let glyph_noise = cell_glyph_noise(facts);
    if glyph_noise > 0u {
        let middle = (vec2<f32>(cell) + 0.5 + vec2<f32>(params.level_origin)) * aspect;
        let f = ground_noise(middle, glyph_noise);
        fg *= select(f, vec3(dot(f, vec3(1.0 / 3.0))), cell_petals(facts));
    }
    let bg_noise = cell_bg_noise(facts);
    if bg_noise > 0u {
        let fields = ground_fields(at);
        var ground = vec4(0.0);
        let place = local / params.cell_size;
        let quarter = select(0u, 1u, place.x > 0.5) + select(0u, 2u, place.y > 0.5);
        // How far from the nearest side, in cell widths: the rim shifts no farther in.
        let inside = (0.5 - abs(place - 0.5)) * aspect;
        if extractBits(cell_meets(facts), quarter, 1u) != 0u
            && min(inside.x, inside.y) < GROUND_RIM + 0.5 * GROUND_WAVER {
            let waver = level_noise(at * GROUND_TURN * 3.0) - 0.5;
            ground = ground_laid(cell, place, fields, aspect.y, waver);
        }
        if ground.a > 0.0 {
            bg = vec4(ground.rgb / ground.a, bg.a);
        } else {
            bg = vec4(bg.rgb * ground_varied(fields, bg_noise), bg.a);
        }
    }
    let damp = cell_damp(facts);
    if damp > 0.0 {
        let spot = level_noise(GROUND_TURN * at * 0.35);
        let deep = damp * (0.85 + DAMP_DRIFT * params.occlusion * field.a);
        bg = vec4(bg.rgb * (1.0 - DAMP_DARK * smoothstep(spot, spot + 0.25, deep)), bg.a);
    }
    // The blood and char on the ground, and on its snow below.
    var stain = vec4(0.0);
    if cell_stained(facts) {
        let bite = level_noise(at * GROUND_TURN * 4.0);
        stain = stain_laid(cell, local / params.cell_size, bite);
        bg = vec4(stained(bg.rgb, stain), bg.a);
    }
    // Depth blur radius in pixels (0: sharp).
    let steps = f32(cell_blur(facts));
    let blur = min(steps, BLUR_MAX) * params.blur_px;

    var coverage = 0.0;
    var glint_strength = 0.0;
    // Where the glyph's ink is, for shape light's tilt (the wave moves it).
    var shape_local = glyph_local;
    if entry == 0u {
        coverage = coverage_at(index, glyph_local, hazed, blur);
    } else {
        let anim = anim_table.entries[entry - 1u];
        let phase = f32(cell_phase(facts)) / 256.0;
        let t = frame.time;
        if anim.glint > 0.0 {
            glint_strength = anim.glint * glint(t, cell_hash(cell + params.level_origin));
        }
        if anim.kind == KIND_WAVE {
            let offset = wave_offset(t, anim.speed, anim.amount, phase) * params.cell_size.x;
            coverage = coverage_at(index, glyph_local - offset, true, blur);
            shape_local = glyph_local - offset;
        } else if anim.kind == KIND_FLOW {
            coverage = flow_coverage(index, glyph_local, anim, cell_flow(facts));
        } else {
            if anim.kind == KIND_SHIMMER {
                fg = mix(fg, anim.color.rgb, shimmer_mix(t, anim.speed, phase));
            } else if anim.kind == KIND_CYCLE {
                index = cycle_glyph(anim, t, phase);
            }
            coverage = coverage_at(index, glyph_local, hazed, blur);
        }
    }
    // The map's fire (`burn.wgsl`): the cell drawn toward the fire's colour, before the light.
    if burning.mode == BURN_PAINT {
        fg = mix(fg, burning.color, burning.amount);
        bg = vec4(mix(bg.rgb, burning.color, burning.amount), bg.a);
        coverage *= burning.ink;
    }
    if blur > 0.0 {
        // Seen from far up, the glyph is also washed toward its background.
        fg = mix(fg, bg.rgb, min(steps, BLUR_MAX) * BLUR_PULL);
    }
    // Ambient occlusion: the share of the ambient light (and of the readability floor) kept
    // toward the walls and into the corners; a point light's own light is not shut out.
    let kept = 1.0 - params.occlusion * field.r;
    // The casters' shadows from the sky (`sky_shadow.wgsl`): their share of the grid's
    // light, taken from it before it shades and before the point lights are added, as the
    // compose pass shades a cell the game shades whole; and what the ground keeps under the drop
    // shadows, after.
    let shadows = vec2<i32>(textureDimensions(sky_shadows));
    let shaded = textureLoad(sky_shadows, min(vec2<i32>(frag), shadows - 1), 0);
    // Visual light, sampled where the pixel is (not where haze moved the glyph from).
    stands = ink_top(cell + light_first(), local / params.cell_size);
    var light = light_kept(cell, local / params.cell_size, kept * shaded.rgb);
    // Shape light on a wall in basic light: each face lit by its open neighbour, the body dim
    // (`wall_light`). Dynamic light keeps the tilt toward the open sides below. A wall torch
    // (`in_wall`) is lit so behind its glyph, which keeps its own light: the cell reads as its
    // wall, not as a box of the torch's light. What stops light but is no wall (a tree, a stone, a
    // mountain) is none to `is_wall`: lit as the ground about it.
    var bg_light = light;
    if !REAL_LIGHTS && params.shape_tilt > 0.0 && light.lit && is_wall(cell) {
        let tilted = fg_texel.a < TILTED_ALPHA;
        if !tilted || in_wall(cell) {
            bg_light = wall_light(
                cell,
                local / params.cell_size,
                params.shape_face_band,
                params.shape_face_fall,
                light,
            );
            if !tilted {
                light = bg_light;
            }
        }
    }
    // Sight ends softly: ground in sight beside ground remembered is drawn as that is on their
    // side, and whole again a cell or so in, so no staircase of cells shows. The glyphs keep their
    // light, so what is in sight is told from what is not, but for what the snow buries (`sunk`).
    let whole = smoothstep(0.0, 1.0, light.depth);
    // How much of the ground its snow hides, and of the glyph.
    var lies = 0.0;
    var sunk = 0.0;
    // The snow on the ground (`snow_white`), over the cell's colours before the light.
    let snow = cell_snow(facts);
    if cell_snowy(facts) {
        // Patches a cell or two across, ragged at their edges, the two noises turned off the
        // grid's axes and off each other's, so neither lattice shows.
        let bite = level_noise(at * GROUND_TURN * 2.5);
        let spot = 0.7 * level_noise(GROUND_TURN * at * 0.6) + 0.3 * bite;
        let laid = snow_laid(cell, local / params.cell_size, aspect.y, bite - 0.5);
        let trodden = laid.y;
        // A trail takes less drift as it packs, firm none.
        let drifted = 1.0 + SNOW_DRIFT * params.occlusion * field.r;
        let cm = laid.x * mix(drifted, TRODDEN_COVER, trodden);
        lies = smoothstep(spot - 0.2, spot + 0.2, cm / SNOW_WHOLE) * min(laid.x * 5.0, 1.0);
        var fading = light;
        fading.rgb *= whole;
        var white = snow_white(at, fading) * mix(vec3(1.0), TRODDEN_TINT, trodden);
        var pale = params.snow_shade.rgb;
        if stain.a > 0.0 {
            white = stained(white, stain);
            pale = stained(pale, stain);
        }
        bg = vec4(mix(bg.rgb, white, lies), bg.a);
        if snow.g == 0u || snow.g == SNOW_KEEP {
            // A glyph the snow does not bury (a way in, an object, a mountain) that is too light
            // for the snow turns dark in its own hue, so it reads on the white.
            let ink = max(dot(fg, LUMA), 1e-4);
            let snow_luma = dot(white, LUMA);
            let dark = fg * (SNOW_INK * snow_luma / ink);
            fg = mix(fg, dark, smoothstep(0.8, 1.0, ink / (SNOW_CONTRAST * snow_luma)) * lies);
        }
        if snow.g == 0u {
            // A thing standing in the snow keeps its glyph, with snow on its topmost ink: where
            // nothing of it lies above, up to a third of the cell.
            var above = 0.0;
            for (var k = 1; k <= 4; k++) {
                let up = vec2(0.0, params.cell_size.y * 0.08 * f32(k));
                above = max(above, coverage_at(index, glyph_local - up, hazed, blur));
            }
            fg = mix(fg, white, (1.0 - above) * 0.5 * min(cm / 5.0, 1.0) * lies);
        } else if snow.g != SNOW_KEEP {
            // The ground's glyph pales toward the snow's shade as the snow rises to bury it,
            // down to a faint trace; out of sight toward the snow as remembered.
            let buried = max(f32(snow.g - 1u) / 253.0, trodden);
            let under = select(white, pale, light.lit);
            sunk = buried * lies;
            fg = mix(fg, under, sunk * (1.0 - SNOW_TRACE));
        }
    }
    let keep = (1.0 - params.dim) * kept;
    if light.lit {
        let floor = TERRAIN_FLOOR * keep;
        let ink = fg;
        let ground = bg.rgb;
        fg = shade(fg, light, floor);
        bg = vec4(shade(bg.rgb, bg_light, floor), bg.a);
        if whole < 1.0 {
            // What varies the ground varies it as remembered too.
            let bare = ground * remembered_bg(facts) / max(cell_bg(facts).rgb, vec3(1e-5));
            let past = mix(bare, remembered_snow(ground), lies);
            fg = mix(fg, remembered_snow(ink) * keep, (1.0 - whole) * sunk);
            bg = vec4(mix(past * keep, bg.rgb, whole), bg.a);
        }
        // Drop shadows: the floor under and beside what stands on a cell is darkened after the
        // light, so it shows in a bright room too; the thing's own ink is not.
        bg = vec4(bg.rgb * shaded.a, bg.a);
        // The walls' edges, on the lit ground (the ink keeps its colour), so the dark stays dark.
        if params.occlusion > 0.0 && solid {
            bg = vec4(bg.rgb * (1.0 + edge_at(px, cell)), bg.a);
        }
        // A glint reflects the light on the cell: its color (hue drift included) and intensity
        // gain (light stability); none in the dark.
        fg += glint_strength * GLINT_GAIN * min(light.rgb, vec3(1.0)) * light.gain;
        // The air over the cell: smoke, gas, falling snow.
        let air = field.g;
        if airy && air > 0.0 {
            let at = local / params.cell_size;
            let points = sources_at(cell + light_first(), at, params.air_dim * air);
            fg = through_air(fg, air, points);
            bg = vec4(through_air(bg.rgb, air, points), bg.a);
        }
    } else {
        // Remembered terrain darkens with the rest of the view.
        fg *= keep;
        bg = vec4(bg.rgb * keep, bg.a);
    }
    // Effects: lit colors stay within display range, so bright light alone never blooms; then
    // glowing glyphs (not their backgrounds) go past 1, and bloom puts a halo around them.
    if params.glow_gain > 0.0 {
        let glow = select(0.0, cell_glow(facts), seen);
        fg = min(fg, vec3(1.0)) * (1.0 + glow * params.glow_gain);
        bg = vec4(min(bg.rgb, vec3(1.0)), bg.a);
    }
    // The fire's light, given off past the light (bloom takes what is over 1).
    if burning.mode == BURN_PAINT {
        fg += burning.emit;
        bg = vec4(bg.rgb + burning.emit, bg.a);
    }
    // Shape light, last, as the free glyphs take it over their lit colour: on the ink only
    // (without ink the colour is not drawn); an object's from all four sides, a wall's from its
    // open ones.
    if params.shape_tilt > 0.0 && light.lit && coverage > 0.0
        && (fg_texel.a < TILTED_ALPHA || (REAL_LIGHTS && is_wall(cell))) {
        let sides = light_sides(cell, params.shape_lean, fg_texel.a >= TILTED_ALPHA);
        let half = 0.5 * params.cell_size;
        let across = (shape_local - half) / half;
        fg = shape_lit(fg, shape_gain(sides, across, params.shape_tilt));
    }
    return compose(fg, coverage, bg);
}

// --- Painted highlights --------------------------------------------------------------

// The map's painted highlights (`shape.wgsl`), a draw of their own over the console's: a quad
// an instance for every cell whose thing shines (`Cells::shiny`: its column, row, shine, and
// facets), which the vertex stage gives no area unless the cell is in sight and lit and a
// light catches it. So a matte cell costs nothing, and the console's own shader knows nothing
// of highlights. The vertex stage finds a cell's highlights once (`sheen_spots`, lit from the
// strongest lights there, `sheen_way`), on the glyph as its animation has it now (a waving
// glyph's moved, a cycling one's frame; none on flowing water); the fragment stage paints them
// over the glyph's ink (`sheen_amount`, blurred as the glyph is by depth), and on a very shiny
// object (`TILTED_ALPHA`; `look.star_from`: steel faintly, gold, gems) their star glints over
// the background too.
struct SheenOutput {
    @builtin(position) position: vec4<f32>,
    // The pixel's place in the glyph's cell, less the wave's offset.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) glyph: u32,
    // The ink as the light makes it, and how much of a star its spots take (0: none).
    @location(2) @interpolate(flat) ink: vec4<f32>,
    // The light on the cell times the spots' strength, and their radius.
    @location(3) @interpolate(flat) light: vec4<f32>,
    // The brightest's gleam (`Sheen::along`), how many spots there are, and the depth blur in
    // pixels.
    @location(4) @interpolate(flat) gleam: vec4<f32>,
    // The spots (`sheen_packed`).
    @location(5) @interpolate(flat) spots0: vec4<u32>,
    @location(6) @interpolate(flat) spots1: vec4<u32>,
    // 1 where the glyph moves off the pixel grid (a wave), so its ink is read smoothly.
    @location(7) @interpolate(flat) moved: f32,
}

@vertex
fn sheen_vertex(@builtin(vertex_index) index: u32, @location(0) shiny: vec4<u32>) -> SheenOutput {
    var out: SheenOutput;
    out.position = vec4(0.0, 0.0, 0.0, 1.0);
    let cell = vec2<i32>(shiny.xy);
    let shine = f32(shiny.z) / 255.0;
    if !in_sight(cell) {
        return out;
    }
    let facts = draw_cell(cell);
    out.glyph = cell_slot(facts);
    var offset = vec2(0.0);
    let entry = cell_anim(facts);
    if entry != 0u {
        let anim = anim_table.entries[entry - 1u];
        let phase = f32(cell_phase(facts)) / 256.0;
        if anim.kind == KIND_FLOW {
            return out;
        } else if anim.kind == KIND_WAVE {
            offset = wave_offset(frame.time, anim.speed, anim.amount, phase) * params.cell_size.x;
            out.moved = 1.0;
        } else if anim.kind == KIND_CYCLE {
            out.glyph = cycle_glyph(anim, frame.time, phase);
        }
    }
    // The light at the cell's middle, less what the glyphs' shadows from the sky take there.
    let middle = vec2<i32>(params.origin + (vec2<f32>(cell) + 0.5) * params.cell_size);
    let shadows = vec2<i32>(textureDimensions(sky_shadows));
    let kept = textureLoad(sky_shadows, clamp(middle, vec2(0), shadows - 1), 0).rgb;
    let light = light_kept(cell, vec2(0.5), kept);
    let sheen = sheen_spots(
        sdf,
        smooth_sampler,
        slot_of(out.glyph, params.atlas_columns),
        params.sdf_cell,
        params.sdf_scale,
        params.cell_size,
        sheen_way(vec2<f32>(cell) + 0.5),
        shine,
        max(f32(shiny.w), 1.0),
    );
    if !light.lit || sheen.count == 0 {
        return out;
    }
    // The quad's corner, as a strip: top left, top right, bottom left, bottom right.
    let corner = vec2(f32(index & 1u), f32(index >> 1u));
    out.local = corner * params.cell_size - offset;
    out.position = clip_from_pixels(params.origin + (vec2<f32>(cell) + corner) * params.cell_size);
    let fg = cell_fg(facts);
    let star_from = light_table.look.star_from;
    let star = select(0.0, smoothstep(star_from.x, star_from.y, shine), fg.a < TILTED_ALPHA);
    out.ink = vec4(min(shade(fg.rgb, light, TERRAIN_FLOOR * (1.0 - params.dim)), vec3(1.0)), star);
    out.light = vec4(min(light.rgb, vec3(1.0)) * light.gain * sheen.bright, sheen.size);
    let blur = min(f32(cell_blur(facts)), BLUR_MAX) * params.blur_px;
    out.gleam = vec4(sheen.along, f32(sheen.count), blur);
    let packed = sheen_packed(sheen);
    out.spots0 = packed[0];
    out.spots1 = packed[1];
    return out;
}

// The ink's colour with its highlights over what the console drew: all of it where a spot is
// bright, none where there is none, so the console's own pixel shows between them.
@fragment
fn sheen_fragment(in: SheenOutput) -> @location(0) vec4<f32> {
    let frag = in.position.xy;
    // Where the map burns (`burn.wgsl`), the highlights go with its ink: less as it chars or
    // catches.
    let burning = burn_stage(frag);
    let amount = sheen_amount(in.local, array(in.spots0, in.spots1), i32(in.gleam.z), in.light.w, in.gleam.xy);
    let coverage = coverage_at(in.glyph, in.local, in.moved > 0.0, in.gleam.w);
    // The ink with its highlight, and over it the star, as bright as a highlight gets.
    let lit = coverage * burning.ink * min(amount.x * light_table.look.over, 1.0);
    let star = min(amount.y * in.ink.a, 1.0) * burning.ink;
    let over = star + lit * (1.0 - star);
    let color = sheen_lit(in.ink.rgb, in.light.rgb, 1.0) * star
        + sheen_lit(in.ink.rgb, in.light.rgb, amount.x) * lit * (1.0 - star);
    return vec4(color / max(over, 1e-6), over);
}
