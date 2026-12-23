//! The objects protected for the quests' sake, stored with the quests: the stored set
//! is the one a fresh look at the quests gives, as a world is made and restored and after each
//! change of a quest's stage or draw.

use crate::content::ObjectId;
use crate::test_support::{builtin, run, scene};
use crate::world::combat::item_damage::quest_objects;
use crate::world::*;
use std::collections::BTreeSet;

/// The showcase's gardener beside the player, his two quests (Three apples, fixed; Words for the
/// beds, rolled) not yet given.
fn courtyard() -> World {
    scene("####\n#@G#\n####")
        .legend('G', "creature = \"gardener\"")
        .in_campaign("showcase")
        .world()
}

/// The set as stored, and as a fresh look at the quests gives it.
fn stored_and_fresh(w: &World) -> (BTreeSet<ObjectId>, BTreeSet<ObjectId>) {
    let quests = w.quests();
    (
        quests.protected().clone(),
        quest_objects(w.content(), quests),
    )
}

fn object(w: &World, id: &str) -> ObjectId {
    w.content().object_id(id).expect(id)
}

/// The object Words for the beds drew as it was given.
fn drawn(w: &World) -> ObjectId {
    let roll = (w.quests().record("slug_charm"))
        .and_then(|r| r.roll.as_ref())
        .expect("drawn");
    object(w, &roll.target)
}

#[test]
fn a_new_world_stores_the_set() {
    let w = courtyard();
    let (stored, fresh) = stored_and_fresh(&w);
    assert!(
        fresh.contains(&object(&w, "apple")),
        "Three apples asks for them"
    );
    assert_eq!(stored, fresh);
}

#[test]
fn a_restored_world_rebuilds_the_set_it_never_saved() {
    let w = courtyard();
    let mut state = w.state().clone();
    let saved = serde_json::to_string(&state.quests).expect("saved");
    state.quests = serde_json::from_str(&saved).expect("loaded");
    assert!(state.quests.protected().is_empty(), "not saved");
    let restored = World::from_state(w.content().clone(), state).expect("restores");
    let (stored, fresh) = stored_and_fresh(&restored);
    assert_eq!(stored, fresh);
}

#[test]
fn a_rolled_quest_given_protects_what_it_drew() {
    let mut w = courtyard();
    run(&mut w, "ask:E:quest-slug_charm");
    let (stored, fresh) = stored_and_fresh(&w);
    assert!(fresh.contains(&drawn(&w)));
    assert_eq!(stored, fresh);
}

#[test]
fn a_rolled_quest_done_lets_what_it_drew_go() {
    let mut w = courtyard();
    run(&mut w, "ask:E:quest-slug_charm");
    let scroll = drawn(&w);
    run(&mut w, "quest_done:slug_charm");
    let (stored, fresh) = stored_and_fresh(&w);
    assert!(!fresh.contains(&scroll));
    assert_eq!(stored, fresh);
}

#[test]
fn a_fixed_quest_done_for_good_lets_its_object_go() {
    let mut w = courtyard();
    run(&mut w, "quest_done:apples");
    let (stored, fresh) = stored_and_fresh(&w);
    assert!(!fresh.contains(&object(&w, "apple")));
    assert_eq!(stored, fresh);
}

/// Another campaign's quest protects nothing: the content holds every campaign's quests (the
/// test world's too, in a build with it), and a run of one campaign keeping another's objects
/// from rotting or breaking made a replay diverge between the builds (Three apples kept
/// Cēaptūn's apples from rotting away in the `showcase` build only).
#[test]
fn another_campaigns_quest_protects_nothing() {
    let w = World::new(builtin(), "ceaptun", None).expect("ceaptun");
    let apple = object(&w, "apple");
    let asks = |q: &crate::content::QuestDef| q.hand_in().is_some_and(|(o, _)| o == apple);
    let quests = w.content().quests();
    assert!(
        (quests.iter()).any(|q| asks(q) && q.campaign.as_deref() == Some("showcase")),
        "premise: Three apples asks for them"
    );
    assert!(
        !(quests.iter()).any(|q| asks(q) && q.campaign.as_deref() != Some("showcase")),
        "premise: no quest of Cēaptūn's asks for them"
    );
    assert!(!w.quests().protected().contains(&apple));
}
