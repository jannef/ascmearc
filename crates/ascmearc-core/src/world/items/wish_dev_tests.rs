//! The dev `wish:` (`wish_dev.rs`): items, stacks, stock, gems, and corpses put in the pack, no
//! time, refusals, and replays.

use crate::action::parse_actions;
use crate::replay::Replay;
use crate::test_support::{last, run, world};

/// How many of object `id` the player carries, over every stack.
fn carried(w: &crate::world::World, id: &str) -> u32 {
    let object = w.content().object_id(id).expect("object");
    (w.state().player().inventory.iter())
        .filter(|s| s.object == object)
        .map(|s| s.count)
        .sum()
}

#[test]
fn wishes_put_items_and_stacks_in_the_pack_at_no_time() {
    let mut w = world("arena");
    let (before, time) = (carried(&w, "arrow"), w.state().time);
    let outcome = run(&mut w, "wish:arrow:40");
    assert!(!outcome[0].took_turn);
    assert_eq!(w.state().time, time);
    assert_eq!(carried(&w, "arrow"), before + 40);
    assert!(last(&w).contains("(dev)"), "{}", last(&w));
    // A thing that does not stack comes one stack each.
    let daggers = carried(&w, "dagger");
    let stacks = w.state().player().inventory.len();
    run(&mut w, "wish:dagger:2");
    assert_eq!(carried(&w, "dagger"), daggers + 2);
    assert_eq!(w.state().player().inventory.len(), stacks + 2);
}

#[test]
fn wishes_name_stock_gems_and_materials_as_a_level_file_does() {
    let mut w = world("arena");
    run(
        &mut w,
        "wish:piece:iron:5 wish:gem:ruby:2 wish:dagger:bronze",
    );
    let content = w.content().clone();
    let inv = &w.state().player().inventory;
    let iron = content.material_id("iron").expect("iron");
    let ingots = inv.iter().find(|s| content.object(s.object).id == "piece");
    let ingots = ingots.expect("ingots");
    assert_eq!(ingots.count, 5);
    assert_eq!(ingots.parts(&content)[0].material, iron);
    let ruby = content.material_id("ruby").expect("ruby");
    let rubies = inv
        .iter()
        .find(|s| s.gem(&content).is_some_and(|(m, _)| m == ruby));
    assert_eq!(rubies.expect("rubies").count, 2);
    let bronze = content.material_id("bronze").expect("bronze");
    assert!(inv.iter().any(
        |s| content.object(s.object).id == "dagger" && s.parts(&content)[0].material == bronze
    ));
}

#[test]
fn a_wished_corpse_is_of_its_creature_and_dies_now() {
    let mut w = world("arena");
    run(&mut w, "wait*3");
    let now = w.state().time;
    run(&mut w, "wish:corpse:kobold:2");
    let content = w.content().clone();
    let corpse = content.corpse_of(content.creature_id("kobold").expect("kobold"));
    let corpse = corpse.expect("a kobold leaves a corpse");
    let inv = &w.state().player().inventory;
    let corpses: Vec<_> = inv.iter().filter(|s| s.object == corpse).collect();
    assert_eq!(corpses.iter().map(|s| s.count).sum::<u32>(), 2);
    assert!(corpses.iter().all(|s| s.died() == Some(now)));
}

#[test]
fn wishes_for_what_cannot_be_placed_are_refused_with_nothing_given() {
    let mut w = world("arena");
    let pack = w.state().player().inventory.clone();
    for wish in [
        "wish:no_such_thing",
        "wish:dagger:no_such_metal",
        "wish:corpse:no_such_creature",
        "wish:gem",
    ] {
        let outcome = run(&mut w, wish);
        assert!(!outcome[0].took_turn, "{wish}");
        assert_eq!(w.state().player().inventory, pack, "{wish}");
        assert!(
            last(&w).contains("(dev)") || last(&w).contains("no creature"),
            "{wish}: {}",
            last(&w)
        );
    }
}

#[test]
fn a_run_with_wishes_replays_without_divergence() {
    let mut w = world("arena");
    let mut replay = Replay::new(&w);
    let actions = "wish:arrow:12 wish:corpse:kobold wish:piece:iron:3 wait*2 drop:0";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let replay = Replay::from_json(&replay.to_json()).expect("parses");
    let (again, divergence) = replay.play(w.content().clone()).expect("plays");
    assert!(divergence.is_none(), "{divergence:?}");
    assert_eq!(again.state_hash(), w.state_hash());
}
