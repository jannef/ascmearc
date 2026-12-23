//! Shots by distance (`World::flight_profile`, `data/ranged.toml`; the bands themselves:
//! `crate::content::ranged`): the to-hit a shot attacks each creature on its line with, by its own
//! distance, throws left as they are; that the player's shots and a creature's roll with it; and
//! Parry against a shot from beside its target.

use super::shoot::Flight;
use super::weapon_ability_tests::{give, world};
use crate::action::AttackKind;
use crate::combat::{Category, Profile, Strike, roll_natural};
use crate::test_support::{actor_at, blow_label, rig, rig_trial, weapon_values as values};
use crate::world::*;

/// A distance within 50 % of the short range all these use.
const CLEAN: i32 = 3;
const RANGE: i32 = 10;

/// A corridor with the player at x = 1 and `other` (a glyph of the yard) `cells` east of them.
fn corridor(other: char, cells: i32) -> World {
    let gap = ".".repeat(cells as usize - 1);
    world(&format!(
        "##################\n#@{gap}{other}....\n##################\n"
    ))
}

/// A flight of `kind`, one arrow attacking with `to_hit`, reaching [`RANGE`] cells.
fn flight(w: &World, kind: AttackKind, to_hit: i32) -> Flight {
    let arrow = w.content().object_id("arrow").expect("arrows");
    let trap = w.content().trap_id("arrow").expect("the arrow trap");
    let crate::content::TrapEffect::Shot { attack, .. } = &w.content().trap(trap).effect else {
        panic!("the arrow trap shoots");
    };
    let mut profile = Profile::bare(attack);
    profile.to_hit = to_hit;
    Flight {
        kind,
        with: arrow,
        flies: arrow,
        profile,
        range: RANGE,
        lands: None,
        breaks: 0,
    }
}

/// The first strike of `shot`, loosed by `shooter` at cell `target`, and who it struck.
fn strike(
    w: &mut World,
    (shooter, target): (ActorId, Pos),
    shot: Flight,
) -> Option<(ActorId, Strike)> {
    let mut events = Vec::new();
    w.fly(shooter, target, shot, &mut events);
    events.iter().find_map(|e| match *e {
        Event::Attacked { target, strike, .. } => Some((target, strike?)),
        _ => None,
    })
}

#[test]
fn a_shot_attacks_each_cell_by_its_distance_and_a_throw_alike() {
    let w = corridor('p', 1);
    let (rules, from) = (w.content().ranged(), w.player_pos());
    let far = rules.bands.last().expect("a band").to_hit;
    assert!(rules.adjacent != 0 && far != 0);
    // The last: beyond both bands of a range of 1, the neighbour takes the adjacent penalty.
    for (range, cells, penalty) in [
        (RANGE, 1, rules.adjacent),
        (RANGE, CLEAN, 0),
        (RANGE, RANGE, far),
        (1, 1, rules.adjacent),
    ] {
        let cell = Pos::new(from.x + cells, from.y);
        for (kind, more) in [(AttackKind::Ranged, penalty), (AttackKind::Thrown, 0)] {
            let mut flight = flight(&w, kind, 7);
            flight.range = range;
            let to_hit = w.flight_profile(&flight, from, cell).to_hit;
            assert_eq!(to_hit, 7 + more, "{kind:?} at {cells} of {range}");
        }
    }
}

/// The least natural roll with which a shot by `shooter` at cell `target` hits `struck`.
fn needs(w: &World, (shooter, target): (ActorId, Pos), struck: ActorId) -> i32 {
    let label = blow_label(w, shooter, struck);
    let hits = |natural: &i32| {
        let mut w = w.clone();
        rig(&mut w, &label, |r| roll_natural(r) == *natural);
        let shot = flight(&w, AttackKind::Ranged, 0);
        let (who, strike) = strike(&mut w, (shooter, target), shot).expect("a shot");
        assert_eq!(who, struck);
        strike.is_hit()
    };
    (3..=21).find(hits).expect("a roll that hits")
}

#[test]
fn the_players_shots_and_a_creatures_roll_with_their_distance() {
    // One more on the roll for each point of the penalty.
    for shooter in ['p', 'a'] {
        let at = |cells: i32| {
            let w = corridor(shooter, cells);
            let (player, other) = (w.player_id(), actor_at(&w, 1 + cells, 1));
            match shooter {
                'p' => needs(&w, (player, Pos::new(1 + cells, 1)), other),
                _ => needs(&w, (other, w.player_pos()), player),
            }
        };
        let w = corridor(shooter, 1);
        let far = w.content().ranged().bands.last().expect("a band").to_hit;
        assert_eq!(at(RANGE), at(CLEAN) - far, "{shooter}");
    }
}

#[test]
fn a_shot_strikes_a_bystander_on_its_line_as_at_their_own_distance() {
    let w = world("##################\n#@p......p.......\n##################\n");
    let shot = (w.player_id(), Pos::new(9, 1));
    let bystander = needs(&w, shot, actor_at(&w, 2, 1));
    let clean = corridor('p', CLEAN);
    let post = actor_at(&clean, 1 + CLEAN, 1);
    let alone = needs(&clean, (clean.player_id(), Pos::new(1 + CLEAN, 1)), post);
    assert_eq!(bystander, alone - w.content().ranged().adjacent);
}

/// The player with the test foil, Duelist at `duelist`, an archer `cells` east of them.
fn fencer(cells: i32, duelist: u16) -> World {
    let mut w = corridor('a', cells);
    let player = w.player_id();
    give(&mut w, player, "wa_foil");
    values(&mut w, player, &[("long_blades", 10), ("duelist", duelist)]);
    w
}

#[test]
fn a_blade_parries_a_shot_from_beside_and_with_measure_every_missile() {
    for (duelist, close, parries) in [
        (90, true, true),
        (90, false, false),
        (100, true, true),
        (100, false, true),
    ] {
        let w = fencer(1, duelist);
        let struck = w.target_shot(w.player_id(), true, close);
        let parry = struck.defence.bonus(Category::Parry) > 0;
        assert_eq!(parry, parries, "Duelist {duelist}, close: {close}");
    }
}

#[test]
fn a_shot_from_beside_is_parried_a_throw_or_one_from_afar_is_not() {
    let parried = Some(Strike::Missed {
        by: Some(Category::Parry),
    });
    let act = |kind| {
        move |w: &mut World| {
            let player = w.player_id();
            let archer =
                (w.state.actors.keys().copied().find(|&id| id != player)).expect("an archer");
            let (at, shot) = (w.player_pos(), flight(w, kind, 0));
            strike(w, (archer, at), shot).map(|(_, strike)| strike)
        }
    };
    let mut beside = fencer(1, 90);
    rig_trial(&mut beside, act(AttackKind::Ranged), |_, s| s == parried);
    let mut afar = fencer(CLEAN, 90);
    afar.reseed(beside.state.seed);
    assert_eq!(act(AttackKind::Ranged)(&mut beside.clone()), parried);
    assert_ne!(act(AttackKind::Thrown)(&mut beside), parried);
    assert_ne!(act(AttackKind::Ranged)(&mut afar), parried);
}
