//! The schools as skills (`school.rs`, the spell difficulty design §7): a school skill's points
//! on the cast and learn checks of its own school's spells only, and its marks from them only,
//! trained only.

use super::caster_tests::{sp, world_with};
use super::learn_tests::set_decipher;
use crate::content::{ContentFiles, School};
use crate::skills::{Effect, SkillId, Skills};
use crate::test_support::{builtin, run};
use crate::world::*;

fn skill(content: &Content, id: &str) -> SkillId {
    content.skill_id(id).expect("a school skill")
}

/// The player trained in `id` at `value`, or untrained in it (`None`).
fn set(w: &mut World, id: &str, value: Option<u16>) {
    let id = skill(&w.content, id);
    let rest: Skills = (w.state.player().skills.iter())
        .filter(|&(s, _)| s != id)
        .collect();
    w.edit_player().skills = rest;
    if let Some(value) = value {
        w.edit_player().skills.add(id, i32::from(value));
    }
}

/// The marks the player's skill `id` holds; `None` untrained.
fn marks(w: &World, id: &str) -> Option<u8> {
    let id = skill(&w.content, id);
    w.state.player().skills.get(id).map(|t| t.marks)
}

/// What skill `id` at its value gives the player of the `school` effect.
fn points(w: &World, id: &str) -> i32 {
    let me = w.state.player();
    me.skill_effect_of(&w.content, skill(&w.content, id), Effect::School)
}

/// A wizard's cast bonus on Fireball.
fn fireball_cast_bonus(w: &World) -> i32 {
    (w.state.player()).cast_bonus(&w.content, w.content.spell(sp("fireball")))
}

#[test]
fn evocation_adds_its_school_points_to_a_wizards_fireball_cast_check() {
    let mut w = world_with(builtin(), "wizard");
    set(&mut w, "evocation", None);
    let without = fireball_cast_bonus(&w);
    set(&mut w, "evocation", Some(17));
    assert!(points(&w, "evocation") > 0);
    assert_eq!(fireball_cast_bonus(&w) - without, points(&w, "evocation"));
}

#[test]
fn necromancy_adds_nothing_to_a_wizards_fireball_cast_check() {
    let mut w = world_with(builtin(), "wizard");
    set(&mut w, "necromancy", None);
    let without = fireball_cast_bonus(&w);
    set(&mut w, "necromancy", Some(17));
    assert!(points(&w, "necromancy") > 0);
    assert_eq!(fireball_cast_bonus(&w), without);
}

/// Every school of magic is a school skill: a skill of its id with the `school` benefit, so
/// no school's spells go without a skill to learn and cast them by.
#[test]
fn every_school_has_a_school_skill() {
    let content = builtin();
    for school in School::ALL {
        let id = content.skill_id(school.id());
        let id = id.unwrap_or_else(|| panic!("no skill `{}`", school.id()));
        let benefits = &content.skill(id).benefits;
        assert!(
            benefits.iter().any(|b| b.effect == Effect::School),
            "`{}` gives no `school` benefit",
            school.id()
        );
    }
}

/// A lit hall (`@` the player, `r` a giant rat), the player with 60 mana, Spellcraft 999 (no
/// cast of theirs fails), Decipher script 0 (they may study), knowing Grave breath and Spark, a
/// grimoire of Fireball in their pack (a), and every school skill's marks certain.
fn hall(map: &str) -> World {
    let mut files = ContentFiles::builtin();
    files.edit_table("skills", |text| {
        if !text.contains("effect = \"school\"") {
            return text.to_string();
        }
        (text.lines())
            .map(|l| match l.starts_with("mark = ") {
                true => {
                    "mark = [{ on = \"cast\", chance = 100 }, { on = \"study\", chance = 100 }]"
                }
                false => l,
            })
            .collect::<Vec<_>>()
            .join("\n")
    });
    files.insert(
        "levels/hall.toml",
        &format!(
            "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"r\" = {{ terrain = \"floor\", creature = \"rat\" }}\n"
        ),
    );
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\nhp = 500\nmana = 60\n\
         carry = [\"grimoire_of_fireball\"]\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content.clone(), "hall", Some(1)).expect("world");
    set_decipher(&mut w, 0);
    let spellcraft = content.skill_id("spellcraft").expect("spellcraft");
    w.edit_player().skills.add(spellcraft, 999);
    w.player_mut()
        .spells
        .insert(sp("grave_breath"), crate::skills::Trained::at(10));
    w.player_mut()
        .spells
        .insert(sp("spark"), crate::skills::Trained::at(10));
    w
}

/// The player casts Grave breath at the rat two cells east.
fn grave_breath(w: &mut World) {
    let here = w.player_pos();
    let at = Pos::new(here.x + 2, here.y);
    let out = w.apply(&Action::Cast("grave_breath".into(), Some(at)));
    assert!(out.took_turn, "cast");
}

const RAT: &str = "#######\n#.....#\n#..@.r#\n#.....#\n#######\n";
const EMPTY: &str = "#######\n#.....#\n#..@..#\n#.....#\n#######\n";

#[test]
fn a_wizard_without_necromancy_who_casts_grave_breath_gains_no_necromancy() {
    let mut w = hall(RAT);
    set(&mut w, "necromancy", None);
    grave_breath(&mut w);
    assert_eq!(marks(&w, "necromancy"), None);
}

#[test]
fn a_cast_of_grave_breath_marks_necromancy_once() {
    let mut w = hall(RAT);
    set(&mut w, "necromancy", Some(10));
    grave_breath(&mut w);
    assert_eq!(marks(&w, "necromancy"), Some(1));
}

#[test]
fn a_cast_of_grave_breath_gives_evocation_no_marks() {
    let mut w = hall(RAT);
    set(&mut w, "evocation", Some(10));
    grave_breath(&mut w);
    assert_eq!(marks(&w, "evocation"), Some(0));
}

#[test]
fn evocation_adds_its_school_points_to_the_study_check_of_fireball() {
    let mut w = hall(EMPTY);
    set(&mut w, "evocation", None);
    let without = w.player_study_odds(sp("fireball")).expect("odds").check.0;
    set(&mut w, "evocation", Some(17));
    let with = w.player_study_odds(sp("fireball")).expect("odds").check.0;
    assert_eq!(with - without, points(&w, "evocation"));
}

#[test]
fn a_study_of_fireball_marks_evocation() {
    let mut w = hall(EMPTY);
    set(&mut w, "evocation", Some(10));
    run(&mut w, "read:a");
    assert_eq!(marks(&w, "evocation"), Some(1));
}

#[test]
fn a_study_of_fireball_gives_necromancy_no_marks() {
    let mut w = hall(EMPTY);
    set(&mut w, "necromancy", Some(10));
    run(&mut w, "read:a");
    assert_eq!(marks(&w, "necromancy"), Some(0));
}
