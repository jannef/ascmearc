// The animation curves the console (in-cell `wave`, `shimmer`, `cycle`) and the free glyphs (a
// glyph's curve, `wave` and `pulse`, and its look: `shimmer`, `cycle`, the unaware mark's
// breath) share, joined before both. Each mirrors its function of the same name in
// the client's `render/anim.rs`, whose constants are the curves' numbers; its
// `shader_constants_match` test holds these against them.

const PI: f32 = 3.14159265;
const TAU: f32 = 6.2831853;
// A wave's sideways sway relative to its bob.
const WAVE_SWAY: f32 = 0.35;
// The heartbeat's bumps, in beats: the "lub" and the smaller "dub" (`LUB` and `DUB`, each a
// centre and a half width), and the dub's height.
const LUB_CENTER: f32 = 0.10;
const LUB_HALF_WIDTH: f32 = 0.10;
const DUB_CENTER: f32 = 0.32;
const DUB_HALF_WIDTH: f32 = 0.10;
const DUB_HEIGHT: f32 = 0.6;

// `wave_offset`: a bob with a smaller sideways sway, in cell widths (x right, y down).
fn wave_offset(t: f32, speed: f32, amount: f32, phase: f32) -> vec2<f32> {
    let a = TAU * (t * speed - phase);
    return vec2(WAVE_SWAY * cos(a), sin(a)) * amount;
}

// `bump`: a raised cosine, 1 at `center`, 0 from `center ± half_width` on.
fn bump(x: f32, center: f32, half_width: f32) -> f32 {
    let d = abs(x - center) / half_width;
    if d >= 1.0 {
        return 0.0;
    }
    return 0.5 + 0.5 * cos(PI * d);
}

// `heartbeat`: the lub-dub over one beat, in [0, 1].
fn heartbeat(beat: f32) -> f32 {
    // `rem_euclid(1.0)`: `fract` is `x - floor(x)`, never negative.
    let x = fract(beat);
    return bump(x, LUB_CENTER, LUB_HALF_WIDTH) + DUB_HEIGHT * bump(x, DUB_CENTER, DUB_HALF_WIDTH);
}

// `pulse_scale`: a `pulse` glyph's scale at `t` (1 at rest).
fn pulse_scale(t: f32, bpm: f32, amount: f32, phase: f32) -> f32 {
    return 1.0 + amount * heartbeat(t * bpm / 60.0 + phase);
}

// `shimmer_mix`: how far a `shimmer` has moved toward its colour at `t`, in [0, 1].
fn shimmer_mix(t: f32, speed: f32, phase: f32) -> f32 {
    return 0.5 - 0.5 * cos(TAU * (t * speed + phase));
}

// `breathe`: a slow breath at `t`, in [0, 1]: 0 at the start of each `period` seconds (shifted
// by `phase`, in periods), 1 halfway through.
fn breathe(t: f32, period: f32, phase: f32) -> f32 {
    return 0.5 - 0.5 * cos(TAU * (t / period + phase));
}

// `cycle_frame`: the frame a `cycle` of `count` frames shows at `t`.
fn cycle_frame(t: f32, fps: f32, phase: f32, count: u32) -> u32 {
    let n = i32(max(count, 1u));
    let step = i32(floor(t * fps + phase * f32(n)));
    return u32(((step % n) + n) % n);
}

// Frame `i`'s atlas slot of a `cycle`'s frames, two 16-bit slots to a word, the first low.
fn cycle_slot(frames: vec4<u32>, i: u32) -> u32 {
    return (frames[i / 2u] >> ((i % 2u) * 16u)) & 0xffffu;
}
