//! Cloud shadows under the open sky (`docs/design/fx-eye-candy.md` 4.3, #2290): by day in clear
//! weather, wide soft patches where the sunlight is a little dimmer drift slowly east over the
//! map, on the overworld and on every outdoor level. Visual only: the rules never read them, and
//! they only ever take light away.
//!
//! [`clock`] says whether they show, at what moment, and at which scale, from the perception
//! snapshot (the level's kind, the sun, the weather) and the `weather` switch; [`Clouds::shade`]
//! is the share of the sun's light a cell keeps at that moment, a pure function of its level
//! position and the clock. The visual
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
/// The noise below which there is no cloud: about half the map is under some cloud, its
/// thinner edges included.
const THRESHOLD: f32 = 0.5;
/// How far above the threshold the noise rises to the patch's full depth: its soft edge.
const EDGE: f32 = 0.22;
/// The overworld's patches: a cell there is a journey, so a cloud's shadow is about twelve
/// cells across and drifts about a cell every three seconds, east and a little south (the title
/// scene's clouds drift east).
const OVERWORLD: Scale = Scale {
    size: 12.0,
    wind: Vec2::new(0.33, 0.08),
};
/// An outdoor level's patches: a cell there is a few paces, so one cloud's shadow is wider than
/// much of the view and drifts faster across it, its soft edge passing in a quarter of a minute.
const OUTDOOR: Scale = Scale {
    size: 36.0,
    wind: Vec2::new(0.7, 0.17),
};
/// The clock's steps a second: the light is recomposited this often while the shadows show,
/// and the shader's blending between cells hides the steps.
const RATE: f32 = 10.0;
/// The noise's seed.
const SEED: u64 = 0x636c_6f75_6473;

/// How big the patches are and how they drift, in the level's cells.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scale {
    /// Cells to one unit of the noise: the patches are about this wide.
    size: f32,
    /// The wind: cells a second.
    wind: Vec2,
}

/// The cloud shadows of one frame: the moment, and the level's scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clouds {
    /// Seconds, stepped at [`RATE`]: the light is recomposited when it steps.
    time: f32,
    scale: Scale,
}

/// The cloud shadows now, or `None` when there are none: on a level not under the open sky
/// (a dungeon), with the sun down, in any weather but clear (overcast light is flat), or with the
/// `weather` switch off. With `motion` off they stand where they are at time 0.
pub fn clock(view: &PerceptionView<'_>, effects: &Effects, visual: &VisualTime) -> Option<Clouds> {
    let scale = match view.level_kind() {
        LevelKind::Overworld => OVERWORLD,
        LevelKind::Outdoor => OUTDOOR,
        LevelKind::Dungeon => return None,
    };
    let shows = effects.weather
        && view.sun().is_some_and(|sun| sun.is_up())
        && view.weather() == Some(Weather::Clear);
    shows.then(|| Clouds {
        time: match effects.motion {
            true => (visual.seconds * RATE).floor() / RATE,
            false => 0.0,
        },
        scale,
    })
}

impl Clouds {
    /// The share of the sun's light the cell whose centre is `at` (level cells) keeps: 1 in the
    /// open, down to `1 - DEPTH` under a patch's heart.
    pub fn shade(self, at: Vec2) -> f32 {
        let Scale { size, wind } = self.scale;
        let p = (at - wind * self.time) / size;
        let cover = smooth((folds(SEED, p, 2, None) - THRESHOLD) / EDGE);
        1.0 - DEPTH * cover
    }

    /// The moment, in seconds (tests).
    #[cfg(test)]
    pub fn time(self) -> f32 {
        self.time
    }

    /// The same clouds at moment `time` (tests: the clock steps).
    #[cfg(test)]
    pub fn at(self, time: f32) -> Self {
        Self { time, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(scale: Scale, time: f32) -> Clouds {
        Clouds { time, scale }
    }

    fn cells() -> impl Iterator<Item = Vec2> {
        (0..60).flat_map(|y| (0..120).map(move |x| Vec2::new(x as f32 + 0.5, y as f32 + 0.5)))
    }

    #[test]
    fn shadows_only_dim_and_never_by_much() {
        for scale in [OVERWORLD, OUTDOOR] {
            shadows_only_dim(scale);
        }
    }

    fn shadows_only_dim(scale: Scale) {
        // Over a stretch of the level as many patches wide whatever their size.
        let span = scale.size / OVERWORLD.size;
        let shades: Vec<f32> = cells().map(|c| at(scale, 3.7).shade(c * span)).collect();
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
        for scale in [OVERWORLD, OUTDOOR] {
            // The same shadow, carried along by the wind.
            for c in cells().step_by(37) {
                let later = at(scale, 6.0).shade(c + scale.wind * 6.0);
                assert!((at(scale, 0.0).shade(c) - later).abs() < 1e-5);
            }
            // Slowly: a tenth of a second moves no cell's light by more than a sliver.
            for c in cells() {
                let step = at(scale, 2.0).shade(c) - at(scale, 2.1).shade(c);
                assert!(step.abs() < DEPTH * 0.1);
            }
            // Softly: no patch has a hard edge, its full depth from one cell to the next.
            for c in cells() {
                let step = (at(scale, 1.0).shade(c) - at(scale, 1.0).shade(c + Vec2::X)).abs();
                assert!(step < DEPTH * 0.75, "{c}: {step}");
            }
        }
    }
}
