//! Weapon skills and styles grow by rolls (skill scale slice 3, #2840,
//! docs/design/skill-scale.md §5, §7): a first mark makes a skill appear at value 1, marks
//! never roll by themselves (#3358), a level's roll may be spent on one
//! (`advance:long_blades`), and the roll is the regular skills' (the one ladder of marks, a
//! step up for `known_for`, +1 for a class's or race's weapon, `gain`'s divisor).

use crate::character::CharacterSpec;
use crate::content::{Factor, WeaponSkillId};
use crate::skills::Trained;
use crate::test_support::{CONTENT as BUILTIN, draws, last, rig_training, run};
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
fn set(w: &mut World, name: &str, value: u8, marks: u8) {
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

/// No weapon skill rolls by itself (#3358): marks far past what once rolled it (`auto_at`,
/// #1328) only gather, up to 255, and stay there; the gameplay and levels streams untouched.
#[test]
fn long_blades_never_rolls_by_itself() {
    let mut w = world("human,male,warrior");
    let long = weapon(&w, "long_blades");
    set(&mut w, "long_blades", 1, 254);
    let (gameplay, levels) = (draws(&w), w.state.levels_rng.clone());
    w.mark_weapon(long, 1);
    assert_eq!(
        held(&w, "long_blades"),
        Trained {
            value: 1,
            marks: 255
        }
    );
    w.mark_weapon(long, 10);
    assert_eq!(
        held(&w, "long_blades"),
        Trained {
            value: 1,
            marks: 255
        },
        "full, and still no roll"
    );
    assert_eq!(draws(&w), gameplay, "the gameplay stream is untouched");
    assert_eq!(w.state.levels_rng, levels, "nothing rolled");
    assert!(w.due().is_none(), "no level's rolls touched");
}

/// A weapon use's marks on the one scale (#3358): its earned marks times the skill's `worth` at
/// its value, in percent; each whole hundred a mark, the rest a chance of one more, drawn from
/// the training stream.
#[test]
fn a_blows_marks_are_its_earned_marks_at_the_skills_worth() {
    let w = world("human,male,warrior");
    let long = weapon(&w, "long_blades");
    let (value, earned) = (40, 5);
    let percent = earned * w.content().weapon_skills().worth(long, value);
    assert!(
        percent > 100 && !percent.is_multiple_of(100),
        "the premise: a mark and a chance of one more"
    );
    for (draw, more) in [(0, 1), (99, 0)] {
        let mut x = w.clone();
        rig_training(
            &mut x,
            |c| _ = c.worth_marks(long, value, earned),
            |d| d == draw,
        );
        let marks = x.worth_marks(long, value, earned);
        assert_eq!(marks, percent / 100 + more, "draws of {draw}");
    }
}

/// The roll on a weapon skill is the regular one, its step read from the marks on the one
/// ladder whatever the value (#3358): the most marks a skill holds, 255, throw the top die; +1
/// for a weapon the class starts in.
#[test]
fn a_weapon_roll_reads_its_step_from_the_marks() {
    let w = world("human,male,warrior");
    let long = weapon(&w, "long_blades");
    let content = w.content();
    let ladder = content.ladder();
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
    let top = roll(255);
    assert_eq!(top.practice, ladder.die(ladder.top()));
    // Each step from its own marks on, as a regular skill's.
    let middle = ladder.top() / 2;
    let at = ladder.marks[middle];
    assert_eq!(roll(at).practice, ladder.die(middle));
    assert_eq!(roll(at - 1).practice, ladder.die(middle - 1));
    // The warrior starts in long blades: +1. Value 55 is past `gain`'s 50: divided by 2.
    assert_eq!(top.bonus, Some(RollBonus::Class));
    assert_eq!(top.divisor, 2);
}

/// The player sees a held weapon skill's value and its meter (#2841): its marks' step on the
/// one ladder, in quarters, as a regular skill's (`own_skills`). The ladder's middle step is two
/// quarters.
#[test]
fn the_player_sees_a_weapon_skills_meter() {
    let mut w = world("human,male,warrior");
    let daggers = weapon(&w, "daggers");
    let ladder = w.content().ladder();
    let middle = ladder.marks[ladder.top() / 2];
    set(&mut w, "daggers", 20, middle);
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
    set(&mut w, "long_blades", 55, 200);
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
