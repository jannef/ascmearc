//! Eye adaptation (#2257, the owner's idea): when something very bright appears (a lightning
//! bolt, a fireball), the rest of the screen dims hard and briefly, as eyes adapt, so the flash
//! pops against a dark world and the world comes back as the eyes recover. An auto-exposure in
//! bloom's screen pass, on with [`Post::bloom`](crate::frontend::Post) and off with it.
//!
//! **Measured on the GPU**: bloom's quarter-size overbright part is averaged down to one value
//! (`bloom.wgsl`'s `reduce` passes, then `adapt`), the mean of what the screen has over
//! [`BLOOM_THRESHOLD`](super::bloom::BLOOM_THRESHOLD), the brightest channel of it. Nothing is
//! read back: the exposure is kept in a one-texel texture and smoothed there, frame to frame.
//!
//! **The target** ([`target`]) is exactly 1 while that mean is at most [`EXPOSURE_FLOOR`]: a
//! glint, a glowing gem, a lit brazier dim nothing, and a frame with nothing overbright is the
//! same picture as without adaptation. Past it the target falls by [`EXPOSURE_STRENGTH`] for
//! each unit, never below [`EXPOSURE_MIN`] (the owner, #2263: "push the effect hard"). At
//! 1280x720 the bolt's peak, a few frames long, dims the rest to about 0.4 and the fireball's
//! to about 0.3; the same flash on a larger share of the screen (a smaller window) dims more. The spells' own `darken` (`effects.toml`)
//! stacks with it.
//!
//! **Applied to what does not glow** ([`scene_factor`]): a scene pixel over white (the flash
//! itself) keeps its brightness, and the halos are added after, undimmed, so the bolt and the
//! fireball stay as bright as before against the darkened rest.
//!
//! **Smoothed** ([`step`]): towards a darker target with the time constant [`ATTACK`] (the dip
//! is at once), back towards a lighter one with [`RELEASE`] (fast at first, then easing into 1,
//! as eyes adapt), by the visual time between two drawn frames. With no
//! time between them (the first frame drawn, a frozen clock: `--freeze-time` captures) the
//! exposure is its target at once, so a capture shows the adapted picture.
//!
//! The functions here are the shader's, in Rust for the tests (`bloom.wgsl` mirrors the
//! constants, tested in `shaders.rs`).

/// The overbright mean under which nothing dims.
pub const EXPOSURE_FLOOR: f32 = 0.0005;

/// How far the target falls for each unit of overbright mean past [`EXPOSURE_FLOOR`].
pub const EXPOSURE_STRENGTH: f32 = 900.0;

/// The lowest the exposure goes.
pub const EXPOSURE_MIN: f32 = 0.3;

/// How far over white a scene pixel is when the exposure no longer dims it at all: from white
/// up to this much over it, it is dimmed less and less ([`scene_factor`]).
pub const EXPOSURE_KNEE: f32 = 0.25;

/// Closer than this to its target, the exposure is its target: it comes back to exactly 1
/// (the steps are ever smaller on the way).
pub const EXPOSURE_SNAP: f32 = 0.002;

/// The time constant, in seconds, of dimming: 95 % of the way in 60 ms, so even the bolt's
/// brief peak (a few frames) dims the rest nearly all the way.
pub const ATTACK: f32 = 0.02;

/// The time constant of coming back: two thirds of the way in 200 ms, 95 % in 600 ms.
pub const RELEASE: f32 = 0.2;

/// The longest step between two drawn frames: a stall is one step, as the host's
/// (`host/pump.rs::MAX_DT`).
pub const MAX_DT: f32 = 0.25;

/// The exposure for a screen whose overbright mean is `over`.
pub fn target(over: f32) -> f32 {
    (1.0 - EXPOSURE_STRENGTH * (over - EXPOSURE_FLOOR).max(0.0)).clamp(EXPOSURE_MIN, 1.0)
}

/// What a scene pixel whose brightest channel is `peak` is multiplied by at `exposure`: the
/// exposure itself up to white, 1 from [`EXPOSURE_KNEE`] over it (the flash is not dimmed).
pub fn scene_factor(exposure: f32, peak: f32) -> f32 {
    let lit = ((peak - 1.0) / EXPOSURE_KNEE).clamp(0.0, 1.0);
    exposure + (1.0 - exposure) * lit
}

/// How far a step of `dt` seconds goes towards a darker target, and towards a lighter one: all
/// the way with no time.
pub fn rates(dt: f32) -> [f32; 2] {
    let dt = dt.min(MAX_DT);
    if dt <= 0.0 {
        return [1.0; 2];
    }
    [ATTACK, RELEASE].map(|tau| 1.0 - (-dt / tau).exp())
}

/// The exposure after `last`, its target `goal`, at `rates` ([`rates`]).
pub fn step(last: f32, goal: f32, [attack, release]: [f32; 2]) -> f32 {
    let rate = if goal < last { attack } else { release };
    let next = last + (goal - last) * rate;
    if (next - goal).abs() < EXPOSURE_SNAP {
        goal
    } else {
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn little_overbright_dims_nothing_and_much_dims_to_the_floor() {
        assert_eq!(target(0.0), 1.0);
        assert_eq!(target(EXPOSURE_FLOOR), 1.0);
        assert!(target(0.0008) < 1.0);
        assert!(target(0.0008) > target(0.001));
        assert_eq!(target(100.0), EXPOSURE_MIN);
        // A glint, a gem, a brazier (an overbright mean up to about 0.00012) dims nothing; the
        // bolt and the fireball at their peaks (about 0.0013 and 0.0012 to 0.0015 at 1280x720)
        // dim hard, to about the floor.
        assert_eq!(target(0.00012), 1.0);
        assert_eq!(target(0.0013), EXPOSURE_MIN);
        assert!((0.3..=0.4).contains(&target(0.0012)), "{}", target(0.0012));
        const { assert!(EXPOSURE_MIN >= 0.25 && EXPOSURE_MIN <= 0.35) };
    }

    /// The flash is not dimmed: up to white a pixel takes the exposure, from `EXPOSURE_KNEE`
    /// over it none of it, and between more and more of its brightness.
    #[test]
    fn what_glows_keeps_its_brightness() {
        assert_eq!(scene_factor(0.4, 0.0), 0.4);
        assert_eq!(scene_factor(0.4, 1.0), 0.4);
        assert_eq!(scene_factor(0.4, 1.0 + EXPOSURE_KNEE), 1.0);
        assert_eq!(scene_factor(0.4, 4.0), 1.0);
        let half = scene_factor(0.4, 1.0 + EXPOSURE_KNEE / 2.0);
        assert!((half - 0.7).abs() < 1e-6, "{half}");
        // No dip, no change.
        for peak in [0.0, 0.5, 1.0, 1.1, 3.0] {
            assert_eq!(scene_factor(1.0, peak), 1.0);
        }
    }

    /// The exposure after `seconds` of steps of `dt` from `last` towards `goal`.
    fn run(mut last: f32, goal: f32, dt: f32, seconds: f32) -> f32 {
        for _ in 0..(seconds / dt).round() as u32 {
            last = step(last, goal, rates(dt));
        }
        last
    }

    /// Fast down, slow up: at 60 frames a second the dip is nine tenths of the way in 50 ms;
    /// back, it is fast at first and eases into 1: about two thirds of the way in 200 ms, most
    /// of it by 600 ms, all of it (exactly 1) by 1.25 s.
    #[test]
    fn it_dims_fast_and_comes_back_slowly() {
        let dt = 1.0 / 60.0;
        let dip = EXPOSURE_MIN;
        let dimmed = |seconds| (1.0 - run(1.0, dip, dt, seconds)) / (1.0 - dip);
        assert!(dimmed(0.05) > 0.9, "{}", dimmed(0.05));
        assert!(dimmed(0.1) > 0.95, "{}", dimmed(0.1));
        let back = |seconds| (run(dip, 1.0, dt, seconds) - dip) / (1.0 - dip);
        assert!(back(0.1) > 0.3 && back(0.1) < 0.45, "{}", back(0.1));
        assert!(back(0.2) > 0.55 && back(0.2) < 0.7, "{}", back(0.2));
        assert!(back(0.5) < 0.95, "{}", back(0.5));
        assert!(back(0.6) > 0.93, "{}", back(0.6));
        // Fast at first: the first 100 ms bring back more than the next.
        assert!(back(0.1) > back(0.2) - back(0.1));
        assert!(run(dip, 1.0, dt, 1.0) < 1.0);
        assert_eq!(run(dip, 1.0, dt, 1.25), 1.0);
        // The same curve at another frame rate.
        let slow = run(1.0, dip, 1.0 / 20.0, 0.1);
        assert!((slow - run(1.0, dip, dt, 0.1)).abs() < 1e-3);
    }

    #[test]
    fn no_time_is_the_target_at_once_and_a_stall_one_step() {
        assert_eq!(step(1.0, 0.8, rates(0.0)), 0.8);
        assert_eq!(step(0.8, 1.0, rates(-1.0)), 1.0);
        assert_eq!(rates(10.0), rates(MAX_DT));
    }
}
