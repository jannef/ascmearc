//! A letter for the deep (`campaigns/ascmearc/data/quests/wulfrun.toml`): once Fire in
//! the deep is done, Factor Wulfrun gives a sealed letter for the deep gnomes; handed to Headman
//! Peran in Gimmwīc it is done, and he pays with a cut stone and gives the moot's answer, which
//! Wulfrun takes back in Cēaptūn. Dēopgang is never hidden, so the letter reveals nothing; the
//! answer opens the Skeul Hir, a shortcut home (`skeul_hir_tests.rs`).

use crate::test_support::{
    QUIET as CONTENT, ask, beside_person, carried, object, quests_done, quiet, run, stage,
    stand_and_look, texts, topics,
};
use crate::world::*;

const LETTER: &str = "quest-gnome_letter";
const REPLY: &str = "quest-gnome_reply";

fn offers(w: &World, npc: &str, quest: &str) -> bool {
    topics(w, npc).iter().any(|t| t == quest)
}

/// In Cēaptūn, the letter given once Fire in the deep is done.
fn letter_given() -> World {
    let mut w = quiet("ceaptun");
    quests_done(&mut w, &["barrow_heart", "lost_shaft", "fire_deep"]);
    ask(&mut w, "wulfrun", LETTER);
    w
}

#[test]
fn the_letter_waits_for_the_drake_to_be_dead() {
    let mut w = quiet("ceaptun");
    quests_done(&mut w, &["barrow_heart", "lost_shaft"]);
    assert!(!offers(&w, "wulfrun", LETTER));
    quests_done(&mut w, &["barrow_heart", "lost_shaft", "fire_deep"]);
    assert!(offers(&w, "wulfrun", LETTER));
}

#[test]
fn wulfrun_hands_over_the_letter_and_marks_nothing() {
    let w = letter_given();
    assert_eq!(stage(&w, "gnome_letter"), Some(Stage::Active));
    assert_eq!(carried(&w, "sealed_letter"), 1);
    assert!(w.state.revealed.is_empty());
}

/// A human without a light: the lamp over his seat shows him.
#[test]
fn the_lamp_over_his_seat_shows_peran() {
    let mut w = quiet("gimmwic");
    let to = beside_person(&mut w, "peran");
    assert!(w.perception().is_visible(w.player_pos().step(to)));
}

/// [`letter_given`], and the letter handed to Peran: the run before the hand-in and after it.
fn handed_over() -> (World, World) {
    let mut before = letter_given();
    before.travel("gimmwic", None).expect("the gnomes' town");
    let mut w = before.clone();
    ask(&mut w, "peran", LETTER);
    (before, w)
}

#[test]
fn peran_takes_the_letter_and_pays_with_a_cut_stone() {
    let (before, w) = handed_over();
    assert!(offers(&before, "peran", LETTER));
    assert_eq!(stage(&w, "gnome_letter"), Some(Stage::Done));
    assert_eq!(carried(&w, "sealed_letter"), 0);
    assert_eq!(carried(&w, "gem"), carried(&before, "gem") + 1);
    assert!(texts(&w).iter().any(|m| m.contains("for the walk down")));
}

#[test]
fn wulfrun_pays_for_the_moots_answer() {
    let (_, mut w) = handed_over();
    assert!(offers(&w, "peran", REPLY));
    run(&mut w, "levelup:auto");
    ask(&mut w, "peran", REPLY);
    assert_eq!(stage(&w, "gnome_reply"), Some(Stage::Active));
    assert_eq!(carried(&w, "sealed_letter"), 1);
    w.travel("ceaptun", None).expect("back in Cēaptūn");
    let gold = carried(&w, "gold_coin");
    ask(&mut w, "wulfrun", REPLY);
    assert_eq!(stage(&w, "gnome_reply"), Some(Stage::Done));
    assert_eq!(carried(&w, "sealed_letter"), 0);
    assert!(texts(&w).iter().any(|m| m.contains("every word of it")));
    let reply = CONTENT.quest(CONTENT.quest_id("gnome_reply").expect("the answer"));
    assert_eq!(carried(&w, "gold_coin"), gold + reply.reward.gold);
}

#[test]
fn a_letter_left_on_a_forgotten_floor_turns_up_on_the_altar_step() {
    let mut w = letter_given();
    w.travel("grundleas:1", None).expect("Grundlēas");
    run(&mut w, "drop");
    assert_eq!(carried(&w, "sealed_letter"), 0);
    w.travel("ceaptun", None).expect("back up");
    w.forget_floors(&[Event::LevelChanged {
        from: "grundleas:1".into(),
        to: "ceaptun".into(),
    }]);
    assert!(!w.state.levels.contains_key("grundleas:1"), "forgotten");
    let places = &CONTENT.level("ceaptun").expect("Cēaptūn").places;
    let step = (places.iter()).find(|(_, p)| p.name == "the altar step");
    let (&step, _) = step.expect("the altar step");
    stand_and_look(&mut w, step);
    let letter = object(&w, "sealed_letter");
    let pile = w.state.current().objects_at(step);
    let at = pile.iter().position(|s| s.object == letter);
    let row = char::from(b'a' + at.expect("the letter lies there") as u8);
    run(&mut w, &format!("pickup:{row}"));
    assert_eq!(carried(&w, "sealed_letter"), 1);
    // Peran takes it all the same.
    w.travel("gimmwic", None).expect("the gnomes' town");
    ask(&mut w, "peran", LETTER);
    assert_eq!(stage(&w, "gnome_letter"), Some(Stage::Done));
}
