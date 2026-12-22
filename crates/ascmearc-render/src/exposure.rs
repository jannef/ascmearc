//! Eye adaptation: when something very bright appears (a lightning bolt, a fireball), the rest of
//! the screen dims hard and briefly, as eyes adapt, so the flash pops against a dark world and the
//! world comes back as the eyes recover. An auto-exposure in bloom's screen pass, on with
//! [`Post::bloom`](ascmearc_engine::Post) and off with it.
//!
//! **Measured on the GPU**: bloom's quarter-size overbright part is averaged down to one value
//! (`bloom.wgsl`'s `reduce` passes, then `adapt`), the mean of what the screen has over
//! [`BLOOM_THRESHOLD`](super::bloom::BLOOM_THRESHOLD), the brightest channel of it. Nothing is
//! read back: the exposure is kept in a one-texel texture and smoothed there, frame to frame.
//!
//! **The target** ([`target`]) is exactly 1 while that mean is at most [`EXPOSURE_FLOOR`]: a glint,
//! a glowing gem, a lit brazier dim nothing, and a frame with nothing overbright is the same
//! picture as without adaptation. Past it the target falls by [`EXPOSURE_STRENGTH`] for each unit,
//! never below [`EXPOSURE_MIN`]. At 1280x720 the bolt's peak, a few frames long, dims the rest to
//! about 0.4 and the fireball's to about 0.3; the same flash on a larger share of the screen (a
//! smaller window) dims more. The spells' own `darken` (`looks/effects.toml`) stacks with it.
//!
//! **Applied to what does not glow** (`bloom.wgsl`'s `composite`): a scene pixel over white (the
//! flash itself) keeps its brightness, less and less dimmed up to [`EXPOSURE_KNEE`] over white, and
//! the halos are added after, undimmed, so the bolt and the fireball stay as bright as before
//! against the darkened rest.
//!
//! **Smoothed** (`bloom.wgsl`'s `adapt`, at [`rates`]): towards a darker target with the time
//! constant [`ATTACK`] (the dip is at once), back towards a lighter one with [`RELEASE`] (fast at
//! first, then easing into 1, as eyes adapt), by the visual time between two drawn frames. With no
//! time between them (the first frame drawn, a frozen clock: `--freeze-time` captures) the exposure
//! is its target at once, so a capture shows the adapted picture. Closer than [`EXPOSURE_SNAP`] to
//! its target, it is the target: [`EXPOSURE_SETTLES`](ascmearc_engine::EXPOSURE_SETTLES) after a
//! flash at the latest, which a client that slows its frames down counts on.
//!
//! `bloom.wgsl` mirrors the constants, tested in `shaders.rs`.

/// The overbright mean under which nothing dims.
pub const EXPOSURE_FLOOR: f32 = 0.0005;

/// How far the target falls for each unit of overbright mean past [`EXPOSURE_FLOOR`].
pub const EXPOSURE_STRENGTH: f32 = 900.0;

/// The lowest the exposure goes.
pub const EXPOSURE_MIN: f32 = 0.3;

/// How far over white a scene pixel is when the exposure no longer dims it at all: from white
/// up to this much over it, it is dimmed less and less.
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

/// How far a step of `dt` seconds goes towards a darker target, and towards a lighter one: all
/// the way with no time.
pub fn rates(dt: f32) -> [f32; 2] {
    let dt = dt.min(MAX_DT);
    if dt <= 0.0 {
        return [1.0; 2];
    }
    [ATTACK, RELEASE].map(|tau| 1.0 - (-dt / tau).exp())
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

    #[test]
    fn no_time_is_the_target_at_once_and_a_stall_one_step() {
        assert_eq!(rates(0.0), [1.0; 2]);
        assert_eq!(rates(-1.0), [1.0; 2]);
        assert_eq!(rates(10.0), rates(MAX_DT));
    }

    #[test]
    fn the_deepest_dip_is_back_at_its_target_in_the_time_told() {
        let steps = (ascmearc_engine::EXPOSURE_SETTLES * 60.0) as i32;
        let left = (1.0 - rates(1.0 / 60.0)[1]).powi(steps);
        assert!((1.0 - EXPOSURE_MIN) * left < EXPOSURE_SNAP);
    }
}
