//! Slow eyes (design `fx-eye-candy` 4.1): stepping from a bright place into a dark one, the
//! whole view starts a little too dark and comes up over a second and a half; from dark into
//! bright, it starts a little too bright and settles quickly. Eyes take longer to get used to
//! the dark than to the light.
//!
//! Eye candy only, from the perception snapshot: the steady light on the player's own cell
//! ([`steady_brightness`]: the snapshot's light there without the spells' flashes, which are
//! #2257's and the spell effects' to show) is compared between two turns, a level change
//! included. Only a sharp change starts an adaptation ([`adaptation`]: four times brighter or
//! darker or more), so walking down a corridor of torches never does. Its strength is a
//! perceived darkening or brightening, eased back to none ([`Adapt::shown`]), which the light
//! takes as one linear factor ([`SlowEyes::factor`], `LightInputs::eyes` in
//! `render/lighting.rs`): every light on the map scaled by it, and while it darkens, the
//! readability floor and the cells drawn unlit too, as a spell effect's darkening does. A
//! brightening never lifts the floor, so a cell the game calls dark never looks lit.
//!
//! Behind the `screen_fades` effect (off with reduced effects): off, the factor is 1 and a
//! running adaptation ends. With frozen visual time (`--freeze-time T`) the last turn's
//! adaptation began at visual time 0, so a capture shows its moment `T`.

use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::render::{Effects, VisualTime};
use ascmearc_core::perception::PerceptionView;
use glam::Vec3;

/// How much darker the view looks at first after the sharpest step into the dark (on screen,
/// sRGB-like, as a spell effect's `dim`).
const DARK: f32 = 0.15;
/// How long the eyes take to get used to the dark, in seconds of visual time.
const DARK_SECONDS: f32 = 1.5;
/// How much brighter the view looks at first after the sharpest step into the light.
const BRIGHT: f32 = 0.08;
/// How long the eyes take to get used to the light.
const BRIGHT_SECONDS: f32 = 0.4;
/// The ratio of the two turns' light (log 2) below which nothing adapts, and the one at which
/// the adaptation is at its full strength: 4 and 16 times.
const FROM_RATIO: f32 = 2.0;
const FULL_RATIO: f32 = 4.0;
/// Light (1.0 = fully lit) added to both sides of the ratio, so darkness is not infinitely far
/// from a dim glow.
const EPSILON: f32 = 0.05;
/// The gamma a perceived change works in (as `render/lighting.rs`'s darkening).
const GAMMA: f32 = 2.2;

/// The eyes' state: the light on the player's cell when the last turn was shown, and the
/// adaptation running.
#[derive(Clone, Debug)]
pub(crate) struct SlowEyes {
    turn: Option<u64>,
    /// [`steady_brightness`] at the last turn shown; `None` before the first, or blind.
    seen: Option<f32>,
    adapt: Option<Adapt>,
    /// This frame's factor on the light ([`SlowEyes::factor`]).
    factor: f32,
}

impl Default for SlowEyes {
    fn default() -> Self {
        Self {
            turn: None,
            seen: None,
            adapt: None,
            factor: 1.0,
        }
    }
}

impl SlowEyes {
    /// The factor on every light this frame (linear): below 1 while the eyes get used to the
    /// dark, above 1 while they get used to the light, 1 otherwise.
    pub(crate) fn factor(&self) -> f32 {
        self.factor
    }
}

/// An adaptation: how much darker (negative) or brighter (positive) the view looked when it
/// began, on screen, and when it began.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Adapt {
    from: f32,
    start: f32,
}

impl Adapt {
    /// How much darker or brighter the view looks at `time`: `from` at the start, eased back to
    /// none (quickly at first, then slower) by its end.
    fn shown(&self, time: f32) -> f32 {
        let seconds = if self.from < 0.0 {
            DARK_SECONDS
        } else {
            BRIGHT_SECONDS
        };
        let x = ((time - self.start) / seconds).clamp(0.0, 1.0);
        self.from * (1.0 - x).powi(2)
    }
}

/// The perceived change `shown` (−0.2 is a fifth darker on screen) as a factor on linear light.
fn linear(shown: f32) -> f32 {
    (1.0 + shown).max(0.0).powf(GAMMA)
}

/// The adaptation a step from light `before` to light `after` (each 1.0 = fully lit) starts:
/// none unless one is at least four times the other (with [`EPSILON`] added to each), at full
/// strength from sixteen times; negative into the dark, positive into the light.
pub(super) fn adaptation(before: f32, after: f32) -> f32 {
    let ratio = (before.max(0.0) + EPSILON) / (after.max(0.0) + EPSILON);
    let steps = ratio.log2();
    let strength = ((steps.abs() - FROM_RATIO) / (FULL_RATIO - FROM_RATIO)).clamp(0.0, 1.0);
    if steps > 0.0 {
        -DARK * strength
    } else {
        BRIGHT * strength
    }
}

/// The steady light on the player's own cell (luma, 1.0 = fully lit): the snapshot's light
/// there less what the spells' flashes give it. `None` where
/// the player does not see their own cell (blind).
pub(super) fn steady_brightness(view: &PerceptionView<'_>) -> Option<f32> {
    let at = view.viewer();
    let rgb = |c: [u16; 3]| Vec3::new(c[0].into(), c[1].into(), c[2].into());
    let mut light = rgb(view.light(at)?.rgb);
    let flashes = (view.light_sources().iter())
        .filter(|s| s.is_flash())
        .flat_map(|s| s.contributions.iter());
    for (p, l) in flashes {
        if *p == at {
            light -= rgb(l.rgb);
        }
    }
    let luma = Vec3::new(54.0, 183.0, 19.0) / 256.0;
    Some(light.max(Vec3::ZERO).dot(luma) / 255.0)
}

/// Reads a new turn: a sharp change of the light on the player's cell starts an adaptation
/// (with `screen_fades` on). Every frame: this frame's factor.
pub(super) fn track(
    game: &Tracked<Game>,
    visual: &VisualTime,
    effects: &Effects,
    eyes: &mut SlowEyes,
    watch: &mut Seen,
) {
    let now = visual.seconds;
    if !effects.screen_fades {
        eyes.adapt = None;
    }
    if watch.changed(game.revision()) {
        let turn = game.world.turn();
        if eyes.turn.replace(turn) != Some(turn) {
            let after = steady_brightness(&game.world.perception());
            if let (Some(before), Some(after)) = (eyes.seen, after)
                && effects.screen_fades
            {
                // Frozen, it began at visual time 0: the freeze names its moment. It never ends
                // in frozen time, so only the last turn's shows.
                let start = if visual.frozen {
                    eyes.adapt = None;
                    0.0
                } else {
                    now
                };
                begin(eyes, adaptation(before, after), start, now);
            }
            eyes.seen = after;
        }
    }
    if eyes.adapt.is_some_and(|a| a.shown(now) == 0.0) {
        eyes.adapt = None;
    }
    eyes.factor = eyes.adapt.map_or(1.0, |a| linear(a.shown(now)));
}

/// Starts adaptation `from` at `start`, unless one the same way that looks stronger at `now`
/// runs: a lesser step into the dark does not lighten eyes still getting used to it.
fn begin(eyes: &mut SlowEyes, from: f32, start: f32, now: f32) {
    if from == 0.0 {
        return;
    }
    let running = eyes.adapt.map_or(0.0, |a| a.shown(now));
    if running * from > 0.0 && running.abs() >= from.abs() {
        return;
    }
    eyes.adapt = Some(Adapt { from, start });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;

    #[test]
    fn only_a_sharp_change_adapts_and_the_dark_more_than_the_light() {
        // A corridor of torches: next to one and between two.
        assert_eq!(adaptation(1.0, 0.25), 0.0);
        assert_eq!(adaptation(0.25, 1.0), 0.0);
        // Four times darker (with the epsilon) is where it starts.
        assert!(adaptation(4.0 * (0.2 + EPSILON) - EPSILON, 0.2).abs() < 1e-4);
        // Out of daylight into the unlit dark: at full strength.
        assert_eq!(adaptation(1.0, 0.0), -DARK);
        assert_eq!(adaptation(0.0, 1.0), BRIGHT);
        // Between: partly.
        let half = adaptation(8.0 * (0.1 + EPSILON) - EPSILON, 0.1);
        assert!((half + DARK / 2.0).abs() < 1e-5, "{half}");
    }

    #[test]
    fn an_adaptation_eases_back_to_none_by_its_end() {
        let dark = Adapt {
            from: -DARK,
            start: 1.0,
        };
        assert_eq!(dark.shown(1.0), -DARK);
        let mut last = dark.shown(1.0);
        for i in 1..=30 {
            let now = dark.shown(1.0 + i as f32 * 0.05);
            assert!(now >= last && now <= 0.0, "{i}: {now}");
            last = now;
        }
        assert_eq!(dark.shown(1.0 + DARK_SECONDS), 0.0);
        // Quickly at first: past half of the way back at a third of the time.
        assert!(dark.shown(1.0 + DARK_SECONDS / 3.0) > -DARK / 2.0);
        let bright = Adapt {
            from: BRIGHT,
            start: 0.0,
        };
        assert!(bright.shown(BRIGHT_SECONDS / 2.0) > 0.0);
        assert_eq!(bright.shown(BRIGHT_SECONDS), 0.0);
        // On linear light: a fifth darker on screen keeps (0.8)^2.2 of it.
        assert!((linear(-0.2) - 0.8f32.powf(2.2)).abs() < 1e-6);
        assert_eq!(linear(0.0), 1.0);
        assert!(linear(BRIGHT) > 1.0);
    }

    #[test]
    fn a_lesser_step_does_not_cut_a_stronger_adaptation_short() {
        let mut eyes = SlowEyes::default();
        begin(&mut eyes, -DARK, 0.0, 0.0);
        // A small further step into the dark a little later: the first runs on.
        begin(&mut eyes, -0.05, 0.1, 0.1);
        assert_eq!(eyes.adapt.map(|a| a.from), Some(-DARK));
        // Back into the light: the eyes start over.
        begin(&mut eyes, BRIGHT, 0.2, 0.2);
        assert_eq!(
            eyes.adapt,
            Some(Adapt {
                from: BRIGHT,
                start: 0.2
            })
        );
        // Nothing to adapt to changes nothing.
        begin(&mut eyes, 0.0, 0.3, 0.3);
        assert_eq!(eyes.adapt.map(|a| a.start), Some(0.2));
    }

    /// Steps from Wedertorr's track at 10:00 on midsummer's day to its tower's door, then into
    /// the middle of its unlit south hall, beyond the daylight that comes in through the door and
    /// the windows (#3483), and back out to the doorway, each turn shown at the visual time `at`
    /// gives it; the factor at `when` seconds after each turn.
    fn into_the_tower_and_out(effects: &Effects, frozen: bool, when: f32) -> Vec<f32> {
        use ascmearc_core::World;
        use std::sync::Arc;
        let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
        let mut world = World::new(content, "wedertorr", None).expect("a run");
        // Midsummer's day at 10:00, under a clear sky: the sun high (a low winter sun's long
        // shadows, or clouds coming and going, would change the light on the way).
        let actions = ascmearc_core::action::parse_actions("skip:5280h weather:clear");
        for action in actions.expect("actions") {
            world.apply(&action);
        }
        let mut game = Tracked::new(Game::from_world(world, "eyes".into()));
        let (mut eyes, mut watch) = (SlowEyes::default(), Seen::default());
        let at = |seconds: f32| VisualTime { seconds, frozen };
        track(&game, &at(0.0), effects, &mut eyes, &mut watch);
        // A jump (`goto`, no time) shows on the turn waited after it.
        let mut path = vec!["move:N"; 6];
        path.extend(["goto:35,16 wait", "move:W", "move:E", "goto:35,22 wait"]);
        let mut factors = Vec::new();
        for (turn, actions) in path.into_iter().enumerate() {
            for action in actions.split_whitespace() {
                game.apply(&action.parse().expect("an action"));
            }
            let shown = 10.0 * (turn + 1) as f32;
            if frozen {
                track(&game, &at(when), effects, &mut eyes, &mut watch);
            } else {
                track(&game, &at(shown), effects, &mut eyes, &mut watch);
                track(&game, &at(shown + when), effects, &mut eyes, &mut watch);
            }
            factors.push(eyes.factor());
        }
        factors
    }

    #[test]
    fn stepping_into_the_dark_darkens_the_view_and_back_out_brightens_it() {
        let at_once = into_the_tower_and_out(&Effects::ALL_ON, false, 0.0);
        // Six steps in daylight (a door opened on the way), then into the dark at full strength,
        // two steps on in the dark (nothing new), then back out into the light.
        let dark = linear(-DARK);
        let bright = linear(BRIGHT);
        assert_eq!(at_once[..6], [1.0; 6], "{at_once:?}");
        assert!((at_once[6] - dark).abs() < 1e-5, "{at_once:?}");
        assert_eq!(at_once[8..], [1.0, bright], "{at_once:?}");
        // Halfway: partly back; by the end, nothing.
        let half = into_the_tower_and_out(&Effects::ALL_ON, false, DARK_SECONDS / 2.0);
        assert!(half[6] > dark && half[6] < 1.0, "{half:?}");
        // The light is got used to sooner.
        assert_eq!(half[9], 1.0, "{half:?}");
        let half = into_the_tower_and_out(&Effects::ALL_ON, false, BRIGHT_SECONDS / 2.0);
        assert!(half[9] > 1.0 && half[9] < bright, "{half:?}");
        let after = into_the_tower_and_out(&Effects::ALL_ON, false, DARK_SECONDS);
        assert!(after.iter().all(|&f| f == 1.0), "{after:?}");
        // Off with screen fades (and so with reduced effects).
        let off = Effects {
            screen_fades: false,
            ..Effects::ALL_ON
        };
        let none = into_the_tower_and_out(&off, false, 0.0);
        assert!(none.iter().all(|&f| f == 1.0), "{none:?}");
        // Frozen at T: the moment T after each turn's start, the same as live.
        // (Up to the rounding of the live clock's later seconds.)
        let frozen = into_the_tower_and_out(&Effects::ALL_ON, true, BRIGHT_SECONDS / 2.0);
        let same = frozen.iter().zip(&half).all(|(a, b)| (a - b).abs() < 1e-4);
        assert!(same, "{frozen:?} {half:?}");
        let frozen = into_the_tower_and_out(&Effects::ALL_ON, true, 0.0);
        assert_eq!(frozen, at_once);
    }
}
