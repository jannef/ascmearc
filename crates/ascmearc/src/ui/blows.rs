//! When a turn's blows land on screen: the moment an effect that answers a blow (a flinch, a
//! death's morph) starts, on the same visual timeline as the motion that delivers it.
//!
//! A melee blow lands when the attacker's lunge, which begins as the turn is shown, reaches
//! furthest out ([`motion::LUNGE_CONTACT`]), a shot or a throw when its missile reaches the
//! target's cell (`missiles::reaches`), a spell's blow when its effect strikes there
//! (`spells::strikes`). Anything else (bleeding, a touch that shows no effect) lands at once.
//! Times are seconds after the turn began, for effects that run with the `motion` effect on.

use super::{missiles, motion, spells};
use ascmearc_core::content::Content;
use ascmearc_core::{AttackKind, Event};

/// When the blow `events[i]` lands, in seconds after the turn began (module docs).
pub(super) fn lands(content: &Content, events: &[Event], i: usize) -> f32 {
    match events[i] {
        Event::Attacked {
            kind: AttackKind::Melee,
            ..
        } => motion::LUNGE_CONTACT,
        Event::Attacked {
            kind: AttackKind::Ranged | AttackKind::Thrown,
            to,
            ..
        } => missiles::reaches(content, events, i, to).unwrap_or(0.0),
        Event::Attacked {
            kind: AttackKind::Spell,
            to,
            ..
        } => spells::strikes(content, events, i, to).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// The blow that killed: the last blow that landed on the creature of the death `events[i]`
/// (an `Event::Died`) before it, if one did (not for a trap's spell or bleeding).
pub(super) fn killing_blow(events: &[Event], i: usize) -> Option<usize> {
    let Event::Died { actor, .. } = events[i] else {
        return None;
    };
    events[..i].iter().rposition(|e| {
        matches!(*e, Event::Attacked { target, strike: Some(s), .. } if target == actor && s.is_hit())
    })
}

/// When the death `events[i]` (an `Event::Died`) is struck, in seconds after the turn began:
/// when its [`killing_blow`] lands, else when a spell (a trap's) strikes where it died, or at
/// once if neither did.
pub(super) fn death_lands(content: &Content, events: &[Event], i: usize) -> f32 {
    match (killing_blow(events, i), &events[i]) {
        (Some(b), _) => lands(content, events, b),
        (None, Event::Died { at, .. }) => spells::strikes(content, events, i, *at).unwrap_or(0.0),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::CONTENT;
    use ascmearc_core::combat::Strike;
    use ascmearc_core::content::ObjectId;
    use ascmearc_core::world::ActorId;
    use ascmearc_core::{MissileEnd, Pos, SpellShape};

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

    #[test]
    fn a_melee_blow_lands_at_the_lunges_contact() {
        let events = [attack(AttackKind::Melee, 2, 1), died(2, 1)];
        assert_eq!(lands(&CONTENT, &events, 0), motion::LUNGE_CONTACT);
        assert_eq!(death_lands(&CONTENT, &events, 1), motion::LUNGE_CONTACT);
    }

    #[test]
    fn a_shot_lands_when_its_missile_arrives() {
        // A shot over eight cells that kills, then a throw over three, which flies after it.
        let events = [
            missile(8),
            attack(AttackKind::Ranged, 2, 8),
            died(2, 8),
            missile(3),
            attack(AttackKind::Thrown, 3, 3),
        ];
        let first = lands(&CONTENT, &events, 1);
        assert!(
            first > 0.2 && first < 0.3,
            "7.2 cells at 30 a second: {first}"
        );
        assert_eq!(death_lands(&CONTENT, &events, 2), first);
        let second = lands(&CONTENT, &events, 4);
        assert!(
            second > first + 0.1,
            "after the first, a gap, and its own flight"
        );
        // A creature passed on the way (a piercing shot) is struck before the end.
        let pierced = [missile(8), attack(AttackKind::Ranged, 4, 4)];
        let at_four = lands(&CONTENT, &pierced, 1);
        assert!(
            at_four > 0.05 && at_four < first,
            "{at_four} before {first}"
        );
    }

    /// A spell's blow lands as its effect strikes the cell, and so falls a death it caused, by
    /// a blow or without one (a trap's).
    #[test]
    fn a_spells_blow_lands_as_its_effect_strikes() {
        let fireball = Event::Spell {
            effect: "fireball".into(),
            origin: Pos::new(0, 0),
            shape: SpellShape::Burst {
                center: Pos::new(8, 0),
                radius: 1,
            },
            cells: (7..=9).map(|x| Pos::new(x, 0)).collect(),
            cast: None,
        };
        let events = [
            fireball,
            attack(AttackKind::Spell, 2, 8),
            died(2, 8),
            died(3, 9),
            // Where it never reached.
            attack(AttackKind::Spell, 4, 3),
        ];
        let (_, _, _, timeline) = crate::ui::moments::spells(&CONTENT, &events)[0];
        assert!(timeline.impact_start() > 0.0, "it flies first");
        assert_eq!(lands(&CONTENT, &events, 1), timeline.impact_start());
        assert_eq!(death_lands(&CONTENT, &events, 2), timeline.impact_start());
        assert_eq!(death_lands(&CONTENT, &events, 3), timeline.impact_start());
        assert_eq!(lands(&CONTENT, &events, 4), 0.0);
    }

    #[test]
    fn other_blows_and_deaths_without_one_land_at_once() {
        let events = [
            attack(AttackKind::Spell, 2, 3),
            died(5, 1),
            // A shot whose missile was not seen.
            attack(AttackKind::Ranged, 6, 3),
        ];
        assert_eq!(lands(&CONTENT, &events, 0), 0.0);
        assert_eq!(death_lands(&CONTENT, &events, 1), 0.0);
        assert_eq!(lands(&CONTENT, &events, 2), 0.0);
    }
}
