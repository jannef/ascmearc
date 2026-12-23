// The kept picture (`Picture` in `frontend/picture.rs`): the scene as one frame drew it, over the
// scene of this one: drained of its colour, turned to ink on paper, charred, and burnt away.
// `fullscreen.wgsl` and `noise.wgsl` are joined before it.

struct PictureParams {
    // A texel of the field in pixels, and how many the picture covers.
    texel: vec2<f32>,
    span: vec2<f32>,
    paper: vec2<f32>,
    patchy: f32,
    time: f32,
    drain: f32,
    hue: f32,
    faint: f32,
    vary: f32,
    fray: f32,
    grain: f32,
    scorch: f32,
    flame: f32,
    cooling: f32,
    ash: f32,
    embers: f32,
    ink: vec4<f32>,
    heat: vec4<f32>,
    charcoal: vec4<f32>,
    glow: vec4<f32>,
    tints: array<vec4<f32>, 4>,
}

@group(1) @binding(0) var<uniform> params: PictureParams;
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var linear_sampler: sampler;
// The paper's linear colour, and the moment it catches.
@group(1) @binding(3) var field: texture_2d<f32>;

// How far the ink has sunk into the paper at the scorching's end.
const SINK: f32 = 0.9;
// The brightness whose ink is full: low, so that a glyph lit on one side is as whole as in the light.
const FULL: f32 = 0.02;
// Below this a glyph was too dark to see, and leaves no ink.
const UNSEEN: f32 = 0.004;

fn luma(rgb: vec3<f32>) -> f32 {
    return dot(rgb, vec3(0.2126, 0.7152, 0.0722));
}

// The picture `at` texels in, its alpha the glyphs' ink. Its glow is in it already: no brighter than
// white, it blooms no more.
fn kept(at: vec2<f32>) -> vec4<f32> {
    return min(textureSampleLevel(picture, linear_sampler, at / params.span, 0.0), vec4(1.0));
}

// The field between its texels' centres (by hand: full floats are not filterable everywhere).
fn field_at(at: vec2<f32>) -> vec4<f32> {
    let c = at - 0.5;
    let base = vec2<i32>(floor(c));
    let last = vec2<i32>(textureDimensions(field)) - 1;
    var sum = vec4(0.0);
    for (var i = 0; i < 4; i++) {
        let d = vec2(i & 1, i >> 1u);
        let w = mix(1.0 - fract(c), fract(c), vec2<f32>(d));
        sum += textureLoad(field, clamp(base + d, vec2(0), last), 0) * w.x * w.y;
    }
    return sum;
}

// The picture on `paper`: its colour drained, then its glyphs drawn in ink, fainter for one
// that was hardly seen; `left` of the ink is still there. The light on the ground leaves no ink.
fn drawn(at: vec2<f32>, paper: vec3<f32>, left: f32) -> vec3<f32> {
    let seen = kept(at);
    let rgb = seen.rgb;
    let bright = luma(rgb);
    let uneven = 1.0 + params.vary * (2.0 * level_noise(at * vec2(0.5, 1.0)) - 1.0);
    let strength = mix(params.faint, 1.0, min(bright / FULL, 1.0))
        * min(bright / UNSEEN, 1.0);
    let ink = clamp(seen.a * strength * uneven, 0.0, 1.0) * left;
    let inked = mix(paper, params.ink.rgb, ink) + (rgb - bright) * params.hue * seen.a * left;
    let length = params.paper.y - params.paper.x;
    let lag = length * params.patchy * level_noise(at * vec2(0.05, 0.1));
    let on = params.time - params.paper.x - lag;
    let turned = smoothstep(0.0, 1.0, on / max(length * (1.0 - params.patchy), 1e-3));
    // The paper comes up as drained as the picture was, and takes its colour as it turns.
    let shown = mix(rgb, max(inked, vec3(0.0)), turned);
    return mix(vec3(luma(shown)), shown, mix(1.0 - params.drain, 1.0, turned));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let at = in.position.xy / params.texel;
    let piece = in.position.xy / max(params.grain, 1.0);
    let here = field_at(at);
    let frayed = params.fray * (2.0 * burn_noise(piece + vec2(57.3, 91.7)) - 1.0);
    let since = params.time - here.a - frayed;
    if since < 0.0 {
        // The paper; scorching, browning to black, the fire's light at the very front.
        let k = max(1.0 + since / max(params.scorch, 1e-3), 0.0);
        let stop = min(u32(k * 3.0), 2u);
        let tint = mix(params.tints[stop], params.tints[stop + 1u], k * 3.0 - f32(stop)).rgb;
        let front = max((k - 0.75) / 0.25, 0.0);
        let light = tint + params.heat.rgb * front * front;
        return vec4(drawn(at, here.rgb, 1.0 - SINK * k) * light, 1.0);
    }
    let charred = since - params.flame;
    let cooled = charred - params.cooling;
    if cooled < 0.0 {
        // Burning, then char: the flames' glow dying down to embers, then to nothing.
        let burning = mix(1.0, params.embers, since / max(params.flame, 1e-3));
        let cooling = params.embers * (1.0 - charred / max(params.cooling, 1e-3));
        let warm = select(cooling, burning, charred < 0.0);
        return vec4(params.charcoal.rgb + params.glow.rgb * warm, 1.0);
    }
    // Ash: easing into the scene, and crumbling away into it at its own moment.
    if cooled >= params.ash * burn_noise(piece) {
        return vec4(0.0);
    }
    return vec4(params.charcoal.rgb, 1.0 - smoothstep(0.0, 1.0, cooled / params.ash));
}
