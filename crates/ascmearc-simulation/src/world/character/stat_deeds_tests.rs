//! Deeds that cost stat marks, and the drop (the design's §7): each deed takes
//! its marks at its hook, a pile within reach of a drop is warned of in words first, a check
//! drops the stat with its odds and pays the drop's price back, never past zero, never below the
//! floors, and never lowers the potential; noise cancels, and a round trip costs more than it
//! gives.

use super::stat_training_tests::{checked, rig_check};
use crate::character::CharacterSpec;
use crate::content::{StatDeed, TrapId};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    CONTENT as BUILTIN, draws, rig, rigged_stream, run, said, scene, spoken,
};
use crate::world::*;
use std::sync::LazyLock;

/// The built-in content with every training and deed chance at 100, so marks come without a
/// draw.
static SURE: LazyLock<Arc<Content>> = LazyLock::new(|| scene("").sure_stat_marks().content());

fn world_with(content: Arc<Content>) -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    World::with_character(content, "showcase", Some(7), Some(&spec)).expect("world")
}

fn marks(world: &World, stat: Stat) -> i32 {
    world.state.player().rare().stat_marks[stat]
}

/// Every score 10, every potential `potential`; the piles empty.
fn set_stats(world: &mut World, potential: u8) {
    let content = world.content.clone();
    let p = world.player_mut();
    p.edit(&content).stats = Stats::new(PerStat::splat(10), PerStat::splat(potential));
    p.rare_mut().stat_marks = PerStat::splat(0);
}

fn set_nutrition(w: &mut World, n: i32) {
    w.edit_player().rare().satiation = Some(crate::hunger::Satiation::new(n));
}

/// The player's faint chance a turn while Fainting (`data/hunger.toml`).
fn faint_chance(w: &World) -> u32 {
    u32::from(w.content().hunger().faint.chance)
}

/// Fainting, the next faint's draw rigged to come (or not), and the training stream's next
/// 20 % draw, a faint's Willpower mark, rigged to come (or not).
fn fainting(faints: bool, marks: bool) -> World {
    let mut w = world_with(BUILTIN.clone());
    set_stats(&mut w, 18);
    set_nutrition(&mut w, 100);
    let chance = faint_chance(&w);
    rig(&mut w, "hunger/faint/player", |r| {
        r.chance(chance) == faints
    });
    w.state.training = rigged_stream("training", |r| r.chance(20) == marks);
    w
}

/// Strength at 14 (its potential 16) with `pile` marks.
fn strength_at_fourteen(pile: i32) -> World {
    let mut w = world_with(BUILTIN.clone());
    let content = w.content.clone();
    let p = w.player_mut();
    p.edit(&content).stats = Stats::new(PerStat::splat(14), PerStat::splat(16));
    p.rare_mut().stat_marks = PerStat::splat(0);
    p.rare_mut().stat_marks[Stat::Strength] = pile;
    w
}

/// The daily check, made now as if 06:00 had come.
fn dawn(w: &mut World) {
    w.daily_stat_check();
}

#[test]
fn a_hungry_dawn_takes_strength_and_toughness_before_the_draws() {
    let mut w = world_with(BUILTIN.clone());
    set_stats(&mut w, 18);
    set_nutrition(&mut w, 300);
    let training = w.state.training.clone();
    dawn(&mut w);
    assert_eq!(marks(&w, Stat::Strength), -15);
    assert_eq!(marks(&w, Stat::Toughness), -15);
    assert_eq!(marks(&w, Stat::Dexterity), 0);
    // Marks taken at once draw nothing: the check's six draws only.
    let mut six = training;
    for _ in 0..6 {
        six.below(crate::content::ODDS_SCALE);
    }
    assert_eq!(w.state.training, six);
    // Fed, the dawn takes nothing.
    set_stats(&mut w, 18);
    set_nutrition(&mut w, 2000);
    dawn(&mut w);
    assert_eq!(marks(&w, Stat::Strength), 0);
}

#[test]
fn starving_hit_points_cost_toughness_marks() {
    let mut w = world_with(SURE.clone());
    set_stats(&mut w, 18);
    set_nutrition(&mut w, -10);
    let player = w.state.player;
    let (lost, before) = w.digest(player, 1800);
    assert_eq!(before, Some(crate::hunger::Hunger::Starving));
    assert_eq!(lost, 3);
    assert_eq!(marks(&w, Stat::Toughness), -3, "a mark a hit point, sure");
    // At the data's 50 % it draws once a hit point, from the training stream.
    let mut w = world_with(BUILTIN.clone());
    set_stats(&mut w, 18);
    set_nutrition(&mut w, -10);
    let (rng, training) = (draws(&w), w.state.training.clone());
    let (lost, _) = w.digest(player, 6000);
    assert_eq!(lost, 10);
    assert!((-10..=0).contains(&marks(&w, Stat::Toughness)));
    assert_eq!(draws(&w), rng, "never the gameplay stream");
    let mut drawn = training;
    for _ in 0..10 {
        drawn.chance(50);
    }
    assert_eq!(w.state.training, drawn);
}

#[test]
fn a_faint_whose_draw_wins_costs_a_willpower_mark() {
    let mut w = fainting(true, true);
    assert!(w.faint() > 0, "fainted");
    assert_eq!(marks(&w, Stat::Willpower), -1);
}

#[test]
fn a_faint_whose_draw_loses_costs_nothing() {
    let mut w = fainting(true, false);
    assert!(w.faint() > 0, "fainted");
    assert_eq!(marks(&w, Stat::Willpower), 0);
}

#[test]
fn no_faint_draws_no_mark() {
    let mut w = fainting(false, true);
    let training = w.state.training.clone();
    assert_eq!(w.faint(), 0, "no faint");
    assert_eq!(w.state.training, training);
    assert_eq!(marks(&w, Stat::Willpower), 0);
}

#[test]
fn acting_overloaded_costs_dexterity_marks_but_waiting_searching_and_dropping_do_not() {
    let mut w = world_with(SURE.clone());
    let content = w.content.clone();
    set_stats(&mut w, 18);
    let boulder = w.content().object_id("boulder").expect("boulder");
    let p = w.player_mut();
    p.edit(&content)
        .inventory
        .set_stacks(vec![Stack::new(boulder, 10)], &content);
    p.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    let load = w.load_of(w.state.player);
    assert_eq!(load.burden(), Burden::Overloaded);
    run(&mut w, "wait*3 search search:3");
    assert_eq!(
        marks(&w, Stat::Dexterity),
        0,
        "waiting is searching (#1326)"
    );
    // Picking things up takes a turn each.
    let content = w.content().clone();
    let pile = ["dagger", "ration"]
        .map(|id| Stack::new(content.object_id(id).expect(id), 1))
        .to_vec();
    let here = w.player_pos();
    w.state.current_mut().set_pile(here, pile);
    let turn = w.state.turn;
    run(&mut w, "pickup:a pickup:a");
    assert!(w.state.turn > turn, "the pickups took time: {:?}", said(&w));
    assert_eq!(marks(&w, Stat::Dexterity), -2);
    // A step refused takes no time and costs nothing.
    run(&mut w, "move:N move:S move:E move:W");
    assert_eq!(marks(&w, Stat::Dexterity), -2);
    run(&mut w, "drop");
    assert_eq!(marks(&w, Stat::Dexterity), -2, "dropping the load is free");
}

#[test]
fn springing_a_known_trap_costs_intelligence_marks_and_a_hidden_one_nothing() {
    let alarm: TrapId = BUILTIN.trap_id("alarm").expect("an alarm trap");
    for known in [false, true] {
        let mut w = world_with(BUILTIN.clone());
        set_stats(&mut w, 18);
        let (player, here) = (w.state.player, w.player_pos());
        let at = here;
        let trap = crate::content::Trap {
            kind: alarm,
            known,
            charges: None,
            dir: None,
            rigged: false,
        };
        w.state.current_mut().traps.insert(at, trap);
        w.step_onto_trap(at, player, &mut Vec::new());
        let want = if known { -20 } else { 0 };
        assert_eq!(marks(&w, Stat::Intelligence), want, "known {known}");
    }
}

#[test]
fn a_deed_that_brings_a_drop_within_reach_warns_once_in_words() {
    let mut w = world_with(BUILTIN.clone());
    set_stats(&mut w, 18);
    // At 10 a drop pays back 55: in play from -14 (a quarter of it).
    let rules = w.content().stat_training().clone();
    assert_eq!(rules.drop_price(10), 55);
    w.stat_deed(StatDeed::Caught);
    let warned = |w: &World| {
        let line = "You feel small and unregarded.";
        said(w).iter().filter(|m| *m == line).count()
    };
    assert_eq!(marks(&w, Stat::Presence), -20);
    assert_eq!(warned(&w), 1);
    w.stat_deed(StatDeed::Caught);
    assert_eq!(marks(&w, Stat::Presence), -40);
    assert_eq!(warned(&w), 1, "once per crossing");
    // Out of reach again, and back: warned again.
    w.player_mut().rare_mut().stat_marks[Stat::Presence] = -5;
    w.say(crate::lang::literal("Between."));
    w.stat_deed(StatDeed::Caught);
    assert_eq!(warned(&w), 2);
    // A positive pile taken down but not within reach says nothing.
    w.player_mut().rare_mut().stat_marks[Stat::Intelligence] = 30;
    w.stat_deed(StatDeed::KnewBetter);
    assert_eq!(marks(&w, Stat::Intelligence), 10);
    assert!(!said(&w).iter().any(|m| m == "Your mind feels dull."));
}

#[test]
fn a_hungry_dawn_warns_before_its_own_check_drops_the_stat() {
    // At 14 a drop pays back 75: in play from -19 (a quarter of it). A Weak dawn takes 15 marks
    // before its draws: from -10 to -25, within reach, and the check that follows may drop it.
    let mut w = strength_at_fourteen(-10);
    set_nutrition(&mut w, 300);
    let rules = w.content().stat_training().clone();
    assert_eq!(rules.drop_price(14), 75);
    let odds = rules.odds(25, 75);
    w.state.training = checked("training", Stat::Strength, odds, true);
    dawn(&mut w);
    assert_eq!(w.state.player().stats.score(Stat::Strength), 13);
    let log = said(&w);
    let warned = log
        .iter()
        .position(|m| m == "You feel your strength wasting.");
    let fell = log.iter().position(|m| m == "You feel weaker.");
    assert!(warned.is_some() && warned < fell, "{log:?}");
}

#[test]
fn a_drop_lowers_the_score_leaves_the_potential_and_pays_its_price_back() {
    let mut w = strength_at_fourteen(-100);
    rig_check(&mut w, Stat::Strength, true);
    w.check_stats();
    let p = w.state.player();
    assert_eq!(p.stats.score(Stat::Strength), 13);
    assert_eq!(p.stats.potential(Stat::Strength), 16, "the potential stays");
    let price = w.content().stat_training().drop_price(14);
    assert_eq!(marks(&w, Stat::Strength), -100 + price as i32);
}

#[test]
fn a_pile_that_does_not_drop_keeps_its_marks() {
    let mut w = strength_at_fourteen(-30);
    rig_check(&mut w, Stat::Strength, false);
    w.check_stats();
    assert_eq!(w.state.player().stats.score(Stat::Strength), 14);
    assert_eq!(marks(&w, Stat::Strength), -30);
}

#[test]
fn each_stats_drop_is_told_in_its_own_words() {
    for (stat, line) in Stat::ALL.into_iter().zip([
        "You feel weaker.",
        "You feel clumsier.",
        "You feel frailer.",
        "You feel duller.",
        "Your resolve wavers.",
        "You feel less sure of yourself.",
    ]) {
        let mut w = strength_at_fourteen(0);
        w.player_mut().rare_mut().stat_marks[stat] = -100;
        rig_check(&mut w, stat, true);
        w.check_stats();
        assert_eq!(w.state.player().stats.score(stat), 13, "{stat:?}");
        assert_eq!(spoken(&w, &w.action.news), [line]);
    }
}

#[test]
fn each_stats_warning_is_told_in_its_own_words() {
    // One deed that takes every stat within reach of a drop.
    let deeds: String = (Stat::ALL.iter())
        .map(|s| {
            format!(
                "\n[[training.deed]]\nstat = \"{}\"\non = \"caught\"\nmarks = 20\n",
                s.id()
            )
        })
        .collect();
    let content = scene("").rewrite("stats", |text| {
        let head = text.split("\n[[training.deed]]").next().expect("a head");
        format!("{head}{deeds}")
    });
    let mut w = world_with(content.content());
    set_stats(&mut w, 18);
    let before = said(&w).len();
    w.stat_deed(StatDeed::Caught);
    assert_eq!(
        said(&w)[before..],
        [
            "You feel your strength wasting.",
            "Your hands feel less sure.",
            "You feel your health failing.",
            "Your mind feels dull.",
            "Your will feels brittle.",
            "You feel small and unregarded.",
        ]
    );
}

/// Every score `score`, and `stat` with a pile so deep that its check is all but sure to drop
/// it, checked.
fn dropped(score: u8, stat: Stat, damaged: i32) -> World {
    let mut w = world_with(BUILTIN.clone());
    let content = w.content.clone();
    let p = w.player_mut();
    p.edit(&content).stats = Stats::new(PerStat::splat(score), PerStat::splat(30));
    p.edit(&content).rare().damage.take(stat, damaged, score);
    p.rare_mut().stat_marks = PerStat::splat(0);
    p.rare_mut().stat_marks[stat] = -10_000;
    p.hp = p.max_hp();
    rig_check(&mut w, stat, true);
    w.check_stats();
    w
}

#[test]
fn a_score_at_the_floor_never_drops_and_keeps_its_pile() {
    let w = dropped(3, Stat::Dexterity, 0);
    assert_eq!(w.state.player().stats.score(Stat::Dexterity), 3);
    assert_eq!(marks(&w, Stat::Dexterity), -10_000);
    let above = dropped(4, Stat::Dexterity, 0);
    assert_eq!(above.state.player().stats.score(Stat::Dexterity), 3);
}

#[test]
fn a_score_never_drops_under_the_damage_it_carries() {
    let strength = |damaged| {
        let w = dropped(6, Stat::Strength, damaged);
        w.state.player().stats.score(Stat::Strength)
    };
    assert_eq!((strength(4), strength(5)), (5, 6));
}

#[test]
fn a_toughness_drop_cuts_the_hit_points_to_the_new_maximum() {
    let full = dropped(30, Stat::Strength, 0).state.player().hp;
    let w = dropped(30, Stat::Toughness, 0);
    let p = w.state.player();
    assert_eq!(p.stats.score(Stat::Toughness), 29);
    assert!(p.hp < full, "{} of {full}", p.hp);
    assert_eq!(p.hp, p.max_hp());
}

#[test]
fn a_round_trip_costs_more_than_it_gives() {
    let rules = BUILTIN.stat_training();
    // Losing a point costs fewer marks of deeds than winning it back of use (the potential
    // stays, `a_drop_lowers_the_score_and_leaves_the_potential`).
    for score in 4..=18 {
        assert!(
            rules.drop_price(score) < rules.price(score - 1, score),
            "at {score}"
        );
    }
}
