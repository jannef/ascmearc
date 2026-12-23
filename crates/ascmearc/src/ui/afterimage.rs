//! The bolt's afterimage (design `fx-eye-candy` 4.10): for a moment after a bright jagged bolt
//! (lightning) is gone, a faint dark line lies where its last shape was, still, and fades, as a
//! bright line leaves a dark trace in the eye.
//!
//! An effect leaves one when its data asks (`afterimage` in `data/looks/effects.toml`: a jagged bolt's,
//! no `head` or `tail`). `ui/spells.rs` draws it from the end of the bolt with the strokes of its
//! last shape (its last flicker slot; no forks, as its linger has none), on the cells the player
//! saw the bolt on; this module is its curve and its strokes. It only ever darkens, so it never
//! makes a dark cell look lit. Behind the `screen_fades` switch, and only for an effect that
//! plays out (`motion`): reduced effects turns it off. With frozen time it began with its effect
//! at visual time 0.

use crate::looks::Afterimage;
use crate::render::color::LinearRgba;
use crate::render::particles::linear;
use crate::render::spells::{Stroke, smoothstep};
use ascmearc_simulation::color::Rgb;
use glam::Vec2;

/// How much of the trace is left `since` seconds after the bolt ended, 1 to 0: a smooth step over
/// `seconds`; 0 before and after.
pub(super) fn fade(since: f32, seconds: f32) -> f32 {
    if since < 0.0 || seconds <= 0.0 || since >= seconds {
        return 0.0;
    }
    1.0 - smoothstep(since / seconds)
}

/// Draws the trace of `strokes` (a bolt's last shape, `line` its line glyph) `since` seconds
/// after the bolt ended: each stroke turned along itself and stretched to its length, as the
/// bolt drew it, in the afterimage's color at its opacity, fading. Cells are `aspect` times
/// taller than wide.
pub(super) fn draw(
    put: &mut impl FnMut(Vec2, char, LinearRgba, f32, f32),
    strokes: &[Stroke],
    line: char,
    since: f32,
    afterimage: &Afterimage,
    aspect: f32,
    paint: impl Fn(Rgb) -> Rgb,
) {
    let k = fade(since, afterimage.seconds) * afterimage.opacity;
    if k <= 0.0 {
        return;
    }
    let mut color = linear(paint(afterimage.color));
    color.alpha = k;
    for s in strokes {
        // In cell widths on screen: a glyph is one cell width across at scale 1.
        let run = (s.to - s.from) * Vec2::new(1.0, aspect);
        let mid = (s.from + s.to) * 0.5;
        put(mid - 0.5, line, color, run.length(), run.y.atan2(run.x));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trace_starts_as_the_bolt_ends_and_fades_out() {
        assert_eq!(fade(-0.01, 0.35), 0.0, "not while the bolt shows");
        assert_eq!(fade(0.0, 0.35), 1.0);
        assert!(fade(0.1, 0.35) > fade(0.2, 0.35));
        assert_eq!(fade(0.175, 0.35), 0.5, "half gone halfway");
        assert_eq!(fade(0.35, 0.35), 0.0, "gone after `seconds`");
        assert_eq!(fade(0.1, 0.0), 0.0);
    }

    #[test]
    fn the_trace_is_drawn_at_its_opacity_along_the_strokes() {
        let afterimage = Afterimage {
            color: Rgb::new(40, 20, 70),
            opacity: 0.1,
            seconds: 0.4,
        };
        let stroke = Stroke {
            from: Vec2::new(3.0, 4.5),
            to: Vec2::new(4.0, 4.5),
            index: 0,
            fork: false,
        };
        let mut drawn = Vec::new();
        let mut put = |at: Vec2, ch: char, color: LinearRgba, scale: f32, turn: f32| {
            drawn.push((at, ch, color.alpha, scale, turn));
        };
        draw(&mut put, &[stroke], '━', 0.0, &afterimage, 2.0, |c| c);
        assert_eq!(drawn, vec![(Vec2::new(3.0, 4.0), '━', 0.1, 1.0, 0.0)]);
        drawn.clear();
        let mut put = |at: Vec2, ch: char, color: LinearRgba, scale: f32, turn: f32| {
            drawn.push((at, ch, color.alpha, scale, turn));
        };
        draw(&mut put, &[stroke], '━', 0.4, &afterimage, 2.0, |c| c);
        assert!(drawn.is_empty(), "faded out");
    }
}
