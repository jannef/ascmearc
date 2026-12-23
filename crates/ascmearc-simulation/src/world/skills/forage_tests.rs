//! Foraging: only those trained in Survival may forage, only in the
//! wild (the overworld's land and its local areas, never water, a town, or a dungeon); a forage
//! takes its time, then finds food by the ground's chance plus Survival, fresh, into the pack;
//! refusals take none; it trains Survival; replays verify.

use super::forage::{find, food};
use crate::ability::{Ability, Unavailable};
use crate::content::{ForageGround, Landscape, ObjectId};
use crate::dice::Dice;
use crate::skills::Effect;
use crate::test_support::{
    Scene, carried, drawing, draws, last_text, plain_marks, refuses, replays_and_saves, rig_all_at,
    run, scene, skill_marks, times_said_part, trained, world,
};
use crate::world::*;

/// A wood of the overworld where nobody comes by, one kind of food and one herb in it.
fn wood() -> Scene {
    scene("fff\nf@f\nfff")
        .level("kind = \"overworld\"")
        .legend('f', "terrain = \"forest\"")
        .legend('@', "terrain = \"forest\"")
        .file(
            "data/forage.toml",
            "seconds = 600\n[[ground]]\nlandscape = \"forest\"\nchance = 40\ncount = \"2\"\n\
             finds = [{ object = \"apple\", weight = 1 }]\n\
             herbs = [{ object = \"vervain\", weight = 1 }]\n",
        )
        .edit(
            "skills",
            "{ on = \"forage\", chance = 150 }",
            "{ on = \"forage\", chance = 100 }",
        )
        .without_encounters()
        .without_weather()
        .without_hunger()
}

/// The player in [`wood`], trained in Survival and Herbalism at these.
fn forager(survival: Option<u8>, herbalism: Option<u8>) -> World {
    let mut w = wood().world();
    trained(&mut w, "survival", survival);
    trained(&mut w, "herbalism", herbalism);
    w
}

/// Rigs the draws of the forage begun now: each stream's first `below(100)`.
fn rig_forage<const N: usize>(w: &mut World, labels: [&str; N], drawn: [u32; N]) {
    let ends = w.state.time.seconds() + u64::from(w.content().forage().seconds);
    rig_all_at(w, ends, labels, |streams| {
        (streams.into_iter().zip(drawn)).all(|(mut rng, d)| rng.below(100) == d)
    });
}

const FOOD: &str = "forage/food/player";
const HERBS: &str = "forage/herbs/player";

fn forage_in_menu(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Forage)
        .map(|a| a.unavailable)
}

/// What a forage at `p` would search.
fn ground(w: &World, p: Pos) -> Option<Landscape> {
    let run = (w.state.campaign.as_str(), w.state.seed);
    forage_ground(w.content(), run, w.state.current(), p).map(|g| g.landscape)
}

#[test]
fn a_find_comes_by_its_chance_and_its_weight() {
    let (apple, berry) = (ObjectId(1), ObjectId(2));
    let finds = [(apple, 1), (berry, 3)];
    for (chance, drawn, weight, found) in [
        (40, 39, 0, Some(apple)),
        (40, 39, 1, Some(berry)),
        (40, 39, 3, Some(berry)),
        (40, 40, 0, None),
        (-5, 0, 0, None),
        (140, 99, 0, Some(apple)),
    ] {
        let mut rng = drawing("find", &[(100, drawn), (4, weight)]);
        assert_eq!(
            find(chance, &finds, &mut rng),
            found,
            "{chance}, {drawn}, {weight}"
        );
    }
}

#[test]
fn food_is_found_by_the_grounds_chance_and_survivals_at_the_grounds_count() {
    let apple = ObjectId(1);
    let ground = ForageGround {
        landscape: Landscape::Forest,
        chance: 40,
        count: Dice::of(1, 3),
        finds: vec![(apple, 1)],
        herbs: Vec::new(),
    };
    for (bonus, drawn, die, found) in [
        (0, 39, 0, Some((apple, 1))),
        (0, 39, 2, Some((apple, 3))),
        (0, 40, 0, None),
        (20, 59, 0, Some((apple, 1))),
        (20, 60, 0, None),
    ] {
        let mut rng = drawing("food", &[(100, drawn), (1, 0), (3, die)]);
        assert_eq!(
            food(&ground, bonus, &mut rng),
            found,
            "{bonus}, {drawn}, {die}"
        );
    }
}

#[test]
fn only_those_trained_in_survival_may_forage() {
    let mut w = forager(None, None);
    assert_eq!(forage_in_menu(&w), None, "untrained: not in the menu");
    refuses(
        &mut w,
        "forage",
        "You do not know how to live off the land.",
    );
    trained(&mut w, "survival", Some(0));
    assert_eq!(forage_in_menu(&w), Some(None), "trained at 0: listed");
    let survival = w.content().skill_id("survival").expect("Survival");
    assert!(
        !(w.perception().abilities().iter())
            .any(|a| matches!(a.ability, Ability::Skill(id) if id == survival)),
        "Survival is listed as its use, not as a skill"
    );
}

#[test]
fn foraging_is_refused_out_of_the_wild() {
    let mut w = scene("####\n#@.#\n####").world();
    trained(&mut w, "survival", Some(20));
    assert_eq!(forage_in_menu(&w), Some(Some(Unavailable::NotHere)));
    refuses(&mut w, "forage", "There is nothing to forage here.");
}

#[test]
fn a_local_area_forages_as_its_overworld_cell() {
    let w = world("forest");
    let here = ground(&w, w.player_pos());
    assert!(
        matches!(here, Some(Landscape::Forest | Landscape::DenseForest)),
        "{here:?}"
    );
}

#[test]
fn the_overworld_forages_by_the_land_underfoot_and_never_a_road_or_water() {
    let w = scene("@rwe")
        .level("kind = \"overworld\"")
        .legend('@', "terrain = \"forest\"")
        .legend('r', "terrain = \"road\"")
        .legend('w', "terrain = \"lake\"")
        .legend('e', "terrain = \"hills\"")
        .world();
    let found: Vec<_> = (0..4).map(|x| ground(&w, Pos::new(x, 0))).collect();
    assert_eq!(
        found,
        [Some(Landscape::Forest), None, None, Some(Landscape::Hills)]
    );
}

#[test]
fn water_in_a_local_area_is_never_foraged() {
    let mut w = world("forest");
    let here = w.player_pos();
    assert!(ground(&w, here).is_some(), "dry, it is");
    let water = w.content().terrain_id("shallow_water").expect("water");
    w.set_terrain(here, water);
    assert_eq!(ground(&w, here), None);
}

#[test]
fn a_forage_that_finds_food_takes_its_time_and_the_food_is_fresh() {
    let mut w = forager(Some(0), None);
    rig_forage(&mut w, [FOOD], [39]);
    let start = w.state.time;
    run(&mut w, "forage");
    let spent = w.state.time.since(start).as_seconds();
    assert_eq!(spent, u64::from(w.content().forage().seconds));
    assert_eq!(last_text(&w), "You gather 2 apples.");
    let apple = crate::test_support::object(&w, "apple");
    let found = (w.state.player().inventory.iter()).find(|s| s.object == apple);
    let found = found.expect("in the pack");
    assert_eq!((found.count, found.died()), (2, Some(w.state.time)));
}

#[test]
fn a_forage_that_found_nothing_may_be_tried_again_at_once() {
    let mut w = forager(Some(0), None);
    rig_forage(&mut w, [FOOD], [40]);
    run(&mut w, "forage");
    assert_eq!(carried(&w, "apple"), 0);
    assert_eq!(last_text(&w), "You find nothing worth eating.");
    let out = &run(&mut w, "forage")[0];
    assert!(out.took_turn && !out.elapsed.is_zero());
}

#[test]
fn survival_adds_its_forage_effect_to_the_grounds_chance() {
    let master = forager(Some(100), None);
    let bonus = master
        .state
        .player()
        .skill_effect(master.content(), Effect::Forage);
    let chance = 40 + bonus.unsigned_abs();
    assert!(bonus > 0 && chance < 100, "{chance}");
    for (drawn, apples) in [(chance - 1, 2), (chance, 0)] {
        let mut w = master.clone();
        rig_forage(&mut w, [FOOD], [drawn]);
        run(&mut w, "forage");
        assert_eq!(carried(&w, "apple"), apples, "{drawn} under {chance}");
    }
}

#[test]
fn a_herbalist_finds_a_herb_besides_by_herbalisms_chance() {
    let herbalist = forager(Some(0), Some(100));
    let chance = herbalist
        .state
        .player()
        .skill_effect(herbalist.content(), Effect::Herbs);
    let chance = chance.unsigned_abs();
    assert!((1..100).contains(&chance), "{chance}");
    for (drawn, herbs) in [(chance - 1, 1), (chance, 0)] {
        let mut w = herbalist.clone();
        rig_forage(&mut w, [FOOD, HERBS], [39, drawn]);
        run(&mut w, "forage");
        assert_eq!(carried(&w, "vervain"), herbs, "{drawn} under {chance}");
        assert_eq!(
            times_said_part(&w, "Your eye for herbs finds "),
            herbs as usize
        );
    }
}

#[test]
fn nothing_is_drawn_for_herbs_untrained_or_when_no_food_was_found() {
    let drawn = |herbalism, food| {
        let mut w = forager(Some(0), herbalism);
        rig_forage(&mut w, [FOOD], [food]);
        let before = draws(&w);
        run(&mut w, "forage");
        draws(&w) - before
    };
    let untrained = drawn(None, 39);
    assert_eq!(drawn(Some(100), 39), untrained + 1, "trained");
    assert_eq!(drawn(Some(100), 40), drawn(None, 40), "no food");
}

#[test]
fn a_forage_marks_survival_and_herbalism_and_a_refused_one_nothing() {
    let marks = |w: &World| (skill_marks(w, "survival"), skill_marks(w, "herbalism"));
    let mut w = forager(Some(10), Some(10));
    plain_marks(&mut w);
    run(&mut w, "forage");
    assert_eq!(marks(&w), (Some(1), Some(1)));
    let road = w.content().terrain_id("road").expect("a road");
    w.set_terrain(w.player_pos(), road);
    refuses(&mut w, "forage", "There is nothing to forage here.");
    assert_eq!(marks(&w), (Some(1), Some(1)));
}

#[test]
fn a_forage_replays_and_saves() {
    let w = wood().character("human,ranger").world();
    let start = w.state.time;
    let (w, _) = replays_and_saves(w, "forage forage move:N forage");
    let spent = w.state.time.since(start).as_seconds();
    assert!(spent > 3 * u64::from(w.content().forage().seconds));
}
