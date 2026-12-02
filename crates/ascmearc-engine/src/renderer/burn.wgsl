// The map console's burn mask (`Burn` in `frontend/layers.rs`; #2400), joined into the console's
// module: `console.wgsl` asks `burnt` first and draws the cell only where it says nothing has
// burnt. It uses `cell_hash` and `hash_phase` from there.
//
// The field is one texture of full-float texels over the framebuffer: the linear colour shown
// once the place has burnt, and the moment it burns. A pixel reads its four nearest texels and
// takes their values between the centres (bilinear, by hand: full floats are not filterable
// everywhere), so the front moves smoothly from texel to texel; a value noise of about `grain`
// pixels a piece puts its moment off by up to `ragged` seconds, so the edge is ragged within a
// texel and the paper goes in pieces.

struct BurnParams {
    // Framebuffer position of texel (0, 0)'s top-left corner, and a texel's size in pixels.
    origin: vec2<f32>,
    texel: vec2<f32>,
    // Now, on the field's clock.
    time: f32,
    // The most the noise puts a pixel's moment off, in seconds.
    ragged: f32,
    // The noise's pieces, in pixels.
    grain: f32,
    // 0: no mask.
    on: u32,
}

@group(1) @binding(14) var<uniform> burn: BurnParams;
@group(1) @binding(15) var burn_field: texture_2d<f32>;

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

// What the pixel at framebuffer position `frag` shows once it has burnt, alpha 1; alpha 0 where
// it has not (or there is no mask, or it is outside the field).
fn burnt(frag: vec2<f32>) -> vec4<f32> {
    if burn.on == 0u {
        return vec4(0.0);
    }
    let px = frag - burn.origin;
    let p = px / burn.texel;
    if any(p < vec2(0.0)) || any(p >= vec2<f32>(textureDimensions(burn_field))) {
        return vec4(0.0);
    }
    let c = p - vec2(0.5);
    let base = vec2<i32>(floor(c));
    let f = c - floor(c);
    let top = mix(burn_texel(base), burn_texel(base + vec2(1, 0)), f.x);
    let bottom = mix(burn_texel(base + vec2(0, 1)), burn_texel(base + vec2(1, 1)), f.x);
    let v = mix(top, bottom, f.y);
    let at = v.a + burn.ragged * burn_noise(px / max(burn.grain, 1.0));
    if burn.time < at {
        return vec4(0.0);
    }
    return vec4(v.rgb, 1.0);
}
