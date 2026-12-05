//! The ladders to item level 40 (docs/design/item-level-40.md §12) and the trim (docs/design/
//! enchanting.md §12, E1), checked exactly: an affix is picked by its weight among those that may
//! roll there (each band's edges rigged), every tier rolled is one the item level reaches, and
//! a trimmed find keeps its rarity and fits its capacity. That the tiers reached roll flat (§4)
//! is `magic::tests::tiers_roll_flat_over_every_tier_the_item_level_reaches`'s. How many affixes
//! rares keep at each item level, a share over many finds, is a balance probe (`cargo xtask
//! balance --only loot_rare_kept`, docs/dev/balance.md), not a test.

use super::*;
use crate::rng::Rng;
use crate::test_support::{builtin, drawing};

const LEVELS: [u8; 6] = [1, 8, 16, 24, 32, 40];

/// The affixes of `kind` a pick on `def` at `level` draws among, by id as the pick orders
/// them, each with its weight (the first pick's, no category taken).
fn open<'c>(c: &'c Content, def: &ObjectDef, level: u8, kind: AffixKind) -> Vec<(&'c str, u32)> {
    let item = def.kind.expect("a base magic rolls on");
    let mut open: Vec<(&str, u32)> = (c.affixes().all().iter())
        .filter(|a| a.kind == kind && a.weight > 0 && a.tiers_at(level) > 0)
        .filter(|a| may_roll(c, a, item, def))
        .map(|a| (a.id.as_str(), a.weight))
        .collect();
    open.sort();
    open
}

/// Every affix of either kind a long sword may roll at item level 40 is picked on the first and
/// the last draw of its weight's band: so each takes its weight's share and no more.
#[test]
fn an_affix_is_picked_on_its_weights_band_among_those_that_may_roll() {
    let c = builtin();
    let sword = c.object(c.object_id("long_sword").expect("long sword"));
    for kind in [AffixKind::Prefix, AffixKind::Suffix] {
        let open = open(&c, sword, 40, kind);
        let total: u32 = open.iter().map(|(_, w)| w).sum();
        let mut from = 0;
        for (id, weight) in open {
            for draw in [from, from + weight - 1] {
                let rng = &mut drawing("affix pick", &[(total, draw)]);
                let got = loot::roll_affix(&c, rng, sword, 40, kind, &[]).expect("an affix");
                assert_eq!(got.id, id, "{kind:?} draw {draw} of {total}");
            }
            from += weight;
        }
    }
}

/// Every tier loot rolls is one the item level reaches, at every level of the ladder and past
/// its last (an invariant of each find).
#[test]
fn every_tier_loot_rolls_is_one_the_item_level_reaches() {
    // Without the exploding item level (#2784): the finds are of the level named.
    let c = crate::test_support::UNEXPLODED.clone();
    for level in LEVELS.into_iter().chain([60]) {
        let mut rng = Rng::stream(11, "shares");
        for _ in 0..300 {
            let found = crate::test_support::found(&c, &mut rng, level, LootGrade::Magic);
            for rolled in found
                .iter()
                .filter_map(|s| s.magic())
                .flat_map(|m| m.rolled(&c))
            {
                let reached = rolled.def.tier(rolled.tier).expect("tier").level;
                assert!(
                    reached <= level,
                    "level {level}: {} tier {}",
                    rolled.def.id,
                    rolled.tier
                );
            }
        }
    }
}

/// `n` magic or rare finds of floor loot at `level` short of the trim, from one stream.
fn untrimmed(c: &Content, level: u8, n: usize) -> Vec<crate::object::Stack> {
    let mut classes: Vec<crate::content::ItemClassId> = (c.object_defs().iter())
        .filter(|o| o.frequency > 0 && o.kind.is_some())
        .map(|o| o.class)
        .collect();
    classes.sort();
    classes.dedup();
    let mut rng = Rng::stream(13, "trim shares");
    let spec = loot::Spec::new(loot::Origin::Floor, level).classes(&classes);
    let mut made = Vec::new();
    while made.len() < n {
        let Some(base) = loot::base(c, &spec, &mut rng) else {
            continue;
        };
        let spec = spec.grade(LootGrade::Magic);
        let none = &loot::Finder::NONE;
        let stack = loot::make_unfinished(c, &spec, base, 1, none, &mut rng);
        if stack.magic().is_some() {
            made.push(stack);
        }
    }
    made
}

/// A trimmed find holds at least one affix and at most its capacity (an invariant of each).
#[test]
fn a_trimmed_find_keeps_one_affix_to_its_capacity() {
    let c = builtin();
    let mut rng = Rng::stream(14, "trim");
    for level in LEVELS {
        for made in untrimmed(&c, level, 100) {
            let cap = usize::from(capacity(&made, &c));
            let done = loot::finished(&c, &mut rng, made);
            let kept = done.magic().map_or(0, |m| m.affixes.len());
            assert!((1..=cap).contains(&kept), "level {level}: {kept} of {cap}");
        }
    }
}

/// The trim keeps a find's rarity (an invariant of each).
#[test]
fn the_trim_keeps_the_rarity() {
    let c = builtin();
    let mut rng = Rng::stream(14, "trim");
    for level in LEVELS {
        for made in untrimmed(&c, level, 100) {
            let was = made.rarity();
            assert_eq!(
                loot::finished(&c, &mut rng, made).rarity(),
                was,
                "level {level}"
            );
        }
    }
}
