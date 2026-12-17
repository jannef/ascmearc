// Console grid renderer (the grid layer and the UI layer). `frame.wgsl`, `fullscreen.wgsl`,
// `lighting.wgsl`, `sight.wgsl` (the LOS mask), `sdf.wgsl`, `shape.wgsl`, `burn.wgsl` (the map's burn mask:
// the death scene's, and fire on the ground's), and `anim.wgsl` (the curves it shares with the
// free glyphs: `PI`, `TAU`, `wave_offset`) are joined before it.
//
// A console is one triangle that covers the screen. Each fragment finds its cell from its framebuffer position, looks up the
// cell's glyph, colors, and animation in small per-cell textures, and reads glyph coverage from the
// atlas with integer texel addressing — so still glyphs are drawn 1:1, crisp, with no filtering.
//
// In-cell animation is evaluated here from visual time: `wave` bobs the glyph inside
// its cell (sampling the supersampled atlas with linear filtering), `flow` moves it downstream
// along the cell's flow (running water), `shimmer` moves the foreground toward a color, `cycle`
// steps through glyph frames. Water may also glint in the color of the light on it. The curves
// mirror `render/anim.rs` and `render/water.rs`.
//
// Per-cell textures: `glyphs` (atlas slot, low and high byte; then the cell's flow, `flow_byte` in
// water.rs, and its depth blur, `Console::set_blur`), `fg_colors`, `bg_colors`, and `anims` (animation table entry plus one, phase, glow,
// haze).
//
// Effects: `glow` brightens a glyph past 1 so bloom picks it up, and heat haze
// distorts glyphs over hot cells by shifting where their coverage is read. Both come from per-cell
// bytes next to the animation data, and are off (0) on the UI console and with reduced effects,
// and on a map cell out of sight (the LOS mask, `sight.wgsl`).
// The depth blur softens a glyph seen far below (a tower's window view, one step per storey) and
// pulls it toward its background; it is off with haze (the `distortion` switch).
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
    // Framebuffer rectangle outside of which the console draws nothing.
    clip_min: vec2<f32>,
    clip_max: vec2<f32>,
    // Console size in cells.
    grid_size: vec2<u32>,
    // Atlas slots per row.
    atlas_columns: u32,
    // Linear size of the smooth atlas relative to the 1:1 atlas.
    supersample: u32,
    // Visual time in seconds (frozen by --freeze-time).
    time: f32,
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
    // A wall's face in basic light (`wall_face`): the band of cells it lights fully, and the
    // cells over which it then falls off to none.
    shape_face_band: f32,
    shape_face_fall: f32,
    // A slot of the atlas's distance field in texels, and its texels a pixel of a cell.
    sdf_cell: vec2<f32>,
    sdf_scale: f32,
    // Ambient occlusion: the share of its colour an open pixel shut in all round loses; 0 off.
    occlusion: f32,
    // The air (`air_at`): how much air of density 1 dims what lies in it (by e^-air_dim), and
    // how much of the point lights' light it gives back, in `air_color` (linear); 0 off.
    air_dim: f32,
    air_glow: f32,
    // Drop shadows (`drop_at`): the share of its lit colour the floor right under what stands
    // on a cell loses; 0 off.
    drop: f32,
    air_color: vec4<f32>,
    // The snow on the ground (`snow_on`): its linear colour in full light and in shade.
    snow_color: vec4<f32>,
    snow_shade: vec4<f32>,
}

// A cell whose foreground alpha is below this is an object, lit by shape light: the client
// writes 254 for it, 255 for the rest (`frontend::TILTED_ALPHA`).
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
@group(1) @binding(2) var glyphs: texture_2d<u32>;
@group(1) @binding(3) var fg_colors: texture_2d<f32>;
@group(1) @binding(4) var bg_colors: texture_2d<f32>;
@group(1) @binding(5) var anims: texture_2d<u32>;
@group(1) @binding(6) var smooth_atlas: texture_2d<f32>;
@group(1) @binding(7) var smooth_sampler: sampler;
@group(1) @binding(8) var<uniform> anim_table: GridAnimTable;
// Bindings 9, 10, 12, and 13 are the light's (`lighting.wgsl`); 14 and 15 the burn's.
// The atlas's distance field (the smooth atlas's slots, `sdf_cell` texels each): the painted
// highlights' (`sheen_vertex`), which the console's own draw reads nothing of.
@group(1) @binding(16) var sdf: texture_2d<f32>;
// The solid field and the solid cells it was made from (`solid.rs`): the map's ambient
// occlusion; and in the cells, what casts shadows on each (`Solid::casts`, its creature's glyph
// and place).
@group(1) @binding(17) var solid_field: texture_2d<f32>;
@group(1) @binding(18) var solid_cells: texture_2d<u32>;
// The cells the solid cells reach past the grid on each side (`SOLID_MARGIN` in
// `frontend/layers.rs`).
const SOLID_MARGIN: f32 = 2.0;
// The snow on the cells (`Cells::snow`): its depth in 2 mm, and what it does to the glyph.
@group(1) @binding(19) var snow_cells: texture_2d<u32>;
// The atlas's slots filled to their ink's convex hull (`Atlas::hull`), laid out as `sdf`.
@group(1) @binding(21) var hull_atlas: texture_2d<f32>;

// The snow on the ground (#3544), drawn over a cell from its depth: below `SNOW_WHOLE` cm it
// lies in patches with the ground between, thicker as it deepens; then whole. White in full
// light, blue-white in shade (`snow_white`), its surface a little uneven.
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

// Value noise over the level, 0 to 1, in pieces a cell wide across at `p` in cell widths.
fn snow_noise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash_phase(cell_hash(i));
    let b = hash_phase(cell_hash(i + vec2(1, 0)));
    let c = hash_phase(cell_hash(i + vec2(0, 1)));
    let d = hash_phase(cell_hash(i + vec2(1, 1)));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// The snow's colour at level point `at` (in cells) under `light`: white in full light,
// blue-white in shade; on a cell out of sight dimmed and greyed as remembered terrain is
// (`ui::remembered`).
fn snow_white(at: vec2<f32>, light: CellLight) -> vec3<f32> {
    let uneven = 0.96 + 0.08 * snow_noise(at * 4.0);
    if !light.lit {
        let c = params.snow_shade.rgb;
        return mix(vec3(dot(c, LUMA)), c, 0.5) * 0.1 * uneven;
    }
    let full = smoothstep(0.0, 0.25, dot(light.rgb, LUMA));
    return mix(params.snow_shade.rgb, params.snow_color.rgb, full) * uneven;
}

// Ambient occlusion at pixel `px` of the grid: how shut in by solid cells it is, 0 to 1, read
// between the solid field's texels; none on a solid cell itself.
fn occlusion_at(px: vec2<f32>) -> f32 {
    let at = px / params.cell_size + SOLID_MARGIN;
    if textureLoad(solid_cells, vec2<i32>(floor(at)), 0).r != 0u {
        return 0.0;
    }
    let size = vec2<f32>(textureDimensions(solid_cells));
    return textureSampleLevel(solid_field, smooth_sampler, at / size, 0.0).r;
}

// What the glyph the grid draws on a cell of the solid cells casts (`Solid::casts`): how tall it
// stands for the sky's shadows, in quarter cells (0 none), its hull's, and a drop shadow.
const CAST_HEIGHT: u32 = 63u;
const CAST_HULL: u32 = 64u;
const CAST_DROP: u32 = 128u;
// A creature's height for the sky's shadows, in cells.
const CREATURE_HEIGHT: f32 = 1.0;
// A drop shadow: how far below the thing it lies, and its edge's softness, in cell widths.
const DROP_SHIFT: f32 = 0.16;
const DROP_SPREAD: f32 = 0.1;
// Where a glyph stands in its cell, down from its top: the foot its sky's shadow starts from.
const FOOT: f32 = 0.8;
// The tallest caster, in cells (the tallest terrain's height), which bounds a shadow's reach.
const TALLEST: f32 = 3.0;
// The sky's diffuse light on open ground against the direct beam's (`compose_light.wgsl`).
const DIFFUSE: f32 = 0.1;

// Something on the map that casts shadows (#3600): its glyph's atlas slot, where that glyph is
// drawn (its cell's top left corner, in cells of the solid cells), whether its hull casts, its
// height for the sky's shadows in cells (0 none), and whether it casts a drop shadow.
struct Caster {
    slot: u32,
    at: vec2<f32>,
    hull: bool,
    height: f32,
    drop: bool,
}

// The casters on cell `c` of the solid cells: the glyph the grid draws there, if it casts, and
// the creature drawn there (`creature_byte`: a nibble each way from its cell's middle, x low).
fn casters_at(c: vec2<i32>) -> array<Caster, 2> {
    let none = Caster(0u, vec2(0.0), false, 0.0, false);
    var out = array(none, none);
    if any(c < vec2(0)) || any(c >= vec2<i32>(textureDimensions(solid_cells))) {
        return out;
    }
    let texel = textureLoad(solid_cells, c, 0);
    let casts = texel.g >> 8u;
    let grid = c - vec2(i32(SOLID_MARGIN));
    if casts != 0u && all(grid >= vec2(0)) && all(grid < vec2<i32>(params.grid_size)) {
        let g = textureLoad(glyphs, grid, 0);
        let height = f32(casts & CAST_HEIGHT) / 4.0;
        let hull = (casts & CAST_HULL) != 0u;
        // What stands in a wall (a wall torch) drops no shadow.
        let drop = (casts & CAST_DROP) != 0u && texel.r == 0u;
        out[0] = Caster(g.r | (g.g << 8u), vec2<f32>(c), hull, height, drop);
    }
    if texel.a != 0u {
        let shift = (vec2<f32>(vec2(texel.a & 15u, texel.a >> 4u)) - 8.0) / 16.0;
        out[1] = Caster(texel.b, vec2<f32>(c) + shift, false, CREATURE_HEIGHT, true);
    }
    return out;
}

// The ink of glyph `index` at `local` (0 to 1 across its cell), read between the smooth atlas's
// texels, or its hull's, read between the hulls' (laid out as the distance field).
fn ink_at(index: u32, local: vec2<f32>, hull: bool) -> f32 {
    if any(local < vec2(0.0)) || any(local >= vec2(1.0)) {
        return 0.0;
    }
    let slot = vec2<f32>(slot_of(index));
    if hull {
        let p = clamp(local * params.sdf_cell, vec2(0.5), params.sdf_cell - vec2(0.5));
        let uv = (slot * params.sdf_cell + p) / vec2<f32>(textureDimensions(hull_atlas));
        return textureSampleLevel(hull_atlas, smooth_sampler, uv, 0.0).r;
    }
    let ss = params.cell_size * f32(params.supersample);
    let p = clamp(local * ss, vec2(0.5), ss - vec2(0.5));
    let uv = (slot * ss + p) / vec2<f32>(textureDimensions(smooth_atlas));
    return textureSampleLevel(smooth_atlas, smooth_sampler, uv, 0.0).r;
}

// The drop shadows' depth at pixel `px` of the grid (#3519): what stands on the cells about it,
// each its glyph's ink set `DROP_SHIFT` down and softened over `DROP_SPREAD` (five reads of
// it), 0 to 1; none on a solid cell.
fn drop_at(px: vec2<f32>) -> f32 {
    let at = px / params.cell_size + SOLID_MARGIN;
    let home = vec2<i32>(floor(at));
    if textureLoad(solid_cells, home, 0).r != 0u {
        return 0.0;
    }
    var depth = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let casters = casters_at(home + vec2(dx, dy));
            for (var k = 0; k < 2; k++) {
                let c = casters[k];
                if c.drop {
                    let local = at - c.at - vec2(0.0, DROP_SHIFT);
                    let r = vec2(DROP_SPREAD, DROP_SPREAD * params.cell_size.x / params.cell_size.y);
                    let ink = ink_at(c.slot, local, false) + ink_at(c.slot, local + r, false)
                        + ink_at(c.slot, local - r, false) + ink_at(c.slot, local + vec2(r.x, -r.y), false)
                        + ink_at(c.slot, local + vec2(-r.x, r.y), false);
                    depth = max(depth, ink / 5.0);
                }
            }
        }
    }
    return depth;
}

// How much of the sky's light the casters about pixel `px` of the grid hide (#3600), 0 to 1:
// each stands upright at its glyph's foot, and its glyph's ink (or hull) is cast away from the
// sun or the moon, `height` times the shadow a cell-tall caster casts
// (`light_table.shadow.zw`), as wide as its cell across. Walls cast none here: theirs are the
// game's, whole cells (`compose_light.wgsl`).
fn cast_at(px: vec2<f32>) -> f32 {
    let shadow = light_table.shadow.zw;
    let length = length(shadow);
    if length < 1e-3 {
        return 0.0;
    }
    let at = px / params.cell_size + SOLID_MARGIN;
    let way = shadow / length;
    let side = vec2(-way.y, way.x);
    var hidden = 0.0;
    let steps = i32(ceil(length * TALLEST)) + 1;
    for (var k = 0; k <= steps; k++) {
        for (var s = -1; s <= 1; s++) {
            let p = at - way * f32(k) + side * f32(s);
            let casters = casters_at(vec2<i32>(floor(p - vec2(0.0, FOOT - 0.5))));
            for (var n = 0; n < 2; n++) {
                let c = casters[n];
                if c.height <= 0.0 {
                    continue;
                }
                // From its foot: up its glyph (t, 0 to 1 at the cell's top) and across it.
                let r = at - (c.at + vec2(0.5, FOOT));
                let t = dot(r, way) / (length * c.height);
                if t >= 0.0 && t <= 1.0 {
                    let local = vec2(0.5 + dot(r, side), FOOT * (1.0 - t));
                    hidden = max(hidden, ink_at(c.slot, local, c.hull));
                }
            }
        }
    }
    // The light a shadow keeps against the beam by the sun's height (`sky_shaded`).
    let sine = 1.0 / sqrt(1.0 + length * length);
    return hidden * sine / (sine + DIFFUSE);
}

// The walls' edges at pixel `px` of grid cell `cell` (#3523), as a share of the colour to add:
// inside a solid cell along its sides toward open cells in sight, a dark contact line on the
// cell's edge (`EDGE_LINE`) and a lighter rim just within it (`EDGE_RIM`, `EDGE_INSET` cell
// widths in), each a Gaussian of `EDGE_WIDTH` cell widths. The distance is to the nearest of
// the eight neighbours open and in sight, by its box, so an outer corner rounds and an inner one
// meets. A solid cell with no solid neighbour on a side (a lone tree, a pillar) takes none: the
// edge belongs to a wall's run, not a box round one cell.
const EDGE_WIDTH: f32 = 0.07;
const EDGE_INSET: f32 = 0.16;
const EDGE_LINE: f32 = -0.7;
const EDGE_RIM: f32 = 1.0;
fn edge_at(px: vec2<f32>, cell: vec2<i32>) -> f32 {
    let at = px / params.cell_size + SOLID_MARGIN;
    let home = cell + vec2(i32(SOLID_MARGIN));
    if textureLoad(solid_cells, home, 0).r == 0u {
        return 0.0;
    }
    var nearest = 1.0;
    var run = false;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let other = home + vec2(dx, dy);
            let solid = textureLoad(solid_cells, other, 0).r != 0u;
            run = run || (solid && dx * dy == 0 && dx + dy != 0);
            if !solid && in_sight(light_flags, cell + vec2(dx, dy)) {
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

// The air's density at pixel `px` of the grid (#3420): smoke, gas, falling snow, 0 to 1,
// read between the solid field's texels (soft across cells, stopped by the solid); none on a
// solid cell.
fn air_at(px: vec2<f32>) -> f32 {
    let at = px / params.cell_size + SOLID_MARGIN;
    if textureLoad(solid_cells, vec2<i32>(floor(at)), 0).r != 0u {
        return 0.0;
    }
    let size = vec2<f32>(textureDimensions(solid_cells));
    return textureSampleLevel(solid_field, smooth_sampler, at / size, 0.0).g;
}

// A lit colour seen through `air` of the air (#3420), top-down: what lies in it dimmed by the
// air's transmittance, and the air's own glow added over it, the point lights' light reaching
// the pixel (`sources_at`: their colour, flicker, falloff, and shadows; never the sun's, the
// moons', or the ambient, so a lit day stays clear) scattered back by it, eased toward its
// most by its brightest channel (`p / (1 + max p)`, the hue kept) so the air on a fire or a
// lamp's own cell glows without burning white.
fn through_air(color: vec3<f32>, air: f32, points: vec3<f32>) -> vec3<f32> {
    let scattered = points / (1.0 + max(points.r, max(points.g, points.b)));
    return color * exp(-params.air_dim * air) + params.air_color.rgb * scattered * (params.air_glow * air);
}

fn slot_of(index: u32) -> vec2<u32> {
    return vec2<u32>(index % params.atlas_columns, index / params.atlas_columns);
}

// Coverage of glyph `index` at whole-pixel position `local` inside the cell (1:1 atlas).
fn coverage_crisp(index: u32, local: vec2<i32>) -> f32 {
    let texel = vec2<i32>(slot_of(index)) * vec2<i32>(params.cell_size) + local;
    return textureLoad(atlas, texel, 0).r;
}

// Coverage of glyph `index` at sub-pixel position `local` inside the cell (smooth atlas). Ink
// moved outside the cell is cut off, so the glyph stays inside its cell.
fn coverage_smooth(index: u32, local: vec2<f32>) -> f32 {
    if any(local < vec2(0.0)) || any(local >= params.cell_size) {
        return 0.0;
    }
    let ss = f32(params.supersample);
    let slot = vec2<f32>(slot_of(index)) * params.cell_size * ss;
    // Stay half a texel inside the slot so filtering never reads a neighbor.
    let p = clamp(local * ss, vec2(0.5), params.cell_size * ss - vec2(0.5));
    let size = vec2<f32>(textureDimensions(smooth_atlas));
    return textureSampleLevel(smooth_atlas, smooth_sampler, (slot + p) / size, 0.0).r;
}

// `cycle_frame` in anim.rs, returning the frame's atlas slot.
fn cycle_glyph(anim: GridAnim, t: f32, phase: f32) -> u32 {
    return cycle_slot(anim.frames, cycle_frame(t, anim.speed, phase, anim.frame_count));
}

// --- Water -------------------------------------------------------------------------

// `scramble` in anim.rs (MurmurHash3 finalizer).
fn scramble(x: u32) -> u32 {
    var h = x;
    h ^= h >> 16u;
    h *= 0x85ebca6bu;
    h ^= h >> 13u;
    h *= 0xc2b2ae35u;
    return h ^ (h >> 16u);
}

// `cell_hash` in anim.rs.
fn cell_hash(p: vec2<i32>) -> u32 {
    return scramble((bitcast<u32>(p.x) * 0x8da6b343u) ^ (bitcast<u32>(p.y) * 0xd8163841u));
}

// `hash_phase` in anim.rs.
fn hash_phase(h: u32) -> f32 {
    return f32(h >> 8u) / 16777216.0;
}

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
    let p = local - flow_shift(params.time, speed, flow_step(code), params.cell_size);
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

// Haze strength of a cell (0 to 1), from the per-cell effect bytes.
fn cell_haze(cell: vec2<i32>) -> f32 {
    let max_cell = vec2<i32>(params.grid_size) - vec2(1);
    return f32(textureLoad(anims, clamp(cell, vec2(0), max_cell), 0).a) / 255.0;
}

// Haze strength at grid pixel `px`, interpolated between cell centers so it has no seams.
fn haze_at(px: vec2<f32>) -> f32 {
    if params.haze_px <= 0.0 {
        return 0.0;
    }
    let c = px / params.cell_size - vec2(0.5);
    let base = vec2<i32>(floor(c));
    let f = c - floor(c);
    let top = mix(cell_haze(base), cell_haze(base + vec2(1, 0)), f.x);
    let bottom = mix(cell_haze(base + vec2(0, 1)), cell_haze(base + vec2(1, 1)), f.x);
    return mix(top, bottom, f.y);
}

// Haze displacement at `p` (in cells) at time `t`, at most about 1: mostly sideways ripples that
// rise, like air over a fire. A glyph pixel at `p` shows the glyph moved by minus this.
fn haze_offset(p: vec2<f32>, t: f32) -> vec2<f32> {
    let rise = TAU * (p.y * 1.4 + t * 0.9) + 1.7 * sin(TAU * (p.x * 0.6 + t * 0.3));
    let x = 0.7 * sin(rise) + 0.3 * sin(TAU * (p.y * 3.1 + p.x * 0.8 + t * 1.9));
    let y = 0.35 * sin(TAU * (p.x * 1.2 - p.y * 0.5 + t * 0.7));
    return vec2(x, y);
}

// -----------------------------------------------------------------------------------------------

// Glyph over background over whatever is below (non-premultiplied output for alpha blending).
fn compose(fg: vec3<f32>, coverage: f32, bg: vec4<f32>) -> vec4<f32> {
    let alpha = coverage + bg.a * (1.0 - coverage);
    if alpha <= 0.0 {
        return vec4(0.0);
    }
    return vec4((fg * coverage + bg.rgb * bg.a * (1.0 - coverage)) / alpha, alpha);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let frag = in.position.xy;
    if any(frag < params.clip_min) || any(frag >= params.clip_max) {
        return vec4(0.0);
    }
    let px = frag - params.origin;
    let grid_px = vec2<f32>(params.grid_size) * params.cell_size;
    if any(px < vec2(0.0)) || any(px >= grid_px) {
        return vec4(0.0);
    }
    // Where the map burns (`burn.wgsl`; never on the UI): what shows there instead, or how the
    // cell scorches.
    let burning = burn_stage(frag);
    if burning.mode == BURN_SHOW {
        return vec4(burning.color, 1.0);
    }
    let cell = vec2<i32>(floor(px / params.cell_size));
    let local = px - vec2<f32>(cell) * params.cell_size;
    // The LOS mask (`sight.wgsl`): a cell out of sight takes neither haze nor glow.
    let seen = in_sight(light_flags, cell);
    // Heat haze: glyphs read their coverage from a slightly moved position (sub-pixel, so sampled
    // smoothly). Backgrounds and light stay put, so cell edges stay straight.
    let haze = select(0.0, haze_at(px), seen);
    let hazed = haze > 0.0;
    var glyph_local = local;
    if hazed {
        glyph_local += haze_offset(px / params.cell_size, params.time) * haze * params.haze_px;
    }

    let g = textureLoad(glyphs, cell, 0);
    var index = g.r | (g.g << 8u);
    let fg_texel = textureLoad(fg_colors, cell, 0);
    var fg = fg_texel.rgb;
    var bg = textureLoad(bg_colors, cell, 0);
    let a = textureLoad(anims, cell, 0);
    // Depth blur radius in pixels (0: sharp).
    let blur = min(f32(g.a), BLUR_MAX) * params.blur_px;

    var coverage = 0.0;
    var glint_strength = 0.0;
    // Where the glyph's ink is, for shape light's tilt (the wave moves it).
    var shape_local = glyph_local;
    if a.r == 0u {
        coverage = coverage_at(index, glyph_local, hazed, blur);
    } else {
        let anim = anim_table.entries[a.r - 1u];
        let phase = f32(a.g) / 256.0;
        let t = params.time;
        if anim.glint > 0.0 {
            glint_strength = anim.glint * glint(t, cell_hash(cell + params.level_origin));
        }
        if anim.kind == KIND_WAVE {
            let offset = wave_offset(t, anim.speed, anim.amount, phase) * params.cell_size.x;
            coverage = coverage_at(index, glyph_local - offset, true, blur);
            shape_local = glyph_local - offset;
        } else if anim.kind == KIND_FLOW {
            coverage = flow_coverage(index, glyph_local, anim, g.b);
        } else {
            if anim.kind == KIND_SHIMMER {
                fg = mix(fg, anim.color.rgb, shimmer_mix(t, anim.speed, phase));
            } else if anim.kind == KIND_CYCLE {
                index = cycle_glyph(anim, t, phase);
            }
            coverage = coverage_at(index, glyph_local, hazed, blur);
        }
    }
    // The map's fire (`burn_map`): the cell drawn toward the fire's colour, before the light.
    if burning.mode == BURN_PAINT {
        fg = mix(fg, burning.color, burning.amount);
        bg = vec4(mix(bg.rgb, burning.color, burning.amount), bg.a);
        coverage *= burning.ink;
    }
    if blur > 0.0 {
        // Seen from far up, the glyph is also washed toward its background.
        fg = mix(fg, bg.rgb, min(f32(g.a), BLUR_MAX) * BLUR_PULL);
    }
    // Ambient occlusion: the share of the ambient light (and of the readability floor) kept
    // toward the walls and into the corners; a point light's own light is not shut out.
    // Off (0, the UI's), its textures are not read at all.
    var kept = 1.0;
    if params.occlusion > 0.0 {
        kept = 1.0 - params.occlusion * occlusion_at(px);
    }
    // Visual light, sampled where the pixel is (not where haze moved the glyph from).
    var light = light_kept(cell, local / params.cell_size, kept);
    // Shape light on a wall in basic light: each face lit by its open neighbour, the body dim
    // (`wall_light`). Dynamic light keeps the tilt toward the open sides below. A wall torch
    // (`in_wall`) is lit so behind its glyph, which keeps its own light: the cell reads as its
    // wall, not as a box of the torch's light (#2508). A wall with snow on it (a mountain, an opaque tree) is lit
    // as the snowy ground about it.
    let snow = textureLoad(snow_cells, cell, 0).rg;
    var bg_light = light;
    if !REAL_LIGHTS && params.shape_tilt > 0.0 && light.lit && is_wall(cell) && snow.r == 0u {
        let tilted = fg_texel.a < TILTED_ALPHA;
        if !tilted || in_wall(cell) {
            bg_light.rgb = wall_light(
                cell,
                local / params.cell_size,
                params.shape_face_band,
                params.shape_face_fall,
            );
            if !tilted {
                light.rgb = bg_light.rgb;
            }
        }
    }
    // The snow on the ground (`snow_white`), over the cell's colours before the light.
    if snow.r > 0u {
        let cm = f32(snow.r) * 0.2;
        // In cell widths across and down, so the patches are round on the screen.
        let aspect = vec2(1.0, params.cell_size.y / params.cell_size.x);
        let at = (px / params.cell_size + vec2<f32>(params.level_origin)) * aspect;
        // Patches a cell or two across, ragged at their edges.
        let spot = 0.7 * snow_noise(at * 0.6) + 0.3 * snow_noise(at * 2.5);
        let lies = smoothstep(spot - 0.2, spot + 0.2, cm / SNOW_WHOLE);
        let white = snow_white(at, light);
        bg = vec4(mix(bg.rgb, white, lies), bg.a);
        if snow.g == 0u || snow.g == SNOW_KEEP {
            // A glyph the snow does not bury (a way in, an object, a mountain) that is too light
            // for the snow turns dark in its own hue, so it reads on the white (#3596).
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
            let buried = f32(snow.g - 1u) / 253.0;
            let under = select(white, params.snow_shade.rgb, light.lit);
            fg = mix(fg, under, buried * (1.0 - SNOW_TRACE) * lies);
        }
    }
    let keep = (1.0 - params.dim) * kept;
    if light.lit {
        let floor = TERRAIN_FLOOR * keep;
        fg = shade(fg, light, floor);
        bg = vec4(shade(bg.rgb, bg_light, floor), bg.a);
        // Drop shadows: the floor under and beside what stands on a cell is darkened after the
        // light, so it shows in a bright room too; the thing's own ink is not. With them the
        // casters' shadows from the sky (#3600) take the sky's share of the light; a cell the
        // game shades whole (alpha 1) has none to take.
        if params.drop > 0.0 {
            var shadow = 1.0 - params.drop * drop_at(px);
            let here = textureLoad(solid_cells, cell + vec2(i32(SOLID_MARGIN)), 0);
            let t = cell + vec2(MARGIN);
            if here.r == 0u && all(t < vec2<i32>(textureDimensions(sky_light))) {
                let sky = textureLoad(sky_light, t, 0);
                let share = dot(sky.rgb, LUMA) * (1.0 - sky.a) / max(dot(light.rgb, LUMA), 1e-4);
                if share > 0.0 {
                    shadow *= 1.0 - cast_at(px) * min(share, 1.0);
                }
            }
            bg = vec4(bg.rgb * shadow, bg.a);
            if (here.g >> 8u) == 0u {
                fg *= shadow;
            }
        }
        // The walls' edges, on the lit ground (the ink keeps its colour), so the dark stays dark.
        if params.occlusion > 0.0 {
            bg = vec4(bg.rgb * (1.0 + edge_at(px, cell)), bg.a);
        }
        // A glint reflects the light on the cell: its color (hue drift included) and intensity
        // gain (light stability); none in the dark.
        fg += glint_strength * GLINT_GAIN * min(light.rgb, vec3(1.0)) * light.gain;
        // The air over the cell: smoke, gas, falling snow (`through_air`); off, the field is
        // not read.
        if params.air_dim > 0.0 || params.air_glow > 0.0 {
            let air = air_at(px);
            if air > 0.0 {
                let points = sources_at(cell + vec2(MARGIN), local / params.cell_size, params.air_dim * air);
                fg = through_air(fg, air, points);
                bg = vec4(through_air(bg.rgb, air, points), bg.a);
            }
        }
    } else {
        // Remembered terrain darkens with the rest of the view.
        fg *= keep;
        bg = vec4(bg.rgb * keep, bg.a);
    }
    if burning.mode == BURN_TINT {
        fg *= burning.color;
        bg = vec4(bg.rgb * burning.color, bg.a);
        coverage *= burning.ink;
    }
    // Effects: lit colors stay within display range, so bright light alone never blooms; then
    // glowing glyphs (not their backgrounds) go past 1, and bloom puts a halo around them.
    if params.glow_gain > 0.0 {
        let glow = select(0.0, f32(a.b) / 255.0, seen);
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
// the background too. None where the map has burnt away (`burn.wgsl`).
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
    if !in_sight(light_flags, cell) {
        return out;
    }
    let g = textureLoad(glyphs, cell, 0);
    out.glyph = g.r | (g.g << 8u);
    var offset = vec2(0.0);
    let a = textureLoad(anims, cell, 0);
    if a.r != 0u {
        let anim = anim_table.entries[a.r - 1u];
        let phase = f32(a.g) / 256.0;
        if anim.kind == KIND_FLOW {
            return out;
        } else if anim.kind == KIND_WAVE {
            offset = wave_offset(params.time, anim.speed, anim.amount, phase) * params.cell_size.x;
            out.moved = 1.0;
        } else if anim.kind == KIND_CYCLE {
            out.glyph = cycle_glyph(anim, params.time, phase);
        }
    }
    let light = light_at(cell, vec2(0.5));
    let sheen = sheen_spots(
        sdf,
        smooth_sampler,
        vec2<f32>(slot_of(out.glyph)),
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
    let fg = textureLoad(fg_colors, cell, 0);
    let star_from = light_table.look.star_from;
    let star = select(0.0, smoothstep(star_from.x, star_from.y, shine), fg.a < TILTED_ALPHA);
    out.ink = vec4(min(shade(fg.rgb, light, TERRAIN_FLOOR * (1.0 - params.dim)), vec3(1.0)), star);
    out.light = vec4(min(light.rgb, vec3(1.0)) * light.gain * sheen.bright, sheen.size);
    let blur = min(f32(g.a), BLUR_MAX) * params.blur_px;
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
    if any(frag < params.clip_min) || any(frag >= params.clip_max) {
        return vec4(0.0);
    }
    // Where the map burns (`burn.wgsl`), the highlights go with its ink: none where it has
    // burnt away, less as it chars or catches.
    let burning = burn_stage(frag);
    if burning.mode == BURN_SHOW {
        return vec4(0.0);
    }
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
