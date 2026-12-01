//! `--morph AB` (dev): one glyph morphing into another beside the player, over and over, so the
//! morph mode of the free glyphs (`render/free_glyph.rs`, [`Morph`]) can be looked at and
//! recorded (`cargo xtask clip ... -- --morph "r%"`). No effect of the game uses the mode yet
//! (#2280); this is its only caller.
//!
//! One round is [`PERIOD`] seconds of visual time: the first glyph rests, then over [`MORPH`]
//! seconds it flies along a short arc to the right while it becomes the second, which rests
//! there until the round ends. Under a frozen clock it shows the middle of the flight.

use crate::game::Game;
use crate::render::VisualTime;
use crate::render::color::LinearRgba;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs, Morph};
use crate::render::grid::MapGrid;
use glam::Vec2;

/// Seconds a round takes, the rest before the flight, and the flight.
const PERIOD: f32 = 1.2;
const REST: f32 = 0.3;
const MORPH: f32 = 0.4;

/// How large the glyph is drawn, in cells.
const SCALE: f32 = 3.0;

/// The arc, in cells from the player: where it starts, the point it bends towards, and where
/// it ends (a quadratic Bézier curve).
const ARC: [Vec2; 3] = [
    Vec2::new(1.5, 2.0),
    Vec2::new(3.5, -0.5),
    Vec2::new(5.5, 2.0),
];

/// The two glyphs' colours (sRGB): a creature's, and a thing's lying on the floor.
const FROM: [u8; 3] = [0xd0, 0x60, 0x50];
const INTO: [u8; 3] = [0xe8, 0xc8, 0x70];

/// How far the morph is at `seconds` of visual time, 0 to 1, eased at both ends.
fn progress(visual: &VisualTime) -> f32 {
    if visual.frozen {
        return 0.5;
    }
    let t = ((visual.seconds.rem_euclid(PERIOD) - REST) / MORPH).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Pushes the demo's glyph for this frame, over everything else on the map.
pub(super) fn emit(
    pair: Option<[char; 2]>,
    game: &Game,
    grid: &MapGrid,
    visual: &VisualTime,
    free: &mut FreeGlyphs,
) {
    let Some([from, into]) = pair else { return };
    let t = progress(visual);
    let [a, b, c] = ARC;
    let along = a.lerp(b, t).lerp(b.lerp(c, t), t);
    let player = game.world.player_pos();
    let at = Vec2::new(player.x as f32, player.y as f32) + along;
    let linear = |[r, g, b]: [u8; 3]| LinearRgba::from_srgb_u8(r, g, b).to_f32_array();
    let (x, y) = (linear(FROM), linear(INTO));
    let mixed = |i: usize| x[i] + (y[i] - x[i]) * t;
    free.push_morph(
        FreeGlyph {
            pos: grid.to_screen(at),
            ch: from,
            color: LinearRgba::rgb(mixed(0), mixed(1), mixed(2)),
            scale: SCALE,
            slant: 0.0,
            turn: 0.0,
        },
        Morph { into, t },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_rests_flies_and_rests() {
        let at = |seconds: f32| {
            progress(&VisualTime {
                seconds,
                frozen: false,
            })
        };
        assert_eq!((at(0.0), at(REST)), (0.0, 0.0));
        let halfway = |seconds: f32| (at(seconds) - 0.5).abs() < 1e-3;
        assert!(halfway(REST + MORPH / 2.0));
        assert!(at(REST + MORPH) > 0.999 && at(PERIOD - 0.01) == 1.0);
        assert!(halfway(PERIOD + REST + MORPH / 2.0), "and again");
        let frozen = VisualTime {
            seconds: 0.0,
            frozen: true,
        };
        assert_eq!(progress(&frozen), 0.5);
    }
}
