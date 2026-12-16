// The compose pass (#2544): the map's light made on the GPU from the game's light as the client
// sends it about once a turn (`Light` in `frontend/layers.rs`) and what moves with time. Two
// draws of one triangle, each only on a frame something in it changed (`compose.rs`):
//
// - `modulate`, into `light_mods` (one texel a light of the table): the light's flicker now,
//   a pure function of its key, its stability, and the frame's visual time, with what scales
//   all of its light alike (its fade, the spells' darkening, slow eyes);
// - `compose`, into the map's light texture (one texel a cell: red, green, and blue light, and
//   in alpha the intensity gain the shading applies), which every shader that lights by the map
//   reads (`lighting.wgsl`).
//
// A cell's light is its base light (ambient, what is not a light of the table) and the
// sky's (the sun's under the cloud shadows and its own shadows, less a creature's shadow line), with the table's
// lights that reach it: each one's colour times its falloff at the cell's centre, the cell's
// share, its modulation, and what the creatures in its way keep of it (`light_way`). All of
// that eases in where the game's light rose (`light_ease`). Then the lights the darkening leaves
// alone (they never ease). In dynamic light the table's lights are left out of the open cells,
// which `lighting.wgsl::sources_at` lights per pixel; walls take them here, flat, in both modes.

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
    // The frame's visual time, in seconds (the frame's own parameters are the vertex stages').
    time: f32,
    // The cloud shadows: a patch's size (cells), the wind (cells a second), and the most of
    // the sun's light a patch takes.
    clouds: vec4<f32>,
    // The noise below which there is no cloud, and how far above it a patch is at its depth.
    cloud_edge: vec4<f32>,
    // The sky's shadow line: the cells a step along it (away from the sun or the moon), the
    // steps a creature shades, and the sun's or the moon's height above the horizon (degrees).
    sky_shadow: vec4<f32>,
    // The sun's or the moon's apparent diameter, in degrees: the penumbra's source.
    sky_disc: f32,
    // The title's wash (`TitleWash`, under `TITLE`): how many cloud layers and flashes; the
    // grid's first cell's corner and a cell; the calm's middle and reach; its keep, and the
    // breath's period and amount; a layer's band, wavelengths, threshold, softness, wind,
    // wrap, colour, and veil (three a layer), and its noise's keys; a flash's place, reach,
    // and colour (two a flash). In pixels and seconds.
    title_count: vec2<u32>,
    title_grid: vec4<f32>,
    title_calm: vec4<f32>,
    title_breath: vec4<f32>,
    title_clouds: array<vec4<f32>, 12>,
    title_keys: array<vec4<u32>, 4>,
    title_flashes: array<vec4<f32>, 8>,
}

@group(1) @binding(0) var<uniform> compose_params: ComposeParams;
@group(1) @binding(1) var light_base: texture_2d<f32>;
@group(1) @binding(2) var light_sky: texture_2d<f32>;
@group(1) @binding(3) var light_ease: texture_2d<f32>;
@group(1) @binding(4) var light_warm: texture_2d<f32>;

const FLICKER: u32 = 1u;
const DYNAMIC: u32 = 2u;
const SKY: u32 = 4u;
const EASE: u32 = 8u;
const CLOUDS: u32 = 16u;
const CLOUDS_MOVE: u32 = 32u;
const TITLE: u32 = 64u;
const TITLE_DRIFT: u32 = 128u;

const LUMA: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);
const TAU: f32 = 6.2831853;
// Salts that give the hue, the dips, and the second octave their own streams per light.
const HUE: u32 = 0x4f6cdd1du;
const DIPS: u32 = 0x676a9a99u;
const DIP_DEPTH: u32 = 0xd9b4e019u;
const OCTAVE: u32 = 0x9e3779b9u;
// The cloud noise's seed.
const CLOUD_SEED: u32 = 0x636c6f75u;
// The most steps of the sky's shadow line walked.
const SKY_STEPS: i32 = 32;
// The sky's diffuse light on open ground against the direct beam's on ground facing it
// (`sky_shaded`).
const DIFFUSE: f32 = 0.1;
// The most steps of a shadow walked to find its length and its tip.
const TIP_STEPS: i32 = 40;

fn switched(which: u32) -> bool {
    return (compose_params.switches & which) != 0u;
}

// A 32-bit hash (lowbias32).
fn hash(x: u32) -> u32 {
    var h = x;
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return h;
}

// A hash as a number in 0 to 1.
fn unit(h: u32) -> f32 {
    return f32(h >> 8u) / 16777216.0;
}

// A random value in -1 to 1 for `key` at lattice index `i`.
fn lattice(key: u32, i: i32) -> f32 {
    return unit(hash(key ^ hash(bitcast<u32>(i)))) * 2.0 - 1.0;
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
        let time = compose_params.time;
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
    let h = hash(seed);
    let a = unit(hash(bitcast<u32>(c.x) ^ hash(bitcast<u32>(c.y) ^ h)));
    let b = unit(hash(bitcast<u32>(c.x + 1) ^ hash(bitcast<u32>(c.y) ^ h)));
    let c0 = unit(hash(bitcast<u32>(c.x) ^ hash(bitcast<u32>(c.y + 1) ^ h)));
    let d = unit(hash(bitcast<u32>(c.x + 1) ^ hash(bitcast<u32>(c.y + 1) ^ h)));
    return mix(mix(a, b, f.x), mix(c0, d, f.x), f.y);
}

// The share of the sun's light the cell whose centre is `at` (level cells) keeps under the
// cloud shadows: two octaves of value noise carried by the wind, 1 in the open, down to
// 1 less the depth under a patch's heart.
fn cloud(at: vec2<f32>) -> f32 {
    if !switched(CLOUDS) {
        return 1.0;
    }
    let time = select(0.0, compose_params.time, switched(CLOUDS_MOVE));
    let p = (at - compose_params.clouds.yz * time) / compose_params.clouds.x;
    let folds = (value_noise_2d(CLOUD_SEED, p) + 0.5 * value_noise_2d(CLOUD_SEED ^ OCTAVE, p * 2.0)) / 1.5;
    let cover = smoothstep(0.0, 1.0, (folds - compose_params.cloud_edge.x) / compose_params.cloud_edge.y);
    return 1.0 - compose_params.clouds.w * cover;
}

// The share of the sky's light light grid cell `t` keeps behind the creatures along the sky's
// shadow line toward the sun or the moon, up to the first wall: the shadow's keep next to a
// creature, easing back to all of the light one step past the shadow's end.
fn sky_way(t: vec2<i32>) -> f32 {
    let steps = min(i32(compose_params.sky_shadow.z), SKY_STEPS);
    if light_table.casters == 0u || steps <= 0 {
        return 1.0;
    }
    var kept = 1.0;
    for (var k = 1; k <= steps; k++) {
        let off = compose_params.sky_shadow.xy * f32(k);
        // Halves round away from zero, as the game's shadow lines do.
        let cell = t - vec2<i32>(sign(off) * floor(abs(off) + 0.5));
        let flags = flags_at(cell).r;
        if (flags & BLOCKS) != 0u {
            break;
        }
        if (flags & CASTER) != 0u {
            kept *= caster_keep(1.0 + f32(k - 1) * (light_table.shadow.y - 1.0) / f32(steps));
        }
    }
    return kept;
}

// A cell of the light grid in the sky's light: 1 in a shadow the game casts on open ground, 0
// in the light, -1 neither (a wall, a roof, out of sight, off the grid).
fn sky_cell(c: vec2<i32>) -> i32 {
    let size = vec2<i32>(textureDimensions(light_sky));
    if any(c < vec2(0)) || any(c >= size) {
        return -1;
    }
    let sky = textureLoad(light_sky, c, 0);
    if sky.a > 0.5 {
        return 1;
    }
    return select(-1, 0, sky.r + sky.g + sky.b > 0.0);
}

// The cell `k` steps along the sky's shadow line from `t` (toward the sun or the moon for
// negative `k`), halves rounding away from zero as the game's shadow lines do.
fn sky_step(t: vec2<i32>, k: i32) -> i32 {
    let off = compose_params.sky_shadow.xy * f32(k);
    return sky_cell(t + vec2<i32>(sign(off) * floor(abs(off) + 0.5)));
}

// How much of the sun's disc (or a moon's) the terrain hides from light grid cell `t`, 0 to 1.
// The game shades whole cells; here a shadow's tip blurs by how far the cell lies from the
// caster (sharp at its foot, a cell or two soft at the end of a long winter shadow): the
// caster's top, seen from the cell, against the disc (`sky_disc`) about the body's height h.
fn sky_hidden(t: vec2<i32>) -> f32 {
    let here = sky_cell(t);
    let h = sky_height();
    if here < 0 || all(compose_params.sky_shadow.xy == vec2(0.0)) {
        return f32(max(here, 0));
    }
    // `x`: how far into the shadow from its tip (negative past it); `length`: from the caster
    // to the tip; both in steps.
    var x = 0.0;
    var length = 0.0;
    if here == 1 {
        var tip = 1;
        while tip <= TIP_STEPS && sky_step(t, tip) == 1 {
            tip++;
        }
        if tip > TIP_STEPS || sky_step(t, tip) != 0 {
            // It ends on a wall or out of sight: no tip to soften.
            return 1.0;
        }
        var foot = 0;
        while foot < TIP_STEPS && sky_step(t, -foot - 1) == 1 {
            foot++;
        }
        x = f32(tip) - 0.5;
        length = f32(foot + tip);
    } else {
        var gap = 1;
        while gap <= TIP_STEPS && sky_step(t, -gap) == 0 {
            gap++;
        }
        if gap > TIP_STEPS || sky_step(t, -gap) != 1 {
            return 0.0;
        }
        var run = 1;
        while run < TIP_STEPS && sky_step(t, -gap - run) == 1 {
            run++;
        }
        x = 0.5 - f32(gap);
        length = f32(run);
    }
    // The caster's top seen from the cell, against the sun's disc around h: a caster as tall
    // as casts a shadow `length` long hides the disc's middle at the tip.
    let rise = atan(length * tan(h) / max(length - x, 1e-3));
    return clamp(0.5 + (rise - h) / max(radians(compose_params.sky_disc), 1e-4), 0.0, 1.0);
}

// The sun's or the moon's height above the horizon, in radians.
fn sky_height() -> f32 {
    return radians(clamp(compose_params.sky_shadow.w, 0.0, 90.0));
}

// The sky's light on light grid cell `t` in the terrain's shadows: the share of the disc hidden
// takes the beam, and a low sun gives a weaker shadow. A beam at height h lights the ground by
// sin h against the sky's diffuse light (`DIFFUSE`), so a shadow takes at most
// sin h / (sin h + DIFFUSE) of the light (0.55 at 7°, 0.89 at 53°); the light it keeps is grey,
// under the sky's own blue in the base light.
fn sky_shaded(t: vec2<i32>) -> vec3<f32> {
    let sky = textureLoad(light_sky, t, 0).rgb;
    let hidden = sky_hidden(t);
    let h = sky_height();
    let kept = DIFFUSE / (sin(h) + DIFFUSE);
    return sky * (1.0 - hidden) + vec3(dot(sky, LUMA) * kept * hidden);
}

// --- The title's wash (#3487): the client's `render/title/` (`noise.rs`, `sky.rs`), per cell ---

// The client's `anim::scramble`.
fn scramble(x: u32) -> u32 {
    var h = x;
    h ^= h >> 16u;
    h *= 0x85ebca6bu;
    h ^= h >> 13u;
    h *= 0xc2b2ae35u;
    return h ^ (h >> 16u);
}

// `noise::value`: value noise in 0 to 1, the same again every `wrap` whole points across.
fn title_value(key: u32, p: vec2<f32>, wrap: i32) -> f32 {
    let cell = floor(p);
    let f0 = p - cell;
    let f = f0 * f0 * (3.0 - 2.0 * f0);
    let c = vec2<i32>(cell);
    let n = max(wrap, 1);
    let x0 = ((c.x % n) + n) % n;
    let x1 = ((c.x + 1) % n + n) % n;
    let at = array(
        unit(scramble(bitcast<u32>(x0) ^ scramble(bitcast<u32>(c.y) ^ key))),
        unit(scramble(bitcast<u32>(x1) ^ scramble(bitcast<u32>(c.y) ^ key))),
        unit(scramble(bitcast<u32>(x0) ^ scramble(bitcast<u32>(c.y + 1) ^ key))),
        unit(scramble(bitcast<u32>(x1) ^ scramble(bitcast<u32>(c.y + 1) ^ key))),
    );
    return mix(mix(at[0], at[1], f.x), mix(at[2], at[3], f.x), f.y);
}

// `noise::folds` of two octaves, whose keys are `a` and `b`.
fn title_folds(a: u32, b: u32, p: vec2<f32>, wrap: i32) -> f32 {
    return (title_value(a, p, wrap) + 0.5 * title_value(b, p * 2.0, wrap * 2)) / 1.5;
}

// `Layer::veil`: how thick cloud layer `i` is over the pixel `at` at `time`.
fn title_veil(i: u32, at: vec2<f32>, time: f32) -> f32 {
    let a = compose_params.title_clouds[3u * i];
    let b = compose_params.title_clouds[3u * i + 1u];
    let keys = compose_params.title_keys[i];
    let wrap = i32(b.w);
    let p = vec2(at.x + a.z / 2.0 - b.z * time, at.y);
    let t = (a.y - p.y) / max(a.y - a.x, 1.0);
    if t < 0.0 || t > 1.0 {
        return 0.0;
    }
    let edge = smoothstep(0.0, 1.0, min(t, 1.0 - t) / 0.35);
    var q = p / a.zw;
    let bend = title_folds(keys.z, keys.w, vec2(q.x * 2.0, 0.5), wrap * 2);
    q.y += (bend - 0.5) * 1.6;
    let f = 0.5 + (title_folds(keys.x, keys.y, q, wrap) - 0.5) * 2.6;
    return smoothstep(0.0, 1.0, (f + (edge - 1.0) * 0.5 - b.x) / b.y);
}

// The title's light on cell `t`: the night's wash, the breathing light swelling in it, over the
// open sky the clouds' veil and the flashes' light (`Painting::wash`); then shown as much as the
// night shows, over the light of what covers it.
fn title(t: vec2<i32>) -> vec4<f32> {
    let own = textureLoad(light_base, t, 0);
    let night = textureLoad(light_sky, t, 0);
    let breath = compose_params.title_breath;
    let time = compose_params.time;
    let swell = breath.z * sin(TAU * time / breath.y);
    var rgb = night.rgb + textureLoad(light_warm, t, 0).rgb * swell;
    if night.a > 0.0 {
        let grid = compose_params.title_grid;
        let at = grid.xy + (vec2<f32>(t) + 0.5) * grid.zw;
        let calm_at = length((at - compose_params.title_calm.xy) / compose_params.title_calm.zw);
        let calm = breath.x + (1.0 - breath.x) * smoothstep(0.0, 1.0, calm_at);
        let drift = select(0.0, time, switched(TITLE_DRIFT));
        for (var i = 0u; i < compose_params.title_count.x; i++) {
            let look = compose_params.title_clouds[3u * i + 2u];
            if look.w > 0.0 {
                let veil = title_veil(i, at, drift) * look.w * night.a;
                rgb = mix(rgb, look.rgb * calm, veil);
            }
        }
        for (var i = 0u; i < compose_params.title_count.y; i++) {
            let flash = compose_params.title_flashes[2u * i];
            let d = flash.xy - at;
            let near = max(1.0 - dot(d, d) / (flash.z * flash.z), 0.0);
            rgb += compose_params.title_flashes[2u * i + 1u].rgb * (near * near * night.a * calm);
        }
    }
    return vec4(own.rgb + own.a * (rgb - night.rgb), 1.0);
}

@fragment
fn compose(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let t = vec2<i32>(position.xy);
    if switched(TITLE) {
        return title(t);
    }
    let flags = flags_at(t).r;
    if (flags & LIT) == 0u {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    let centre = vec2<f32>(t) + 0.5;
    // The share of the steady light drawn while it eases in.
    var ease = vec3(1.0);
    if switched(EASE) {
        let began = textureLoad(light_ease, t, 0).rgb;
        let x = clamp(
            (compose_params.time - compose_params.ease_start) / max(compose_params.ease_seconds, 1e-6),
            0.0,
            1.0,
        );
        ease = began + (vec3(1.0) - began) * (1.0 - (1.0 - x) * (1.0 - x));
    }
    // The steady light, which the darkening scales and the ease eases.
    var steady = textureLoad(light_base, t, 0).rgb;
    if switched(SKY) {
        steady += sky_shaded(t) * cloud(centre + compose_params.origin) * sky_way(t);
    }
    steady *= ease * (compose_params.keep * compose_params.eyes);
    // The lights' light, and each one's intensity gain weighed by how much light it draws (x)
    // with those weights (y).
    var lights = vec3(0.0);
    var weight = vec2(0.0);
    // The table's lights: on every cell in basic light, on walls (flat) in dynamic light.
    let count = min(light_table.count, arrayLength(&light_table.lights));
    if count > 0u && (!switched(DYNAMIC) || (flags & OPAQUE) != 0u) {
        let reach = textureLoad(light_reach, t, 0);
        let shares = unpack4x8unorm(reach.w) * (255.0 / 128.0);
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
            var lit = light.color.rgb * mods.rgb
                * (falloff * light_way(light.place.xy, centre, free));
            if free {
                lit *= shares.a;
            } else if (light.kind.y & BRIGHT) != 0u {
                lit *= shares.rgb;
            } else {
                lit *= shares.rgb * ease;
            }
            lights += lit;
            weight += vec2(mods.a, 1.0) * (lit.r + lit.g + lit.b);
        }
    }
    weight += vec2(steady.r + steady.g + steady.b);
    let gain = select(1.0, weight.x / weight.y, weight.y > 0.0);
    return vec4(steady + lights, gain);
}
