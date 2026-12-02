// The map console's burn mask (`Burn` in `frontend/layers.rs`; #2400, #2421), joined into the
// console's module: `console.wgsl` asks `burn_stage` first, draws the stage's colour in place of
// the cell where it says so, and tints the cell where it scorches. It uses `cell_hash` and
// `hash_phase` from there.
//
// The field is one texture of full-float texels over the framebuffer: the linear colour shown
// once the place has burnt away, and the moment it catches. A pixel reads its four nearest
// texels and takes their values between the centres (bilinear, by hand: full floats are not
// filterable everywhere), so the front moves smoothly from texel to texel; a value noise of
// about `grain` pixels a piece puts its moment off either way by up to `fray` seconds, so the
// front is ragged within a texel. From the time since that moment each pixel picks its own
// stage: scorching, burning, char, ash crumbling away (by a second noise), and what is left.

struct BurnParams {
    // Framebuffer position of texel (0, 0)'s top-left corner, and a texel's size in pixels.
    origin: vec2<f32>,
    texel: vec2<f32>,
    // Now, on the field's clock.
    time: f32,
    // The most the noise puts a pixel's moment off, either way, in seconds.
    fray: f32,
    // The noise's pieces, in pixels.
    grain: f32,
    // 0: no mask.
    on: u32,
    // The stages in seconds: scorching before the moment; burning, char, and ash after it.
    scorch: f32,
    flame: f32,
    cooling: f32,
    ash: f32,
    // How many of `tints` the scorching runs through (0 reads as 1).
    tint_count: u32,
    // The share of `glow` left as the flames go out.
    embers: f32,
    // Linear colours (`.rgb`): added to the tint at the very front; the char; added to the char
    // at the flames' hottest; the scorching's tints, evenly from its start to the moment.
    heat: vec4<f32>,
    charcoal: vec4<f32>,
    glow: vec4<f32>,
    tints: array<vec4<f32>, 5>,
}

@group(1) @binding(14) var<uniform> burn: BurnParams;
@group(1) @binding(15) var burn_field: texture_2d<f32>;

// What a pixel of the map shows: the cell as it is, the cell tinted, or a colour in its place.
const BURN_NONE: u32 = 0u;
const BURN_TINT: u32 = 1u;
const BURN_SHOW: u32 = 2u;

// How far the glyph has sunk into its background at the scorching's end.
const BURN_SINK: f32 = 0.9;

struct BurnStage {
    mode: u32,
    // `BURN_TINT`: the cell's colours are multiplied by it; `BURN_SHOW`: the pixel's colour.
    color: vec3<f32>,
    // `BURN_TINT`: what is left of the glyph's coverage.
    ink: f32,
}

// Texel `t` of the field, the nearest edge texel past its edge.
fn burn_texel(t: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(burn_field)) - vec2(1);
    return textureLoad(burn_field, clamp(t, vec2(0), last), 0);
}

// Value noise at `p`, 0 to 1: the hashes of the lattice's corners, eased between.
fn burn_value(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash_phase(cell_hash(i));
    let b = hash_phase(cell_hash(i + vec2(1, 0)));
    let c = hash_phase(cell_hash(i + vec2(0, 1)));
    let d = hash_phase(cell_hash(i + vec2(1, 1)));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Three octaves of it, 0 to 1: pieces of about one unit, with smaller bites out of their edges.
fn burn_noise(p: vec2<f32>) -> f32 {
    return 0.5 * burn_value(p)
        + 0.3 * burn_value(p * 2.03 + vec2(17.1, 5.3))
        + 0.2 * burn_value(p * 4.07 + vec2(41.3, 29.9));
}

// The scorching's tint `k` (0 to 1) of the way through it.
fn burn_tint(k: f32) -> vec3<f32> {
    let n = clamp(burn.tint_count, 1u, 5u);
    if n == 1u {
        return burn.tints[0].rgb;
    }
    let at = clamp(k, 0.0, 1.0) * f32(n - 1u);
    let i = min(u32(floor(at)), n - 2u);
    return mix(burn.tints[i].rgb, burn.tints[i + 1u].rgb, at - f32(i));
}

// The stage of the pixel at framebuffer position `frag`: none where there is no mask, outside
// the field, and before the scorching.
fn burn_stage(frag: vec2<f32>) -> BurnStage {
    let none = BurnStage(BURN_NONE, vec3(1.0), 1.0);
    if burn.on == 0u {
        return none;
    }
    let px = frag - burn.origin;
    let p = px / burn.texel;
    if any(p < vec2(0.0)) || any(p >= vec2<f32>(textureDimensions(burn_field))) {
        return none;
    }
    let c = p - vec2(0.5);
    let base = vec2<i32>(floor(c));
    let f = c - floor(c);
    let top = mix(burn_texel(base), burn_texel(base + vec2(1, 0)), f.x);
    let bottom = mix(burn_texel(base + vec2(0, 1)), burn_texel(base + vec2(1, 1)), f.x);
    let v = mix(top, bottom, f.y);
    let piece = px / max(burn.grain, 1.0);
    let at = v.a + burn.fray * (2.0 * burn_noise(piece + vec2(57.3, 91.7)) - 1.0);
    let since = burn.time - at;
    if since < -burn.scorch {
        return none;
    }
    if since < 0.0 {
        // Scorching: browning to black, the fire's light at the very front.
        let k = 1.0 + since / burn.scorch;
        let front = max((k - 0.75) / 0.25, 0.0);
        let tint = burn_tint(k) + burn.heat.rgb * front * front;
        return BurnStage(BURN_TINT, tint, 1.0 - BURN_SINK * k);
    }
    let charred = since - burn.flame;
    let cooled = charred - burn.cooling;
    if cooled < 0.0 {
        // Burning, then char: the flames' glow dying down to embers, then to nothing.
        var warm: f32;
        if charred < 0.0 {
            warm = mix(1.0, burn.embers, since / burn.flame);
        } else {
            warm = burn.embers * (1.0 - charred / burn.cooling);
        }
        return BurnStage(BURN_SHOW, burn.charcoal.rgb + burn.glow.rgb * warm, 1.0);
    }
    // Ash: easing into what is left, and crumbling away into it at its own moment.
    if cooled >= burn.ash * burn_noise(piece) {
        return BurnStage(BURN_SHOW, v.rgb, 1.0);
    }
    let gone = smoothstep(0.0, 1.0, cooled / burn.ash);
    return BurnStage(BURN_SHOW, mix(burn.charcoal.rgb, v.rgb, gone), 1.0);
}
