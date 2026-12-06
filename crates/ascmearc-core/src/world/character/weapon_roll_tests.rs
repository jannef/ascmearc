//! Weapon skills and styles grow by rolls (skill scale slice 3, #2840,
//! docs/design/skill-scale.md §5, §7): a first mark makes a skill appear at value 1, marks
//! reaching the skill's `auto_at` roll by themselves, a level's roll may be spent on one
//! (`advance:long_blades`), and the roll is the regular skills' (the ladder read in percent of
//! `auto_at`, a step up for `known_for`, +1 for a class's or race's weapon, `gain`'s divisor).

use crate::character::CharacterSpec;
use crate::content::{Factor, WeaponSkillId};
use crate::skills::Trained;
use crate::test_support::{CONTENT as BUILTIN, draws, last, run};
use crate::world::*;

fn world(character: &str) -> World {
    let spec: CharacterSpec = character.parse().expect("a character");
    World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world")
}

fn weapon(w: &World, name: &str) -> WeaponSkillId {
    w.content().weapon_skills().id(name).expect(name)
}

fn held(w: &World, name: &str) -> Trained {
    w.state.player().weapon_skills.get(weapon(w, name))
}

/// Sets the player's value and marks in weapon skill `name`.
fn set(w: &mut World, name: &str, value: u16, marks: u32) {
    let id = weapon(w, name);
    w.player_mut()
        .weapon_skills
        .set(id, Trained { value, marks });
}

/// Grants the XP that takes the player to `level`.
fn reach(w: &mut World, level: u8) {
    let spec = w.state.character.as_ref().map(|c| &c.spec);
    let factor = Factor::of(w.content(), spec);
    let need = w.content().experience().threshold_for(level, factor);
    let more = need - w.player_xp();
    run(w, &format!("xp:{more}"));
    assert_eq!(w.player_level(), level, "reached level {level}");
}

/// A weapon skill the player does not hold does not exist for them; its first mark adds it at
/// value 1, with that mark, and from then on it is held (listed).
#[test]
fn a_first_dagger_mark_adds_daggers_at_value_1() {
    let mut w = world("human,male,warrior");
    let daggers = weapon(&w, "daggers");
    assert_eq!(held(&w, "daggers"), Trained::default());
    assert!(!w.state.player().weapon_skills.holds(daggers), "not held");
    w.mark_weapon(daggers, 1);
    assert_eq!(held(&w, "daggers"), Trained { value: 1, marks: 1 });
    assert!(w.state.player().weapon_skills.holds(daggers), "held");
    // Value 1 gives nothing: every benefit curve reads 0 below its first point above 0.
    let table = w.content().weapon_skills();
    assert_eq!(table.benefit(daggers, 1), table.benefit(daggers, 0));
}

/// `advance:` takes a weapon skill's id: one of the level's rolls, spent on it.
#[test]
fn advance_long_blades_spends_a_level_roll() {
    let mut w = world("human,male,warrior");
    reach(&mut w, 2);
    let rolls = w.due().expect("rolls due").rolls;
    let before = held(&w, "long_blades");
    run(&mut w, "advance:long_blades");
    let after = held(&w, "long_blades");
    assert!(after.value > before.value, "{before:?} → {after:?}");
    assert_eq!(last(&w), "You feel more skilled with long blades.");
    assert_eq!(w.due().map_or(0, |d| d.rolls), rolls - 1, "one roll spent");
    // One not held is refused, and nothing is spent.
    run(&mut w, "advance:daggers");
    assert_eq!(held(&w, "daggers"), Trained::default());
    assert_eq!(w.due().map_or(0, |d| d.rolls), rolls - 1);
}

/// A weapon skill whose marks reach its `auto_at` (a curve over its value) rolls by itself, at
/// once, the regular automatic roll: half the marks spent, the gameplay stream untouched, the
/// level's rolls left alone.
#[test]
fn long_blades_rolls_by_itself_at_auto_at() {
    let mut w = world("human,male,warrior");
    let long = weapon(&w, "long_blades");
    let auto_at = w.content().weapon_skills().auto_at(long, 30);
    // The melee curve's point at 30, three times the marks rank 3 once asked (#2828).
    assert_eq!(auto_at, 1500);
    set(&mut w, "long_blades", 30, auto_at - 2);
    let gameplay = draws(&w);
    w.mark_weapon(long, 1);
    assert_eq!(
        held(&w, "long_blades"),
        Trained {
            value: 30,
            marks: auto_at - 1
        },
        "below it, nothing"
    );
    w.mark_weapon(long, 1);
    let after = held(&w, "long_blades");
    assert!(after.value > 30, "rolled: {after:?}");
    assert_eq!(after.marks, auto_at / 2, "the roll spent half");
    assert_eq!(draws(&w), gameplay, "the gameplay stream is untouched");
    assert!(w.due().is_none(), "no level's rolls touched");
}

/// The roll on a weapon skill is the regular one: the ladder's step read in percent of the
/// skill's `auto_at`, +1 for a weapon the class starts in.
#[test]
fn a_weapon_roll_reads_the_ladder_in_percent_of_auto_at() {
    let w = world("human,male,warrior");
    let long = weapon(&w, "long_blades");
    let content = w.content();
    let auto_at = content.weapon_skills().auto_at(long, 55);
    let character = w.state.character.as_ref();
    let roll = |marks| {
        skill_roll(
            content,
            character,
            (&[], &[], None),
            SkillRef::Weapon(long),
            Trained { value: 55, marks },
        )
    };
    // The ladder's 50 (`3d3`) is half of `auto_at`.
    let half = roll(auto_at / 2);
    assert_eq!(half.practice.to_string(), "3d3");
    assert_eq!(roll(auto_at / 2 - 1).practice.to_string(), "2d4");
    // The warrior starts in long blades: +1. Value 55 is past `gain`'s 50: divided by 2.
    assert_eq!(half.bonus, Some(RollBonus::Class));
    assert_eq!(half.divisor, 2);
}

/// The player sees a held weapon skill's value and its meter (#2841): its marks' step on the
/// ladder read in percent of its `auto_at`, in quarters, as a regular skill's (`own_skills`).
/// Half of `auto_at` is the ladder's 50, two quarters.
#[test]
fn the_player_sees_a_weapon_skills_meter_in_percent_of_auto_at() {
    let mut w = world("human,male,warrior");
    let daggers = weapon(&w, "daggers");
    let auto_at = w.content().weapon_skills().auto_at(daggers, 20);
    set(&mut w, "daggers", 20, auto_at / 2);
    let own = w.perception().own_weapon_skills_held();
    let row = own.iter().find(|s| s.skill == daggers).expect("held");
    assert_eq!((row.value, row.progress), (20, 2));
}

/// The skills the player does not hold are not among those they see.
#[test]
fn the_player_sees_only_the_weapon_skills_held() {
    let w = world("human,male,warrior");
    let skills = &w.state.player().weapon_skills;
    let seen: Vec<WeaponSkillId> = (w.perception().own_weapon_skills_held().iter())
        .map(|s| s.skill)
        .collect();
    let held: Vec<WeaponSkillId> = (w.content().weapon_skills().ids())
        .map(|(id, _)| id)
        .filter(|&id| skills.holds(id))
        .collect();
    assert!(!held.is_empty());
    assert_eq!(seen, held);
}

/// What a level's roll on a held weapon skill would be, as the level-up screen shows it, is the
/// rules' own roll; on a skill not held there is none.
#[test]
fn the_player_sees_a_weapon_rolls_dice_as_the_rules_make_them() {
    let mut w = world("human,male,warrior");
    set(&mut w, "long_blades", 55, 300);
    let long = weapon(&w, "long_blades");
    let rules = skill_roll(
        w.content(),
        w.state.character.as_ref(),
        (&[], &[], None),
        SkillRef::Weapon(long),
        held(&w, "long_blades"),
    );
    assert_eq!(w.perception().weapon_skill_roll(long), Some(rules));
    let daggers = weapon(&w, "daggers");
    assert_eq!(w.perception().weapon_skill_roll(daggers), None);
}
