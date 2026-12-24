// The compose pass: the map's light made on the GPU from the game's light as the client
// sends it about once a turn (`Light` in `frontend/layers.rs`) and what moves with time. Two
// draws of one triangle, each only on a frame something in it changed (`compose.rs`):
//
// - `modulate`, into `light_mods` (one texel a light of the table): the light's flicker now,
//   a pure function of its key, its stability, and the frame's visual time, with what scales
//   all of its light alike (its fade, the spells' darkening, slow eyes);
// - `compose`, into the map's light texture (one texel a cell: red, green, and blue light, and
//   in alpha its colour saturation, how deep in sight it is, and the intensity gain the shading
//   applies, `pack_light`), which every shader that lights by the map reads (`lighting.wgsl`).
//
// A cell's light is its base light (ambient, what is not a light of the table) and the
// sky's (the sun's under the cloud shadows and the terrain's shadows), with the table's
// lights that reach it: each one's colour times its falloff at the cell's centre, the cell's
// share, its modulation, and what the creatures in its way keep of it (`light_way`). All of
// that eases in where the game's light rose (`light_ease`). Then the lights the darkening leaves
// alone (they never ease). In dynamic light the table's lights are left out of the open cells,
// which `lighting.wgsl::sources_at` lights per pixel. A solid cell in sight takes the light of
// the brightest open cell seen before the faces it shows the viewer, the table's lights
// included, flat, in both modes, its saturation with it.

// `LightParams` in `frontend/layers.rs`, as `bytes::compose` packs it.
struct ComposeParams {
    // The level position of the light grid's first cell (the clouds are the level's).
    origin: vec2<f32>,
    // The share of light the spells' darkening keeps, and slow eyes' factor.
    keep: f32,
    eyes: f32,
    // The visual time the running ease began, and how long it takes.
    ease_start: f32,
    ease_seconds: f32,
    // `FLICKER`, `DYNAMIC`, `SKY`, `EASE`, `CLOUDS`, `CLOUDS_MOVE`.
    switches: u32,
    // The cloud shadows: a patch's size (cells), the wind (cells a second), and the most of
    // the sun's light a patch takes.
    clouds: vec4<f32>,
    // The noise below which there is no cloud, and how far above it a patch is at its depth.
    cloud_edge: vec4<f32>,
    // The sky's shadow line: the cells a step along it (away from the sun or the moon), the
    // steps of the shadow a caster a cell tall casts, and the sun's or the moon's height above
    // the horizon (degrees).
    sky_shadow: vec4<f32>,
    // The sun's or the moon's apparent diameter, in degrees, over the share of its direct light
    // the clouds let through: the penumbra's source, wider the more of the light the sky gives.
    sky_disc: f32,
    // The most steps walked toward the sun or the moon for what shades a cell
    // (`bytes.rs::sky_steps`).
    sky_steps: u32,
    // The viewer's light grid cell.
    viewer: vec2<f32>,
}

// What casts shadows from the sky (`Casters`), a word a cell: the light grid's cells and those past
// it toward the sun or the moon.
struct CasterPlane {
    size: vec2<u32>,
    before: vec2<u32>,
    quarters: array<i32>,
}

@group(1) @binding(0) var<uniform> compose_params: ComposeParams;
@group(1) @binding(1) var<storage, read> caster_facts: CasterPlane;

const FLICKER: u32 = 1u;
const DYNAMIC: u32 = 2u;
const SKY: u32 = 4u;
const EASE: u32 = 8u;
const CLOUDS: u32 = 16u;
const CLOUDS_MOVE: u32 = 32u;

const TAU: f32 = 6.2831853;
// Salts that give the hue, the dips, and the second octave their own streams per light.
const HUE: u32 = 0x4f6cdd1du;
const DIPS: u32 = 0x676a9a99u;
const DIP_DEPTH: u32 = 0xd9b4e019u;
const OCTAVE: u32 = 0x9e3779b9u;
// The cloud noise's seed.
const CLOUD_SEED: u32 = 0x636c6f75u;
// The sky's diffuse light on open ground against the direct beam's on ground facing it
// (`sky_shaded`).
const DIFFUSE: f32 = 0.1;
// Rounds a step's halves away from zero, as the game's line does: a hair more than its own error.
const HALF_UP: f32 = 0.50004;

fn switched(which: u32) -> bool {
    return (compose_params.switches & which) != 0u;
}

// A random value in -1 to 1 for `key` at lattice index `i`.
fn lattice(key: u32, i: i32) -> f32 {
    return hash_phase(mix32(key ^ mix32(bitcast<u32>(i)))) * 2.0 - 1.0;
}

// Value noise in -1 to 1: random values at whole `x`, eased in between.
fn value_noise(key: u32, x: f32) -> f32 {
    let i = floor(x);
    let t = x - i;
    let ease = t * t * (3.0 - 2.0 * t);
    return mix(lattice(key, i32(i)), lattice(key, i32(i) + 1), ease);
}

// Smooth noise in -1 to 1: two octaves, the second faster and weaker, so a light drifts calmly
// with a little life in it.
fn noise(key: u32, x: f32) -> f32 {
    return 0.7 * value_noise(key, x) + 0.3 * value_noise(key ^ OCTAVE, x * 2.3 + 0.37);
}

// How deep into a dip a light is at `time`: 0 outside dips, rising smoothly to between 0.5 and
// 1 (drawn per dip) and back. Time is cut into slots of `every` seconds; each holds one dip of
// `length` seconds at a moment drawn from the key and the slot, so dips never overlap and come
// about once every `every` seconds, irregularly.
fn dip(key: u32, every: f32, length: f32, time: f32) -> f32 {
    let slot = floor(time / every);
    let index = i32(slot);
    let at = 0.5 * (lattice(key ^ DIPS, index) + 1.0);
    let start = (slot + at * (1.0 - length / every)) * every;
    let x = (time - start) / length;
    if x < 0.0 || x >= 1.0 {
        return 0.0;
    }
    let strength = 0.5 + 0.25 * (lattice(key ^ DIP_DEPTH, index) + 1.0);
    return strength * 0.5 * (1.0 - cos(TAU * x));
}

// Per-channel multipliers that turn the hue of light of colour `color` by `degrees` (positive
// turns red toward yellow), keeping its luminance. The turn scales the two weaker channels
// together against the strongest, as a flame's colour moves when it burns hotter or cooler; a
// colour whose weaker channels are equal (grey, pure red) has no hue to turn this way.
fn hue_tint(color: vec3<f32>, degrees: f32) -> vec3<f32> {
    var top = 2;
    if color.r >= color.g && color.r >= color.b {
        top = 0;
    } else if color.g >= color.b {
        top = 1;
    }
    let next = (top + 1) % 3;
    let prev = (top + 2) % 3;
    let toward = select(-1.0, 1.0, color[next] >= color[prev]);
    let mid = max(color[next], color[prev]);
    let low = min(color[next], color[prev]);
    if mid - low <= 0.0 || color[top] <= 0.0 {
        return vec3(1.0);
    }
    // Where the hue lies between the strongest channel's primary (0) and the secondary toward
    // the middle channel (1), in steps of 60 degrees; scaling the weaker channels by `f` moves
    // it to f·(mid − low) / (top − f·low).
    let at = (mid - low) / (color[top] - low);
    let to = clamp(at + toward * degrees / 60.0, 0.0, 1.0);
    var tint = vec3(to * color[top] / (mid - low + to * low));
    tint[top] = 1.0;
    let turned = dot(color * tint, LUMA);
    if turned <= 0.0 {
        return vec3(1.0);
    }
    return tint * (dot(color, LUMA) / turned);
}

// A light's modulation now: its hue's tint times what scales all of its light alike, and in
// alpha its intensity.
@fragment
fn modulate(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let i = u32(position.x);
    if i >= light_table.count {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    let light = light_table.lights[i];
    var tint = vec3(1.0);
    var gain = 1.0;
    if switched(FLICKER) {
        let key = light.kind.x;
        let time = frame.time;
        var deep = 0.0;
        if light.dips.x != 0.0 {
            deep = dip(key, light.dips.y, light.dips.z, time);
            gain -= light.dips.x * deep;
        }
        if light.drift.x != 0.0 {
            gain += light.drift.x * noise(key, time * light.drift.y);
        }
        if light.drift.z != 0.0 {
            // A dip pulls the drift toward the deep end: all the way at its bottom.
            let drift = noise(key ^ HUE, time * light.drift.w) * (1.0 - deep) - deep;
            tint = hue_tint(light.color.rgb, light.drift.z * drift);
        }
    }
    let kept = select(compose_params.keep, 1.0, (light.kind.y & BRIGHT) != 0u);
    return vec4(tint * (light.place.w * kept * compose_params.eyes), gain);
}

// Value noise in 0 to 1 over the plane: random values at whole points, eased in between.
fn value_noise_2d(seed: u32, p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f0 = p - cell;
    let f = f0 * f0 * (3.0 - 2.0 * f0);
    let c = vec2<i32>(cell);
    let h = mix32(seed);
    let a = hash_phase(mix32(bitcast<u32>(c.x) ^ mix32(bitcast<u32>(c.y) ^ h)));
    let b = hash_phase(mix32(bitcast<u32>(c.x + 1) ^ mix32(bitcast<u32>(c.y) ^ h)));
    let c0 = hash_phase(mix32(bitcast<u32>(c.x) ^ mix32(bitcast<u32>(c.y + 1) ^ h)));
    let d = hash_phase(mix32(bitcast<u32>(c.x + 1) ^ mix32(bitcast<u32>(c.y + 1) ^ h)));
    return mix(mix(a, b, f.x), mix(c0, d, f.x), f.y);
}

// The share of the sun's light the cell whose centre is `at` (level cells) keeps under the
// cloud shadows: two octaves of value noise carried by the wind, 1 in the open, down to
// 1 less the depth under a patch's heart.
fn cloud(at: vec2<f32>) -> f32 {
    if !switched(CLOUDS) {
        return 1.0;
    }
    let time = select(0.0, frame.time, switched(CLOUDS_MOVE));
    let p = (at - compose_params.clouds.yz * time) / compose_params.clouds.x;
    let folds = (value_noise_2d(CLOUD_SEED, p) + 0.5 * value_noise_2d(CLOUD_SEED ^ OCTAVE, p * 2.0)) / 1.5;
    let cover = smoothstep(0.0, 1.0, (folds - compose_params.cloud_edge.x) / compose_params.cloud_edge.y);
    return 1.0 - compose_params.clouds.w * cover;
}

// How tall what stands on light grid cell `t`, or past the grid toward the body, is in quarter
// cells: below 0 where the glyphs' shadows draw its shape, above where it shades whole cells.
fn caster_at(t: vec2<i32>) -> f32 {
    let past = vec2<i32>(caster_facts.size) - light_size();
    let before = select(vec2(0), past, compose_params.sky_shadow.xy > vec2(0.0));
    let i = facts_index(caster_facts.size, t + before);
    return f32(select(0, caster_facts.quarters[max(i, 0)], i >= 0));
}

// How much of the sun's disc (or a moon's) the terrain hides from light grid cell `t`, 0 to 1, by
// the casters on the cells of the game's own line toward the body (`HALF_UP`). One that shades whole cells hides the disc by its top
// seen from the cell, so a shadow is sharp at its foot and a cell or two soft at the end of a long
// winter shadow; it reaches no cell the game lights but one lit for what stands on it. One the
// glyphs' shadows draw (`sky_shadow.wgsl`) hides nothing here. Where the game shades the cell and
// none of them does, the player does not know the cause: whole.
fn sky_hidden(t: vec2<i32>) -> f32 {
    let game = light_sky(t).a;
    let line = compose_params.sky_shadow;
    let h = sky_height();
    var hidden = 0.0;
    var known = false;
    for (var k = 1; k <= i32(compose_params.sky_steps); k++) {
        let off = line.xy * f32(k);
        let caster = caster_at(t - vec2<i32>(sign(off) * floor(abs(off) + HALF_UP)));
        // The steps its shadow is long, the game's.
        let reach = floor(abs(caster) / 4.0 * line.z + 0.5);
        let reaches = f32(k) <= reach;
        known = known || reaches;
        if caster > 0.0 && !(reaches && game == 0.0) {
            let rise = atan(reach * tan(h) / (f32(k) - 0.5));
            let disc = max(radians(compose_params.sky_disc), 1e-4);
            hidden = max(hidden, clamp(0.5 + (rise - h) / disc, 0.0, 1.0));
        }
    }
    return select(hidden, 1.0, game > 0.0 && !known);
}

// The sun's or the moon's height above the horizon, in radians.
fn sky_height() -> f32 {
    return radians(clamp(compose_params.sky_shadow.w, 0.0, 90.0));
}

// The sky's light on light grid cell `t` in the terrain's shadows: the share of the disc hidden
// takes the beam, and a low sun gives a weaker shadow. A beam at height h lights the ground by sin
// h against the sky's diffuse light (`DIFFUSE`), so a shadow takes at most sin h / (sin h +
// DIFFUSE) of the light; the light it keeps is grey, under the sky's own blue in the base light.
fn sky_shaded(t: vec2<i32>) -> vec3<f32> {
    let sky = light_sky(t).rgb;
    let hidden = sky_hidden(t);
    let h = sky_height();
    let kept = DIFFUSE / (sin(h) + DIFFUSE);
    return sky * (1.0 - hidden) + vec3(dot(sky, LUMA) * kept * hidden);
}

// The share of light grid cell `t`'s steady light drawn while it eases in.
fn eased(t: vec2<i32>) -> vec3<f32> {
    if !switched(EASE) {
        return vec3(1.0);
    }
    let began = light_ease(t);
    let x = clamp(
        (frame.time - compose_params.ease_start) / max(compose_params.ease_seconds, 1e-6),
        0.0,
        1.0,
    );
    return began + (vec3(1.0) - began) * (1.0 - (1.0 - x) * (1.0 - x));
}

// The steady light on light grid cell `t`: its base light and the sky's under the clouds, which
// the darkening scales and the ease eases.
fn steady_at(t: vec2<i32>) -> vec3<f32> {
    var steady = light_base(t);
    if switched(SKY) {
        steady += sky_shaded(t) * cloud(vec2<f32>(t) + 0.5 + compose_params.origin);
    }
    return steady * eased(t) * (compose_params.keep * compose_params.eyes);
}

@fragment
fn compose(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let t = vec2<i32>(position.xy);
    let flags = light_flags(t);
    if (flags & LIT) == 0u {
        return vec4(0.0);
    }
    if (flags & BLOCKS) == 0u {
        return cell_light(t, !switched(DYNAMIC) || (flags & OPAQUE) != 0u);
    }
    // A solid cell in sight carries no light of the game's: it takes the light of the brightest
    // open cell seen before the faces it shows the viewer (`faces`), the table's lights and all,
    // so a wall lit only on its far side stays dark on the near one, also where the far side
    // shows through a door; with none it is dark, in its own saturation (the terminal's
    // `solid_light` on the CPU: change both together, `wall_light.txt` holds them to it).
    let toward = vec2<i32>(sign(compose_params.viewer - vec2<f32>(t)));
    var brightest = vec4(0.0, 0.0, 0.0, pack_light(light_saturation(t), 1.0, 1.0));
    for (var k = 0; k < 9; k++) {
        let d = vec2(k % 3 - 1, k / 3 - 1);
        let q = t + d;
        if (light_flags(q) & (LIT | BLOCKS)) == LIT && dot(toward, faces(t, d)) > 0 {
            let near = cell_light(q, true);
            if dot(near.rgb, LUMA) > dot(brightest.rgb, LUMA) {
                brightest = near;
            }
        }
    }
    let look = unpack_light(brightest.a);
    return vec4(brightest.rgb, pack_light(look.x, depth_at(t), look.z));
}

// The steady light, near the least that normal eyes see by, over which a cell in sight does not fade.
const SEEN_ALONE: vec2<f32> = vec2(0.157, 0.2);

// How far the middle of light grid cell `t` is from the nearest cell remembered beside it, over
// `RIM`: 1 with none, and on a wall, which does not fade; `DEEPEST` where the steady light alone
// shows the cell (by day, not by darkvision's grey glow), as what is out of sight beside it is so
// for another reason than a light's end (a dark doorway, a corner).
fn depth_at(t: vec2<i32>) -> f32 {
    var nearest = RIM;
    for (var k = 0; k < 9 && (light_flags(t) & OPAQUE) == 0u; k++) {
        let d = vec2(k % 3 - 1, k / 3 - 1);
        if is_past(t + d) {
            nearest = min(nearest, 0.5 * length(vec2<f32>(d)));
        }
    }
    if nearest == RIM || light_saturation(t) < 1.0 {
        return nearest / RIM;
    }
    let alone = smoothstep(SEEN_ALONE.x, SEEN_ALONE.y, dot(steady_at(t), LUMA));
    return mix(nearest / RIM, DEEPEST, alone);
}

// The way the wall at solid cell `t` faces open cell `t + d`. A cell across a corner lies before the
// row of wall that runs on from `t` along it, so a row is lit to its end, also where the floor
// before the end is too dark to see; where a wall runs on both ways, or neither, `t` faces it with
// its corner.
fn faces(t: vec2<i32>, d: vec2<i32>) -> vec2<i32> {
    let x = (light_flags(t + vec2(d.x, 0)) & BLOCKS) != 0u;
    let y = (light_flags(t + vec2(0, d.y)) & BLOCKS) != 0u;
    return d * vec2(i32(!x || y), i32(!y || x));
}

// The light at the centre of light grid cell `t`, a lit one, as its texel: the steady light and,
// with `lights_too`, the table's.
fn cell_light(t: vec2<i32>, lights_too: bool) -> vec4<f32> {
    let centre = vec2<f32>(t) + 0.5;
    let ease = eased(t);
    let steady = steady_at(t);
    // The lights' light, as much of it as shows over the steady (`adapted`), and each one's
    // intensity gain weighed by how much light it draws (x) with those weights (y).
    let shows = adapted(steady);
    var lights = vec3(0.0);
    var weight = vec2(0.0);
    let count = min(light_table.count, arrayLength(&light_table.lights));
    if count > 0u && lights_too {
        let reach = light_reach(t);
        let shares = reach_shares(reach);
        for (var i = 0u; i < count; i++) {
            let free = i >= light_table.reached;
            if !free && !reached(reach, i) {
                continue;
            }
            let light = light_table.lights[i];
            let falloff = light_falloff(light, centre);
            if falloff <= 0.0 {
                continue;
            }
            let mods = textureLoad(light_mods, vec2<i32>(i32(i), 0), 0);
            // In dynamic light a cell's reach names lights a shaped thing stops too (`FOOTPRINT`).
            var lit = light.color.rgb * mods.rgb
                * (falloff * light_way(light.place.xy, centre, free || switched(DYNAMIC)) * shows);
            if !free {
                lit *= shares * select(ease, vec3(1.0), (light.kind.y & BRIGHT) != 0u);
            }
            lights += lit;
            weight += vec2(mods.a, 1.0) * (lit.r + lit.g + lit.b);
        }
    }
    weight += vec2(steady.r + steady.g + steady.b);
    let gain = select(1.0, weight.x / weight.y, weight.y > 0.0);
    return vec4(steady + lights, pack_light(light_saturation(t), depth_at(t), gain));
}

// What of `compose`'s light on light grid cell `t` a full shadow of a glyph would take
// (`sky_shadow.wgsl`): the sky's light where the terrain leaves it, less the grey a shadow keeps
// (`sky_shaded`), under the clouds and eased and scaled as the steady light. In alpha, the share
// of the table's lights that shows over the steady light (`adapted`) and the share of the sky's
// the terrain leaves plus one (`pack_look`: a half of 0 there would leave a denormal, which a GPU
// may flush), which the painted highlights rank the lights by (`sheen_way`).
@fragment
fn compose_sky(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let t = vec2<i32>(position.xy);
    if (light_flags(t) & LIT) == 0u {
        return vec4(0.0);
    }
    let shows = adapted(steady_at(t));
    if !switched(SKY) {
        return vec4(0.0, 0.0, 0.0, pack_look(shows, 1.0));
    }
    let sky = light_sky(t).rgb;
    let kept = DIFFUSE / (sin(sky_height()) + DIFFUSE);
    let left = 1.0 - sky_hidden(t);
    let taken = max(sky - vec3(dot(sky, LUMA) * kept), vec3(0.0)) * left;
    let scale = cloud(vec2<f32>(t) + 0.5 + compose_params.origin) * compose_params.keep * compose_params.eyes;
    return vec4(taken * eased(t) * scale, pack_look(shows, 1.0 + left));
}
