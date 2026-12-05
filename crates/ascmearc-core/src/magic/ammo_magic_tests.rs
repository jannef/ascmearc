//! Magical ammunition (docs/dev/magic-items.md "Magical ammunition"): a stack rolls affixes as a
//! weapon does, one fewer than other equipment holds by its grade; only what betters a shot, never
//! a stat; stacks of different magic never join.

use super::loot::{Finder, Origin, Spec, finished, make_unfinished};
use super::{Affix, LootGrade, Magic, Quality, Rarity, capacity, may_roll};
use crate::content::{ItemKind, ObjectId};
use crate::object::{Stack, add_to_inventory};
use crate::rng::Rng;
use crate::test_support::CONTENT;

fn object(id: &str) -> ObjectId {
    CONTENT.object_id(id).expect(id)
}

/// `count` arrows with the one affix `id`, rolling `value` at tier 1.
fn arrows(count: u32, id: &str, value: i32) -> Stack {
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: vec![Affix {
            id: id.into(),
            tier: 1,
            value,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let arrow = object("arrow");
    (magic.check(CONTENT.object(arrow), &CONTENT)).expect("a valid item");
    Stack::with_magic(arrow, count, magic)
}

/// `stack` made of `quality`.
fn made(mut stack: Stack, quality: Option<Quality>) -> Stack {
    if let Some(q) = quality {
        stack.set_worked(q.worked(CONTENT.object(stack.object)).expect("aspects"));
    }
    stack
}

#[test]
fn ammunition_holds_one_affix_less_than_a_weapon_by_its_grade() {
    let grades = [
        None,
        Some(Quality::Fine),
        Some(Quality::Marvellous),
        Some(Quality::Masterwork),
    ];
    let of = |id: &str, count| {
        grades.map(|q| capacity(&made(Stack::new(object(id), count), q), &CONTENT))
    };
    assert_eq!(of("long_sword", 1), [2, 2, 3, 4]);
    // Sling stones are stone, which binds one less again (`binding` −1).
    assert_eq!(of("sling_stone", 12), [1, 1, 1, 2]);
    for ammo in ["arrow", "bolt"] {
        assert_eq!(of(ammo, 12), [1, 1, 2, 3], "{ammo}");
    }
}

/// Rare arrows found at item level 12, short of the trim, from one stream.
fn rare_arrows() -> Vec<Stack> {
    let mut rng = Rng::stream(3, "ammo-magic");
    let spec = Spec::new(Origin::Floor, 12).grade(LootGrade::Rare);
    (0..100)
        .map(|_| {
            make_unfinished(
                &CONTENT,
                &spec,
                object("arrow"),
                12,
                &Finder::NONE,
                &mut rng,
            )
        })
        .collect()
}

/// `rolled`'s magic on a stack of 12 arrows of `quality`, trimmed.
fn trimmed(rolled: &Stack, quality: Option<Quality>, rng: &mut Rng) -> Stack {
    let magic = rolled.magic().expect("rare").clone();
    let stack = made(Stack::with_magic(rolled.object, 12, magic), quality);
    finished(&CONTENT, rng, stack)
}

/// Plain rare arrows are trimmed to one affix (an invariant of each).
#[test]
fn plain_rare_arrows_are_trimmed_to_one_affix() {
    let mut rng = Rng::stream(4, "trim");
    for rolled in rare_arrows() {
        let plain = trimmed(&rolled, None, &mut rng);
        assert_eq!(plain.magic().expect("rare").affixes.len(), 1);
    }
}

/// Masterwork rare arrows keep at most their capacity, the whole stack (an invariant of each).
#[test]
fn masterwork_rare_arrows_keep_at_most_their_capacity() {
    let mut rng = Rng::stream(4, "trim");
    for rolled in rare_arrows() {
        let master = trimmed(&rolled, Some(Quality::Masterwork), &mut rng);
        let cap = usize::from(capacity(&master, &CONTENT));
        assert!(master.magic().expect("rare").affixes.len() <= cap);
        assert_eq!(master.count, 12, "the whole stack");
    }
}

/// Every affix rare arrows roll betters a shot (an invariant of each).
#[test]
fn rare_arrows_roll_only_what_betters_a_shot() {
    for rolled in rare_arrows() {
        for r in rolled.magic().expect("rare").rolled(&CONTENT) {
            assert!(r.def.effect.betters_a_shot(), "{}", r.def.id);
        }
    }
}

/// A Masterwork stack of rare arrows that rolled the most affixes (`rare_counts`' largest)
/// fills its capacity.
#[test]
fn a_masterwork_stack_that_rolled_the_most_fills_its_capacity() {
    let affixes = CONTENT.affixes();
    let rare = affixes.rarity_weight(Rarity::Rare);
    let total: u32 = affixes.rare_counts.iter().map(|(_, w)| w).sum();
    let most = affixes
        .rare_counts
        .iter()
        .map(|&(n, _)| n)
        .max()
        .expect("counts");
    let from: u32 = (affixes.rare_counts.iter())
        .take_while(|&&(n, _)| n != most)
        .map(|(_, w)| w)
        .sum();
    let mut rng = crate::test_support::drawing("full", &[(rare, 0), (total, from)]);
    let spec = Spec::new(Origin::Floor, 12).grade(LootGrade::Rare);
    let rolled = make_unfinished(
        &CONTENT,
        &spec,
        object("arrow"),
        12,
        &Finder::NONE,
        &mut rng,
    );
    let master = trimmed(&rolled, Some(Quality::Masterwork), &mut rng);
    let cap = usize::from(capacity(&master, &CONTENT));
    assert_eq!(master.magic().expect("rare").affixes.len(), cap);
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
    // Loot's own rolls keep to it.
    let mut rng = Rng::stream(5, "ammo-loot");
    for _ in 0..300 {
        let stack = crate::test_support::made(
            &CONTENT,
            &mut rng,
            object("arrow"),
            10,
            12,
            LootGrade::Magic,
        );
        for r in stack
            .magic()
            .map(|m| m.rolled(&CONTENT))
            .unwrap_or_default()
        {
            assert!(r.def.effect.betters_a_shot(), "{}", r.def.id);
        }
    }
}

/// Every arrow of a stack shares its magic: arrows of one bane join, of another stay apart.
#[test]
fn stacks_of_different_magic_never_join() {
    let mut pack = Vec::new();
    add_to_inventory(&mut pack, arrows(12, "of_orc_bane", 2), &CONTENT);
    add_to_inventory(&mut pack, arrows(5, "of_undead_bane", 2), &CONTENT);
    add_to_inventory(&mut pack, arrows(3, "of_orc_bane", 2), &CONTENT);
    add_to_inventory(&mut pack, arrows(4, "of_orc_bane", 1), &CONTENT);
    add_to_inventory(&mut pack, Stack::new(object("arrow"), 6), &CONTENT);
    let counts: Vec<u32> = pack.iter().map(|s| s.count).collect();
    assert_eq!(counts, [15, 5, 4, 6]);
}
