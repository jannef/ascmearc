//! The errand's log entry (`errand.rs`): listed first from turn 0, `bearing` while the unique it
//! names is carried (in the pack or worn), `seeking` otherwise, and counted by no tally.

use crate::content::QuestKind;
use crate::test_support::{english_of, run, world};
use crate::world::World;

/// The log's first entry: its kind, and its status in English.
fn first(w: &World) -> (QuestKind, String) {
    let log = w.perception().quests();
    let q = log.first().expect("an entry");
    (q.kind, english_of(w.content(), &q.status))
}

const SEEKING: &str = "You have not found Stonebiter.";
const BEARING: &str = "You carry Stonebiter. The cart road lies open.";

#[test]
fn the_errand_is_listed_first_from_the_first_turn() {
    let w = world("quarry");
    let log = w.perception().quests();
    assert_eq!(log.len(), 1, "the errand alone");
    let q = &log[0];
    assert_eq!((q.id.as_str(), q.kind), ("errand", QuestKind::Errand));
    assert!(q.active && !q.failed && q.giver.is_none());
    assert_eq!(first(&w), (QuestKind::Errand, SEEKING.to_string()));
    assert_eq!(
        english_of(w.content(), &q.objective),
        "Find Stonebiter, the quarry's notched dagger, and carry it out by the cart road. \
         It lies in the quarry, beside the pick-axe."
    );
}

#[test]
fn the_errand_is_borne_while_its_unique_is_carried_or_worn() {
    let mut w = world("quarry");
    run(&mut w, "move:W pickup");
    assert_eq!(first(&w).1, BEARING, "in the pack");
    run(&mut w, "equip:main_hand:d");
    assert_eq!(first(&w).1, BEARING, "worn");
    run(&mut w, "remove:main_hand drop:d");
    assert_eq!(first(&w).1, SEEKING, "dropped");
}

#[test]
fn the_errand_stays_first_before_the_quests_and_after_them() {
    // The hub's hermit's quest, taken up: the errand is still the log's first entry.
    let mut w = world("showcase");
    run(
        &mut w,
        "move:N*3 open:N move:N*2 move:E*67 open:S move:S*4 move:SE*3 ask:SE:quest-rats",
    );
    let kinds: Vec<QuestKind> = (w.perception().quests().iter()).map(|q| q.kind).collect();
    assert_eq!(kinds, [QuestKind::Errand, QuestKind::Kill]);
}

#[test]
fn no_tally_counts_the_errand() {
    let mut w = world("quarry");
    let before = w.perception().own_experience();
    run(&mut w, "move:W pickup equip:main_hand:d");
    assert_eq!(first(&w).1, BEARING);
    assert_eq!(
        w.quests().records().count(),
        0,
        "no record, so no `completed` nor goodwill"
    );
    assert!(
        w.quests().guild_ranks(w.content()).is_empty(),
        "no guild rank"
    );
    assert_eq!(w.perception().own_experience(), before, "no experience");
}
