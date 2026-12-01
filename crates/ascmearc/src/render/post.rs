//! Post-processing (layer 4), the client's half: the colours that bloom, and the screen tints
//! over the map (the fade on level change, and flashes as a hook for hit-style effects), which
//! [`compose`] merges into one flat tint for the frame (`Post::tints`). The host has the bloom
//! itself and the tints' overlay (the engine's `renderer/bloom.rs` and `tint.wgsl`).
//!
//! Only colors brighter than 1 bloom (glyphs that content marks as glowing are pushed past 1),
//! and the bloom is added on top, so everything else keeps its exact palette color. Heat-haze
//! distortion is not here: it runs in the console shader, per cell, so text elsewhere stays
//! crisp. With the `glow` effect off there is no bloom; with `screen_fades` off, no tint.

use crate::frontend;
use crate::render::Rect;
use crate::render::color::LinearRgba;
use glam::Vec3;

/// HDR brightness gain of a fully glowing glyph: its color is multiplied by
/// `1 + glow × GLOW_GAIN`, which pushes it past the bloom threshold.
pub const GLOW_GAIN: f32 = 1.0;

/// `color` brightened past 1 by `glow` (0 to 1), for bloom. Alpha is kept.
pub fn emissive(color: LinearRgba, glow: f32) -> LinearRgba {
    let k = 1.0 + glow.max(0.0) * GLOW_GAIN;
    LinearRgba::new(color.red * k, color.green * k, color.blue * k, color.alpha)
}

/// `color` with red, green, and blue at most 1: lit colors may be overbright, but only glowing
/// glyphs should bloom.
pub fn in_range(color: LinearRgba) -> LinearRgba {
    LinearRgba::new(
        color.red.min(1.0),
        color.green.min(1.0),
        color.blue.min(1.0),
        color.alpha,
    )
}

/// A full-screen color that fades out: `color` (its alpha is the peak opacity) at `start`,
/// gone `duration` seconds later.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub color: LinearRgba,
    pub start: f32,
    pub duration: f32,
}

impl Tint {
    /// Opacity at `time`: full at the start, easing out to 0.
    fn alpha(&self, time: f32) -> f32 {
        let x = ((time - self.start) / self.duration.max(f32::EPSILON)).clamp(0.0, 1.0);
        self.color.alpha * (1.0 - x * x * (3.0 - 2.0 * x))
    }

    fn is_done(&self, time: f32) -> bool {
        time - self.start >= self.duration
    }
}

/// Running screen tints over the map viewport.
#[derive(Debug, Default)]
pub struct ScreenTints {
    tints: Vec<Tint>,
}

impl ScreenTints {
    /// Starts a flash of `color` (alpha = peak opacity) at `time` that fades out over `duration`
    /// seconds: black for a fade-in after a level change, a red tint for a future hit flash.
    pub fn flash(&mut self, color: LinearRgba, duration: f32, time: f32) {
        self.tints.push(Tint {
            color,
            start: time,
            duration,
        });
    }

    pub fn clear(&mut self) {
        self.tints.clear();
    }

    /// The running tints composited in start order (later over earlier), as one non-premultiplied
    /// color; alpha 0 when nothing is showing.
    pub fn overlay(&self, time: f32) -> LinearRgba {
        let mut rgb = Vec3::ZERO;
        let mut alpha = 0.0;
        for tint in &self.tints {
            let a = tint.alpha(time);
            let c = Vec3::new(tint.color.red, tint.color.green, tint.color.blue);
            // `tint` over what is below, premultiplied.
            rgb = c * a + rgb * (1.0 - a);
            alpha = a + alpha * (1.0 - a);
        }
        if alpha <= 0.0 {
            return LinearRgba::NONE;
        }
        LinearRgba::new(rgb.x / alpha, rgb.y / alpha, rgb.z / alpha, alpha)
    }

    fn prune(&mut self, time: f32) {
        self.tints.retain(|t| !t.is_done(time));
    }
}

/// The frame's tints over `clip` (the map viewport) at `time`, the client's half of the overlay:
/// the running ones merged into one flat tint, none when nothing shows. Ended tints are
/// dropped, and with the `screen_fades` switch off all of them.
pub fn compose(
    tints: &mut ScreenTints,
    screen_fades: bool,
    clip: Rect,
    time: f32,
) -> Vec<frontend::Tint> {
    if !screen_fades {
        tints.clear();
    }
    tints.prune(time);
    let color = tints.overlay(time);
    (color.alpha > 0.0)
        .then(|| frontend::Tint {
            clip: frontend::Rect {
                min: clip.min.to_array(),
                max: clip.max.to_array(),
            },
            color: [color.red, color.green, color.blue, color.alpha],
            falloff: None,
        })
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flash_eases_out_and_ends() {
        let mut tints = ScreenTints::default();
        tints.flash(LinearRgba::new(1.0, 0.0, 0.0, 0.5), 0.2, 10.0);
        let at = |t| tints.overlay(t);
        assert_eq!(at(10.0), LinearRgba::new(1.0, 0.0, 0.0, 0.5));
        let mid = at(10.1).alpha;
        assert!((mid - 0.25).abs() < 1e-5, "{mid}");
        assert!(at(10.15).alpha < mid);
        assert_eq!(at(10.2), LinearRgba::NONE);
        assert_eq!(
            at(9.0).alpha,
            0.5,
            "before the start it shows at full strength"
        );
        tints.prune(10.25);
        assert!(tints.tints.is_empty());
    }

    #[test]
    fn later_tints_composite_over_earlier_ones() {
        let mut tints = ScreenTints::default();
        tints.flash(LinearRgba::new(0.0, 0.0, 0.0, 1.0), 1.0, 0.0);
        tints.flash(LinearRgba::new(1.0, 1.0, 1.0, 0.5), 1.0, 0.0);
        let c = tints.overlay(0.0);
        assert!((c.alpha - 1.0).abs() < 1e-6);
        // Half white over opaque black: mid grey.
        assert!((c.red - 0.5).abs() < 1e-5 && (c.blue - 0.5).abs() < 1e-5);
        tints.clear();
        assert_eq!(tints.overlay(0.0), LinearRgba::NONE);
    }

    #[test]
    fn the_running_tints_are_sent_as_one_flat_tint() {
        let clip = Rect {
            min: glam::Vec2::new(0.0, 16.0),
            max: glam::Vec2::new(320.0, 200.0),
        };
        let mut tints = ScreenTints::default();
        assert!(compose(&mut tints, true, clip, 0.0).is_empty());
        tints.flash(LinearRgba::new(0.0, 0.0, 0.0, 1.0), 1.0, 0.0);
        tints.flash(LinearRgba::new(1.0, 0.0, 0.0, 0.5), 1.0, 0.0);
        let sent = compose(&mut tints, true, clip, 0.0);
        assert_eq!(
            sent,
            [frontend::Tint {
                clip: frontend::Rect {
                    min: [0.0, 16.0],
                    max: [320.0, 200.0],
                },
                color: [0.5, 0.0, 0.0, 1.0],
                falloff: None,
            }]
        );
        assert!(compose(&mut tints, false, clip, 0.0).is_empty());
    }

    #[test]
    fn glow_brightens_past_one() {
        let c = emissive(LinearRgba::new(1.0, 0.5, 0.0, 0.25), 1.0);
        assert!(c.red > 1.0 && (c.green - 0.5 * (1.0 + GLOW_GAIN)).abs() < 1e-6);
        assert_eq!(c.alpha, 0.25);
        assert_eq!(emissive(LinearRgba::WHITE, 0.0), LinearRgba::WHITE);
        let bright = LinearRgba::new(1.4, 0.5, 2.0, 0.5);
        assert_eq!(in_range(bright), LinearRgba::new(1.0, 0.5, 1.0, 0.5));
    }
}
