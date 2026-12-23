//! The pedlar's offer (`world/people/wares.rs`, docs/dev/creatures.md "Encounters"):
//! one favoured item at a fixed price, made the same for the same run, bought or left, refused
//! without the gold, sold once; the three uniques by a forced chance, each once a run; the load
//! checks; a save and a replay.

use super::wares::favoured_price;
use crate::content::Rarity;
use crate::test_support::{beside_actor, first_of, replays_and_saves, run as act, scene};
use crate::world::*;
use std::sync::LazyLock;

const DIALOGUE: &str = "campaigns/ascmearc/data/dialogue/road.toml";

/// Built-in content with nobody hungering.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| scene("").without_hunger().content());

/// The same, the pedlar's uniques certain.
static CERTAIN: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let certain = scene("").edit(DIALOGUE, "chance = 200,", "chance = 10000,");
    certain.without_hunger().content()
});

fn said(world: &World, text: &str) -> bool {
    world.messages().iter().any(|m| m.text.contains(text))
}

/// How the pedlar is met: on the road, at noon, and hailed.
const MET: &str = "goto:19,28 skip:4h meet:road_pedlar encounter:hail";

/// A run of `content` on the road east of Cēaptūn, the pedlar met ([`MET`]), the player put
/// beside him: his id and the way to him.
fn beside_the_pedlar(content: &Arc<Content>) -> (World, ActorId, Dir) {
    let mut w = World::new(content.clone(), "ascmearc", None).expect("a run");
    act(&mut w, MET);
    let pedlar = first_of(&w, "pedlar");
    let dir = beside_actor(&mut w, pedlar);
    (w, pedlar, dir)
}

fn gold(w: &World, id: ActorId) -> u32 {
    let currency = w.content.shops().currency;
    super::shop::count_of(&w.state.actors[&id].inventory, currency)
}

/// The player's purse set to `amount` gold.
fn set_gold(w: &mut World, amount: u32) {
    let content = w.content.clone();
    let currency = content.shops().currency;
    let player = w.state.player;
    let mut edit = w.edit_actor(player).expect("player");
    let pack = &mut edit.inventory;
    pack.edit_stacks(&content, |v| v.retain(|s| s.object != currency));
    if amount > 0 {
        pack.add(Stack::new(currency, amount), &content);
        drop(edit);
    }
}

fn wares_topic(w: &World, pedlar: ActorId) -> TopicView {
    (w.topics(pedlar).into_iter())
        .find(|t| t.id == "wares")
        .expect("the offer")
}

#[test]
fn chatting_makes_one_favoured_identified_offer() {
    let (mut w, pedlar, dir) = beside_the_pedlar(&CONTENT);
    // Nothing is made before he is spoken to.
    assert!(w.state.wares.is_empty());
    assert_eq!(wares_topic(&w, pedlar).price, None);
    act(&mut w, &format!("chat:{dir:?}"));
    let wares = w.state.wares[&pedlar].clone();
    let item = wares.item.clone().expect("for sale");
    let magic = item.magic().expect("magic");
    assert_eq!(magic.rarity, Rarity::Rare);
    // Rolled with four to six, then held to what its make can bear (docs/dev/items.md).
    let room = crate::magic::capacity(&item, &CONTENT);
    assert!((1..=6).contains(&magic.affixes.len()), "{magic:?}");
    assert!(magic.affixes.len() <= usize::from(room), "{magic:?}");
    assert!(magic.unique.is_none());
    // The player's level plus four, at least four.
    assert_eq!(magic.level, (w.player_level() + 4).max(4));
    assert!(w.lore().knows(&item), "a trader names his wares");
    assert!(u64::from(wares.price) > item.value(&w.content));
    let topic = wares_topic(&w, pedlar);
    assert_eq!(topic.price, Some(wares.price));
    let ware = topic.ware.expect("the item in words");
    let ware = crate::messages::english_arg(w.content(), &ware, "bare");
    let listed = crate::test_support::english_of(w.content(), &w.lore().listed(&item));
    assert!(ware.contains(&listed[1..]), "{ware}");
    // Chatting again changes nothing.
    act(&mut w, &format!("chat:{dir:?}"));
    assert_eq!(w.state.wares[&pedlar], wares);
}

#[test]
fn a_favoured_item_costs_its_value_and_its_affixes_by_its_level() {
    assert_eq!(favoured_price(100, 15, (0, 9)), 100);
    assert_eq!(favoured_price(100, 15, (1, 9)), 235);
    assert_eq!(favoured_price(100, 15, (4, 10)), 700);
    assert_eq!(favoured_price(u64::from(u32::MAX), 1, (1, 1)), u32::MAX);
}

#[test]
fn buying_pays_takes_the_time_and_he_has_nothing_more() {
    let (mut w, pedlar, dir) = beside_the_pedlar(&CONTENT);
    act(&mut w, &format!("chat:{dir:?}"));
    let wares = w.state.wares[&pedlar].clone();
    let item = wares.item.clone().expect("for sale");
    set_gold(&mut w, wares.price + 7);
    let his = gold(&w, pedlar);
    let before = w.state.time;
    act(&mut w, &format!("ask:{dir:?}:wares"));
    assert!(said(&w, &format!("{} gold for", wares.price)), "paid");
    assert_eq!(gold(&w, w.state.player), 7);
    assert_eq!(gold(&w, pedlar), his + wares.price);
    assert!(w.state.player().inventory.contains(&item));
    assert!(w.state.time > before, "a deal takes a chat's time");
    assert!(said(&w, "Pleasure doin' business"));
    assert_eq!(w.state.wares[&pedlar].item, None);
    assert_eq!(wares_topic(&w, pedlar).price, None);
    // Asked again: the only one he had, and nothing taken.
    let before = w.state.time;
    act(&mut w, &format!("ask:{dir:?}:wares"));
    assert!(said(&w, "That was the only one I 'ad"));
    assert_eq!((gold(&w, w.state.player), w.state.time), (7, before));
}

/// A second purchase is refused by the rules themselves, whatever a stale screen still
/// offers: with gold for two, the ware is sold once and paid for once.
#[test]
fn a_second_purchase_is_refused() {
    let (mut w, pedlar, dir) = beside_the_pedlar(&CONTENT);
    act(&mut w, &format!("chat:{dir:?}"));
    let wares = w.state.wares[&pedlar].clone();
    let item = wares.item.clone().expect("for sale");
    set_gold(&mut w, wares.price * 2);
    let pack = |w: &World| {
        w.state
            .player()
            .inventory
            .iter()
            .filter(|s| **s == item)
            .count()
    };
    act(&mut w, &format!("ask:{dir:?}:wares ask:{dir:?}:wares"));
    assert_eq!(pack(&w), 1, "one ware");
    assert_eq!(gold(&w, w.state.player), wares.price, "paid once");
    assert_eq!(w.state.wares[&pedlar].item, None);
}

#[test]
fn without_the_gold_nothing_changes_hands() {
    let (mut w, pedlar, dir) = beside_the_pedlar(&CONTENT);
    act(&mut w, &format!("chat:{dir:?}"));
    let wares = w.state.wares[&pedlar].clone();
    set_gold(&mut w, wares.price - 1);
    let (pack, before) = (w.state.player().inventory.clone(), w.state.time);
    act(&mut w, &format!("ask:{dir:?}:wares"));
    assert!(said(&w, "You cannot pay."));
    assert_eq!(w.state.player().inventory, pack);
    assert_eq!(w.state.time, before, "no time");
    assert_eq!(w.state.wares[&pedlar], wares, "still for sale");
}

#[test]
fn the_uniques_come_by_their_chance_each_once_a_run() {
    let (mut w, pedlar, dir) = beside_the_pedlar(&CERTAIN);
    act(&mut w, &format!("chat:{dir:?}"));
    let first = w.state.wares[&pedlar].clone();
    let item = first.item.expect("for sale");
    let unique = item
        .magic()
        .and_then(|m| m.unique.map(String::from))
        .expect("a unique");
    assert_eq!(first.price, 1500);
    assert!(w.lore().knows(&item));
    assert_eq!(w.state.uniques_offered, BTreeSet::from([unique.clone()]));
    // Three more pedlars of the same run: the other two, then a favoured find.
    let mut seen = BTreeSet::from([unique]);
    let creature = CERTAIN.creature_id("pedlar").expect("the pedlar's type");
    let dialogue = CERTAIN.dialogue_of(creature, None).expect("his dialogue");
    for n in 0..3 {
        // Another pedlar's stock, as his first chat makes it.
        let other = ActorId(9000 + n);
        w.stock_wares(other, dialogue);
        let magic = (w.state.wares[&other].item.as_ref())
            .and_then(|s| s.magic())
            .cloned()
            .expect("magic");
        match (n, magic.unique) {
            (0 | 1, Some(u)) => assert!(seen.insert(u.into()), "each once"),
            (2, None) => assert_eq!(magic.rarity, Rarity::Rare),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(w.state.uniques_offered, seen);
    assert_eq!(seen.len(), 3);
}

#[test]
fn an_offer_is_checked_when_content_loads() {
    for (from, to, says) in [
        ("id = \"wares\"", "id = \"news\"", "a topic's"),
        (
            "affixes = [[4, 50]",
            "affixes = [[7, 50]",
            "at most 6 affixes",
        ),
        (
            "\"grendles_grape\"]",
            "\"grendles_grape\", \"nobody\"]",
            "unknown unique",
        ),
    ] {
        let err = scene("").edit(DIALOGUE, from, to).refusal();
        assert!(err.contains(says), "{to}: {err}");
    }
}

#[test]
fn the_offer_replays_and_saves() {
    let (there, pedlar, dir) = beside_the_pedlar(&CONTENT);
    let at = there.player_pos();
    let start = World::new(CONTENT.clone(), "ascmearc", None).expect("a run");
    let asked = format!("goto:{},{} chat:{dir} ask:{dir}:wares", at.x, at.y);
    let (w, loaded) = replays_and_saves(start, &format!("{MET} {asked}"));
    assert_eq!(loaded.state.wares[&pedlar], w.state.wares[&pedlar]);
}
