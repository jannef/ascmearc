//! The world sways (design `fx-eye-candy` 4.20): while the player reels (one of the statuses
//! `data/sway.toml` names, from `own_effects`) or stands in deep water (the cell under them, as
//! they see it, is `swim` terrain), the whole map view wavers slowly by a pixel or two. Reeling,
//! the view moves as one around an ellipse; under water, a travelling wave moves rows and columns
//! apart. Each eases in as its state begins and out as it ends; the UI over the map stays still.
//!
//! It is the engine's warp (`frontend::Warp::sway`, packed with the blasts' rings by
//! `MapPresentation::pack_warp`) over the map viewport. Eye candy only, from the perception
//! snapshot. It moves the whole view, so it is one of the effects that can cause motion
//! sickness: behind `distortion` **and** `view_motion` (off with "Reduce motion sickness" and
//! with reduced effects), shown only over a run. With frozen visual time a state the last turn
//! began starts at visual time 0, so `--freeze-time T` shows its moment `T`.

use crate::client::watch::{Seen, Tracked};
use crate::frontend;
use crate::game::Game;
use crate::render::{Effects, VisualTime};
use ascmearc_core::content::{SwayMotion, ViewSway};
use ascmearc_core::perception::CellView;
use std::f32::consts::TAU;

/// What the sway remembers: each state's easing in or out.
#[derive(Debug, Default)]
pub(crate) struct WorldSway {
    reel: Fade,
    water: Fade,
}

/// One state's easing: whether it is on, since when, and how far in it was then.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fade {
    on: bool,
    since: f32,
    from: f32,
}

impl Fade {
    /// How far in it is at `time`, 0 to 1: from where it was toward 1 (on) or 0 (off) over
    /// `ease` seconds, smoothly.
    fn weight(&self, time: f32, ease: f32) -> f32 {
        let x = if ease > 0.0 {
            ((time - self.since) / ease).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let s = x * x * (3.0 - 2.0 * x);
        if self.on {
            self.from + (1.0 - self.from) * s
        } else {
            self.from * (1.0 - s)
        }
    }

    /// Turns it `on` or off at `begun` (no change when it already is), from where it is at
    /// `now`.
    fn set(&mut self, on: bool, now: f32, begun: f32, ease: f32) {
        if on != self.on {
            *self = Fade {
                on,
                since: begun,
                from: self.weight(now, ease),
            };
        }
    }
}

/// Reads a new turn: whether the player reels and whether they are under water.
pub(super) fn track(
    game: &Tracked<Game>,
    visual: &VisualTime,
    sway: &mut WorldSway,
    watch: &mut Seen,
) {
    if !watch.changed(game.revision()) {
        return;
    }
    let (content, view) = (game.world.content(), game.world.perception());
    let table = content.view_sway();
    let reels =
        (table.reel.as_ref()).is_some_and(|r| view.own_effects().any(|s| r.statuses.contains(&s)));
    let under = match view.cell(view.viewer()) {
        CellView::Visible(t) => content.terrain(t).swim,
        _ => false,
    };
    let now = visual.seconds;
    // Frozen, the turn began at visual time 0.
    let begun = if visual.frozen { 0.0 } else { now };
    let ease = |m: Option<SwayMotion>| m.map_or(0.0, |m| m.ease);
    let reel_ease = ease(table.reel.as_ref().map(|r| r.motion));
    sway.reel.set(reels, now, begun, reel_ease);
    let water_ease = ease(table.water.map(|w| w.motion));
    sway.water
        .set(under && table.water.is_some(), now, begun, water_ease);
}

/// The sway at visual `time` with `scale` physical pixels to a logical one, if it shows. Under
/// water wins: the reel counts only as far as the water is not eased in, and the stronger of
/// the two shows, weakened by the other, so one passes into the other through stillness rather
/// than with a jump. None with `distortion` or `view_motion` off.
pub(super) fn sway(
    sway: &WorldSway,
    table: &ViewSway,
    effects: &Effects,
    time: f32,
    scale: f32,
) -> Option<frontend::Sway> {
    if !(effects.distortion && effects.view_motion) {
        return None;
    }
    let reel =
        (table.reel.as_ref()).map(|r| (r.motion, 0.0, sway.reel.weight(time, r.motion.ease)));
    let water = (table.water).map(|w| {
        (
            w.motion,
            w.wavelength,
            sway.water.weight(time, w.motion.ease),
        )
    });
    let under = water.map_or(0.0, |s| s.2);
    let reel = reel.map(|(m, l, w)| (m, l, w * (1.0 - under)));
    let weight = |s: Option<(SwayMotion, f32, f32)>| s.map_or(0.0, |s| s.2);
    let (shown, other) = if weight(water) >= weight(reel) {
        (water, weight(reel))
    } else {
        (reel, weight(water))
    };
    let (motion, wavelength, w) = shown?;
    let strength = w - other;
    if strength <= 0.0 {
        return None;
    }
    Some(frontend::Sway {
        amplitude: motion.pixels.map(|p| p * scale * strength),
        phase: TAU * (time / motion.seconds).fract(),
        wavelength: wavelength * scale,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::content::{Reel, Waver};

    fn motion(ease: f32) -> SwayMotion {
        SwayMotion {
            pixels: [1.5, 1.0],
            seconds: 4.0,
            ease,
        }
    }

    fn table() -> ViewSway {
        ViewSway {
            reel: Some(Reel {
                statuses: Vec::new(),
                motion: motion(1.0),
            }),
            water: Some(Waver {
                motion: SwayMotion {
                    pixels: [1.0, 0.5],
                    ..motion(2.0)
                },
                wavelength: 240.0,
            }),
        }
    }

    /// A state eases in from nothing to full over its `ease`, smoothly and never past it, and
    /// out again from wherever it was.
    #[test]
    fn a_state_eases_in_and_out() {
        let mut f = Fade::default();
        assert_eq!(f.weight(5.0, 1.0), 0.0);
        f.set(true, 10.0, 10.0, 1.0);
        let mut last = 0.0;
        for i in 0..=20 {
            let w = f.weight(10.0 + i as f32 * 0.05, 1.0);
            assert!((last..=1.0).contains(&w), "{w}");
            last = w;
        }
        assert_eq!(f.weight(11.0, 1.0), 1.0);
        assert!((f.weight(10.5, 1.0) - 0.5).abs() < 1e-6);
        // Off halfway in: from there down to nothing, no jump.
        let mut half = f;
        half.set(true, 10.5, 10.5, 1.0);
        assert_eq!(half, f, "already on: nothing changes");
        half.set(false, 10.5, 10.5, 1.0);
        assert!((half.weight(10.5, 1.0) - 0.5).abs() < 1e-6);
        assert_eq!(half.weight(11.5, 1.0), 0.0);
        // No ease: at once.
        let mut sudden = Fade::default();
        sudden.set(true, 3.0, 3.0, 0.0);
        assert_eq!(sudden.weight(3.0, 0.0), 1.0);
    }

    /// Reeling, the whole view moves as one (no wavelength) by the data's pixels; under water
    /// it is a wave, and wins over the reel, passing into it through stillness; nothing with the
    /// switches off.
    #[test]
    fn the_sway_is_the_state_further_in_and_only_with_its_switches() {
        let table = table();
        let mut sway = WorldSway::default();
        let effects = Effects::ALL_ON;
        assert_eq!(super::sway(&sway, &table, &effects, 9.0, 1.0), None);
        sway.reel.set(true, 0.0, 0.0, 1.0);
        let s = super::sway(&sway, &table, &effects, 9.0, 2.0).expect("reeling");
        assert_eq!((s.amplitude, s.wavelength), ([3.0, 2.0], 0.0));
        assert!((s.phase - TAU * 0.25).abs() < 1e-5, "{}", s.phase);
        // Into the water, still reeling: the reel goes as the waver comes in, through stillness
        // halfway (the water a quarter in, the reel three quarters).
        sway.water.set(true, 9.0, 9.0, 2.0);
        let s = super::sway(&sway, &table, &effects, 9.0, 1.0).expect("still reeling");
        assert_eq!(s.wavelength, 0.0);
        let s = super::sway(&sway, &table, &effects, 10.5, 1.0).expect("under water");
        assert_eq!(s.wavelength, 240.0);
        assert!(s.amplitude[0] > 0.0 && s.amplitude[0] < 1.0);
        let s = super::sway(&sway, &table, &effects, 11.0, 1.0).expect("under water, reeling");
        assert_eq!((s.amplitude, s.wavelength), ([1.0, 0.5], 240.0));
        let mut last = 1.5;
        for i in 0..=100 {
            let at = 9.0 + i as f32 * 0.02;
            let a = super::sway(&sway, &table, &effects, at, 1.0).map_or(0.0, |s| s.amplitude[0]);
            assert!(
                i == 0 || (a - last).abs() < 0.1,
                "a jump at {at}: {last} to {a}"
            );
            last = a;
        }
        for off in [
            Effects {
                distortion: false,
                ..effects
            },
            Effects {
                view_motion: false,
                ..effects
            },
            Effects::ALL_OFF,
        ] {
            assert_eq!(super::sway(&sway, &table, &off, 13.0, 1.0), None);
        }
        assert_eq!(
            super::sway(&sway, &ViewSway::default(), &effects, 13.0, 1.0),
            None,
            "no data, no sway"
        );
    }
}
