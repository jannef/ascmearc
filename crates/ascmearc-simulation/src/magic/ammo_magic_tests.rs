//! Magical ammunition (docs/dev/items.md "Affix rules"): a stack rolls affixes as a
//! weapon does; only what betters a shot, never a stat; stacks of different magic never join.

use super::loot::{Finder, Origin, Spec, make};
use super::{LootGrade, Rarity, may_roll};
use crate::content::{ItemKind, ObjectId};
use crate::object::{Stack, add_to_inventory};
use crate::test_support::{CONTENT, affixed};

fn object(id: &str) -> ObjectId {
    CONTENT.object_id(id).expect(id)
}

/// A stack of plain arrows holds every affix a rare rolls, whatever the count drawn.
#[test]
fn a_plain_stack_keeps_every_affix_a_rare_rolls() {
    let affixes = CONTENT.affixes();
    let rare = affixes.rarity_weight(Rarity::Rare);
    let total = affixes.rare_counts.iter().map(|(_, w)| w).sum();
    let mut from = 0;
    for &(count, weight) in &affixes.rare_counts {
        let mut rng = crate::test_support::drawing("full", &[(rare, 0), (total, from)]);
        let spec = Spec::new(Origin::Kit, 12).grade(LootGrade::Rare);
        let made = make(
            &CONTENT,
            &spec,
            object("arrow"),
            12,
            &Finder::NONE,
            &mut rng,
        );
        assert!(made.worked().is_none(), "no make: {made:?}");
        let held = made.magic().expect("rare").affixes.len();
        assert_eq!((held, made.count), (usize::from(count), 12));
        from += weight;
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
