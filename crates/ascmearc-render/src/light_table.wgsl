// The map's light as the client sends it (`Light` and `LightParams` in `frontend/layers.rs`),
// joined before `lighting.wgsl` (the shaders the light is drawn by) and `compose_light.wgsl`
// (the pass that makes it): the cells' flags, the table of point lights, each cell's reach, and
// the lights' modulation, with the walk from a light to a point that both take.
//
// `light_flags` (red): `LIT` on the cells in sight, `OPAQUE` on walls, `BLOCKS` on the walls the
// player knows, `CASTER` on the cells of the creatures the player has noticed; green the cell's
// colour saturation (a byte over 255); blue and alpha the field light (`particles.wgsl`).
//
// `light_reach`: bit `i` of its first three words where light `i` of the table reaches the cell
// in the game; the fourth word the share of those lights' red, green, and blue the cell takes (a
// byte each from the lowest, over 128), and in its highest byte the share of a free light's light
// the cell keeps (over 128 too).
//
// `light_mods`: one texel a light, written once a frame by `compose_light.wgsl::modulate`: what
// its colour is times now (the flicker's hue, its fade, the spells' darkening, slow eyes) and in
// alpha its intensity (the flicker's gain).

@group(1) @binding(10) var light_flags: texture_2d<u32>;
@group(1) @binding(11) var light_mods: texture_2d<f32>;
@group(1) @binding(12) var<storage, read> light_table: LightTable;
@group(1) @binding(13) var light_reach: texture_2d<u32>;

// `PointLight` in `frontend/layers.rs`.
struct PointLight {
    // Its place (cells of the light grid), `R²` of its falloff, and the share of it drawn (its
    // fade).
    place: vec4<f32>,
    // Its red, green, and blue at the light.
    color: vec4<f32>,
    // Its flicker: the intensity's amount and speed, the hue's degrees and speed.
    drift: vec4<f32>,
    // Its dips: depth, every, length.
    dips: vec4<f32>,
    // The flicker's key, and the light's kind (`SOFT`, `BRIGHT`).
    kind: vec4<u32>,
}

// The painted highlights' look (`data/highlights.toml`, `shape.wgsl`): all 0 paints none.
struct SheenLook {
    turn: vec4<f32>,
    size: vec2<f32>,
    edge: vec2<f32>,
    bright: vec2<f32>,
    next: vec2<f32>,
    star_from: vec2<f32>,
    star: vec2<f32>,
    dome: f32,
    lift: f32,
    spread: f32,
    reach: f32,
    bend: f32,
    apart: f32,
    keep: f32,
    gleam: f32,
    facet: f32,
    fine: f32,
    full: f32,
    tint: f32,
    over: f32,
    rise: f32,
}

// `LightTable`: how many lights there are, how many of them (the first) the cells' reach names
// (the rest are free: they light every lit cell they have a clear way to), whether creatures
// cast shadows, a shadow's keep and reach and the sky's shadow step (away from the sun or the
// moon; 0 for none), and the painted highlights' look.
struct LightTable {
    count: u32,
    reached: u32,
    casters: u32,
    shadow: vec4<f32>,
    look: SheenLook,
    lights: array<PointLight>,
}

const LIT: u32 = 1u;
const OPAQUE: u32 = 2u;
const BLOCKS: u32 = 8u;
// A solid feature set in a wall (a wall torch): its background lit as the wall is (`IN_WALL` in
// lighting.rs).
const IN_WALL: u32 = 16u;
// A creature the player has noticed stands there: it shades the light behind it.
const CASTER: u32 = 64u;
// A light's falloff squared: softer, for a light far brighter than a lamp (a spell's).
const SOFT: u32 = 1u;
// A light the spells' darkening leaves alone (a spell's own light, a flash).
const BRIGHT: u32 = 2u;
// The most cells a light's way crosses (`MAX_STEPS` in light_sources.rs): more than any light's
// reach.
const MAX_STEPS: i32 = 64;
// A colour's luminance weights (Rec. 709).
const LUMA: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

fn flags_at(t: vec2<i32>) -> vec2<u32> {
    let size = vec2<i32>(textureDimensions(light_flags));
    if any(t < vec2(0)) || any(t >= size) {
        return vec2(0u);
    }
    return textureLoad(light_flags, t, 0).rg;
}

fn is_open(t: vec2<i32>) -> bool {
    return (flags_at(t).r & (LIT | OPAQUE)) == LIT;
}

// The cells the grid's light is read between at `frac` (0 to 1 each way) in light grid cell `t`,
// an open one, and their weights, summing to 1: bilinear between the centres of its cell and the
// three nearest, leaving out those not open (and the diagonal unless an orthogonal one next to
// it is open): `interpolation_weights` and `VisualLight::sample` in lighting.rs. The one
// weighting of the grid's light (`grid_light_at`), the point lights' reach (`sources_at`), and
// the share of it the glyphs' shadows take (`sky_shadow.wgsl`'s `sky_share`), so a shadow takes
// that share of the very light it darkens.
struct GridWeights {
    cells: array<vec2<i32>, 4>,
    weights: vec4<f32>,
}

fn grid_weights(t: vec2<i32>, frac: vec2<f32>) -> GridWeights {
    let f = frac - vec2(0.5);
    let step = select(vec2(1), vec2(-1), f < vec2(0.0));
    let a = abs(f);
    let cells = array(t, t + vec2(step.x, 0), t + vec2(0, step.y), t + step);
    let open_x = is_open(cells[1]);
    let open_y = is_open(cells[2]);
    let open_d = (open_x || open_y) && is_open(cells[3]);
    let weights = vec4(
        (1.0 - a.x) * (1.0 - a.y),
        select(0.0, a.x * (1.0 - a.y), open_x),
        select(0.0, (1.0 - a.x) * a.y, open_y),
        select(0.0, a.x * a.y, open_d),
    );
    return GridWeights(cells, weights / dot(weights, vec4(1.0)));
}

// The share of light `light`'s colour it gives at `p` (cells of the light grid):
// `PointLight::falloff`.
fn light_falloff(light: PointLight, p: vec2<f32>) -> f32 {
    let d = p - light.place.xy;
    let r2 = light.place.z;
    let share = max(r2 - dot(d, d), 0.0) / max(r2, 1e-6);
    return select(share, share * share, (light.kind.y & SOFT) != 0u);
}

// The share of a point light's light that shows over `steady`, the cell's light without the
// table's (#3643): eyes take in what the day already lights, so a lamp lights the dark nearly
// whole, about half of it at dusk, a faint warmth at an overcast noon, and none in full light,
// never a white blob on noon snow. The headroom to full light, squared.
fn adapted(steady: vec3<f32>) -> f32 {
    let room = max(1.0 - dot(steady, LUMA), 0.0);
    return room * room;
}

// Whether light `i` is among the lights of a cell's `reach` (`light_reach`'s texel).
fn reached(reach: vec4<u32>, i: u32) -> bool {
    return (reach[i >> 5u] & (1u << (i & 31u))) != 0u;
}

// How much of a light gets past a creature to a point `behind` cells from it: the shadow's keep
// next to it, easing back to all of it at the shadow's reach (`keep` in light_sources.rs).
fn caster_keep(behind: f32) -> f32 {
    let keep = light_table.shadow.x;
    let t = clamp((behind - 1.0) / max(light_table.shadow.y - 1.0, 1e-3), 0.0, 1.0);
    return keep + (1.0 - keep) * t * t * (3.0 - 2.0 * t);
}

// The share of a light at `start` that reaches `stop` (cells of the light grid) over the cells
// the straight way between them crosses, in order, past the light's own cell and before
// `stop`'s. With `walls`, none where a cell that blocks (`BLOCKS`: a wall the player knows) is
// in the way; a light in a wall shines from its face (the walls the way leaves first stop
// nothing), and through a corner exactly the cells beside it stop nothing. Each creature in the
// way (`CASTER`) keeps `caster_keep` of it, by how far behind the creature `stop` is. `way` in
// light_sources.rs.
fn light_way(start: vec2<f32>, stop: vec2<f32>, walls: bool) -> f32 {
    let casters = light_table.casters != 0u;
    if !walls && !casters {
        return 1.0;
    }
    let d = stop - start;
    var cell = vec2<i32>(floor(start));
    let end = vec2<i32>(floor(stop));
    let step = vec2<i32>(sign(d));
    let edge = select(floor(start), floor(start) + 1.0, d > vec2(0.0));
    let none = d == vec2(0.0);
    var t = select((edge - start) / d, vec2(1e30), none);
    let delta = select(1.0 / abs(d), vec2(1e30), none);
    var leaving = (flags_at(cell).r & BLOCKS) != 0u;
    var kept = 1.0;
    for (var i = 0; i < MAX_STEPS; i++) {
        if all(cell == end) {
            return kept;
        }
        if abs(t.x - t.y) < 1e-5 {
            cell += step;
            t += delta;
        } else if t.x < t.y {
            cell.x += step.x;
            t.x += delta.x;
        } else {
            cell.y += step.y;
            t.y += delta.y;
        }
        if all(cell == end) {
            return kept;
        }
        let flags = flags_at(cell).r;
        if walls {
            if (flags & BLOCKS) == 0u {
                leaving = false;
            } else if !leaving {
                return 0.0;
            }
        }
        if casters && (flags & CASTER) != 0u {
            kept *= caster_keep(distance(vec2<f32>(cell) + 0.5, stop));
        }
    }
    return kept;
}
