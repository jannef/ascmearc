//! The vignette, and the side a blow came from (design `fx-eye-candy` 4.19): the corners of
//! the map view are a shade darker, always; and when a hard blow lands on the player, the side
//! of the view it came from darkens for a moment.
//!
//! Both are black tints shaped by the engine's falloff (`frontend::Falloff`), sent after the
//! merged flat fades (`render/post.rs`) so they darken whatever is under them: black at alpha
//! `a` multiplies the picture by `1 − a`, so they never light a cell, dark or not. The vignette
//! ([`tints`]) is centred on the map view, its outer ellipse through the view's corners,
//! clear inside half of that. A blow's shadow ([`Shadow`]) is centred past the view's edge on
//! the side the blow came from and fades out over [`SHADOW_SECONDS`].
//!
//! Eye candy only, from the turn's perceived events: an `Event::Attacked` on the player that
//! hit and did harm, a hard one ([`is_hard`]: a critical, or one of a turn in which the player
//! lost at least [`HARD_SHARE`] of their hit points, as the status bar shows them), from
//! another cell. The shadow starts when the blow lands on screen (`ui/moments.rs`). Both are
//! behind `screen_fades` (off with reduced effects), shown only over a run (not the title
//! scene). With frozen visual time (`--freeze-time T`) the last turn's blow landed at its
//! landing time after visual time 0, so a capture shows its moment.

use super::moments;
use crate::client::watch::{Seen, Tracked};
use crate::frontend;
use crate::game::Game;
use crate::looks::Looks;
use crate::render::{Effects, Rect, VisualTime};
use ascmearc_core::Event;
use ascmearc_core::combat::Strike;
use glam::Vec2;

/// The vignette's opacity at the view's corners (black: how much darker they look).
const VIGNETTE: f32 = 0.07;
/// The share of the vignette's ellipse left clear about the centre.
const VIGNETTE_INNER: f32 = 0.5;
/// A blow's shadow at its darkest, at the view's edge on the blow's side.
const SHADOW: f32 = 0.22;
/// How long a blow's shadow takes to fade, in seconds of visual time.
const SHADOW_SECONDS: f32 = 0.15;
/// How far past the view's edge the shadow's centre lies, as a share of the view's half size.
const SHADOW_PAST: f32 = 0.3;
/// The share of the player's hit points a turn must take for its blows to be hard.
const HARD_SHARE: f32 = 0.15;

/// What the vignette remembers: the turn last read, the player's hit points then, and the
/// shadows of the blows running.
#[derive(Debug, Default)]
pub(crate) struct Vignette {
    turn: Option<u64>,
    hp: Option<i32>,
    shadows: Vec<Shadow>,
}

/// A hard blow's shadow: the way it came from (a unit vector on the map, x right, y down),
/// and when it landed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shadow {
    from: Vec2,
    start: f32,
}

impl Shadow {
    /// How dark it is at `time`: none before the blow lands, [`SHADOW`] as it lands, eased out
    /// to none over [`SHADOW_SECONDS`].
    fn alpha(&self, time: f32) -> f32 {
        let age = time - self.start;
        if age < 0.0 {
            return 0.0;
        }
        let x = (age / SHADOW_SECONDS).clamp(0.0, 1.0);
        SHADOW * (1.0 - x).powi(2)
    }
}

/// Whether a blow that hit and did harm (`critical` or not) is hard: a critical, or one of a
/// turn in which the player lost `lost` of `max` hit points, at least [`HARD_SHARE`].
pub(super) fn is_hard(critical: bool, lost: i32, max: i32) -> bool {
    critical || lost as f32 >= HARD_SHARE * max.max(1) as f32
}

/// Reads a new turn: each hard blow on the player starts a shadow from its side (with
/// `screen_fades` on). A level change or `screen_fades` off ends the running ones.
pub(super) fn track(
    game: &Tracked<Game>,
    looks: &Looks,
    visual: &VisualTime,
    effects: &Effects,
    vignette: &mut Vignette,
    watch: &mut Seen,
) {
    let now = visual.seconds;
    if !effects.screen_fades {
        vignette.shadows.clear();
    }
    if vignette
        .shadows
        .iter()
        .any(|s| s.alpha(now) == 0.0 && now > s.start)
    {
        vignette
            .shadows
            .retain(|s| now <= s.start || s.alpha(now) > 0.0);
    }
    if !watch.changed(game.revision()) {
        return;
    }
    let turn = game.world.turn();
    if vignette.turn.replace(turn) == Some(turn) {
        return;
    }
    let (hp, max) = game.world.perception().own_hp();
    let lost = vignette.hp.replace(hp).map_or(0, |before| before - hp);
    let events = &game.last_outcome.events;
    if events
        .iter()
        .any(|e| matches!(e, Event::LevelChanged { .. }))
    {
        vignette.shadows.clear();
    }
    if !effects.screen_fades {
        return;
    }
    // Frozen, the turn began at visual time 0, and only its blows show.
    let begun = if visual.frozen {
        vignette.shadows.clear();
        0.0
    } else {
        now
    };
    let player = game.world.player_id();
    let moments = moments::moments(looks, events, true);
    for (event, moment) in events.iter().zip(moments) {
        let &Event::Attacked {
            target,
            from,
            to,
            strike: Some(Strike::Hit { critical }),
            ..
        } = event
        else {
            continue;
        };
        let way = Vec2::new((from.x - to.x) as f32, (from.y - to.y) as f32);
        if target != player || way == Vec2::ZERO || !is_hard(critical, lost, max) {
            continue;
        }
        // Blows from one side landing together (a drake's claws and bite) cast one shadow:
        // stacked, three would darken the edge by half.
        let shadow = Shadow {
            from: way.normalize(),
            start: begun + moment.lands,
        };
        if !vignette.shadows.contains(&shadow) {
            vignette.shadows.push(shadow);
        }
    }
}

/// The frame's shaped tints over `clip` (the map view) at `time`: the vignette, then each
/// blow's shadow showing, in the order they landed; none with `screen_fades` off.
pub(super) fn tints(
    vignette: &Vignette,
    screen_fades: bool,
    clip: Rect,
    time: f32,
) -> Vec<frontend::Tint> {
    let size = clip.max - clip.min;
    if !screen_fades || size.x <= 0.0 || size.y <= 0.0 {
        return Vec::new();
    }
    let (centre, half) = (clip.min + size / 2.0, size / 2.0);
    let shaped = |alpha: f32, falloff: frontend::Falloff| frontend::Tint {
        clip: frontend::Rect {
            min: clip.min.to_array(),
            max: clip.max.to_array(),
        },
        color: [0.0, 0.0, 0.0, alpha],
        falloff: Some(falloff),
    };
    let mut tints = vec![shaped(
        VIGNETTE,
        frontend::Falloff {
            center: centre.to_array(),
            radius: (half * std::f32::consts::SQRT_2).to_array(),
            inner: VIGNETTE_INNER,
            ends: [0.0, 1.0],
        },
    )];
    for shadow in &vignette.shadows {
        let alpha = shadow.alpha(time);
        if alpha <= 0.0 {
            continue;
        }
        tints.push(shaped(
            alpha,
            frontend::Falloff {
                center: (centre + half * shadow.from * (1.0 + SHADOW_PAST)).to_array(),
                radius: half.to_array(),
                inner: 0.0,
                ends: [1.0, 0.0],
            },
        ));
    }
    tints
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip() -> Rect {
        Rect {
            min: Vec2::new(0.0, 32.0),
            max: Vec2::new(640.0, 352.0),
        }
    }

    fn opacity(tint: &frontend::Tint, at: Vec2) -> f32 {
        tint.opacity(at.to_array())
    }

    #[test]
    fn the_vignette_darkens_only_the_corners_and_needs_screen_fades() {
        let none = Vignette::default();
        let sent = tints(&none, true, clip(), 0.0);
        assert_eq!(sent.len(), 1);
        let v = &sent[0];
        assert_eq!(v.color[..3], [0.0; 3], "black: it only darkens");
        assert_eq!(
            opacity(v, Vec2::new(320.0, 192.0)),
            0.0,
            "the centre is clear"
        );
        assert_eq!(opacity(v, Vec2::new(160.0, 192.0)), 0.0, "and half way out");
        assert!((opacity(v, Vec2::new(0.0, 32.0)) - VIGNETTE).abs() < 1e-4);
        let edge = opacity(v, Vec2::new(0.0, 192.0));
        assert!(edge > 0.0 && edge < VIGNETTE, "{edge}");
        // Off with `screen_fades`, and nothing over an empty view.
        assert!(tints(&none, false, clip(), 0.0).is_empty());
        assert!(tints(&none, true, Rect::default(), 0.0).is_empty());
    }

    #[test]
    fn a_blows_shadow_darkens_its_side_then_fades() {
        let from_left = Shadow {
            from: Vec2::new(-1.0, 0.0),
            start: 1.0,
        };
        let v = Vignette {
            shadows: vec![from_left],
            ..Vignette::default()
        };
        assert_eq!(tints(&v, true, clip(), 0.9).len(), 1, "not landed yet");
        let at = tints(&v, true, clip(), 1.0);
        assert_eq!(at.len(), 2);
        let (left, right) = (Vec2::new(0.0, 192.0), Vec2::new(640.0, 192.0));
        let shadow = &at[1];
        assert_eq!(shadow.color[..3], [0.0; 3]);
        assert!(
            opacity(shadow, left) > 0.6 * SHADOW,
            "{}",
            opacity(shadow, left)
        );
        assert_eq!(opacity(shadow, right), 0.0);
        assert_eq!(opacity(shadow, Vec2::new(320.0, 192.0)), 0.0);
        let later = from_left.alpha(1.0 + SHADOW_SECONDS / 2.0);
        assert!(later > 0.0 && later < SHADOW);
        assert_eq!(from_left.alpha(1.01 + SHADOW_SECONDS), 0.0);
        assert_eq!(tints(&v, true, clip(), 1.01 + SHADOW_SECONDS).len(), 1);
    }

    /// The tints of a client's first frame over a showcase run whose last turn was a shot that
    /// hit the player from three cells west (`critical` or not; `blows` times), with the command
    /// line `flags`.
    fn frame_tints(critical: bool, blows: usize, flags: &[&str]) -> Vec<frontend::Tint> {
        use crate::client::Client;
        use crate::frontend::InputEvent;
        use ascmearc_core::AttackKind;
        use clap::Parser;
        let content = crate::test_support::CONTENT.clone();
        let world = ascmearc_core::World::new(content.clone(), "showcase", None).expect("a run");
        let mut game = Game::from_world(world, "vignette".into());
        let at = game.world.perception().viewer();
        let blow = Event::Attacked {
            attacker: game.world.player_id(),
            target: game.world.player_id(),
            kind: AttackKind::Ranged,
            from: ascmearc_core::Pos::new(at.x - 3, at.y),
            to: at,
            strike: Some(Strike::Hit { critical }),
            with: None,
            damage: None,
            natural: None,
            caught: None,
        };
        game.last_outcome.events = vec![blow; blows];
        let args =
            crate::cli::Args::parse_from(["ascmearc", "--capture", "shot.png"].iter().chain(flags));
        let mut client = Client::for_test(&args, content, Some(game));
        let resized = InputEvent::Resized {
            size: [800, 600],
            scale: 1.0,
        };
        client.frame(&[resized], 0.0).post.tints
    }

    // The client: a run's frame carries the vignette; a hard blow from the west adds a shadow
    // on the view's west side; a blow that is not hard adds none; reduced effects sends neither.
    #[test]
    fn the_client_sends_the_vignette_and_a_hard_blows_shadow() {
        let hard = frame_tints(true, 1, &[]);
        assert_eq!(hard.len(), 2, "{hard:?}");
        let (view, shadow) = (&hard[0], &hard[1]);
        let falloff = shadow.falloff.expect("shaped");
        assert!(falloff.center[0] < view.clip.min[0], "west of the view");
        assert_eq!(
            frame_tints(false, 1, &[]).len(),
            1,
            "a light blow: the vignette alone"
        );
        assert!(frame_tints(true, 1, &["--reduced-effects"]).is_empty());
        // Three blows from one side landing together cast one shadow, not three stacked.
        assert_eq!(frame_tints(true, 3, &[]).len(), 2);
    }

    #[test]
    fn only_a_critical_or_a_turn_that_takes_enough_is_hard() {
        assert!(is_hard(true, 0, 20));
        assert!(!is_hard(false, 2, 20));
        assert!(is_hard(false, 3, 20));
        assert!(is_hard(false, 1, 4));
        assert!(!is_hard(false, 0, 0));
    }
}
