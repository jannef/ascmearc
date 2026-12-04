//! The exploding item-level roll (#2784; `magic/loot.rs` `item_level`, the table
//! `content::Explode`, the chance `[item] explode` of `data/loot_sources.toml`).

use super::loot::{self, Origin, Spec};
use crate::content::{Content, ContentFiles, Explode};
use crate::rng::Rng;
use crate::test_support::builtin;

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

/// Over many finds the steps are geometric at the data's chance: about 75% none, 18.75% one,
/// 4.7% two, 1.2% three, each step a fresh 1 in 4 (each count within 5 standard deviations).
#[test]
fn the_steps_are_geometric_at_the_datas_chance() {
    let content = builtin();
    let rolls = 200_000u32;
    let steps = histogram(&content, Origin::Floor, 5, rolls);
    for k in 0..6 {
        let p = 0.75 * 0.25f64.powi(k as i32);
        let want = f64::from(rolls) * p;
        let sigma = (f64::from(rolls) * p * (1.0 - p)).sqrt();
        let got = f64::from(steps[k]);
        assert!(
            (got - want).abs() <= 5.0 * sigma.max(1.0),
            "step {k}: {got} of {rolls}, want about {want:.0}: {steps:?}"
        );
    }
    // Every row that says `explode` rolls so; no other draws or rises.
    for origin in Origin::ALL {
        let rule = origin.rule(&content);
        let mut rng = Rng::stream(3, "explode/rows");
        let before = rng.clone();
        let raised = (0..400)
            .map(|_| loot::item_level(&content, &Spec::new(origin, 5), &mut rng))
            .any(|l| l > 5);
        assert_eq!(raised, rule.explode, "{origin:?}");
        if !rule.explode {
            assert_eq!(rng, before, "{origin:?} draws nothing");
        }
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

/// No cap at the item level 40 tables end at: a find of item level 40 still rises, and what it
/// is made into at an item level past every table (55) is a valid item.
#[test]
fn the_roll_goes_past_the_highest_table_and_makes_valid_items() {
    let content = builtin();
    let steps = histogram(&content, Origin::Floor, 40, 4_000);
    assert!(steps[1..].iter().sum::<u32>() > 600, "{steps:?}");
    let spec = Spec::new(Origin::Floor, 55);
    let mut found = std::collections::BTreeSet::new();
    let mut magic = 0;
    for seed in 0..400 {
        let mut rng = Rng::stream(seed, "explode/55");
        let Some(stack) = loot::find(&content, &spec, &loot::Finder::NONE, &mut found, &mut rng)
        else {
            panic!("seed {seed}: nothing found at item level 55");
        };
        if let Some(m) = stack.magic() {
            magic += 1;
            if m.unique.is_none() {
                assert!(m.level >= 55, "seed {seed}: made at {}", m.level);
            }
            let def = content.object(stack.object);
            m.check(def, &content)
                .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        }
    }
    assert!(magic > 0);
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
