//! Embers (design `fx-eye-candy` 4.7): when a fire effect's flames are gone, the bare ground it
//! was seen burning keeps a dull glow in its glyphs and a faint light, cooling to nothing over
//! about its `afterglow` seconds, each cell a little sooner or later than the next.
//!
//! An effect leaves them when its data asks (`afterglow` in `data/looks/effects.toml`). They begin as
//! its linger begins, under its cooling flames, so they show as the flames thin. `ui/spells.rs`
//! draws them (their glyphs before the effect's own, so under them) and adds their light to the
//! spell light; this module is their curve and their glyphs. Visual only, from the perception:
//! a cell shows embers only while the player sees it, bare (no creature, object, trap, or chest
//! on it), and of ground that holds a stain (not water, lava, or fire), and their light lands
//! only on visible cells, as all spell light does. Behind the `glow` switch, and only for an
//! effect that plays out (`motion`): reduced effects turns them off. With frozen time they began
//! with their effect at visual time 0.

use crate::looks::{Afterglow, Anims};
use crate::render::color::LinearRgba;
use crate::render::grid::point;
use crate::render::particles::linear;
use crate::render::post::emissive;
use crate::render::rng::{Rng, cell_key};
use crate::render::spells::smoothstep;
use ascmearc_simulation::Pos;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::perception::{CellView, PerceptionView};
use glam::Vec2;

/// Seed bit that keeps the embers' randomness apart from other sources'.
const EMBER_KEY: u64 = 1 << 58;
/// How much sooner than `seconds` a cell may cool, as a share of it: the unevenness.
const UNEVEN: f32 = 0.4;
/// How much of its glyph the glow covers at its hottest.
const COVER: f32 = 0.8;
/// How much the glow blooms at its hottest, as a share of its effect's `glow`.
const BLOOM: f32 = 0.35;
/// Below this the glow is not drawn.
const FAINT: f32 = 0.02;

/// How hot embers are `since` seconds after their effect began to linger, 1 to 0: at their
/// hottest as the linger begins, cooling with a smooth step over `seconds` shortened by up to
/// [`UNEVEN`] by `jitter` (0 to 1, a cell's own); 0 before and after.
pub(super) fn heat(since: f32, seconds: f32, jitter: f32) -> f32 {
    let own = seconds * (1.0 - UNEVEN * jitter.clamp(0.0, 1.0));
    if since < 0.0 || own <= 0.0 || since >= own {
        return 0.0;
    }
    1.0 - smoothstep(since / own)
}

/// The share of the embers' light given `since` seconds after the linger began: the heat of an
/// average cell.
pub(super) fn light_share(since: f32, seconds: f32) -> f32 {
    heat(since, seconds, 0.5)
}

/// The glyph the map draws at level cell `p` when embers may glow there: visible bare ground
/// that holds a stain, with nothing on it and no animation of its own.
fn ground_glyph(view: &PerceptionView<'_>, anims: &Anims, p: Pos) -> Option<char> {
    let CellView::Visible(t) = view.cell(p) else {
        return None;
    };
    let def = view.content().terrain(t);
    let ground =
        def.transparent && def.stains && def.flames.is_none() && anims.terrain(t).is_none();
    let bare = view.objects(p).is_empty()
        && view.trap(p).is_none()
        && view.chest_at(p).is_none()
        && view.below(p).is_none()
        && !view.actors().iter().any(|a| a.pos == p);
    (ground && bare).then(|| def.glyph_at(p))
}

/// Draws the embers on `cells` (an effect's, keyed `key`, with its `glow`) `since` seconds after
/// its linger began: each cell's ground glyph again, in the afterglow's color, unlit, covering
/// the glyph by its heat.
pub(super) fn draw(
    put: &mut impl FnMut(Vec2, char, LinearRgba, f32, f32),
    (view, anims): (&PerceptionView<'_>, &Anims),
    cells: &[Pos],
    key: u64,
    since: f32,
    afterglow: &Afterglow,
    glow: f32,
    paint: impl Fn(Rgb) -> Rgb,
) {
    if since < 0.0 || since >= afterglow.seconds {
        return;
    }
    let base = linear(paint(afterglow.color));
    for &p in cells {
        let jitter = Rng::new(EMBER_KEY ^ key ^ cell_key(p.x, p.y), 0).unit();
        let h = heat(since, afterglow.seconds, jitter);
        if h < FAINT {
            continue;
        }
        let Some(ch) = ground_glyph(view, anims, p) else {
            continue;
        };
        let mut color = emissive(base, glow * BLOOM * h);
        color.alpha = COVER * h;
        put(point(p), ch, color, 1.0, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embers_are_hottest_as_the_linger_begins_and_cool_unevenly_to_nothing() {
        assert_eq!(heat(-0.01, 2.0, 0.0), 0.0, "not before the linger");
        assert_eq!(heat(0.0, 2.0, 0.0), 1.0);
        assert!(heat(0.5, 2.0, 0.0) > heat(1.0, 2.0, 0.0));
        assert!(heat(1.9, 2.0, 0.0) > 0.0 && heat(1.9, 2.0, 0.0) < 0.01);
        assert_eq!(heat(1.0, 2.0, 0.0), 0.5, "half cooled halfway");
        assert_eq!(heat(2.0, 2.0, 0.0), 0.0, "cold at `seconds`");
        // A cell of another jitter cools sooner, at most by `UNEVEN`.
        assert!(heat(1.0, 2.0, 1.0) < heat(1.0, 2.0, 0.0));
        assert_eq!(heat(2.0 * (1.0 - UNEVEN), 2.0, 1.0), 0.0);
        assert_eq!(heat(1.0, 0.0, 0.0), 0.0, "no afterglow, no embers");
        assert_eq!(light_share(0.0, 2.0), 1.0);
        assert_eq!(light_share(2.0, 2.0), 0.0);
    }
}
