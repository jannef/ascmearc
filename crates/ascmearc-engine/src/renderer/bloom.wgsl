// Bloom (`bloom.rs`): what the scene has brighter than 1 (a glowing glyph, a glint, a spell's
// light) spreads a faint halo about itself, added on top, so every colour within display range
// stays exactly as it was drawn. The halo is two: a tight one close about the glow, and a wide,
// fainter one that a thin line barely lights but a broad glow (a fireball) does. `frame.wgsl`
// and `fullscreen.wgsl` are joined before it.
//
// Three kinds of pass, each one triangle over its target:
//   `bright`     the scene's overbright part, into a target of half the size;
//   `blur`       a Gaussian along one axis: across, then down, for the tight halo at half size;
//                then the overbright part brought to a quarter of the size, and the wide halo
//                blurred there across and down;
//   `composite`  the scene plus the two halos, into the output. No tonemapping: the output
//                clamps what is still over 1.

struct BloomParams {
    // One texel of the pass's target, in uv.
    texel: vec2<f32>,
    // `blur`: one texel of the source along the blur's axis, in uv.
    step: vec2<f32>,
    // `blur`: the Gaussian's sigma in texels, and how many texels it reaches either side.
    sigma: f32,
    reach: u32,
    // `composite`: how much of the tight halo and of the wide one is added.
    gain: f32,
    wide_gain: f32,
}

@group(1) @binding(0) var<uniform> params: BloomParams;
// The scene as it was drawn, in linear colour past 1 (`Rgba16Float`).
@group(1) @binding(1) var scene: texture_2d<f32>;
// `blur`: the target the pass reads; `composite`: the tight halo.
@group(1) @binding(2) var halo: texture_2d<f32>;
@group(1) @binding(3) var halo_sampler: sampler;
// `composite`: the wide halo (the other passes have `halo` here again and read nothing of it).
@group(1) @binding(4) var wide: texture_2d<f32>;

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
@fragment
fn bright(in: VertexOutput) -> @location(0) vec4<f32> {
    let last = vec2<i32>(textureDimensions(scene)) - vec2(1);
    let p = vec2<i32>(in.position.xy) * 2;
    var sum = vec3(0.0);
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            sum += overbright(textureLoad(scene, min(p + vec2(x, y), last), 0).rgb);
        }
    }
    return vec4(sum * 0.25, 1.0);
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

@fragment
fn blur(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.position.xy * params.texel;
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
    return vec4(sum / total, 1.0);
}

// The scene, and the two halos added to it (the wide one filtered up from its quarter size).
@fragment
fn composite(in: VertexOutput) -> @location(0) vec4<f32> {
    let base = textureLoad(scene, vec2<i32>(in.position.xy), 0);
    let uv = in.position.xy * params.texel;
    let tight = textureSampleLevel(halo, halo_sampler, uv, 0.0).rgb;
    let broad = textureSampleLevel(wide, halo_sampler, uv, 0.0).rgb;
    return vec4(base.rgb + params.gain * tight + params.wide_gain * broad, base.a);
}
