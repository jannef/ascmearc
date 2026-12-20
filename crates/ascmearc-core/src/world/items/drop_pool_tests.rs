//! The drop pool in play (#2103): what a creature drops, and the run's memory of what it found.

use crate::content::CreatureId;
use crate::magic::drop_pool::member;
use crate::magic::drop_pool_tests::sure;
use crate::test_support::world;
use crate::world::{ActorId, ActorKind, World};
use std::collections::BTreeSet;
use std::sync::Arc;

#[test]
fn a_level_s_uniques_of_the_pool_are_found_once_it_is_made() {
    let mut w = world("showcase");
    assert!(!w.state.uniques_dropped.contains("grandmother"));
    w.visit("quarry", None).expect("the quarry");
    // The quarry's showcase: the forty of the pool, never Stonebiter.
    let found: BTreeSet<&str> = w.state.uniques_dropped.iter().map(String::as_str).collect();
    assert_eq!(
        found,
        BTreeSet::from([
            "beornhama",
            "cracked_resurrection_stone",
            "deep_night",
            "demonsoul",
            "dierne",
            "domgeorn",
            "entbana",
            "eorthfaest",
            "faegerfot",
            "fambles",
            "feolaga",
            "frithwebbe",
            "fyrwit",
            "gar",
            "gorb",
            "gorthak",
            "grandmother",
            "haersceorp",
            "hagolscur",
            "hushfoot",
            "kettle_hat",
            "leohtfot",
            "masterpiece",
            "oath",
            "onraes",
            "radiant",
            "satisfaction",
            "scarhide",
            "scrift",
            "silverstrike",
            "sindertread",
            "smitte",
            "smoulder",
            "snaffle",
            "sonneles",
            "stampers",
            "stick",
            "swige",
            "tiptoe",
            "wergild",
            "wrecend",
            "wyrtruma",
            "twifeald",
        ])
    );
}

#[test]
fn a_creature_s_rare_drop_may_be_a_unique_of_the_pool_but_none_found() {
    let content = Arc::new(sure());
    let mut w = World::new(content.clone(), "showcase", None).expect("world");
    let top = (content.uniques().filter(|u| u.pool))
        .map(|u| u.magic().level)
        .max()
        .expect("a pool");
    // A creature that drops loot of an item level every unique of the pool reaches.
    let i = (content.creature_defs().iter())
        .position(|d| d.loot > 0 && d.level >= top)
        .expect("a creature strong enough");
    let mut a = (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .expect("a creature")
        .clone();
    a.edit(&content).creature = CreatureId(i as u16);
    let drops = |w: &World| -> Vec<String> {
        (1..3000)
            .filter_map(|id| {
                let mut a = a.clone();
                a.id = ActorId(id);
                let stack = w.loot_of(&a).pop()?;
                assert_eq!(w.loot_of(&a).pop().as_ref(), Some(&stack), "the same drop");
                member(&content, &stack).map(str::to_string)
            })
            .collect()
    };
    assert!(!drops(&w).is_empty(), "every rare drop is one");
    // Found, none comes again.
    w.state.uniques_dropped = (content.uniques().filter(|u| u.pool))
        .map(|u| u.id.clone())
        .collect();
    assert!(drops(&w).is_empty());
}

#[test]
fn a_struck_creature_drops_gear_of_its_own_culture() {
    let w = world("showcase");
    let content = w.content.clone();
    let factions = content.factions();
    let i = (content.creature_defs().iter())
        .position(|d| d.loot > 0 && d.faction.is_some_and(|f| !factions.def(f).gear.is_empty()))
        .expect("a creature of a faction with gear of its own");
    let mut a = (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .expect("a creature")
        .clone();
    a.edit(&content).creature = CreatureId(i as u16);
    let mut turned = a.clone();
    turned.turn_on_player(&content, factions.struck().expect("a struck faction"));
    for id in 1..20 {
        (a.id, turned.id) = (ActorId(id), ActorId(id));
        assert_eq!(w.loot_of(&turned), w.loot_of(&a), "actor {id}");
    }
}
