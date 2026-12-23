//! Swim (`step_price`, `wade`, `world/levels/ice.rs`): wading made cheaper, and a
//! plunge through the ice halved by a check.

use crate::combat::{HIGHEST, roll_natural};
use crate::rng::Rng;
use crate::test_support::{
    Scene, draws, edge, hp_lost, peek, rig_each, run, scene, skill_marks, take, texts, trained,
};
use crate::world::*;

const THIN: Pos = Pos::new(2, 2);

/// Wading ground in a row over thin ice. Swim spares half of what wading adds at 100, and a
/// wading step's mark is certain.
fn pond() -> Scene {
    scene("########\n#@.~,mb#\n#.t~~~~#\n########")
        .level("temperature = -5")
        .legend('~', "terrain = \"water\"")
        .legend(',', "terrain = \"shallow_water\"")
        .legend('m', "terrain = \"marsh\"")
        .legend('b', "terrain = \"bush\"")
        .legend('t', "terrain = \"water\", ice = 20")
        .edit(
            "skills",
            "{ effect = \"wade\", curve = [[0, 0], [100, 60], [200, 100]] }",
            "{ effect = \"wade\", curve = [[0, 0], [100, 50]] }",
        )
        .edit(
            "skills",
            "{ on = \"wade\", chance = 25 }",
            "{ on = \"wade\", chance = 100 }",
        )
}

fn world(swim: Option<u8>) -> World {
    let mut w = pond().world();
    trained(&mut w, "swim", swim);
    w
}

fn price(w: &World, terrain: &str) -> i64 {
    let id = w.content().terrain_id(terrain).expect("terrain");
    w.step_price(w.player_id(), w.content().terrain(id), false)
}

#[test]
fn swim_spares_its_part_of_wading_and_of_nothing_else() {
    let (without, with) = (world(None), world(Some(100)));
    let plain = price(&without, "floor");
    assert_eq!(price(&with, "floor"), plain);
    for (terrain, spared) in [
        ("water", true),
        ("running_water", true),
        ("shallow_water", true),
        ("marsh", true),
        ("deep_water", true),
        ("bush", false),
    ] {
        let dear = price(&without, terrain);
        assert!(dear > plain, "{terrain} slows");
        let left = if spared { (dear + plain) / 2 } else { dear };
        assert_eq!(price(&with, terrain), left, "{terrain}");
    }
}

#[test]
fn swim_never_goes_past_the_talents_that_spare_all_of_it() {
    for (talent, terrain) in [
        ("strong_swimmer", "water"),
        ("strong_swimmer", "deep_water"),
        ("undertow", "water"),
        ("undertow", "deep_water"),
        ("swimmer", "deep_water"),
    ] {
        for swim in [None, Some(100)] {
            let mut w = world(swim);
            take(&mut w, talent);
            let row = format!("{talent}, {terrain}, {swim:?}");
            assert_eq!(price(&w, terrain), price(&w, "floor"), "{row}");
        }
    }
}

#[test]
fn a_journey_on_the_overworld_is_none_of_swims_business() {
    let mut w = pond().world_of("world");
    trained(&mut w, "swim", None);
    let plain = price(&w, "marsh");
    trained(&mut w, "swim", Some(200));
    assert_eq!(price(&w, "marsh"), plain);
    let marsh = w.content().terrain_id("marsh").expect("marsh");
    w.wade(marsh, 1);
    assert_eq!(skill_marks(&w, "swim"), Some(0), "no mark on the map");
}

#[test]
fn a_wading_step_marks_swim() {
    let mut w = world(Some(10));
    // Dry floor, water, shallow water, marsh, and a bush, slow as it is.
    let marks = [(); 5].map(|()| {
        run(&mut w, "move:E");
        skill_marks(&w, "swim").expect("trained")
    });
    assert_eq!(marks, [0, 1, 2, 3, 3]);
}

#[test]
fn wading_marks_the_trained_alone_and_one_who_wades_free_too() {
    for (swim, free, marks) in [(None, false, None), (Some(10), true, Some(1))] {
        let mut w = world(swim);
        if free {
            take(&mut w, "strong_swimmer");
        }
        let water = w.content().terrain_id("water").expect("water");
        let training = w.state.training.clone();
        w.wade(water, 1);
        assert_eq!(skill_marks(&w, "swim"), marks, "{swim:?}");
        assert_eq!(
            w.state.training == training,
            swim.is_none(),
            "{swim:?}: drawn"
        );
    }
}

/// The world with a plunge of at least 2 (a harm to halve) coming and, for the trained, its check
/// made at its edge or failed by one; and what the plunge rolls.
fn plunging(swim: Option<u8>, made: bool) -> (World, i32) {
    let mut w = world(swim);
    let water = w.content().terrain_id("water").expect("water");
    let plunge = w.content().terrain(water).freeze.expect("freezes").plunge;
    let modifier = super::swim::stroke(w.content(), w.state.player());
    let natural = edge(made, modifier, w.content().tuning().plunge.difficulty);
    let checked = |r: &mut Rng| roll_natural(r) == natural;
    let harms = |r: &mut Rng| plunge.roll(r) >= 2;
    let labels = ["ice/plunge/player", "ice/afloat/player"];
    rig_each(&mut w, &[(labels[0], &harms), (labels[1], &checked)]);
    let rolled = plunge.roll(&mut peek(&w, labels[0]));
    (w, rolled)
}

const KEPT: &str = "You keep your head, and the cold bites less deep.";

#[test]
fn a_plunge_asks_the_trained_a_check_that_made_halves_its_harm() {
    for (swim, made, drawn) in [(None, true, 1), (Some(100), true, 2), (Some(100), false, 2)] {
        let (mut w, rolled) = plunging(swim, made);
        let (hurt, before) = (hp_lost(&w, w.state.player), draws(&w));
        let training = w.state.training.clone();
        w.fall_in(w.state.player, THIN, &mut Vec::new());
        let row = format!("{swim:?}, {made}");
        let kept = swim.is_some() && made;
        let harm = if kept { rolled / 2 } else { rolled };
        assert_eq!(hp_lost(&w, w.state.player) - hurt, harm, "{row}");
        assert_eq!(draws(&w), before + drawn, "{row}");
        assert_eq!(texts(&w).iter().any(|t| t == KEPT), kept, "{row}");
        assert_eq!(skill_marks(&w, "swim"), swim.map(|_| 4), "{row}");
        assert_eq!(w.state.training == training, swim.is_none(), "{row}");
    }
}

#[test]
fn one_a_plunge_cannot_harm_asks_no_check() {
    let mut w = world(Some(100));
    take(&mut w, "swimmer");
    let (hp, before) = (w.state.player().hp, draws(&w));
    w.fall_in(w.state.player, THIN, &mut Vec::new());
    assert_eq!(w.state.player().hp, hp);
    assert_eq!(draws(&w), before);
    assert_eq!(skill_marks(&w, "swim"), Some(0));
}

#[test]
fn walking_onto_thin_ice_plunges_then_asks_the_check() {
    // Ice this thin holds nobody.
    let mut w = world(Some(200));
    crate::test_support::rig(&mut w, "ice/afloat/player", |r| roll_natural(r) == HIGHEST);
    run(&mut w, "move:SE");
    assert_eq!(w.player_pos(), THIN);
    let plunge = "The ice cracks beneath you and you plunge into the freezing water!";
    crate::test_support::said_in_order(&w, plunge, KEPT);
    assert_eq!(
        skill_marks(&w, "swim"),
        Some(1 + 4),
        "the wading's, the check's"
    );
}
