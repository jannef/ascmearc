//! Character creation: a run starts as the chosen character, or
//! as the scenario's; its race gives the player's eyes; its rolls, birth date, and sign follow
//! from the seed, the choices, and the start date; the character is saved and hashed.

use crate::character::CharacterSpec;
use crate::content::Sign;
use crate::stats::Stat;
use crate::test_support::{CONTENT, scene};
use crate::world::*;

fn spec(text: &str) -> CharacterSpec {
    text.parse().expect("a character")
}

fn start(character: &str, seed: u64) -> World {
    World::with_character(
        CONTENT.clone(),
        "showcase",
        Some(seed),
        Some(&spec(character)),
    )
    .expect("world")
}

fn scores(w: &World) -> Vec<u8> {
    Stat::ALL.map(|s| w.state.player().stats.score(s)).to_vec()
}

fn chosen(w: &World) -> Option<&CharacterSpec> {
    w.character().map(|c| &c.spec)
}

#[test]
fn a_run_starts_as_the_chosen_character() {
    let w = start("dwarf,warrior", 1);
    assert_eq!(chosen(&w), Some(&spec("dwarf,warrior")));
    // The player's stats are the character's, rolled for this seed and start date.
    let showcase = CONTENT.scenario("showcase").expect("showcase");
    let made = spec("dwarf,warrior")
        .start(&CONTENT, 1, showcase.start)
        .expect("starts");
    assert_eq!(w.state.player().stats, made.stats);
    assert_eq!(w.character(), Some(&made.character));
    let view = w.perception();
    assert_eq!(view.character(), w.character());
    assert_eq!(view.own_scores(), made.stats.scores());
}

#[test]
fn the_player_sees_with_their_races_eyes() {
    for race in ["dwarf", "elf", "human"] {
        let w = start(&format!("{race},warrior"), 1);
        let eyes = &CONTENT.race(race).expect("a race").vision;
        assert_eq!((&w.state.vision, &w.eyes().id), (eyes, eyes), "{race}");
        assert_eq!(&w.perception().vision().id, eyes, "{race}");
    }
    // A half-elf's are the template's, over the human's (`template.rs`).
    let half = start("half_elf,bard", 1);
    assert_eq!(half.eyes().id, start("elf,bard", 1).eyes().id);
}

#[test]
fn the_birth_counts_back_from_the_scenarios_start_date() {
    let today = CONTENT.scenario("showcase").expect("showcase").start;
    let ages = &CONTENT.race("elf").expect("elves").age;
    let h = CONTENT.horoscope();
    let mut birthday_to_come = std::collections::BTreeSet::new();
    for seed in 0..20 {
        let made = spec("elf,wizard").start(&CONTENT, seed, today);
        let c = made.expect("starts").character;
        let age = c.age_on(today);
        assert!(ages.contains(&age), "{age}");
        let not_yet = (c.born.month, c.born.day) > (today.month(), today.day());
        birthday_to_come.insert(not_yet);
        assert_eq!(
            c.born.year,
            today.year() as i64 - i64::from(age) - i64::from(not_yet)
        );
        // The sign is the birth year's, and the flags answer for it.
        let sign = h.sign_of_year(c.born.year);
        assert_eq!(c.sign.as_ref(), Some(&sign));
        assert!(c.born_in_year_of(&sign.animal));
        let of = h.elements.iter().filter(|e| c.born_of_element(&e.id));
        let of: Vec<&str> = of.map(|e| e.id.as_str()).collect();
        assert_eq!(of, [&sign.element], "born of one element only");
    }
    assert_eq!(birthday_to_come.len(), 2, "both sides of today");
}

#[test]
fn a_scenario_that_starts_a_year_later_makes_the_same_character_a_year_later() {
    // A scenario that starts a year later makes the same character a year later.
    let from = |year: u16| {
        scene("#@#")
            .start(&format!("start_date = [{year}, 11, 11]"))
            .character("human,warrior")
            .seed(3)
            .world()
    };
    let (later, sooner) = (from(1445), from(1444));
    let (a, b) = (
        later.character().expect("c"),
        sooner.character().expect("c"),
    );
    assert_eq!(a.born.year, b.born.year + 1);
    assert_eq!((a.born.month, a.born.day), (b.born.month, b.born.day));
    assert_eq!(a.age_on(later.time()), b.age_on(sooner.time()));
}

#[test]
fn without_a_choice_the_run_is_the_scenarios_character() {
    let w = World::new(CONTENT.clone(), "showcase", None).expect("world");
    assert_eq!(chosen(&w), Some(&spec("human,thief")));
    assert_eq!(w.state.vision, "normal");
    // Choosing the same character is the same run.
    let same = start("human,thief", 1);
    assert_eq!(same.state_hash(), w.state_hash());
}

#[test]
fn the_same_seed_and_choices_make_the_same_character() {
    let a = start("human,commoner", 99);
    let b = start("human,commoner", 99);
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(scores(&a), scores(&b));
}

#[test]
fn another_seed_rolls_another_character() {
    let one = scores(&start("half_orc,berserker", 0));
    let other = scores(&start("half_orc,berserker", 1));
    assert_ne!(one, other);
}

#[test]
fn the_character_is_saved() {
    let w = start("gnome,witch", 5);
    let (w, restored) = crate::test_support::replays_and_saves(w, "wait");
    assert_eq!(restored.character(), w.character());
}

/// The state of a gnome witch's run, its character changed.
fn changed(change: impl FnOnce(&mut crate::character::Character)) -> WorldState {
    let mut state = start("gnome,witch", 5).state.as_ref().clone();
    change(state.character.as_mut().expect("a character"));
    state
}

#[test]
fn another_class_or_birthday_is_another_state() {
    let hash = changed(|_| {}).hash();
    assert_ne!(changed(|c| c.spec = spec("gnome,wizard")).hash(), hash);
    assert_ne!(changed(|c| c.born.year -= 1).hash(), hash);
}

#[test]
fn a_save_of_a_race_or_sign_the_content_lacks_is_refused() {
    let dragon = Sign {
        animal: "dragon".into(),
        element: "fire".into(),
    };
    for (state, why) in [
        (
            changed(|c| c.spec = spec("orc,witch")),
            "unknown race `orc`",
        ),
        (changed(|c| c.sign = Some(dragon)), "unknown birth sign"),
    ] {
        let err = World::from_state(CONTENT.clone(), state).unwrap_err();
        assert!(err.to_string().contains(why), "{err}");
    }
}

#[test]
fn unknown_races_and_classes_cannot_start_a_run() {
    for (character, why) in [
        ("orc,warrior", "unknown race `orc`"),
        ("elf,necromancer", "unknown class `necromancer`"),
    ] {
        let err = World::with_character(CONTENT.clone(), "showcase", None, Some(&spec(character)))
            .expect_err("refused");
        assert_eq!(err, WorldError::Character(why.into()));
    }
}

#[test]
fn the_dev_vision_switch_still_works() {
    let mut w = start("half_orc,berserker", 1);
    assert_eq!(w.perception().vision().id, "darkvision");
    w.apply(&Action::SetVision("uv_sight".into()));
    assert_eq!(w.perception().vision().id, "uv_sight");
    assert_eq!(chosen(&w), Some(&spec("half_orc,berserker")));
}

#[test]
fn a_class_with_a_faith_starts_professing_it() {
    // The class's starting faith (`faith` in its file; the stages design §3.4): professed
    // from the start, with the gifts of the standing it starts in.
    let w = start("human,berserker", 1);
    let faith = w.content().class("berserker").expect("a class").faith;
    assert!(faith.is_some(), "the fixture's class has a faith");
    assert_eq!(w.state.player().rare().faith, faith);
    let faith = faith.expect("a faith");
    let standing = w.standing(faith);
    let gifts = (w.content().faith(faith).gifts.iter())
        .filter(|g| !crate::content::PietyRules::rises(standing, g.standing));
    let mut given = 0;
    for gift in gifts {
        given += 1;
        let held = w.state.player().rare().talents.holds(&gift.talent, None);
        assert!(held, "{}", gift.talent);
    }
    assert!(given > 0, "the fixture's faith gives a gift at the start");
}
