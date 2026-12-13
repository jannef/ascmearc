//! Concentration's hold on mana (#668): the pace and the pool by value, nothing untrained, the
//! pool's fifth, the maximum falling with the skill, and the `mana` marks: a chance a point spent.

use crate::character::CharacterSpec;
use crate::skills::Skills;
use crate::stats::{PerStat, Stats};
use crate::test_support::{CONTENT as BUILTIN, run};
use crate::world::*;

/// An elf wizard in the showcase, every score 14, trained in nothing but Concentration at
/// `value` (untrained with `None`), with a pool of `base` before Concentration, full.
fn wizard(value: Option<u16>, base: i32) -> World {
    let content = crate::test_support::builtin();
    let spec: CharacterSpec = "elf,female,wizard".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    let concentration = w
        .content()
        .skill_id("concentration")
        .expect("concentration");
    let player = w.player_mut();
    player.edit(&content).stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    player.edit(&content).skills = Skills::default();
    if let Some(value) = value {
        player
            .edit(&content)
            .skills
            .add(concentration, i32::from(value));
    }
    // Every score 14 gives the three mental modifiers +2 each.
    player.edit(&content).mana_base = base - 6;
    let max = w.state.player().max_mana();
    w.player_mut().mana = max;
    w
}

fn max(w: &World) -> i32 {
    w.state.player().max_mana()
}

fn marks(w: &World) -> u8 {
    let id = w
        .content()
        .skill_id("concentration")
        .expect("concentration");
    w.state.player().skills.get(id).map_or(0, |t| t.marks)
}

#[test]
fn untrained_or_at_zero_it_gives_nothing() {
    for value in [None, Some(0)] {
        let w = wizard(value, 20);
        assert_eq!(max(&w), 20, "{value:?}");
        assert_eq!(w.mana_rate(w.player_id()), 100, "{value:?}");
    }
}

#[test]
fn the_pace_grows_with_the_value() {
    for (value, rate) in [(20, 105), (60, 122), (100, 140), (200, 160)] {
        let w = wizard(Some(value), 20);
        assert_eq!(w.mana_rate(w.player_id()), rate, "at {value}");
    }
}

#[test]
fn the_pool_grows_a_little_and_at_most_a_fifth() {
    for (value, base, deeper) in [
        (24, 20, 20),
        (25, 20, 21),
        (100, 30, 35),
        (100, 20, 24),
        (200, 30, 36),
        (100, 4, 4),
        (100, 0, 0),
    ] {
        let w = wizard(Some(value), base);
        assert_eq!(max(&w), deeper, "{base} at {value}");
        assert_eq!(w.state.player().lasting_max_mana(&w.content), deeper);
    }
}

#[test]
fn mana_follows_the_maximum_down_when_the_skill_goes() {
    let mut w = wizard(Some(100), 30);
    assert_eq!(w.state.player().mana, 35);
    w.edit_player().skills = Skills::default();
    run(&mut w, "wait");
    assert_eq!(w.state.player().mana, 30);
}

#[test]
fn spending_mana_earns_marks_only_when_trained() {
    let mut w = wizard(Some(10), 400);
    run(&mut w, "drain:10*40");
    let big = marks(&w);
    assert!(
        (6..=30).contains(&big),
        "{big} marks from 400 points at 4 %"
    );

    let mut w = wizard(Some(10), 400);
    run(&mut w, "drain:1*40");
    let small = marks(&w);
    assert!(small < big, "{small} marks from 40 points, {big} from 400");

    let mut w = wizard(None, 400);
    run(&mut w, "drain:10*40");
    assert_eq!(marks(&w), 0);
}

/// The training-stream draws the player's spend of what costs `base` makes beyond an untrained
/// wizard's (the Willpower mark's), and the cost paid.
fn concentration_draws(base: i32) -> (u32, i32) {
    let mut trained = wizard(Some(10), 40);
    let mut untrained = wizard(None, 40);
    let cost = trained.state.player().mana_cost(&trained.content, base);
    for w in [&mut trained, &mut untrained] {
        let player = w.player_id();
        assert!(w.spend_mana(player, base));
    }
    let mut stream = untrained.state.training.clone();
    let mut draws = 0;
    while stream != trained.state.training {
        assert!(draws < 1000, "the streams never meet");
        stream.next_u32();
        draws += 1;
    }
    (draws, cost)
}

#[test]
fn every_point_spent_is_its_own_draw() {
    for base in [1, 5, 12, 30] {
        let (draws, cost) = concentration_draws(base);
        assert_eq!(
            draws,
            u32::try_from(cost).expect("a cost"),
            "spending {base}"
        );
    }
}

#[test]
fn a_spend_of_nothing_marks_nothing() {
    let mut w = wizard(Some(10), 40);
    let before = w.state.training.clone();
    let player = w.player_id();
    assert!(w.spend_mana(player, 0));
    assert_eq!(w.state.training, before);
    assert_eq!(marks(&w), 0);
}

#[test]
fn another_actors_spend_trains_nothing() {
    let mut w = wizard(Some(10), 40);
    let player = w.player_id();
    let other = *(w.state.actors.keys())
        .find(|&&id| id != player)
        .expect("a creature in the showcase");
    w.state.actors.get_mut(&other).expect("the creature").mana = 50;
    let before = w.state.training.clone();
    assert!(w.spend_mana(other, 20));
    assert_eq!(w.state.actors[&other].mana, 30);
    assert_eq!(w.state.training, before);
    assert_eq!(marks(&w), 0);
}

#[test]
fn faster_mana_comes_back_sooner() {
    // Concentration's percent is added to the pace (`World::mana_rate`).
    let slow = wizard(None, 30);
    let fast = wizard(Some(100), 30);
    let pace = |w: &World| w.mana_rate(w.state.player);
    let more = fast
        .state
        .player()
        .mind(&fast.content, crate::skills::Effect::ManaRegen);
    assert!(more > 0);
    assert_eq!(pace(&slow), 100);
    assert_eq!(i64::from(pace(&fast)), 100 + i64::from(more));
}

#[test]
fn a_level_fills_what_it_deepens_too() {
    let mut w = wizard(Some(100), 20);
    assert_eq!((w.state.player().mana, max(&w)), (24, 24));
    let content = w.content.clone();
    w.player_mut().grow_mana_base(&content, 10);
    // A pool of 30, deepened by Concentration's 5: eleven more, all filled.
    assert_eq!((w.state.player().mana, max(&w)), (35, 35));
}
