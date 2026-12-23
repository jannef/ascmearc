//! The exploding item-level roll (`magic/loot.rs` `item_level`, the table
//! `content::Explode`, the chance `[item] explode` of `data/loot_sources.toml`).

use super::loot::{self, Origin, Spec};
use crate::content::Explode;
use crate::rng::Rng;
use crate::test_support::{UNEXPLODED, builtin, refused, rigged_stream};

/// Each step's share of the 2^32 draws is the last one's times the chance, as far as it is above
/// 0, and a draw reaches the steps whose share it falls under. A chance of 0 has no step.
#[test]
fn a_draw_reaches_every_step_whose_share_it_falls_under() {
    let quarter = Explode::new(250);
    for k in 0..=16 {
        assert_eq!(quarter.reach(k), 1u64 << (32 - 2 * k), "step {k}");
    }
    assert_eq!((quarter.deepest(), quarter.reach(17)), (16, 0));
    for (draw, steps) in [(u32::MAX, 0), (1 << 30, 0), ((1 << 30) - 1, 1), (0, 16)] {
        assert_eq!(quarter.steps(draw), steps, "{draw}");
    }
    assert_eq!(
        (Explode::new(0).deepest(), Explode::new(0).steps(0)),
        (0, 0)
    );
}

/// A find of a row that explodes is raised by the steps its one draw reaches (`Explode::steps`):
/// none, one, two, three, each rigged. How often each comes, the data's chance compounded, is a
/// balance probe (`cargo xtask balance --only loot_item_level_raised`).
#[test]
fn a_find_rises_by_the_steps_its_draw_reaches() {
    let content = builtin();
    let explode = &content.loot_sources().explode;
    for steps in 0..4 {
        let mut rng = rigged_stream("explode", |r| explode.steps(r.next_u32()) == steps);
        let got = loot::item_level(&content, &Spec::new(Origin::Floor, 5), &mut rng);
        assert_eq!(got, 5 + steps as u8, "{steps} steps");
    }
}

/// A draw that reaches a step: the stream every row is handed in the two tests below.
fn rising() -> Rng {
    let content = builtin();
    let explode = &content.loot_sources().explode;
    rigged_stream("explode", |r| explode.steps(r.next_u32()) > 0)
}

/// Every row that says `explode` rises on a draw that reaches a step.
#[test]
fn a_row_that_explodes_rises_on_a_rising_draw() {
    let content = builtin();
    for origin in Origin::ALL.into_iter().filter(|o| o.rule(&content).explode) {
        let got = loot::item_level(&content, &Spec::new(origin, 5), &mut rising());
        assert!(got > 5, "{origin:?}");
    }
}

/// A row that does not say `explode` keeps its level on the same draw, and draws nothing.
#[test]
fn a_row_that_does_not_explode_draws_nothing_and_keeps_its_level() {
    let content = builtin();
    for origin in Origin::ALL
        .into_iter()
        .filter(|o| !o.rule(&content).explode)
    {
        let mut rng = rising();
        let got = loot::item_level(&content, &Spec::new(origin, 5), &mut rng);
        assert_eq!((got, rng), (5, rising()), "{origin:?}");
    }
}

/// No cap at the item level 40 tables end at: a find of item level 40 still rises on a rising
/// draw.
#[test]
fn a_find_of_item_level_40_still_rises() {
    let content = builtin();
    let got = loot::item_level(&content, &Spec::new(Origin::Floor, 40), &mut rising());
    assert!(got > 40, "{got}");
}

/// One draw a find, whatever it reaches: the rest of a find's stream stays where it was.
#[test]
fn the_roll_is_one_draw() {
    let mut rng = rising();
    let mut one = rng.clone();
    one.next_u32();
    loot::item_level(&builtin(), &Spec::new(Origin::Chest, 9), &mut rng);
    assert_eq!(rng, one);
}

/// Every base item is made at an item level past every table (55) as a valid magic item.
#[test]
fn an_item_made_past_the_highest_table_is_valid() {
    let content = builtin();
    let spec = Spec::new(Origin::Floor, 55).grade(super::LootGrade::Magic);
    let mut rng = Rng::stream(1, "explode/55");
    for (object, _) in loot::bases(&content, &spec) {
        let stack = loot::make(&content, &spec, object, 1, &loot::Finder::NONE, &mut rng);
        let (magic, def) = (stack.magic().expect("magic"), content.object(object));
        assert_eq!(magic.level, 55);
        magic
            .check(def, &content)
            .unwrap_or_else(|e| panic!("{}: {e}", def.id));
    }
}

/// With a chance of 0 nothing rises and nothing is drawn; one of 1000, always higher, is refused.
#[test]
fn a_chance_of_0_draws_nothing_and_one_of_1000_is_refused() {
    let mut rng = rising();
    let got = loot::item_level(&UNEXPLODED, &Spec::new(Origin::Floor, 5), &mut rng);
    assert_eq!((got, rng), (5, rising()));
    refused(&[(
        "loot_sources",
        "explode = 250",
        "explode = 1000",
        "`item.explode`",
    )]);
}
