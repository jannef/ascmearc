//! Unidentified scrolls: labels per run, identified by reading or by the
//! scroll of identify, known from a starting kit, saved and hashed; the scroll of identify in
//! loot and in the general store.

use crate::character::CharacterSpec;
use crate::test_support::{
    act, builtin, last, replays_and_saves, run, said as texts, said_in_order, scene,
};
use crate::world::*;

/// A lit hall, the player carrying: a, three scrolls of fireball; b, two of lightning; c, two of
/// identify; d, a sealed letter (no reading).
fn world(seed: u64) -> World {
    scene("##########\n#@.......#\n##########")
        .start(
            "carry = [\"scroll_of_fireball*3\", \"scroll_of_lightning*2\", \
\"scroll_of_identify*2\", \"sealed_letter\"]",
        )
        .without_decipher()
        .seed(seed)
        .world()
}

fn id(w: &World, object: &str) -> ObjectId {
    w.content.object_id(object).expect("object")
}

/// What the player sees their pack as, in order.
fn names(w: &World) -> Vec<String> {
    let view = w.perception();
    (view.inventory().iter())
        .map(|s| view.lore().describe(s))
        .collect()
}

fn label(w: &World, object: &str) -> String {
    w.labels.get(id(w, object)).expect("a label").to_string()
}

#[test]
fn every_scroll_wand_and_rod_type_has_its_own_label() {
    let w = world(1);
    type Kind = fn(&crate::content::ObjectDef) -> bool;
    let kinds: [(&str, Kind); 3] = [
        ("scroll", |o| o.read.is_some()),
        ("wand", |o| o.wand.is_some()),
        ("rod", |o| o.rod.is_some()),
    ];
    for (name, is) in kinds {
        let defs = w.content.object_defs().iter();
        let types: Vec<&str> = defs.filter(|o| is(o)).map(|o| o.id.as_str()).collect();
        let labels: BTreeSet<String> = types.iter().map(|id| label(&w, id)).collect();
        assert!(!types.is_empty(), "{name}");
        assert_eq!(labels.len(), types.len(), "{name}s: {labels:?}");
    }
    let scroll = label(&w, "scroll_of_fireball");
    assert_eq!(scroll.to_uppercase(), scroll);
    // A scroll that cannot be read has none: a sealed letter is known on sight.
    assert_eq!(w.labels.get(id(&w, "sealed_letter")), None);
}

#[test]
fn the_labels_are_drawn_from_the_runs_seed_alone() {
    let w = world(1);
    assert_eq!(w.labels, world(1).labels);
    assert_ne!(w.labels, world(2).labels);
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert_eq!(loaded.labels, w.labels);
}

#[test]
fn unknown_scrolls_show_by_their_labels_and_colour() {
    let w = world(1);
    let fire = label(&w, "scroll_of_fireball");
    let ident = label(&w, "scroll_of_identify");
    assert_eq!(
        names(&w),
        [
            format!("3 scrolls labelled {fire}"),
            format!("2 scrolls labelled {}", label(&w, "scroll_of_lightning")),
            format!("2 scrolls labelled {ident}"),
            "a sealed letter".to_string(),
        ]
    );
    let view = w.perception();
    let pack = view.inventory();
    let plain = w.content.scroll_labels().fg;
    assert_eq!(view.lore().fg(&pack[0]), plain);
    assert_eq!(view.lore().fg(&pack[2]), plain);
    assert_eq!(
        view.lore().title(&pack[0]),
        format!("scroll labelled {fire}")
    );
    assert!(!view.lore().is_identified(pack[0].object));
    assert!(view.lore().is_identified(pack[3].object), "no label");
    // Player-facing dumps name them so; the dev dump of actors tells the truth.
    let dump = crate::dump::layer_rows(&w, crate::dump::Layer::Inventory).join("\n");
    assert!(
        dump.contains(&format!("a - 3 scrolls labelled {fire}")),
        "{dump}"
    );
    assert!(!dump.contains("fireball"), "{dump}");
}

#[test]
fn reading_a_scroll_identifies_its_type_for_good() {
    let mut w = world(3);
    let fire = label(&w, "scroll_of_fireball");
    run(&mut w, "read:a:8,1");
    let said = texts(&w);
    let at = (said.iter())
        .position(|t| *t == format!("You read the scroll labelled {fire}."))
        .expect("read by its label");
    assert_eq!(said[at + 1], "It is a scroll of fireball.");
    assert_eq!(names(&w)[0], "2 scrolls of fireball");
    assert!(
        w.state
            .known_scrolls
            .contains(&id(&w, "scroll_of_fireball"))
    );
    // The next is read by its name, with nothing more to learn.
    run(&mut w, "read:a:8,1");
    let said = texts(&w);
    assert!(said.contains(&"You read the scroll of fireball.".to_string()));
    assert_eq!(said.iter().filter(|t| t.starts_with("It is a")).count(), 1);
    // Every scroll of the type is known, wherever it lies: one dropped and picked up again too.
    run(&mut w, "drop:a pickup");
    assert!(names(&w).contains(&"a scroll of fireball".to_string()));
}

#[test]
fn the_scroll_of_identify_identifies_a_scroll_type_and_itself() {
    let mut w = world(1);
    let ident = label(&w, "scroll_of_identify");
    let before = w.state_hash();
    run(&mut w, "read:c:b");
    let read = format!("You read the scroll labelled {ident}.");
    said_in_order(&w, &read, "It is a scroll of identify.");
    assert_eq!(last(&w), "This is 2 scrolls of lightning!");
    assert_ne!(w.state_hash(), before, "the known set is hashed");
    assert_eq!(
        names(&w)[1..3],
        ["2 scrolls of lightning", "a scroll of identify"]
    );
    // Known now: identify has nothing more to learn about it.
    assert!(!act(&mut w, "read:c:b").took_turn);
    assert!(last(&w).starts_with("You already know"));
}

#[test]
fn dev_identify_names_scroll_types_too() {
    let mut w = world(1);
    run(&mut w, "identify");
    assert_eq!(
        names(&w),
        [
            "3 scrolls of fireball",
            "2 scrolls of lightning",
            "2 scrolls of identify",
            "a sealed letter"
        ]
    );
}

#[test]
fn a_characters_kit_scrolls_are_known() {
    let spec: CharacterSpec = "human,wizard".parse().expect("a character");
    let content = builtin();
    let w = World::start_run(content, "showcase", Some(7), Some(&spec), None, true).expect("w");
    let view = w.perception();
    let scrolls: Vec<&Stack> = (view.inventory().iter())
        .filter(|s| w.content.object(s.object).read.is_some())
        .collect();
    assert!(scrolls.len() >= 2, "a wizard starts with scrolls");
    for s in scrolls {
        assert!(view.lore().knows(s), "{}", view.lore().describe(s));
    }
}

#[test]
fn reading_unknown_scrolls_replays_and_saves() {
    let (w, loaded) = replays_and_saves(world(3), "read:c:a read:a:8,1 read:b:7,1");
    assert_eq!(names(&loaded), names(&w));
}

/// A scroll is no food: the refusal names an unknown one by its label, not its true type.
#[test]
fn a_refused_meal_names_an_unknown_scroll_by_its_label() {
    let mut w = world(7);
    let fire = label(&w, "scroll_of_fireball");
    run(&mut w, "eat:a");
    assert_eq!(
        texts(&w).last().unwrap(),
        &format!("You cannot consume a scroll labelled {fire}.")
    );
}

/// A message names an unidentified scroll by what the player sees, never its true type, and reads
/// the same after it is identified: the phrase was taken by value (`docs/dev/localization.md`).
#[test]
fn a_line_names_a_scroll_as_it_was_seen_then() {
    let mut w = world(7);
    let fireball = id(&w, "scroll_of_fireball");
    let stack = crate::object::Stack::new(fireball, 3);
    let phrase = w.lore().phrase(&stack);
    assert_eq!(phrase.head, crate::lang::Word::id("label:scroll"));
    assert!(!format!("{phrase:?}").contains("fireball"), "{phrase:?}");
    let line = crate::lang::Msg::new(crate::msg::combat::CANNOT_THROW).role("what", phrase);
    let english = |w: &World| crate::test_support::english_of(w.content(), &line);
    let before = english(&w);
    assert!(
        before.starts_with("You cannot throw 3 scrolls labelled "),
        "{before}"
    );
    assert!(w.learn_scroll(fireball));
    assert_eq!(w.lore().describe(&stack), "3 scrolls of fireball");
    assert_eq!(
        english(&w),
        before,
        "an old line keeps what the player read"
    );
}
