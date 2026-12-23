//! Cēaptūn's goodwill (`goodwill.rs`): every quest its people give that the player
//! completes makes their services 5% cheaper, after every other discount, up to free; the player
//! is told as it rises; quests from elsewhere do not count; it is derived from the saved records.

use super::goodwill::discounted;
use crate::stats::Stat;
use crate::test_support::{beside_person, carried, person, quests_done, run as act, scene, texts};
use crate::world::*;

/// A run in Cēaptūn with nobody hungering.
fn town() -> World {
    scene("").without_hunger().world_of("ceaptun")
}

/// The price of service `id` of `npc`.
fn price(world: &World, npc: &str, id: &str) -> u32 {
    let topics = world.topics(person(world, npc)).into_iter();
    let price = topics.filter(|t| t.id == id).find_map(|t| t.price);
    price.unwrap_or_else(|| panic!("{npc} sells {id}"))
}

/// What Cēaptūn's prices come to with `goodwill` quests done for it, of what they were in `before`.
fn off(before: [u32; 3], goodwill: u32) -> [u32; 3] {
    let content = crate::test_support::builtin();
    let each = content.town_at("ceaptun").expect("the town").goodwill;
    assert!((1..20).contains(&each), "a few percent a quest");
    before.map(|price| discounted(price, each * goodwill))
}

/// The prices of two of Cēaptūn's people.
fn prices(w: &World) -> [u32; 3] {
    let of = |(npc, id)| price(w, npc, id);
    [("hild", "cure"), ("hild", "mend"), ("wulfrun", "identify")].map(of)
}

#[test]
fn the_discount_is_rounded_up_and_free_only_at_a_hundred_percent() {
    assert_eq!(discounted(60, 0), 60);
    assert_eq!(discounted(60, 5), 57);
    assert_eq!(discounted(40, 15), 34);
    assert_eq!(discounted(1, 95), 1, "a coin's last part is still paid");
    assert_eq!(discounted(100, 100), 0);
    assert_eq!(discounted(100, 150), 0);
}

#[test]
fn a_quest_done_for_the_reeve_makes_the_town_cheaper_and_says_so() {
    let mut w = town();
    let before = prices(&w);
    w.state.quests = crate::test_support::quests(r#"{"kills": {"cealdhlaw:1": {"rat": 99}}}"#);
    w.state.quests.rebuild(&w.content);
    let dir = beside_person(&mut w, "leofric");
    let bearing = |w: &World| w.state.player().rare().stat_marks[Stat::Presence];
    let marks = bearing(&w);
    act(
        &mut w,
        &"ask:DIR:quest-barrow_rats "
            .repeat(2)
            .replace("DIR", &dir.to_string()),
    );
    assert_eq!(bearing(&w), marks + 1, "a quest done trains");
    let told = texts(&w);
    let complete = (told.iter()).position(|m| m.starts_with("Quest complete:"));
    assert_eq!(
        told[complete.expect("the quest is done") + 1],
        "Cēaptūn's folk think the better of you."
    );
    assert_eq!(prices(&w), off(before, 1));
    // Kept: derived from the quest records the save holds.
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content().clone()).expect("loads");
    assert_eq!(prices(&loaded), off(before, 1));
}

#[test]
fn every_completion_counts_but_quests_from_elsewhere_do_not() {
    let mut w = town();
    let before = prices(&w);
    // Gammer Wynflæd's is Holtwīc's, not the town's.
    quests_done(&mut w, &["taken_under_the_hill"]);
    assert_eq!(prices(&w), before);
    // The Gilde's count, and a repeated quest counts each time.
    let twice = ["barrow_rats", "barrow_rats", "guild_quarry"];
    quests_done(&mut w, &twice);
    assert_eq!(prices(&w), off(before, 3));
}

#[test]
fn enough_quests_make_the_towns_services_free() {
    let mut w = town();
    quests_done(&mut w, &["barrow_rats"; 100]);
    assert_eq!(prices(&w), [0; 3], "the cap is everything");
    let before = carried(&w, "gold_coin");
    let dir = beside_person(&mut w, "hild");
    // Caught and incubating: a cure ends it as well, without days of rest to make it show.
    act(&mut w, &format!("infect:the_shakes ask:{dir}:cure"));
    let diseases = &w.state().player().rare().diseases;
    assert!(diseases.iter().next().is_none(), "cured");
    assert_eq!(carried(&w, "gold_coin"), before, "nothing paid");
    assert!(!texts(&w).iter().any(|m| m.starts_with("You pay")));
}
