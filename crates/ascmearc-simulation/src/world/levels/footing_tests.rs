//! Balance on rough ground and when Staggered (`world/levels/footing.rs`).

use crate::test_support::{Scene, run, scene, severity, skill_marks, status, trained};
use crate::world::*;

/// Every kind of slow ground in a row. Balance spares half of what rough ground and a stagger
/// add at 100, and its marks are certain.
fn yard() -> Scene {
    scene("##########\n#@.bur~m.#\n##########")
        .legend('b', "terrain = \"bush\"")
        .legend('u', "terrain = \"rubble\"")
        .legend('r', "terrain = \"reeds\"")
        .legend('~', "terrain = \"water\"")
        .legend('m', "terrain = \"marsh\"")
        .edit(
            "skills",
            "{ effect = \"footing\", curve = [[0, 0], [100, 60], [200, 100]] }",
            "{ effect = \"footing\", curve = [[0, 0], [100, 50]] }",
        )
        .edit(
            "skills",
            "{ effect = \"steady_ease\", curve = [[0, 0], [100, 50], [200, 75]] }",
            "{ effect = \"steady_ease\", curve = [[0, 0], [100, 50]] }",
        )
        .edit(
            "skills",
            "{ on = \"rough_step\", chance = 25 }",
            "{ on = \"rough_step\", chance = 100 }",
        )
        .edit(
            "skills",
            "{ on = \"staggered\", chance = 60 }",
            "{ on = \"staggered\", chance = 100 }",
        )
}

fn world(balance: Option<u8>) -> World {
    let mut w = yard().world();
    trained(&mut w, "balance", balance);
    w
}

fn price(w: &World, terrain: &str) -> i64 {
    let id = w.content().terrain_id(terrain).expect("terrain");
    w.step_price(w.player_id(), w.content().terrain(id), false)
}

#[test]
fn balance_spares_its_part_of_rough_ground_and_none_of_water() {
    let (without, with) = (world(None), world(Some(100)));
    let plain = price(&without, "floor");
    assert_eq!(price(&with, "floor"), plain);
    for (terrain, spared) in [
        ("bush", true),
        ("reeds", true),
        ("rubble", true),
        ("water", false),
        ("marsh", false),
    ] {
        let dear = price(&without, terrain);
        assert!(dear > plain, "{terrain} slows");
        let left = if spared { (dear + plain) / 2 } else { dear };
        assert_eq!(price(&with, terrain), left, "{terrain}");
    }
}

#[test]
fn the_overworld_is_no_rough_ground() {
    let w = yard().world_of("world");
    let bush = w.content().terrain_id("bush").expect("bush");
    assert!(!w.rough_step(w.content().terrain(bush)));
}

#[test]
fn a_step_onto_rough_ground_marks_balance() {
    let mut w = world(Some(10));
    // Floor, bush, rubble, reeds, water, marsh.
    let marks = [(); 6].map(|()| {
        run(&mut w, "move:E");
        skill_marks(&w, "balance").expect("trained")
    });
    assert_eq!(marks, [0, 1, 2, 3, 3, 3]);
}

#[test]
fn the_untrained_get_no_marks() {
    let mut w = world(None);
    run(&mut w, "move:E*2");
    assert_eq!(skill_marks(&w, "balance"), None);
}

#[test]
fn balance_eases_what_a_stagger_adds_and_no_other_slowing() {
    let (without, with) = (world(None), world(Some(100)));
    let cost = |w: &World, id: &str| w.status_cost(w.player_id(), status(w, id));
    let staggered = status(&without, "staggered");
    let whole = without.content().status(staggered).cost;
    assert!(whole > 100);
    assert_eq!(cost(&without, "staggered"), whole);
    assert_eq!(cost(&with, "staggered"), 100 + (whole - 100) / 2);
    assert!(cost(&without, "sluggish") > 100);
    assert_eq!(cost(&with, "sluggish"), cost(&without, "sluggish"));
}

#[test]
fn an_action_taken_staggered_marks_balance_and_the_stagger_wears_off() {
    let mut w = world(Some(10));
    // Given between the player's actions, as a creature's blow does, not during one.
    w.acting = None;
    let me = w.state.player;
    crate::test_support::afflict(&mut w, me, "staggered", 1);
    run(&mut w, "move:E");
    assert_eq!(severity(&w, w.state.player, "staggered"), None);
    assert_eq!(skill_marks(&w, "balance"), Some(1));
    run(&mut w, "move:W");
    assert_eq!(skill_marks(&w, "balance"), Some(1), "no longer staggered");
}
