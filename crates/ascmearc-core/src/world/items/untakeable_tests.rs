//! #2708 (`untakeable.rs`): what a quest asks for is never sold, offered for, thrown, or shot;
//! the shop's sale preview leaves it out; a plain drop still drops it.

use crate::action::{Positions, letter, parse_actions};
use crate::content::{Content, ContentFiles};
use crate::geom::Pos;
use crate::object::Stack;
use crate::test_support::{last_text as last, said_text};
use crate::world::*;
use std::sync::Arc;

/// The cell inside Grimbold's General Store, by its door (`shop_tests.rs`).
const FRONT: Pos = Pos::new(54, 14);

/// The courtyard, with the gardener's quest asking for `object` in place of apples (the showcase's
/// "Three apples", a fixed quest: its object is kept from the start).
fn courtyard_asking(object: &str) -> World {
    let mut files = ContentFiles::builtin();
    if object != "apple" {
        files.replace_in_table(
            "quests",
            "target = \"apple\"",
            &format!("target = \"{object}\""),
        );
    }
    let content = Arc::new(Content::load(&files).expect("content"));
    let w = World::new(content, "courtyard", None).expect("courtyard");
    let id = w.content().object_id(object).expect(object);
    assert!(w.quest_objects().contains(&id), "a quest asks for {object}");
    w
}

fn apply(w: &mut World, actions: &str) -> Outcome {
    let mut last = Outcome::default();
    for action in parse_actions(actions).expect("actions") {
        last = w.apply(&action);
    }
    last
}

/// Gives the player `count` of `object`; its letter.
fn give(w: &mut World, object: &str, count: u32) -> char {
    let content = w.content.clone();
    let id = w.content().object_id(object).expect(object);
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::new(id, count), &content);
    letter(me.inventory.len() - 1).expect("a letter")
}

fn carried(w: &World, object: &str) -> u32 {
    let id = w.content().object_id(object).expect(object);
    (w.state.player().inventory.iter())
        .filter(|s| s.object == id)
        .map(|s| s.count)
        .sum()
}

fn in_shop(object: &str) -> World {
    let mut w = courtyard_asking(object);
    w.player_mut().pos = FRONT;
    w.perceive(&mut Vec::new());
    w
}

#[test]
fn a_shop_neither_buys_nor_offers_for_a_quests_object() {
    let mut w = in_shop("apple");
    let apples = give(&mut w, "apple", 3);
    let at = w.state.player().inventory.len() - 1;
    assert_eq!(w.perception().sale(&Positions::of([at])), None);
    for verb in ["sell", "drop"] {
        let done = apply(&mut w, &format!("{verb}:{apples}"));
        assert!(!done.took_turn, "{verb}");
        assert_eq!(last(&w), "You keep 3 apples for a quest.", "{verb}");
        assert_eq!(carried(&w, "apple"), 3, "{verb}");
        assert!(w.state.current().objects_at(FRONT).is_empty(), "{verb}");
    }
    // Sold with something else, that goes and the apples stay.
    let scroll = give(&mut w, "scroll_of_light", 1);
    let sold = apply(&mut w, &format!("sell:{apples}{scroll}"));
    assert!(sold.took_turn, "{:?}", crate::test_support::texts(&w));
    assert!(said_text(&w, "You keep 3 apples for a quest."));
    assert_eq!(carried(&w, "scroll_of_light"), 0, "the scroll sold");
    assert_eq!(carried(&w, "apple"), 3);
}

#[test]
fn a_quests_object_is_never_thrown() {
    let mut w = courtyard_asking("dagger");
    let dagger = give(&mut w, "dagger", 1);
    let at = w
        .player_pos()
        .step(crate::geom::Dir::E)
        .step(crate::geom::Dir::E);
    let thrown = apply(&mut w, &format!("throw:{dagger}:{},{}", at.x, at.y));
    assert!(!thrown.took_turn);
    assert_eq!(last(&w), "You keep a dagger for a quest.");
    assert_eq!(carried(&w, "dagger"), 1);
}

#[test]
fn a_quests_object_is_never_shot() {
    let mut w = courtyard_asking("arrow");
    let bow = give(&mut w, "short_bow", 1);
    let arrows = give(&mut w, "arrow", 20);
    apply(
        &mut w,
        &format!("equip:missile_weapon:{bow} equip:missiles:{arrows}"),
    );
    let at = w
        .player_pos()
        .step(crate::geom::Dir::E)
        .step(crate::geom::Dir::E);
    let shot = apply(&mut w, &format!("fire:{},{}", at.x, at.y));
    assert!(!shot.took_turn);
    assert_eq!(last(&w), "You keep 20 arrows for a quest.");
    assert_eq!(carried(&w, "arrow"), 20);
}

#[test]
fn a_plain_drop_still_drops_it() {
    let mut w = courtyard_asking("apple");
    let apples = give(&mut w, "apple", 3);
    let dropped = apply(&mut w, &format!("drop:{apples}"));
    assert!(dropped.took_turn);
    assert_eq!(
        carried(&w, "apple"),
        0,
        "it lies there to be picked up again"
    );
}
