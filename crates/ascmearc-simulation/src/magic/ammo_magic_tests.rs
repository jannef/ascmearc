//! Magical ammunition (docs/dev/items.md "Affix rules"): a stack rolls affixes as a
//! weapon does, one fewer than other equipment holds by its grade; only what betters a shot, never
//! a stat; stacks of different magic never join.

use super::loot::{Finder, Origin, Spec, finished, make_unfinished};
use super::{LootGrade, Quality, Rarity, capacity, may_roll};
use crate::content::{ItemKind, ObjectId};
use crate::object::{Stack, add_to_inventory};
use crate::test_support::{CONTENT, affixed};

fn object(id: &str) -> ObjectId {
    CONTENT.object_id(id).expect(id)
}

/// A stack of arrows that rolled the most affixes (`rare_counts`' largest) is trimmed, whole, to
/// what its grade holds: plain, to one.
#[test]
fn a_stack_that_rolled_the_most_fills_its_capacity() {
    let affixes = CONTENT.affixes();
    let rare = affixes.rarity_weight(Rarity::Rare);
    let total = affixes.rare_counts.iter().map(|(_, w)| w).sum();
    let most = (affixes.rare_counts.iter().map(|&(n, _)| n).max()).expect("counts");
    let before = |&&(n, _): &&(u8, u32)| n != most;
    let from = (affixes
        .rare_counts
        .iter()
        .take_while(before)
        .map(|(_, w)| w))
    .sum();
    let mut rng = crate::test_support::drawing("full", &[(rare, 0), (total, from)]);
    let spec = Spec::new(Origin::Floor, 12).grade(LootGrade::Rare);
    let none = &Finder::NONE;
    let rolled = make_unfinished(&CONTENT, &spec, object("arrow"), 12, none, &mut rng);
    for quality in [None, Some(Quality::Marvellous), Some(Quality::Masterwork)] {
        let mut stack = rolled.clone();
        if let Some(q) = quality {
            stack.set_worked(q.worked(CONTENT.object(stack.object)).expect("aspects"));
        }
        let kept = finished(&CONTENT, &mut rng, stack);
        let affixes = kept.magic().expect("rare").affixes.len();
        assert_eq!(
            affixes,
            usize::from(capacity(&kept, &CONTENT)),
            "{quality:?}"
        );
        assert_eq!(
            (quality.is_none(), kept.count),
            (affixes == 1, 12),
            "{quality:?}"
        );
    }
}

/// No stat, Defence, or wearer's affix may roll on ammunition: its pool is what betters a shot,
/// among them every bane, the extra die, and the elemental dice.
#[test]
fn ammunition_never_rolls_a_stat_affix() {
    for id in ["arrow", "bolt", "sling_stone"] {
        let def = CONTENT.object(object(id));
        let pool: Vec<_> = (CONTENT.affixes().all().iter())
            .filter(|a| may_roll(&CONTENT, a, ItemKind::Ammo, def))
            .collect();
        for a in &pool {
            assert!(a.effect.betters_a_shot(), "{} on {id}", a.id);
        }
        let has = |affix: &str| pool.iter().any(|a| a.id == affix);
        assert!(has("of_orc_bane") && has("heavy") && has("flaming") && has("sharp"));
        assert!(!has("of_the_bear") && !has("of_proof"));
    }
}

/// Every arrow of a stack shares its magic: arrows of one bane join, of another stay apart.
#[test]
fn stacks_of_different_magic_never_join() {
    let arrows = |count, bane, value| {
        let mut stack = affixed(&CONTENT, "arrow", &[(bane, value)]);
        stack.count = count;
        stack
    };
    let mut pack = Vec::new();
    add_to_inventory(&mut pack, arrows(12, "of_orc_bane", 2), &CONTENT);
    add_to_inventory(&mut pack, arrows(5, "of_undead_bane", 2), &CONTENT);
    add_to_inventory(&mut pack, arrows(3, "of_orc_bane", 2), &CONTENT);
    add_to_inventory(&mut pack, arrows(4, "of_orc_bane", 1), &CONTENT);
    add_to_inventory(&mut pack, Stack::new(object("arrow"), 6), &CONTENT);
    let counts: Vec<u32> = pack.iter().map(|s| s.count).collect();
    assert_eq!(counts, [15, 5, 4, 6]);
}
