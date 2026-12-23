//! What a quest asks for is never sold, offered for, thrown, or shot; the
//! shop's sale preview leaves it out; a plain drop still drops it.

use crate::test_support::{act, carried, gives, refuses, scene};
use crate::world::*;

/// A general store open to the west, the player in it, and a quest that asks for `object` in
/// place of apples (the showcase's "Three apples", a fixed quest: its object is kept from the
/// start).
fn store_asking(object: &str) -> World {
    let asked = format!("target = \"{object}\"");
    let shop = "[[shop]]\nkind = \"general_store\"\nkeeper = \"Hilda\"\n\
                area = [5, 1, 8, 1]\npost = [8, 1]";
    let w = scene("##########\n#...'@...#\n##########")
        .level(shop)
        .legend('\'', "terrain = \"door_open\"")
        .edit("quests", "target = \"apple\"", &asked)
        .in_campaign("showcase")
        .world();
    let id = w.content().object_id(object).expect(object);
    assert!(w.quest_objects().contains(&id), "a quest asks for {object}");
    w
}

#[test]
fn a_quests_object_is_not_traded() {
    let mut w = store_asking("apple");
    let apples = gives(&mut w, "apple", 3);
    let barter = w.perception().barter().expect("a keeper");
    assert!(!barter.own.contains(&apples));
    refuses(&mut w, format!("deal:{apples}:"), "You cannot trade that.");
}

#[test]
fn a_quests_object_is_never_thrown_or_shot() {
    let mut w = store_asking("dagger");
    let dagger = gives(&mut w, "dagger", 1);
    let line = "You keep a dagger for a quest.";
    refuses(&mut w, format!("throw:{dagger}:2,1"), line);
    let mut w = store_asking("arrow");
    let bow = gives(&mut w, "short_bow", 1);
    let arrows = gives(&mut w, "arrow", 20);
    act(
        &mut w,
        &format!("equip:missile_weapon:{bow} equip:missiles:{arrows}"),
    );
    refuses(&mut w, "fire:2,1", "You keep 20 arrows for a quest.");
}

#[test]
fn a_plain_drop_still_drops_it() {
    let mut w = store_asking("apple");
    act(&mut w, "move:W move:W");
    let apples = gives(&mut w, "apple", 3);
    assert!(act(&mut w, &format!("drop:{apples}")).took_turn);
    assert_eq!(carried(&w, "apple"), 0);
}
