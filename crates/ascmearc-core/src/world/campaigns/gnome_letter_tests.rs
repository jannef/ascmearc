//! A letter for the deep (#1435; `campaigns/ascmearc/data/quests/wulfrun.toml`): once Fire in
//! the deep is done, Factor Wulfrun gives a sealed letter for the deep gnomes; handed to Headman
//! Peran in Gimmwīc it is done, and he pays with a cut stone and gives the moot's answer, which
//! Wulfrun takes back in Cēaptūn. Dēopgang is never hidden, so the letter reveals nothing; the
//! answer opens the Skeul Hir, a shortcut home (`skeul_hir_tests.rs`).

use crate::content::ContentFiles;
use crate::test_support::{run as act, texts};
use crate::world::*;
use std::sync::LazyLock;

const WULFRUN: Pos = Pos::new(72, 26);

/// Built-in content with nobody hungering, and nobody met on the way.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    files.remove_encounter_tables();
    Arc::new(Content::load(&files).expect("builtin content"))
});

/// The player's topics with whoever stands at `at` on the current level.
fn topics(world: &World, at: Pos) -> Vec<String> {
    let level = world.state.current_level.clone();
    let id = (world.state.actor_at(&level, at))
        .expect("someone there")
        .id;
    (world.topics(id).into_iter()).map(|t| t.id).collect()
}

/// Puts the player west of `at`, so they talk to the east.
fn beside(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at.step(Dir::W);
    world.perceive(&mut Vec::new());
}

fn carried(world: &World, object: &str) -> u32 {
    let object = world.content().object_id(object).expect("an object");
    crate::world::people::shop::count_of(&world.state().player().inventory, object)
}

fn stage(world: &World, quest: &str) -> Option<Stage> {
    world.state.quests.record(quest).map(|r| r.stage)
}

/// Marks `done` quests done, as if handed in.
fn done(world: &mut World, done: &[&str]) {
    let records: Vec<String> = (done.iter())
        .map(|q| format!(r#""{q}": {{"stage": "done", "completed": 1}}"#))
        .collect();
    let json = format!(r#"{{"records": {{{}}}}}"#, records.join(", "));
    world.state.quests = serde_json::from_str(&json).expect("quests");
    world.state.quests.rebuild(&world.content);
}

/// Headman Peran's cell in Gimmwīc.
fn peran(world: &World) -> Pos {
    (world.state.actors.values())
        .find(|a| a.rare().npc.as_deref() == Some("peran"))
        .map(|a| a.pos)
        .expect("Headman Peran")
}

#[test]
fn the_letter_waits_for_the_drake_to_be_dead() {
    let mut w = World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn");
    done(&mut w, &["barrow_heart", "lost_shaft"]);
    assert!(!topics(&w, WULFRUN).contains(&"quest-gnome_letter".into()));
}

/// In Cēaptūn beside Wulfrun, Fire in the deep done.
fn after_the_drake() -> World {
    let mut w = World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn");
    beside(&mut w, WULFRUN);
    done(&mut w, &["barrow_heart", "lost_shaft", "fire_deep"]);
    w
}

#[test]
fn the_drake_dead_wulfrun_offers_the_letter() {
    let w = after_the_drake();
    assert!(topics(&w, WULFRUN).contains(&"quest-gnome_letter".into()));
}

/// [`after_the_drake`], the letter asked for.
fn letter_given() -> World {
    let mut w = after_the_drake();
    act(&mut w, "ask:E:quest-gnome_letter");
    w
}

#[test]
fn asked_she_hands_over_the_letter() {
    let w = letter_given();
    assert_eq!(stage(&w, "gnome_letter"), Some(Stage::Active));
    assert_eq!(carried(&w, "sealed_letter"), 1);
}

#[test]
fn asked_she_marks_nothing() {
    let before = after_the_drake();
    let w = letter_given();
    assert_eq!(w.state.revealed, before.state.revealed);
}

/// [`letter_given`], and the player in Gimmwīc beside Headman Peran.
fn at_peran() -> (World, Pos) {
    let mut w = letter_given();
    w.travel("gimmwic", None).expect("the deep gnomes' town");
    let headman = peran(&w);
    beside(&mut w, headman);
    (w, headman)
}

/// A human without a light: the lamp over his seat shows him (#1435).
#[test]
fn the_lamp_over_his_seat_shows_peran() {
    let (w, headman) = at_peran();
    assert!(w.perception().is_visible(headman));
}

#[test]
fn peran_takes_the_letters_hand_in() {
    let (w, headman) = at_peran();
    assert!(topics(&w, headman).contains(&"quest-gnome_letter".into()));
}

/// [`at_peran`], the letter handed over.
fn letter_handed_over() -> (World, Pos) {
    let (mut w, headman) = at_peran();
    act(&mut w, "ask:E:quest-gnome_letter");
    (w, headman)
}

#[test]
fn handed_over_the_letter_is_done_and_his() {
    let (w, _) = letter_handed_over();
    assert_eq!(stage(&w, "gnome_letter"), Some(Stage::Done));
    assert_eq!(carried(&w, "sealed_letter"), 0);
}

#[test]
fn peran_pays_with_a_cut_stone() {
    let (before, _) = at_peran();
    let (w, _) = letter_handed_over();
    assert_eq!(carried(&w, "gem"), carried(&before, "gem") + 1);
    assert!(texts(&w).iter().any(|m| m.contains("for the walk down")));
}

#[test]
fn then_peran_has_the_moots_answer_to_send() {
    let (w, headman) = letter_handed_over();
    assert!(topics(&w, headman).contains(&"quest-gnome_reply".into()));
}

/// [`letter_handed_over`], the answer taken (once the level the reward brought is spent).
fn answer_taken() -> World {
    let (mut w, _) = letter_handed_over();
    act(&mut w, "levelup:auto ask:E:quest-gnome_reply");
    w
}

#[test]
fn asked_he_hands_over_his_answer() {
    let w = answer_taken();
    assert_eq!(stage(&w, "gnome_reply"), Some(Stage::Active));
    assert_eq!(carried(&w, "sealed_letter"), 1);
}

/// [`answer_taken`], and back in Cēaptūn beside Wulfrun.
fn answer_home() -> World {
    let mut w = answer_taken();
    w.travel("ceaptun", None).expect("back in Cēaptūn");
    beside(&mut w, WULFRUN);
    w
}

#[test]
fn wulfrun_takes_the_answer() {
    let mut w = answer_home();
    act(&mut w, "ask:E:quest-gnome_reply");
    assert_eq!(stage(&w, "gnome_reply"), Some(Stage::Done));
    assert_eq!(carried(&w, "sealed_letter"), 0);
    assert!(texts(&w).iter().any(|m| m.contains("every word of it")));
}

#[test]
fn wulfrun_pays_the_answers_gold() {
    let mut w = answer_home();
    let gold = carried(&w, "gold_coin");
    act(&mut w, "ask:E:quest-gnome_reply");
    let reward = &CONTENT
        .quest(CONTENT.quest_id("gnome_reply").expect("the answer"))
        .reward;
    assert_eq!(carried(&w, "gold_coin"), gold + reward.gold);
}

#[test]
fn the_letter_left_on_a_forgotten_floor_turns_up_in_the_mynster_and_the_answer_still_comes() {
    // #2667: dropped on a floor of Grundlēas and the floor forgotten, the letter turns up on the
    // step before the Mynster's altar, so Peran can still have it and send the moot's answer.
    let mut w = World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn");
    beside(&mut w, WULFRUN);
    done(&mut w, &["barrow_heart", "lost_shaft", "fire_deep"]);
    act(&mut w, "ask:E:quest-gnome_letter");
    assert_eq!(carried(&w, "sealed_letter"), 1);
    w.travel("grundleas:1", None).expect("Grundlēas");
    act(&mut w, "drop");
    assert_eq!(carried(&w, "sealed_letter"), 0);
    w.travel("ceaptun", None).expect("back up");
    w.forget_floors(&[Event::LevelChanged {
        from: "grundleas:1".into(),
        to: "ceaptun".into(),
    }]);
    assert!(!w.state.levels.contains_key("grundleas:1"), "forgotten");
    let step = (w.content().level("ceaptun").expect("Cēaptūn").places.iter())
        .find(|(_, p)| p.name == "the altar step")
        .map(|(&at, _)| at)
        .expect("the altar step");
    let id = w.state.player;
    w.state.actors.get_mut(&id).expect("player").pos = step;
    let letter = w.content().object_id("sealed_letter").expect("the letter");
    let top = w
        .state
        .current()
        .objects_at(step)
        .iter()
        .position(|s| s.object == letter);
    let letter_at = (b'a' + top.expect("the letter lies there") as u8) as char;
    act(&mut w, &format!("pickup:{letter_at}"));
    assert_eq!(carried(&w, "sealed_letter"), 1);
    w.travel("gimmwic", None).expect("the deep gnomes' town");
    let headman = peran(&w);
    beside(&mut w, headman);
    act(&mut w, "ask:E:quest-gnome_letter");
    assert_eq!(stage(&w, "gnome_letter"), Some(Stage::Done));
    assert!(topics(&w, headman).contains(&"quest-gnome_reply".into()));
}
