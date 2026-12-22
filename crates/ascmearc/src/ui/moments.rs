//! When a turn's happenings are seen, in seconds after the turn began. The one place that says
//! so ([`moments`]), for the pictures and the sound alike (docs/design/audio.md §5.3), so that they
//! cannot drift apart.
//!
//! A turn's **effects** (its missiles, its spells, its melee lunges) are shown in the strict order
//! they are told; only delays are put between them:
//!
//! - none begins before one told earlier, and none strikes before one told earlier has struck: one
//!   that would is held back;
//! - those of one action (up to its [`Event::ActionEnds`]) play one after another, a flask and
//!   then its burst; the next action's begin [`APART`] after the last one began (a lunge holds
//!   nobody up), and overlap it.
//!
//! What an effect causes (a flinch, a death, a wall's dust) is told after it and falls as it
//! strikes, or as a missile passes the cell; never before what was told earlier. The map it changes
//! is drawn as it was until then ([`super::held`]).
//!
//! All this with the `motion` effect on. Without it nothing flies or lunges, and the spells' still
//! flashes play one after another, whoever cast them: overlapping they would flicker.

use super::{missiles, motion, spells};
use crate::render::spells::Timeline;
use ascmearc_core::content::Content;
use ascmearc_core::{AttackKind, Event};

/// The least time between the beginnings of two actions' missiles or spells, in seconds: two
/// arrows on one way are two.
const APART: f32 = 0.05;

/// How long an effect plays, in seconds after it begins.
pub(super) struct Span {
    /// Until it strikes.
    pub strikes: f32,
    /// Until what follows it in its action may begin.
    pub over: f32,
}

/// When one of a turn's events is seen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Moment {
    /// When it begins, if it is an effect.
    pub begins: f32,
    /// When it strikes, if it is an effect; else when it falls.
    pub lands: f32,
}

/// The span of `event`, if it is an effect. Several lunges of one action are one.
fn span(content: &Content, event: &Event, motion: bool) -> Option<Span> {
    match event {
        Event::Missile { .. } => missiles::span(event, motion),
        Event::Spell { .. } => spells::span(content, event, motion),
        Event::Attacked {
            kind: AttackKind::Melee,
            ..
        } if motion => Some(Span {
            strikes: motion::LUNGE_CONTACT,
            over: 0.0,
        }),
        _ => None,
    }
}

/// When each of a turn's `events` is seen (module docs).
pub(crate) fn moments(content: &Content, events: &[Event], motion: bool) -> Vec<Moment> {
    // The last effect's beginning, its strike, and when its action's next and the next action's
    // may begin; when the last happening fell; and the last effect itself, if a missile.
    let (mut begun, mut struck, mut next, mut apart) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut fell, mut missile) = (0.0f32, None);
    let mut moments = Vec::with_capacity(events.len());
    for event in events {
        if let Some(span) = span(content, event, motion) {
            begun = begun.max(next).max(struck - span.strikes);
            fell = struck;
            struck = struck.max(begun + span.strikes);
            next = begun + span.over;
            apart = begun + span.over.min(APART);
            missile = (motion && matches!(event, Event::Missile { .. })).then_some((event, begun));
            moments.push(Moment {
                begins: begun,
                lands: struck,
            });
            continue;
        }
        let passes = match event {
            Event::ActionEnds => {
                next = if motion { apart } else { next };
                missile = None;
                None
            }
            Event::Attacked { to: at, .. } | Event::Died { at, .. } => {
                missile.and_then(|(m, from)| Some(from + missiles::reaches(m, *at)?))
            }
            _ => None,
        };
        fell = fell.max(passes.unwrap_or(struck));
        moments.push(Moment {
            begins: fell,
            lands: fell,
        });
    }
    moments
}

/// Each spell effect of the turn by its event's index, with its effect's index, when it begins,
/// and its timeline (the starts of its phases).
pub(crate) fn spells(content: &Content, events: &[Event]) -> Vec<(usize, usize, f32, Timeline)> {
    spells::schedule(content, events, true).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::CONTENT;
    use Event::ActionEnds;
    use ascmearc_core::combat::Strike;
    use ascmearc_core::content::ObjectId;
    use ascmearc_core::world::ActorId;
    use ascmearc_core::{MissileEnd, Pos, SpellShape};
    use proptest::prelude::*;

    fn attack(kind: AttackKind, target: u32, to_x: i32) -> Event {
        Event::Attacked {
            attacker: ActorId(1),
            target: ActorId(target),
            kind,
            from: Pos::new(0, 0),
            to: Pos::new(to_x, 0),
            strike: Some(Strike::Hit { critical: false }),
            with: None,
            damage: None,
            natural: None,
            caught: None,
        }
    }

    /// A shot from (0, 0) along the row that strikes at `to_x`.
    fn missile(to_x: i32) -> Event {
        Event::Missile {
            object: ObjectId(0),
            from: Some(Pos::new(0, 0)),
            path: (1..=to_x).map(|x| Pos::new(x, 0)).collect(),
            end: MissileEnd::Struck,
        }
    }

    fn died(actor: u32, to_x: i32) -> Event {
        Event::Died {
            actor: ActorId(actor),
            at: Pos::new(to_x, 0),
            of: None,
        }
    }

    /// A fireball from (0, 0) that bursts at `to_x`.
    fn fireball(to_x: i32) -> Event {
        Event::Spell {
            effect: "fireball".into(),
            origin: Pos::new(0, 0),
            shape: SpellShape::Burst {
                center: Pos::new(to_x, 0),
                radius: 1,
            },
            cells: vec![Pos::new(to_x, 0)],
            cast: None,
        }
    }

    fn seen(events: &[Event]) -> Vec<Moment> {
        moments(&CONTENT, events, true)
    }

    #[test]
    fn a_melee_blow_lands_at_the_lunges_contact() {
        let seen = seen(&[
            attack(AttackKind::Melee, 2, 1),
            attack(AttackKind::Melee, 2, 1),
            died(2, 1),
        ]);
        assert!(seen.iter().all(|m| m.lands == motion::LUNGE_CONTACT));
        assert_eq!(seen[1].begins, 0.0, "claws and bite are one lunge");
    }

    /// One archer's two shots, the first through a creature on the way, fly one after the other.
    #[test]
    fn a_shot_lands_when_its_missile_arrives() {
        let seen = seen(&[
            missile(8),
            attack(AttackKind::Ranged, 4, 4),
            died(4, 4),
            attack(AttackKind::Ranged, 2, 8),
            missile(3),
            attack(AttackKind::Thrown, 3, 3),
        ]);
        let lands: Vec<f32> = seen.iter().map(|m| m.lands).collect();
        assert!(
            lands[1] > 0.05 && lands[1] < lands[3],
            "struck in passing: {lands:?}"
        );
        assert_eq!(lands[2], lands[1], "it dies as it is struck");
        assert!(
            lands[3] > 0.2 && lands[3] < 0.3,
            "7.2 cells at 30 a second: {lands:?}"
        );
        assert!(seen[4].begins > lands[3], "{seen:?}");
        assert!(lands[5] > seen[4].begins);
    }

    /// A flask's burst follows its flight, and what the burst does falls as it strikes.
    #[test]
    fn a_flask_bursts_after_its_flight() {
        let seen = seen(&[
            missile(8),
            fireball(8),
            attack(AttackKind::Spell, 2, 8),
            died(2, 8),
        ]);
        assert!(seen[1].begins > seen[0].lands, "{seen:?}");
        assert!(seen[1].lands > seen[1].begins, "it flies first");
        assert_eq!([seen[2].lands, seen[3].lands], [seen[1].lands; 2]);
    }

    /// Another's arrow, told after a mage's fireball, is loosed while the ball flies and held back
    /// to strike no sooner; one hit by both dies at the one that killed it.
    #[test]
    fn the_next_action_overlaps_the_last_in_order() {
        let shot = [missile(3), attack(AttackKind::Ranged, 2, 3), died(2, 3)];
        let mut events = vec![fireball(8), attack(AttackKind::Spell, 2, 8), ActionEnds];
        events.extend(shot.clone());
        let after = seen(&events);
        let (ball, arrow, death) = (after[0], after[3], after[5]);
        assert!(
            arrow.begins >= APART && arrow.begins < ball.lands,
            "{after:?}"
        );
        assert!(
            arrow.lands >= ball.lands && death.lands >= ball.lands,
            "{after:?}"
        );
        // The arrow first: the ball is on its way as it strikes and kills.
        let mut events = shot.to_vec();
        events.extend([ActionEnds, fireball(8)]);
        let before = seen(&events);
        assert_eq!(before[4].begins, APART);
        assert!(before[2].lands < before[4].lands, "{before:?}");
    }

    /// Without motion a flash waits for no lunge, and two casters' flashes do not overlap.
    #[test]
    fn still_flashes_play_one_after_another() {
        let events = [
            attack(AttackKind::Melee, 2, 1),
            ActionEnds,
            fireball(8),
            ActionEnds,
            fireball(3),
        ];
        let seen = moments(&CONTENT, &events, false);
        assert_eq!(seen[2].begins, 0.0);
        assert!(seen[4].begins > Timeline::still().end(), "{seen:?}");
    }

    proptest! {
        /// Whatever a turn tells, nothing told later begins or strikes before what was told earlier.
        #[test]
        fn moments_never_fall_in_time(
            told in prop::collection::vec((0..8u8, 1..12i32), 0..24),
            motion: bool,
        ) {
            let events: Vec<Event> = (told.into_iter())
                .map(|(kind, x)| match kind {
                    0 => missile(x),
                    1 => fireball(x),
                    2 => attack(AttackKind::Melee, 2, x),
                    3 => attack(AttackKind::Ranged, 2, x),
                    4 => attack(AttackKind::Spell, 2, x),
                    5 => died(2, x),
                    _ => ActionEnds,
                })
                .collect();
            let seen = moments(&CONTENT, &events, motion);
            let effects: Vec<Moment> = (events.iter().zip(&seen))
                .filter(|(e, _)| span(&CONTENT, e, motion).is_some())
                .map(|(_, m)| *m)
                .collect();
            prop_assert!(effects.is_sorted_by_key(|m| m.begins), "{seen:?}");
            prop_assert!(effects.is_sorted_by_key(|m| m.lands), "{seen:?}");
            // A missile strikes whom it passes before it arrives, but nobody before what was
            // told before it.
            let falls = (events.iter().zip(&seen))
                .filter(|(e, _)| !matches!(e, Event::Missile { .. }))
                .map(|(_, m)| m.lands);
            prop_assert!(falls.is_sorted(), "{seen:?}");
        }
    }
}
