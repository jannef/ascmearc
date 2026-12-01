//! Cloud shadows on the overworld (`docs/design/fx-eye-candy.md` 4.3, #2290): by day in clear
//! weather, wide soft patches where the sunlight is a little dimmer drift slowly east over the
//! map. Visual only: the rules never read them, and they only ever take light away.
//!
//! [`clock`] says whether they show and at what moment, from the perception snapshot (the level's
//! kind, the sun, the weather) and the `weather` switch; [`shade`] is the share of the sun's light
//! a cell keeps at that moment, a pure function of its level position and the clock. The visual
//! light (`render/lighting.rs`) scales the sun's contribution by it, so the patches show only
//! where the sun lights a cell the player sees, never on remembered cells or in the shade.

use super::title::noise::{folds, smooth};
use super::{Effects, VisualTime};
use ascmearc_core::content::LevelKind;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::weather::Weather;
use glam::Vec2;

/// The most of the sun's direct light a patch takes away, at its heart. The sky's and the
/// lamps' light stays, so a cell darkens by less.
pub(crate) const DEPTH: f32 = 0.25;
/// Cells to one unit of the noise: the patches are about this wide.
const SIZE: f32 = 12.0;
/// The noise below which there is no cloud: about half the map is under some cloud, its
/// thinner edges included.
const THRESHOLD: f32 = 0.5;
/// How far above the threshold the noise rises to the patch's full depth: its soft edge.
const EDGE: f32 = 0.22;
/// The wind: cells a second, east and a little south (the title scene's clouds drift east).
const WIND: Vec2 = Vec2::new(0.33, 0.08);
/// The clock's steps a second: the light is recomposited this often while the shadows show,
/// and the shader's blending between cells hides the steps.
const RATE: f32 = 10.0;
/// The noise's seed.
const SEED: u64 = 0x636c_6f75_6473;

/// The moment the cloud shadows show, in seconds stepped at [`RATE`], or `None` when there are
/// none: off the overworld, with the sun down, in any weather but clear (overcast light is flat),
/// or with the `weather` switch off. With `motion` off they stand where they are at time 0.
pub fn clock(view: &PerceptionView<'_>, effects: &Effects, visual: &VisualTime) -> Option<f32> {
    let shows = effects.weather
        && view.level_kind() == LevelKind::Overworld
        && view.sun().is_some_and(|sun| sun.is_up())
        && view.weather() == Some(Weather::Clear);
    shows.then(|| match effects.motion {
        true => (visual.seconds * RATE).floor() / RATE,
        false => 0.0,
    })
}

/// The share of the sun's light the cell whose centre is `at` (level cells) keeps at moment
/// `time` of [`clock`]: 1 in the open, down to `1 − DEPTH` under a patch's heart.
pub fn shade(at: Vec2, time: f32) -> f32 {
    let p = (at - WIND * time) / SIZE;
    let cover = smooth((folds(SEED, p, 2, None) - THRESHOLD) / EDGE);
    1.0 - DEPTH * cover
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells() -> impl Iterator<Item = Vec2> {
        (0..60).flat_map(|y| (0..120).map(move |x| Vec2::new(x as f32 + 0.5, y as f32 + 0.5)))
    }

    #[test]
    fn shadows_only_dim_and_never_by_much() {
        let shades: Vec<f32> = cells().map(|c| shade(c, 3.7)).collect();
        assert!(shades.iter().all(|&s| (1.0 - DEPTH..=1.0).contains(&s)));
        // Some of the map is in the open and some under a patch's heart.
        let open = shades.iter().filter(|&&s| s == 1.0).count();
        let deep = shades.iter().filter(|&&s| s < 1.0 - DEPTH * 0.9).count();
        let n = shades.len();
        assert!(
            open > n / 3 && open < n * 9 / 10,
            "{open} of {n} in the open"
        );
        assert!(deep > n / 20, "{deep} of {n} deep in shadow");
    }

    #[test]
    fn patches_drift_with_the_wind_and_are_soft() {
        // The same shadow, carried along by the wind.
        for at in cells().step_by(37) {
            let later = shade(at + WIND * 6.0, 6.0);
            assert!((shade(at, 0.0) - later).abs() < 1e-5);
        }
        // Slowly: a tenth of a second moves no cell's light by more than a sliver.
        for at in cells() {
            assert!((shade(at, 2.0) - shade(at, 2.1)).abs() < DEPTH * 0.1);
        }
        // Softly: no patch has a hard edge, its full depth from one cell to the next.
        for at in cells() {
            let step = (shade(at, 1.0) - shade(at + Vec2::X, 1.0)).abs();
            assert!(step < DEPTH * 0.75, "{at}: {step}");
        }
    }
}
