//! A quest's `on_accept`: Sister Hild gives one potion of healing, its kind known from
//! then on, the first time the player is given any of her quests (the shared `once` key
//! `hild_welcome`); never again, and a save keeps the key.

use crate::object::Stack;
use crate::test_support::{
    ask, carried, gives, object, quests_done, quiet, refused, replays_and_saves, stage, texts,
};
use crate::world::*;

const POTION: &str = "potion_of_healing";

fn asked(w: &mut World, quest: &str) {
    ask(w, "hild", &format!("quest-{quest}"));
}

#[test]
fn hild_gives_a_known_potion_of_healing_with_her_first_quest() {
    let mut w = quiet("ceaptun");
    let healing = object(&w, POTION);
    assert!(!w.lore().is_identified(healing), "unknown at the start");
    let before = carried(&w, POTION);
    asked(&mut w, "grave_goods");
    assert_eq!(carried(&w, POTION), before + 1);
    assert!(w.state.quests.paid_once("hild_welcome"));
    // Handed over, its kind is known: every potion of healing reads as one.
    assert!(w.lore().is_identified(healing));
    let other = Stack::new(healing, 2);
    assert_eq!(w.lore().describe(&other), "2 potions of healing");
    let log = texts(&w);
    let n = log.len();
    let words = "from the Mynster's own still";
    assert!(log[n - 2].contains(words), "{log:?}");
    assert_eq!(log[n - 1], "Sister Hild gives you a potion of healing.");
}

/// Grave goods asked for and handed in, and the fen minster after it.
fn her_next_quests(mut w: World) {
    let after_first = carried(&w, POTION);
    // Asked again: the reminder, nothing more.
    asked(&mut w, "grave_goods");
    gives(&mut w, "silver_chalice", 1);
    asked(&mut w, "grave_goods");
    asked(&mut w, "fen_minster");
    assert_eq!(stage(&w, "fen_minster"), Some(Stage::Active));
    assert_eq!(carried(&w, POTION), after_first, "the once key is paid");
    let log = texts(&w);
    assert_eq!(log.iter().filter(|m| m.contains("own still")).count(), 1);
}

#[test]
fn her_next_quests_give_nothing_more_loaded_or_not() {
    let mut w = quiet("ceaptun");
    asked(&mut w, "grave_goods");
    let bytes = crate::save::encode(&w);
    her_next_quests(crate::save::decode(&bytes, w.content().clone()).expect("loads"));
    her_next_quests(w);
}

#[test]
fn whichever_of_her_quests_comes_first_pays() {
    let mut w = quiet("ceaptun");
    // Grave goods done some other way: the fen minster is the first she gives.
    quests_done(&mut w, &["grave_goods"]);
    let before = carried(&w, POTION);
    asked(&mut w, "fen_minster");
    assert_eq!(carried(&w, POTION), before + 1);
}

#[test]
fn an_on_accept_that_gives_nothing_or_a_bad_key_is_refused() {
    let hild = "campaigns/ascmearc/data/quests/hild.toml";
    let items = "items = [\"potion_of_healing\"], once";
    refused(&[
        (hild, items, "once", "`on_accept` gives nothing"),
        (
            hild,
            "once = \"hild_welcome\"",
            "once = \"hild welcome\"",
            "`on_accept.once` `hild welcome`",
        ),
        (
            hild,
            items,
            "items = [\"no_such_potion\"], once",
            "on_accept: reward:",
        ),
    ]);
}

#[test]
fn being_given_grave_goods_replays_and_saves() {
    let actions = "move:SW*4 move:W*15 open:SW move:SW move:S*2 chat:SE \
                   ask:SE:quest-grave_goods";
    let (w, loaded) = replays_and_saves(quiet("ceaptun"), actions);
    assert!(w.state.quests.paid_once("hild_welcome"));
    assert!(loaded.state.quests.paid_once("hild_welcome"));
}
