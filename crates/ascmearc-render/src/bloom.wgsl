// Bloom (`bloom.rs`): what the scene has brighter than 1 (a glowing glyph, a glint, a spell's
// light) spreads a faint halo about itself, added on top, so every colour within display range
// stays exactly as it was drawn. The halo is two: a tight one close about the glow, and a wide,
// fainter one that a thin line barely lights but a broad glow (a fireball) does. `frame.wgsl`,
// `fullscreen.wgsl`, and `sight.wgsl` are joined before it.
//
// Three kinds of step in one compute pass (on Metal each render pass holds some 4.6 MB), each a
// texel of its target an invocation:
//   `bright`     the scene's overbright part, into a target of half the size;
//   `blur`       a Gaussian along one axis: across, then down, for the tight halo at half size;
//                then the overbright part brought to a quarter of the size, and the wide halo
//                blurred there across and down (the frosts', `frost.rs`, too);
//   `reduce`     the quarter-size overbright part averaged down, a sixteenth at a time.
// And three of a triangle over the target:
//   `adapt`      the exposure (eye adaptation, `exposure.rs`), into one texel;
//   `composite`  the screen pass: the scene times the exposure, plus the two halos, into the
//                output, or into the screen (`screen.rs`) when something reads it back; read
//                where the warp (`Post::warp`) moves it. The halos only over the map's cells
//                in sight (the LOS mask, `sight.wgsl`, joined before this; group 2). Without
//                bloom it runs alone, with no halos and an exposure of 1, while a warp is set;
//   `present`    the screen into the output, with bloom or without (`screen.rs`).
// No tonemapping: the output clamps what is still over 1.

struct BloomParams {
    // One texel of the pass's target, in uv.
    texel: vec2<f32>,
    // `blur`, `reduce`: one texel of the source along the blur's axis (`reduce`: each axis), in uv.
    step: vec2<f32>,
    // `blur`: the Gaussian's sigma in texels, and how many texels it reaches either side.
    sigma: f32,
    reach: u32,
    // `composite`: how much of the tight halo and of the wide one is added.
    gain: f32,
    wide_gain: f32,
    // `adapt`: how far this frame's step goes towards a darker target, and towards a lighter one.
    rates: vec2<f32>,
    // `composite`: the warp (`Warp` in `frontend/frame.rs`, whose `displacement` is the
    // reference for `displacement` below). Its clip, in pixels: empty in every other pass, and
    // in the screen pass without a warp, so nothing moves.
    clip_min: vec2<f32>,
    clip_max: vec2<f32>,
    // `composite`: the exposure is at least this: 0, or 1 without bloom.
    least_exposure: f32,
    // The sway: its amplitude across and down, its phase, and its wave number (2π over the
    // wavelength; 0: the clip moves as one).
    sway: vec4<f32>,
    // The rings: each its centre, radius, and half width; and their strengths, one a channel.
    rings: array<vec4<f32>, 4>,
    strengths: vec4<f32>,
}

@group(1) @binding(0) var<uniform> params: BloomParams;
// The scene as it was drawn, in linear colour past 1 (`Rgba16Float`).
@group(1) @binding(1) var scene: texture_2d<f32>;
// `blur`, `reduce`, `adapt`: the target the pass reads; `composite`: the tight halo.
@group(1) @binding(2) var halo: texture_2d<f32>;
@group(1) @binding(3) var halo_sampler: sampler;
// `composite`: the wide halo (the other passes have `halo` here again and read nothing of it).
@group(1) @binding(4) var wide: texture_2d<f32>;
// `adapt`: the last frame's exposure; `composite`: this frame's (in the red channel). The other
// passes read nothing of it.
@group(1) @binding(5) var exposure: texture_2d<f32>;

// `bright`, `blur`, `reduce`: the target.
@group(2) @binding(0) var halo_out: texture_storage_2d<rgba16float, write>;

// `composite`'s LOS mask (group 2, `SightParams` in `bytes.rs`): the map console's clip, its
// cell (0, 0)'s top-left corner, and its cell size, in pixels; and the map's light flags.
struct SightParams {
    clip_min: vec2<f32>,
    clip_max: vec2<f32>,
    origin: vec2<f32>,
    cell_size: vec2<f32>,
}

@group(2) @binding(0) var<uniform> sight: SightParams;
@group(2) @binding(1) var<storage, read> flag_facts: WordPlane;

// How much of the halos shows at `p`, in pixels: none over a map cell out of sight, all of it
// over one in sight and off the map.
fn halo_shown(p: vec2<f32>) -> f32 {
    if any(p < sight.clip_min) || any(p >= sight.clip_max) {
        return 1.0;
    }
    let cell = vec2<i32>(floor((p - sight.origin) / sight.cell_size));
    return select(0.0, 1.0, in_sight(cell));
}

// Colours up to this bloom nothing (`BLOOM_THRESHOLD` in bloom.rs).
const THRESHOLD: f32 = 1.0;

// What of a colour is over the threshold, in its own hue: nothing up to it.
fn overbright(color: vec3<f32>) -> vec3<f32> {
    let peak = max(color.r, max(color.g, color.b));
    return color * (max(peak - THRESHOLD, 0.0) / max(peak, 0.0001));
}

// The scene's overbright part at half size: each texel the mean of its four scene pixels, each
// taken over the threshold first (a glyph's stroke is a pixel wide: averaged first, it would
// fall under the threshold and glow nothing).
@compute @workgroup_size(8, 8)
fn bright(@builtin(global_invocation_id) id: vec3<u32>) {
    let last = vec2<i32>(textureDimensions(scene)) - vec2(1);
    let p = vec2<i32>(id.xy) * 2;
    var sum = vec3(0.0);
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            sum += overbright(textureLoad(scene, min(p + vec2(x, y), last), 0).rgb);
        }
    }
    textureStore(halo_out, id.xy, vec4(sum * 0.25, 1.0));
}

// A Gaussian along `params.step`, its weights summing to 1. The taps beside the centre are
// taken in pairs, each pair one linear-filtered sample between its two texels, placed so the
// filter weighs them as the Gaussian does: half the samples for the same blur. With a reach of
// 0 it is one sample at the target texel's centre: drawn at half the source's size, the mean of
// the four texels under it (the wide halo's quarter-size source).
fn weight(i: i32) -> f32 {
    let x = f32(i) / params.sigma;
    return exp(-0.5 * x * x);
}

@compute @workgroup_size(8, 8)
fn blur(@builtin(global_invocation_id) id: vec3<u32>) {
    let uv = (vec2<f32>(id.xy) + 0.5) * params.texel;
    let reach = i32(params.reach);
    var sum = textureSampleLevel(halo, halo_sampler, uv, 0.0).rgb;
    var total = 1.0;
    for (var i = 1; i <= reach; i += 2) {
        let near = weight(i);
        let far = select(0.0, weight(i + 1), i + 1 <= reach);
        let w = near + far;
        let offset = (f32(i) + far / w) * params.step;
        sum += w * (textureSampleLevel(halo, halo_sampler, uv + offset, 0.0).rgb
            + textureSampleLevel(halo, halo_sampler, uv - offset, 0.0).rgb);
        total += 2.0 * w;
    }
    textureStore(halo_out, id.xy, vec4(sum / total, 1.0));
}

// The exposure's measure, a step of it: each texel the mean of the four by four texels under
// it, in four linear-filtered samples (`params.step` one source texel). Run until the target is
// at most `REDUCED` (`exposure.rs`) a side.
@compute @workgroup_size(8, 8)
fn reduce(@builtin(global_invocation_id) id: vec3<u32>) {
    let uv = (vec2<f32>(id.xy) + 0.5) * params.texel;
    var sum = vec3(0.0);
    for (var y = -1; y <= 1; y += 2) {
        for (var x = -1; x <= 1; x += 2) {
            let at = uv + vec2(f32(x), f32(y)) * params.step;
            sum += textureSampleLevel(halo, halo_sampler, at, 0.0).rgb;
        }
    }
    textureStore(halo_out, id.xy, vec4(sum * 0.25, 1.0));
}

// Eye adaptation (`exposure.rs`, whose constants and functions these mirror): the exposure
// stays at 1 while little is overbright, dims hard and fast as much is, and comes back
// slowly. It dims what does not glow: a scene pixel over white is dimmed less and less up to
// `EXPOSURE_KNEE` over it, the flash itself not at all.
const EXPOSURE_FLOOR: f32 = 0.0005;
const EXPOSURE_STRENGTH: f32 = 900.0;
const EXPOSURE_MIN: f32 = 0.3;
const EXPOSURE_KNEE: f32 = 0.25;
const EXPOSURE_SNAP: f32 = 0.002;

// The exposure, into one texel: the overbright mean of the reduced target (`halo`, a few texels
// a side, read whole), its target, and a step from the last exposure (`exposure`) towards it at
// this frame's rates. The second channel keeps the mean, for a look.
@fragment
fn adapt(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(halo));
    var sum = vec3(0.0);
    for (var y = 0; y < size.y; y++) {
        for (var x = 0; x < size.x; x++) {
            sum += textureLoad(halo, vec2(x, y), 0).rgb;
        }
    }
    let mean = sum / f32(size.x * size.y);
    let over = max(mean.r, max(mean.g, mean.b));
    let dip = EXPOSURE_STRENGTH * max(over - EXPOSURE_FLOOR, 0.0);
    let goal = clamp(1.0 - dip, EXPOSURE_MIN, 1.0);
    let last = textureLoad(exposure, vec2(0), 0).r;
    let rate = select(params.rates.y, params.rates.x, goal < last);
    var next = last + (goal - last) * rate;
    if abs(next - goal) < EXPOSURE_SNAP {
        next = goal;
    }
    return vec4(next, over, 0.0, 1.0);
}

// The warp's displacement at the pixel `p`: none outside its clip, else the sway's and each
// ring's summed (`Warp::displacement`, step by step).
fn displacement(p: vec2<f32>) -> vec2<f32> {
    if any(p < params.clip_min) || any(p >= params.clip_max) {
        return vec2(0.0);
    }
    let local = p - params.clip_min;
    let sway = params.sway;
    var d = sway.xy * vec2(sin(sway.z + sway.w * local.y), cos(sway.z + sway.w * local.x));
    for (var i = 0; i < 4; i++) {
        let ring = params.rings[i];
        if ring.w <= 0.0 {
            continue;
        }
        let v = p - ring.xy;
        let r = length(v);
        let t = (r - ring.z) / ring.w;
        if r > 0.0 && abs(t) < 1.0 {
            let bump = (1.0 - t * t) * (1.0 - t * t);
            d += v * (params.strengths[i] * bump / r);
        }
    }
    return d;
}

// The scene between its pixels at `at`, in pixels (bilinear by hand: the scene is read by
// texel). At a pixel's centre it is that pixel exactly.
fn scene_at(at: vec2<f32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(scene)) - vec2(1);
    let q = at - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let a = textureLoad(scene, clamp(i, vec2(0), last), 0);
    let b = textureLoad(scene, clamp(i + vec2(1, 0), vec2(0), last), 0);
    let c = textureLoad(scene, clamp(i + vec2(0, 1), vec2(0), last), 0);
    let e = textureLoad(scene, clamp(i + vec2(1, 1), vec2(0), last), 0);
    return mix(mix(a, b, f.x), mix(c, e, f.x), f.y);
}

// The screen pass: the scene times the exposure (what is over white less, the
// flash not at all), then the two halos added undimmed (the wide one filtered up from its quarter
// size), where the LOS mask lets them (`halo_shown`). Each term is neutral when nothing glows: an
// exposure of exactly 1 and halos of 0 leave the scene as it was drawn. Where the warp moves
// the picture, all of it is read at `p − d`, kept half a pixel inside the clip
// (`Warp::source`), the mask too; where it does not, at the pixel itself, as without a warp.
@fragment
fn composite(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = displacement(in.position.xy);
    var at = in.position.xy;
    var base: vec4<f32>;
    if all(d == vec2(0.0)) {
        base = textureLoad(scene, vec2<i32>(at), 0);
    } else {
        at = min(max(at - d, params.clip_min + 0.5), params.clip_max - 0.5);
        base = scene_at(at);
    }
    let uv = at * params.texel;
    let tight = textureSampleLevel(halo, halo_sampler, uv, 0.0).rgb;
    let broad = textureSampleLevel(wide, halo_sampler, uv, 0.0).rgb;
    let exposed = max(textureLoad(exposure, vec2(0), 0).r, params.least_exposure);
    let lit = clamp((max(base.r, max(base.g, base.b)) - 1.0) / EXPOSURE_KNEE, 0.0, 1.0);
    let dim = exposed + (1.0 - exposed) * lit;
    let halos = (params.gain * tight + params.wide_gain * broad) * halo_shown(at);
    return vec4(base.rgb * dim + halos, base.a);
}

// The screen (`scene` here) into the output as it is, opaque.
@fragment
fn present(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4(textureLoad(scene, vec2<i32>(in.position.xy), 0).rgb, 1.0);
}
