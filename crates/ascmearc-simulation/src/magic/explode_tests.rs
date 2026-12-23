//! The exploding item-level roll (`magic/loot.rs` `item_level`, the table
//! `content::Explode`, the chance `[item] explode` of `data/loot_sources.toml`).

use super::loot::{self, Origin, Spec};
use crate::content::{Content, ContentFiles, Explode};
use crate::rng::Rng;
use crate::test_support::{builtin, rigged_stream};

/// How many of `rolls` finds of `origin` at `level` came out at each number of steps higher.
fn histogram(content: &Content, origin: Origin, level: u8, rolls: u32) -> Vec<u32> {
    let mut steps = vec![0u32; 64];
    let mut rng = Rng::stream(7, "explode/test");
    for _ in 0..rolls {
        let got = loot::item_level(content, &Spec::new(origin, level), &mut rng);
        steps[usize::from(got - level)] += 1;
    }
    steps
}

/// The shipped chance is 1 in 4, so each step's share of the 2^32 draws is exactly
/// `2^32 / 4^k`, down to the last whole one, step 16; step 17's would round to 0.
#[test]
fn the_table_holds_every_step_whose_share_is_above_zero() {
    let content = builtin();
    let explode = &content.loot_sources().explode;
    assert_eq!(explode.per_mille, 250);
    assert_eq!(explode.deepest(), 16);
    for k in 0..=16 {
        assert_eq!(explode.reach(k), 1u64 << (32 - 2 * k), "step {k}");
    }
    assert_eq!(explode.reach(17), 0);
    // Any chance: the deepest step is the last with a share, the next one has none.
    for per_mille in [1, 100, 333, 500, 900, 999] {
        let table = Explode::new(per_mille);
        let deepest = table.deepest();
        assert!(table.reach(deepest) > 0, "{per_mille}");
        assert_eq!(table.reach(deepest + 1), 0, "{per_mille}");
        // Falling (never rising: far down the tail two steps may round to one share).
        for k in 1..=deepest {
            assert!(table.reach(k) <= table.reach(k - 1), "{per_mille} {k}");
        }
    }
    assert_eq!(Explode::new(0).deepest(), 0);
    // A draw reaches exactly the steps whose share it falls under.
    assert_eq!(explode.steps(u32::MAX), 0);
    assert_eq!(explode.steps((1 << 30) - 1), 1);
    assert_eq!(explode.steps(1 << 30), 0);
    assert_eq!(explode.steps(0), 16);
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

/// One draw a find, whatever it reaches: the rest of a find's stream stays where it was.
#[test]
fn the_roll_is_one_draw_and_the_same_for_the_same_stream() {
    let content = builtin();
    for seed in 0..200 {
        let mut rng = Rng::stream(seed, "explode/one");
        let mut one = rng.clone();
        one.next_u32();
        let level = loot::item_level(&content, &Spec::new(Origin::Chest, 9), &mut rng);
        assert_eq!(rng, one, "seed {seed}");
        let mut again = Rng::stream(seed, "explode/one");
        let same = loot::item_level(&content, &Spec::new(Origin::Chest, 9), &mut again);
        assert_eq!(level, same, "seed {seed}");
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

/// What a find is made into at an item level past every table (55) is a valid item, made at
/// that level (an invariant of each find).
#[test]
fn a_find_past_the_highest_table_is_a_valid_item() {
    let content = builtin();
    let spec = Spec::new(Origin::Floor, 55).grade(super::LootGrade::Magic);
    let mut found = std::collections::BTreeSet::new();
    for seed in 0..100 {
        let mut rng = Rng::stream(seed, "explode/55");
        let stack = loot::find(
            content.view(""),
            &spec,
            &loot::Finder::NONE,
            &mut found,
            &mut rng,
        )
        .unwrap_or_else(|| panic!("seed {seed}: nothing found at item level 55"));
        let m = stack.magic().expect("magic");
        if m.unique.is_none() {
            assert!(m.level >= 55, "seed {seed}: made at {}", m.level);
        }
        m.check(content.object(stack.object), &content)
            .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    }
}

/// The chance is data: 0 never rises, and 1000 or more is refused.
#[test]
fn the_chance_is_data() {
    let load = |chance: &str| {
        let mut files = ContentFiles::builtin();
        files.replace_in_table("loot_sources", "explode = 250", chance);
        Content::load(&files).map_err(|e| e.message)
    };
    let never = load("explode = 0").expect("loads");
    assert_eq!(histogram(&never, Origin::Floor, 5, 2_000)[0], 2_000);
    let err = load("explode = 1000").unwrap_err();
    assert!(err.contains("`item.explode`"), "{err}");
}
