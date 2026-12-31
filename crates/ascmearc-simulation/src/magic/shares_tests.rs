//! The ladders to item level 40 and the trim,
//! checked exactly: an affix is picked by its weight among those that may
//! roll there (each band's edges rigged). That the tiers reached roll flat
//! is `magic::tests::tiers_roll_flat_over_every_tier_the_item_level_reaches`'s. How many affixes
//! rares keep at each item level, a share over many finds, is a balance probe (`cargo xtask
//! balance --only loot_rare_kept`, docs/dev/balance.md), not a test.

use super::*;
use crate::test_support::{builtin, drawing};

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
                let got =
                    loot::roll_affix(&c, rng, sword, (40, true), kind, &[]).expect("an affix");
                assert_eq!(got.id, id, "{kind:?} draw {draw} of {total}");
            }
            from += weight;
        }
    }
}
