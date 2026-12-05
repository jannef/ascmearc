//! Ammunition's make (`magic/worked.rs::ammunition`, `magic/make.rs`): a stack of arrows of a
//! high item level is Fine, Marvellous, or Masterwork by the item level's row, the whole stack at once and always
//! the same way at one quality; stacks join only their like; the grade is in the name and the
//! worth.

use super::loot::{self, Finder, Origin, Spec};
use super::make::make;
use super::worked::{Aspect, Worked, ammunition, ammunition_make};
use super::{LootGrade, Quality};
use crate::content::{ObjectId, PER_MILLE};
use crate::object::{Stack, add_to_inventory};
use crate::rng::Rng;
use crate::test_support::{CONTENT, drawing};

fn object(id: &str) -> ObjectId {
    CONTENT.object_id(id).expect(id)
}

/// `count` arrows (or `id`) of `quality`.
fn of(id: &str, count: u32, quality: Option<Quality>) -> Stack {
    let mut stack = Stack::new(object(id), count);
    if let Some(q) = quality {
        stack.set_worked(q.worked(CONTENT.object(stack.object)).expect("aspects"));
    }
    stack
}

#[test]
fn ammunition_is_what_has_the_ammo_kind() {
    let is = |id: &str| ammunition(CONTENT.object(object(id)));
    assert!(is("arrow") && is("bolt") && is("sling_stone"));
    assert!(
        !is("brittle_arrow") && !is("flaming_arrow"),
        "no kind, no make"
    );
    assert!(!is("javelin") && !is("short_bow") && !is("arrowhead"));
}

/// One quality is one make: Fine +1 to hit, Marvellous +1 to hit and +1 damage, Masterwork
/// +2 to hit and +1 damage; no dice of its own to grow.
#[test]
fn one_quality_is_always_the_same_make() {
    let arrow = CONTENT.object(object("arrow"));
    let counts = |n: u8| {
        let w = ammunition_make(arrow, n, 3).expect("made");
        (
            w.improvements(),
            w.count(Aspect::ToHit),
            w.count(Aspect::Damage),
        )
    };
    assert_eq!(
        [counts(1), counts(2), counts(3)],
        [(1, 1, 0), (2, 1, 1), (3, 2, 1)]
    );
    assert_eq!(counts(9), counts(3), "at most the anvil's most");
    assert!(ammunition_make(arrow, 0, 3).is_none());
    let sword = CONTENT.object(object("long_sword"));
    assert!(ammunition_make(sword, 2, 3).is_none(), "only ammunition");
    assert_eq!(
        ammunition_make(arrow, 3, 3).map(|w| w.sides()),
        Some(0),
        "no dice"
    );
}

/// The item levels whose `[[item_level]]` row gives no make.
fn plain_levels() -> Vec<u8> {
    (1..=crate::content::MAX_ITEM_LEVEL)
        .filter(|&l| CONTENT.gear_condition().at_item_level(l).odds().improved() == 0)
        .collect()
}

/// Of an item level whose row gives nothing, ammunition draws nothing and stays as made.
#[test]
fn ammunition_of_a_low_item_level_draws_nothing() {
    let arrows = of("arrow", 12, None);
    let levels = plain_levels();
    assert!(!levels.is_empty(), "a row with no make");
    for level in levels {
        let mut rng = Rng::stream(1, "make");
        let before = rng.clone();
        let mut made = arrows.clone();
        make(&CONTENT, &mut rng, level, &mut made);
        assert_eq!((&made, rng), (&arrows, before), "level {level}");
    }
}

/// Each band of the row at item level 20 (improvements 1 to 3, by its fine, marvellous, and
/// masterwork chances per mille): its first and last draw, and the improvements it gives.
fn bands() -> Vec<(u32, u32, u8)> {
    let row = CONTENT.gear_condition().at_item_level(20);
    let odds = row.odds();
    let mut from = u32::from(odds.damaged);
    let mut bands = Vec::new();
    for (n, chance) in [(1, odds.fine), (2, odds.marvellous), (3, odds.masterwork)] {
        if chance > 0 {
            bands.push((from, from + u32::from(chance) - 1, n));
        }
        from += u32::from(chance);
    }
    bands
}

/// A stack of arrows of item level 20 made on draw `draw` (of `PER_MILLE`).
fn arrows_made_on(draw: u32) -> (Stack, Rng) {
    let mut rng = drawing("make", &[(PER_MILLE, draw)]);
    let mut made = of("arrow", 12, None);
    make(&CONTENT, &mut rng, 20, &mut made);
    (made, rng)
}

/// Ammunition takes the make of the band its draw falls in: on the first and the last draw of
/// each, one quality, the whole stack at once. How often each comes is a balance probe (`cargo
/// xtask balance --only make_arrows`).
#[test]
fn ammunition_takes_the_make_its_draw_falls_in() {
    for (first, last, n) in bands() {
        for draw in [first, last] {
            let (made, _) = arrows_made_on(draw);
            let want = ammunition_make(CONTENT.object(made.object), n, CONTENT.temper().most);
            assert_eq!(made.worked(), want.as_ref(), "draw {draw}");
            assert_eq!(made.count, 12, "the whole stack");
        }
    }
}

/// A draw past every band leaves the stack as made: never damaged.
#[test]
fn ammunition_past_the_bands_stays_as_made() {
    let past = bands().last().map(|b| b.1 + 1).expect("a band");
    let (made, _) = arrows_made_on(past);
    assert_eq!(made, of("arrow", 12, None));
}

/// The make is one draw, whatever came of it.
#[test]
fn ammunitions_make_is_one_draw() {
    for (first, _, _) in bands() {
        let (_, rng) = arrows_made_on(first);
        let mut one = drawing("make", &[(PER_MILLE, first)]);
        one.below(PER_MILLE);
        assert_eq!(rng, one, "draw {first}");
    }
}

/// Arrows made as loot of `origin` at item level `level` from `rng`.
fn loot_arrows(origin: Origin, level: u8, rng: &mut Rng) -> Stack {
    let spec = Spec::new(origin, level).grade(LootGrade::default());
    loot::make(&CONTENT, &spec, object("arrow"), 12, &Finder::NONE, rng)
}

/// Through loot's whole making, arrows found at an item level whose row gives nothing are
/// always plain (an invariant of each find).
#[test]
fn loot_arrows_of_a_plain_level_are_plain() {
    let level = plain_levels()[0];
    for seed in 0..100 {
        let made = loot_arrows(Origin::Floor, level, &mut Rng::stream(seed, "ammo"));
        assert!(made.worked().is_none(), "seed {seed}");
    }
}

/// A creature's gear (not loot) takes no make: on a stream that makes loot's arrows of item
/// level 20 finer, the same arrows as gear stay plain.
#[test]
fn a_creatures_arrows_take_no_make_where_loots_would() {
    let improved = |s: &Stack| s.worked().is_some_and(|w| w.improvements() > 0);
    let rng = crate::test_support::rigged_stream("ammo", |r| {
        improved(&loot_arrows(Origin::Floor, 20, r))
    });
    assert!(!improved(&loot_arrows(Origin::Gear, 20, &mut rng.clone())));
}

#[test]
fn ammunition_joins_only_its_like() {
    let c = &*CONTENT;
    let mut pack = vec![of("arrow", 5, None)];
    add_to_inventory(&mut pack, of("arrow", 3, Some(Quality::Fine)), c);
    add_to_inventory(&mut pack, of("arrow", 4, Some(Quality::Fine)), c);
    add_to_inventory(&mut pack, of("arrow", 2, Some(Quality::Marvellous)), c);
    add_to_inventory(&mut pack, of("arrow", 1, None), c);
    let counts: Vec<(u32, Option<&str>)> = (pack.iter())
        .map(|s| (s.count, s.worked().and_then(Worked::word)))
        .collect();
    assert_eq!(
        counts,
        [(6, None), (7, Some("Fine")), (2, Some("Marvellous"))]
    );
    assert!(
        pack.iter().all(|s| s.is_valid_for(c)),
        "a stack of a make is whole"
    );
    assert_eq!(pack[1].describe(c), "7 Fine arrows");
    assert_eq!(pack[2].describe(c), "2 Marvellous arrows");
}

/// Worth as a weapon's: Fine twice, Marvellous three times, Masterwork five times, each.
#[test]
fn the_grade_multiplies_the_worth() {
    let c = &*CONTENT;
    let worth = |q| of("bolt", 10, q).value(c);
    let plain = worth(None);
    assert!(plain > 0);
    assert_eq!(
        [Quality::Fine, Quality::Marvellous, Quality::Masterwork].map(|q| worth(Some(q))),
        [plain * 2, plain * 3, plain * 5]
    );
}
