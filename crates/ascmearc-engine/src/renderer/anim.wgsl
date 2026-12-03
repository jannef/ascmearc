// The animation curves the console (in-cell `wave`) and the free glyphs (a glyph's curve:
// `wave` and `pulse`) share, joined before both. Each mirrors its function of the same name in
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
