//! The potion and wand affixes' hooks, each
//! read where the matching talent's is: of the Alchemist's `potion_kept` in
//! [`Actor::potion_kept`] (beside Thrifty drinker's, which `take_draught` reads), of Wands'
//! `wand_rungs` in [`Actor::spell_mods`] (beside Wand mastery's). The tests bring fixture
//! affixes with ranges of their own, as `world/items/affix_spell_tests.rs` does.

use crate::test_support::{
    affixed, at_the_edge, carried, draws, run, scene, take, times_said, wear,
};
use crate::world::*;

const KEPT: &str = "There is enough left in the flask for another draught.";

/// Fixture affixes, one per effect, with ranges wide enough for every test.
const AFFIXES: &str = r#"
[[suffix]]
id = "fixture_of_the_alchemist"
name = "of the Alchemist"
effect = "potion_kept"
category = "potions"
bases = ["ring", "amulet", "gloves"]
tiers = [{ level = 1, min = 1, max = 50 }]

[[suffix]]
id = "fixture_of_wands"
name = "of Wands"
effect = "wand_rungs"
category = "wand_rungs"
bases = ["gloves", "ring"]
tiers = [{ level = 1, min = 1, max = 5 }]
"#;

/// Thrifty drinker at a sure chance, its file replaced.
const SURE_DRINKER: &str = "[[talent]]\nid = \"thrifty_drinker\"\nname = \"Thrifty drinker\"\n\
     tree = \"delver\"\ndescription = \"x\"\n\
     effects = [{ kind = \"potion_kept\", chance = 100 }]\nsystems = [\"potions\"]\n";

/// A lit hall, the player carrying thirty potions of antidote (a cure: no dice, so the only
/// draw a drink makes is the keep's), with the fixture affixes; Thrifty drinker sure when
/// `sure`.
fn world(sure: bool) -> World {
    let mut place = scene("#####\n#@..#\n#####")
        .start("carry = [\"potion_of_antidote*30\"]")
        .file("data/affixes/zz_draught_fixture.toml", AFFIXES);
    if sure {
        place = place.file("data/talents/thrifty_drinker.toml", SURE_DRINKER);
    }
    place.seed(7).world()
}

/// The player puts on one `object` with the affix `id` at `value`, unidentified (affixes work
/// all the same).
fn puts_on(w: &mut World, object: &str, id: &str, value: i32) {
    let stack = affixed(w.content(), object, &[(id, value)]);
    let me = w.player_id();
    wear(w, me, stack);
}

fn kept(w: &World) -> u8 {
    w.state.player().potion_kept(w.content())
}

#[test]
fn a_drink_with_no_keep_chance_draws_nothing() {
    let mut w = world(false);
    assert_eq!(kept(&w), 0);
    let rng = draws(&w);
    run(&mut w, "eat:a");
    assert_eq!(draws(&w), rng, "no chance, no draw");
    assert_eq!(carried(&w, "potion_of_antidote"), 29);
}

/// The hall with an unidentified ring of the Alchemist at 40 worn.
fn alchemists() -> World {
    let mut w = world(false);
    puts_on(&mut w, "iron_ring", "fixture_of_the_alchemist", 40);
    w
}

#[test]
fn of_the_alchemist_keeps_the_potion_and_says_so_by_its_chance() {
    let w = alchemists();
    assert_eq!(kept(&w), 40);
    let drink = |w: &mut World| {
        run(w, "eat:a");
        (carried(w, "potion_of_antidote"), times_said(w, KEPT))
    };
    at_the_edge(&w, "potion/kept/player", 40, drink, ((30, 1), (29, 0)));
}

#[test]
fn of_the_alchemist_taken_off_keeps_nothing_and_draws_nothing() {
    let mut w = alchemists();
    run(&mut w, "remove:left_ring");
    assert_eq!(kept(&w), 0, "taken off, the chance is gone");
    let rng = draws(&w);
    run(&mut w, "eat:a");
    assert_eq!(draws(&w), rng);
    assert_eq!(carried(&w, "potion_of_antidote"), 29);
}

#[test]
fn of_the_alchemist_adds_to_thrifty_drinker_and_never_past_the_cap() {
    let mut w = world(false);
    w.player_takes("thrifty_drinker", None);
    assert_eq!(kept(&w), 25, "the talent alone");
    puts_on(&mut w, "leather_gloves", "fixture_of_the_alchemist", 10);
    assert_eq!(kept(&w), 35);
    puts_on(&mut w, "jade_amulet", "fixture_of_the_alchemist", 30);
    let most = w.content().tuning().potion_kept.most;
    assert_eq!(kept(&w), most, "25 + 40 held to the cap");
}

#[test]
fn a_talent_above_the_cap_keeps_its_own_chance() {
    let mut w = world(true);
    w.player_takes("thrifty_drinker", None);
    puts_on(&mut w, "iron_ring", "fixture_of_the_alchemist", 30);
    assert_eq!(kept(&w), 100);
    run(&mut w, "eat:a*5");
    assert_eq!(carried(&w, "potion_of_antidote"), 30, "every one kept");
}

/// The rung the player zaps a wand of fireball at.
fn rung(w: &World) -> usize {
    let content = w.content();
    let fireball = content.object_id("wand_of_fireball").expect("a wand");
    let wand = content.object(fireball).wand.expect("a wand");
    let def = content.spell(wand.spell);
    let me = w.state.player();
    me.spell_rung(
        def,
        CastBy::Wand(wand.min_rung),
        &me.spell_mods(content, def),
    )
}

#[test]
fn of_wands_pieces_add_to_a_wands_rung_until_taken_off() {
    let mut w = world(false);
    let own = rung(&w);
    puts_on(&mut w, "iron_ring", "fixture_of_wands", 1);
    assert_eq!(rung(&w), own + 1);
    puts_on(&mut w, "leather_gloves", "fixture_of_wands", 2);
    assert_eq!(rung(&w), own + 3);
    run(&mut w, "remove:hands");
    assert_eq!(rung(&w), own + 1);
}

#[test]
fn of_wands_adds_to_wand_mastery_up_to_the_ladders_last_rung() {
    let mut w = world(false);
    puts_on(&mut w, "iron_ring", "fixture_of_wands", 1);
    let ring = rung(&w);
    take(&mut w, "wand_mastery");
    assert!(rung(&w) > ring);
    puts_on(&mut w, "leather_gloves", "fixture_of_wands", 100);
    let last = rung(&w);
    puts_on(&mut w, "iron_ring", "fixture_of_wands", 1);
    assert_eq!(rung(&w), last);
}
