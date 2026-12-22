//! Magic item content, rolls, and names.

use super::*;
use crate::content::{Content, ObjectId};
use crate::object::Stack;
use crate::rng::Rng;
use crate::test_support::drawing;
use std::collections::BTreeSet;

/// The built-in content without the exploding item level: these tests state what a
/// find is made of at the item level they name.
fn content() -> std::sync::Arc<Content> {
    crate::test_support::UNEXPLODED.clone()
}

fn object(c: &Content, id: &str) -> ObjectId {
    c.object_id(id).unwrap_or_else(|| panic!("object {id}"))
}

/// A magic item of `object` with `affixes` (id, tier, value), identified or not.
fn item(c: &Content, id: &str, affixes: &[(&str, u8, i32)], name: Option<&str>) -> Stack {
    let magic = Magic {
        rarity: if name.is_some() {
            Rarity::Rare
        } else {
            Rarity::Magic
        },
        level: 1,
        affixes: (affixes.iter())
            .map(|(id, tier, value)| Affix {
                id: (*id).into(),
                tier: *tier,
                value: *value,
            })
            .collect(),
        name: name.map(Into::into),
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    magic
        .check(c.object(object(c, id)), c)
        .expect("a valid item");
    Stack::with_magic(object(c, id), 1, magic)
}

/// Rolls `n` items at `level` of at least `grade` from one stream.
fn roll_many(c: &Content, n: usize, level: u8, grade: LootGrade) -> Vec<Stack> {
    let mut rng = Rng::stream(7, "magic-test");
    (0..n)
        .filter_map(|_| crate::test_support::found(c, &mut rng, level, grade))
        .collect()
}

/// `n` items made as loot makes them at `level` but short of the trim (`loot::finished`): what
/// the rolls give before an item is held to its capacity (docs/dev/items.md).
fn roll_untrimmed(c: &Content, n: usize, level: u8, grade: LootGrade) -> Vec<Stack> {
    let mut rng = Rng::stream(7, "magic-test");
    let mut classes: Vec<_> = (c.object_defs().iter())
        .filter(|o| o.frequency > 0 && o.kind.is_some())
        .map(|o| o.class)
        .collect();
    classes.sort();
    classes.dedup();
    let spec = loot::Spec::new(loot::Origin::Floor, level).classes(&classes);
    (0..n)
        .filter_map(|_| {
            let base = loot::base(c, &spec, &mut rng)?;
            let spec = spec.grade(grade);
            let none = &loot::Finder::NONE;
            Some(loot::make_unfinished(c, &spec, base, 1, none, &mut rng))
        })
        .filter(|s| s.magic().is_some())
        .collect()
}

#[test]
fn the_builtin_affixes_cover_every_kind_of_item() {
    let c = content();
    let affixes = c.affixes();
    // The banes count as one: one entry makes them all, one per creature tag.
    let count = |kind: AffixKind| {
        let of = |a: &&AffixDef| a.kind == kind;
        let banes = affixes.all().iter().filter(of).any(|a| a.tag.is_some());
        affixes
            .all()
            .iter()
            .filter(of)
            .filter(|a| a.tag.is_none())
            .count()
            + usize::from(banes)
    };
    assert!(
        (30..=45).contains(&count(AffixKind::Prefix)),
        "about 30 to 45 prefixes"
    );
    assert!(
        (45..=70).contains(&count(AffixKind::Suffix)),
        "about 45 to 70 suffixes"
    );
    // Every affix rolls on some base item, and every base item has a prefix and a suffix to roll
    // at the first item level.
    let bases: Vec<_> = (c.object_defs().iter())
        .filter(|o| o.kind.is_some())
        .collect();
    for a in affixes.all() {
        assert!(
            bases.iter().any(|o| may_roll(&c, a, o.kind.unwrap(), o)),
            "{} rolls on nothing",
            a.id
        );
    }
    for o in &bases {
        let kind = o.kind.unwrap();
        for k in [AffixKind::Prefix, AffixKind::Suffix] {
            let any = (affixes.all().iter())
                .any(|a| a.kind == k && a.tiers_at(1) > 0 && may_roll(&c, a, kind, o));
            assert!(any, "{} has no {k:?} at item level 1", o.id);
        }
    }
}

/// Magic items as loot makes them at item level 8, short of the trim.
fn magic_items(c: &Content) -> Vec<Stack> {
    (roll_untrimmed(c, 300, 8, LootGrade::Magic).into_iter())
        .filter(|s| s.rarity() == Rarity::Magic)
        .collect()
}

/// A magic item has one affix or two, at most one of each kind (an invariant of each).
#[test]
fn a_magic_item_has_one_or_two_affixes_at_most_one_of_each_kind() {
    let c = content();
    // Before the trim: a capacity-1 base keeps one (`capacity_tests.rs`).
    for stack in magic_items(&c) {
        let magic = stack.magic().expect("magic");
        magic.check(c.object(stack.object), &c).expect("valid");
        let rolled = magic.rolled(&c);
        let per = |k: AffixKind| rolled.iter().filter(|r| r.def.kind == k).count();
        assert!(per(AffixKind::Prefix) <= 1 && per(AffixKind::Suffix) <= 1);
        assert!((1..=2).contains(&rolled.len()), "{} affixes", rolled.len());
    }
}

/// A magic item is found unnamed and unidentified (an invariant of each).
#[test]
fn a_magic_item_is_found_unnamed_and_unidentified() {
    let c = content();
    for stack in magic_items(&c) {
        let magic = stack.magic().expect("magic");
        assert!(magic.name.is_none() && !magic.identified);
    }
}

/// `object` made as floor loot of item level `level`, at least of `grade`, short of the trim,
/// from `rng`.
fn made(c: &Content, object: &str, (level, grade): (u8, LootGrade), rng: &mut Rng) -> Stack {
    let spec = loot::Spec::new(loot::Origin::Floor, level).grade(grade);
    let base = self::object(c, object);
    loot::make_unfinished(c, &spec, base, 1, &loot::Finder::NONE, rng)
}

/// A magic long sword's shape (a prefix, a suffix, or one of each) is drawn by the
/// `magic_affixes` weights: each shape on the first and the last draw of its band, after the
/// rarity's draw comes to magic. How often each comes is a balance probe (`cargo xtask balance
/// --only loot_magic_two`).
#[test]
fn a_magic_items_shape_is_drawn_by_the_magic_affixes_weights() {
    let c = content();
    let affixes = c.affixes();
    let rarities = affixes.rarity_weight(Rarity::Magic) + affixes.rarity_weight(Rarity::Rare);
    let [prefix, suffix, both] = affixes.magic_affixes;
    let total = prefix + suffix + both;
    let shapes = [
        (0, prefix, (1, 0)),
        (prefix, suffix, (0, 1)),
        (prefix + suffix, both, (1, 1)),
    ];
    for (from, weight, (prefixes, suffixes)) in shapes {
        for draw in [from, from + weight - 1] {
            let mut rng = drawing("shape", &[(rarities, 0), (total, draw)]);
            let stack = made(&c, "long_sword", (40, LootGrade::Magic), &mut rng);
            let rolled = stack.magic().expect("magic").rolled(&c);
            let per = |k: AffixKind| rolled.iter().filter(|r| r.def.kind == k).count();
            let shape = (per(AffixKind::Prefix), per(AffixKind::Suffix));
            assert_eq!(shape, (prefixes, suffixes), "draw {draw} of {total}");
        }
    }
}

/// Rare items as loot makes them at item level 8, short of the trim.
fn rare_items(c: &Content) -> Vec<Stack> {
    roll_untrimmed(c, 200, 8, LootGrade::Rare)
}

/// A rare item has at most `most_per_kind` prefixes and as many suffixes (an invariant of each).
#[test]
fn a_rare_item_has_at_most_its_most_of_each_kind() {
    let c = content();
    let most = usize::from(c.affixes().most_per_kind);
    for stack in rare_items(&c) {
        let magic = stack.magic().expect("rare");
        assert_eq!(magic.rarity, Rarity::Rare);
        magic.check(c.object(stack.object), &c).expect("valid");
        let rolled = magic.rolled(&c);
        let per = |k: AffixKind| rolled.iter().filter(|r| r.def.kind == k).count();
        assert!(per(AffixKind::Prefix) <= most && per(AffixKind::Suffix) <= most);
    }
}

/// A rare item has a name of two words (an invariant of each).
#[test]
fn a_rare_item_has_a_name_of_two_words() {
    let c = content();
    for stack in rare_items(&c) {
        let name = stack
            .magic()
            .and_then(|m| m.name.as_deref())
            .expect("a name");
        assert_eq!(name.split(' ').count(), 2, "two words: {name}");
    }
}

/// A rare long sword's count of affixes is drawn by the `rare_counts` weights: each count on the
/// first and the last draw of its band (at item level 40, where enough may roll). How often each
/// comes is a balance probe (`cargo xtask balance --only loot_rare_rolled`).
#[test]
fn a_rare_items_count_is_drawn_by_the_rare_counts_weights() {
    let c = content();
    let affixes = c.affixes();
    let rare = affixes.rarity_weight(Rarity::Rare);
    let total: u32 = affixes.rare_counts.iter().map(|(_, w)| w).sum();
    let mut from = 0;
    for &(count, weight) in &affixes.rare_counts {
        for draw in [from, from + weight - 1] {
            let mut rng = drawing("count", &[(rare, 0), (total, draw)]);
            let stack = made(&c, "long_sword", (40, LootGrade::Rare), &mut rng);
            let rolled = stack.magic().expect("rare").affixes.len();
            assert_eq!(rolled, usize::from(count), "draw {draw} of {total}");
        }
        from += weight;
    }
}

/// Rare finds of floor loot at every tenth item level and the top.
fn rares_of_every_level(c: &Content) -> Vec<Stack> {
    [1, 8, 16, 24, 32, 40]
        .into_iter()
        .flat_map(|level| roll_many(c, 200, level, LootGrade::Rare))
        .collect()
}

/// No item loot makes has two affixes of one category, at any item level (an invariant of
/// each).
#[test]
fn no_rolled_item_repeats_an_affix_category() {
    let c = content();
    for stack in rares_of_every_level(&c) {
        let rolled = stack.magic().expect("rare").rolled(&c);
        let categories: BTreeSet<_> = rolled.iter().map(|r| &r.def.category).collect();
        assert_eq!(categories.len(), rolled.len(), "{:?}", stack.magic());
    }
}

/// Nor two of one effect's group, so (an invariant of each).
#[test]
fn no_rolled_item_repeats_an_affix_group() {
    let c = content();
    for stack in rares_of_every_level(&c) {
        let rolled = stack.magic().expect("rare").rolled(&c);
        let groups: BTreeSet<_> = rolled.iter().map(|r| r.def.group()).collect();
        assert_eq!(groups.len(), rolled.len(), "{:?}", stack.magic());
    }
}

/// Rare finds at item levels 1, 3, and 8, with their level.
fn rares_at_low_levels(c: &Content) -> Vec<(u8, Stack)> {
    [1, 3, 8]
        .into_iter()
        .flat_map(|level| {
            roll_many(c, 200, level, LootGrade::Rare)
                .into_iter()
                .map(move |s| (level, s))
        })
        .collect()
}

/// A find is made at its item level (an invariant of each).
#[test]
fn a_find_is_made_at_its_item_level() {
    let c = content();
    for (level, stack) in rares_at_low_levels(&c) {
        assert_eq!(stack.magic().expect("rare").level, level);
    }
}

/// A find's base comes from its own level on (an invariant of each).
#[test]
fn a_finds_base_is_of_its_item_level_or_below() {
    let c = content();
    for (level, stack) in rares_at_low_levels(&c) {
        let def = c.object(stack.object);
        assert!(def.level <= level, "{} at {level}", def.id);
    }
}

/// Every affix rolled is of a tier the item level reaches, its value within the tier, and on a
/// base it may take (an invariant of each).
#[test]
fn every_affix_rolled_is_of_a_reached_tier_its_value_in_range_on_a_base_it_takes() {
    let c = content();
    for (level, stack) in rares_at_low_levels(&c) {
        let kind = c.object(stack.object).kind.expect("a base item");
        for r in stack.magic().expect("rare").rolled(&c) {
            let tier = r.def.tier(r.tier).expect("a tier");
            assert!(
                tier.level <= level,
                "{} tier {} at {level}",
                r.def.id,
                r.tier
            );
            assert!((tier.min..=tier.max).contains(&r.value), "{}", r.def.id);
            assert!(r.def.bases.contains(&kind), "{} on {kind:?}", r.def.id);
        }
    }
}

/// A ring found as floor loot is normal, magic, or rare by the rarity weights: each on the
/// first and the last draw of its band. How often each comes is a balance probe (`cargo xtask
/// balance --only loot_rarity`).
#[test]
fn a_finds_rarity_is_drawn_by_the_rarity_weights() {
    let c = content();
    let weights = Rarity::ROLLED.map(|r| (r, c.affixes().rarity_weight(r)));
    let total: u32 = weights.iter().map(|(_, w)| w).sum();
    let ring = (c.object_defs().iter())
        .find(|o| o.is_jewellery() && o.kind.is_some())
        .map(|o| o.id.clone())
        .expect("a ring");
    let mut from = 0;
    for (rarity, weight) in weights {
        for draw in [from, from + weight - 1] {
            let mut rng = drawing("rarity", &[(total, draw)]);
            let stack = made(&c, &ring, (4, LootGrade::Any), &mut rng);
            assert_eq!(stack.rarity(), rarity, "draw {draw} of {total}");
        }
        from += weight;
    }
}

/// Loot rolls the same from the same stream.
#[test]
fn loot_rolls_the_same_from_the_same_stream() {
    let c = content();
    assert_eq!(
        roll_many(&c, 50, 4, LootGrade::Any),
        roll_many(&c, 50, 4, LootGrade::Any)
    );
}

/// Ammunition is found in stacks, as many as `ammo` allows (an invariant of each find).
#[test]
fn ammunition_is_found_in_stacks_of_the_ammo_range() {
    let c = content();
    let missiles = [c.item_class_id("missiles").expect("missiles")];
    let spec = loot::Spec::new(loot::Origin::Floor, 4).classes(&missiles);
    let [least, most] = c.loot_sources().ammo;
    let mut rng = Rng::stream(7, "ammo");
    for _ in 0..50 {
        let stack = loot::find(
            c.view(""),
            &spec,
            &loot::Finder::NONE,
            &mut BTreeSet::new(),
            &mut rng,
        )
        .expect("a find");
        if c.object(stack.object).kind != Some(ItemKind::Ammo) {
            continue;
        }
        assert!(
            (least..=most).contains(&(stack.count as i32)),
            "{}",
            stack.count
        );
    }
}

#[test]
fn names_follow_rarity_and_what_the_player_knows() {
    let c = content();
    let mut sword = item(
        &c,
        "long_sword",
        &[("sharp", 2, 2), ("of_the_bear", 1, 1)],
        None,
    );
    assert_eq!(sword.describe(&c), "a long sword (magic)");
    assert_eq!(sword.title(&c), "long sword");
    assert!(sword.known_magic().is_none() && !sword.is_identified());
    assert_eq!(sword.rarity(), Rarity::Magic);
    assert!(sword.identify());
    assert!(!sword.identify(), "once is enough");
    assert_eq!(sword.describe(&c), "a Sharp long sword of the Bear");
    assert_eq!(sword.title(&c), "Sharp long sword of the Bear");
    assert!(sword.known_magic().is_some());

    let ring = item(&c, "iron_ring", &[("accurate", 1, 1)], None);
    let mut ring = ring;
    ring.identify();
    assert_eq!(ring.describe(&c), "an Accurate iron ring");

    let mut helm = item(
        &c,
        "iron_helm",
        &[("hale", 1, 3), ("of_the_owl", 1, 1), ("radiant", 1, 0)],
        Some("Dread Visage"),
    );
    assert_eq!(helm.describe(&c), "an iron helm (rare)");
    helm.identify();
    assert_eq!(helm.describe(&c), "Dread Visage, an iron helm");
    assert_eq!(helm.title(&c), "Dread Visage");

    let mut arrows = item(
        &c,
        "arrow",
        &[("sharp", 1, 1), ("of_durability", 1, 25)],
        None,
    );
    arrows.count = 12;
    assert_eq!(arrows.describe(&c), "12 arrows (magic)");
    arrows.identify();
    assert_eq!(arrows.describe(&c), "12 Sharp arrows of Durability");
    assert_eq!(arrows.describe_truth(&c), "12 Sharp arrows of Durability");
    let unknown = item(&c, "arrow", &[("sharp", 1, 1)], None);
    assert_eq!(unknown.describe_truth(&c), "a Sharp arrow (unidentified)");
}

/// A rare item takes "the" where a sentence needs an article and none in a list; a
/// unique is said as its data writes it, its own "the" dropped in a list.
#[test]
fn a_rare_takes_the_in_a_sentence_and_none_in_a_list() {
    use crate::lang::Msg;
    use crate::msg;
    use crate::test_support::english_of;
    let c = content();
    let mut helm = item(
        &c,
        "iron_helm",
        &[("hale", 1, 3), ("of_the_owl", 1, 1), ("radiant", 1, 0)],
        Some("Grim Bite"),
    );
    helm.identify();
    let said = |id, phrase| english_of(&c, &Msg::new(id).role("what", phrase));
    assert_eq!(helm.describe(&c), "Grim Bite, an iron helm", "a list row");
    assert_eq!(helm.title(&c), "Grim Bite", "a label");
    assert_eq!(
        said(msg::items::PICK_UP, helm.phrase(&c)),
        "You pick up the Grim Bite, an iron helm."
    );
    assert_eq!(
        said(msg::turn::FALLS_BELOW, helm.title_phrase(&c)),
        "The Grim Bite falls away to the ground far below."
    );
    assert_eq!(
        said(msg::items::WILL_NOT_LEAVE_HAND, helm.title_phrase(&c)),
        "The Grim Bite will not leave your hand."
    );
    let unique = |id: &str| {
        let mut stack = c.unique(id).expect(id).stack.clone();
        stack.identify();
        stack
    };
    let mene = unique("brosinga_mene");
    assert_eq!(
        c.unique("brosinga_mene").expect("mene").listed_name(),
        "Brosinga Mene"
    );
    assert_eq!(
        mene.title(&c),
        "Brosinga Mene",
        "a list drops its own article"
    );
    assert_eq!(
        said(msg::items::PUT_ON, mene.title_phrase(&c)),
        "You put on the Brosinga Mene."
    );
    let star = unique("sigerics_star");
    assert_eq!(star.title(&c), "Sigeric's Star");
    assert_eq!(
        said(msg::turn::FALLS_BELOW, star.title_phrase(&c)),
        "Sigeric's Star falls away to the ground far below.",
        "a possessive takes no article"
    );
}

#[test]
fn bad_items_are_refused() {
    let c = content();
    let sword = c.object(object(&c, "long_sword"));
    let magic = |affixes: &[(&str, u8, i32)], name: Option<&str>| Magic {
        rarity: if name.is_some() {
            Rarity::Rare
        } else {
            Rarity::Magic
        },
        level: 5,
        affixes: (affixes.iter())
            .map(|(id, tier, value)| Affix {
                id: (*id).into(),
                tier: *tier,
                value: *value,
            })
            .collect(),
        name: name.map(Into::into),
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let bad = [
        (magic(&[], None), "an affix"),
        (magic(&[("nonsense", 1, 1)], None), "unknown affix"),
        (magic(&[("hale", 1, 3)], None), "does not roll"),
        (magic(&[("sharp", 9, 1)], None), "no tier"),
        (magic(&[("sharp", 1, 3)], None), "rolls 1 to 1"),
        (
            magic(&[("sharp", 1, 1), ("glinting", 1, 1)], None),
            "at most 1 prefixes",
        ),
        (
            magic(
                &[("sharp", 1, 1), ("glinting", 1, 1), ("of_precision", 1, 1)],
                Some("X"),
            ),
            "two affixes of category `accuracy`",
        ),
        (
            magic(&[("heavy", 1, 2), ("of_wounding", 1, 2)], Some("X")),
            "two affixes of category `extra_damage`",
        ),
    ];
    for (m, needle) in bad {
        let e = m.check(sword, &c).expect_err(needle);
        assert!(e.contains(needle), "{e}");
    }
    let mut rare = magic(&[("sharp", 1, 1)], None);
    rare.rarity = Rarity::Rare;
    assert!(rare.check(sword, &c).is_err(), "a rare item has a name");
    let rock = c.object(object(&c, "rock"));
    assert!(
        magic(&[("sharp", 1, 1)], None).check(rock, &c).is_err(),
        "no kind"
    );
}

#[test]
fn magic_stacks_join_only_the_same_magic() {
    let c = content();
    let sharp = item(&c, "arrow", &[("sharp", 1, 1)], None);
    let plain = Stack::new(object(&c, "arrow"), 5);
    let mut pile = vec![plain.clone()];
    crate::object::add_to_pile(&mut pile, &[sharp.clone(), sharp.clone()], &c);
    assert_eq!(
        pile.len(),
        2,
        "the sharp arrows join each other, not the plain ones"
    );
    assert_eq!((pile[0].count, pile[1].count), (2, 5));
}

/// Whatever the player knows of either: the stack joined keeps the more known of the two.
#[test]
fn stacks_of_one_roll_join_and_keep_the_greater_knowledge() {
    let c = content();
    let unknown = item(&c, "arrow", &[("sharp", 1, 1)], None);
    let with = |know: fn(&mut Magic)| {
        let mut stack = unknown.clone();
        know(stack.magic_mut().expect("magic"));
        stack
    };
    let knowing: [fn(&mut Magic); 3] = [
        |m| m.identified = true,
        |m| m.curse_known = true,
        |m| m.carried = 60,
    ];
    for known in knowing.map(with) {
        for (held, found) in [(&known, &unknown), (&unknown, &known)] {
            let mut pack = vec![held.clone()];
            crate::object::add_to_inventory(&mut pack, found.clone(), &c);
            let mut both = known.clone();
            both.count = 2;
            assert_eq!(pack, [both]);
        }
    }
}

#[test]
fn effects_sum_with_their_rules() {
    let c = content();
    let shimmering = item(&c, "iron_ring", &[("shimmering", 2, 2)], None);
    let warding = item(
        &c,
        "leather_boots",
        &[("of_warding", 1, 1), ("nimble", 1, 1)],
        None,
    );
    let gloves = item(
        &c,
        "leather_gloves",
        &[("nimble", 1, 1), ("of_precision", 1, 1)],
        None,
    );
    let inventory = vec![shimmering, warding, gloves];
    let mut worn = crate::equipment::Equipment::default();
    for (slot, i) in [("left_ring", 0), ("feet", 1), ("hands", 2)] {
        worn.put(&[c.slot_id(slot).unwrap()], i);
    }
    let mods = Mods::worn(&inventory, &worn, &c);
    assert_eq!(
        mods.get(Effect::Deflection),
        2,
        "the best Deflection counts"
    );
    assert_eq!(mods.get(Effect::Dodge), 2, "Dodge adds up");
    assert_eq!(mods.get(Effect::ToHit), 1, "global on gloves");
    // A weapon's attack effects are its own.
    let sword = item(
        &c,
        "long_sword",
        &[("sharp", 1, 1), ("of_the_bear", 1, 1)],
        None,
    );
    let local = Mods::local(&sword, &c);
    assert_eq!(
        (
            local.get(Effect::Damage),
            local.stat(crate::stats::Stat::Strength)
        ),
        (1, 0)
    );
    assert_eq!(mods::faster(1000, 10), 900);
    assert_eq!(mods::faster(1000, 90), 500, "at most 50 % off");
    assert_eq!(
        mods::faster(120, 50),
        100,
        "never below the cheapest action"
    );
}

#[test]
fn descriptions_say_base_stats_and_known_affixes_in_words() {
    use super::describe::{LineKind, lines};
    let c = content();
    let text =
        |s: &Stack| -> Vec<String> { lines(s, &c).into_iter().map(|l| l.english(&c)).collect() };
    let plain = Stack::one(object(&c, "long_sword"));
    assert_eq!(
        text(&plain),
        [
            "Long sword · steel blade, leather grip · 1.8 kg",
            "Long blade, for the main hand",
            "Damage 1d9; criticals on 20–24, ×2 damage",
            "Slashing or piercing damage",
            "To hit +0, damage 1d9",
        ]
    );
    let mut sword = item(
        &c,
        "long_sword",
        &[("sharp", 2, 2), ("of_celerity", 1, 6)],
        None,
    );
    let unknown = text(&sword);
    assert_eq!(
        unknown[0],
        "Magic long sword · steel blade, leather grip · 1.8 kg"
    );
    assert!(
        unknown
            .last()
            .is_some_and(|l| l.starts_with("Unidentified"))
    );
    assert!(
        !unknown
            .iter()
            .any(|l| l.contains("Sharp") || l.contains("Celerity"))
    );
    // Its numbers are its base ones until it is identified, then its affixes count.
    assert!(unknown.iter().any(|l| l == "To hit +0, damage 1d9"));
    sword.identify();
    let known = lines(&sword, &c);
    assert!(
        known
            .iter()
            .any(|l| l.english(&c) == "To hit +0, damage 1d9+2")
    );
    let affixes: Vec<(LineKind, String)> = (known.iter())
        .filter(|l| matches!(l.kind, LineKind::Affix(_)))
        .map(|l| (l.kind, l.english(&c)))
        .collect();
    assert_eq!(
        affixes,
        [
            (
                LineKind::Affix(AffixKind::Prefix),
                "Sharp: +2 damage".into()
            ),
            (
                LineKind::Affix(AffixKind::Suffix),
                "of Celerity: attacks a little faster".into()
            ),
        ]
    );
    // The item level is a hidden number: never shown.
    assert!(!known.iter().any(|l| l.english(&c).contains("Item level")));
    // Global effects say so; speed stays in words.
    let mut gloves = item(
        &c,
        "leather_gloves",
        &[("vicious", 1, 1), ("of_celerity", 8, 14)],
        None,
    );
    gloves.identify();
    let words = text(&gloves);
    assert!(
        words.contains(&"Vicious: +1 damage with every attack".to_string()),
        "{words:?}"
    );
    assert!(words.contains(&"of Celerity: all your attacks are much faster".to_string()));
    assert!(
        !words
            .iter()
            .any(|l| l.contains('%') && l.contains("faster"))
    );
    // Missile weapons and armour.
    let bow = text(&Stack::one(object(&c, "long_bow")));
    assert_eq!(
        bow[1..],
        [
            "Bow, readied as a missile weapon; shoots arrows",
            "Damage 1d8+2 a shot; criticals on 22–24, ×3 damage",
            "Piercing damage",
            "Needs Strength 14 to draw",
            "Shoots up to 15 cells",
            "To hit +0, damage 1d8+2, range 15",
        ]
    );
    let mail = text(&Stack::one(object(&c, "chain_mail")));
    assert_eq!(
        mail[1..],
        [
            "Worn: body",
            "Armour +2",
            "Protection 3 (+1 against slashing, −1 against piercing)",
            "Dexterity adds at most +4 to Defence while worn",
            "Dv +2, Pv 3",
        ]
    );
    // Penetration is a fact, never a number.
    let hammer = text(&Stack::one(object(&c, "war_hammer")));
    assert!(hammer.iter().any(|l| l == "Pierces armour"), "{hammer:?}");
    assert!(!hammer.iter().any(|l| l.contains("enetrat")), "{hammer:?}");
    let great = text(&Stack::one(object(&c, "great_sword")));
    assert!(great.contains(&"Great blade, for both hands".to_string()));
    assert!(great.contains(&"Slow to strike".to_string()));
    let mut arrows = Stack::one(object(&c, "arrow"));
    arrows.count = 12;
    let arrows = text(&arrows);
    assert_eq!(arrows[0], "12 arrows · iron head, wood shaft · 360 g");
    assert!(arrows.contains(&"Ammunition, quivered; shot from bows".to_string()));
}

#[test]
fn a_weapon_of_a_much_lighter_material_is_said_to_be_light_in_the_hand() {
    // A mithril great sword swings 15 % faster than a steel one (`variant::swing`): in words only.
    use super::describe::lines;
    let c = content();
    let mithril = c.material_id("mithril").expect("mithril");
    let sword = Stack::one(object(&c, "great_sword")).with_parts(vec![
        crate::item_parts::ItemPart::material(&c, None, mithril),
    ]);
    let words: Vec<String> = (lines(&sword, &c).into_iter())
        .map(|l| l.english(&c))
        .collect();
    assert!(
        words.contains(&"Light in the hand".to_string()),
        "{words:?}"
    );
}

/// The English lines of `object`'s description.
fn described(c: &Content, object_id: &str) -> Vec<String> {
    let stack = Stack::one(object(c, object_id));
    (super::describe::lines(&stack, c).into_iter())
        .map(|l| l.english(c))
        .collect()
}

#[test]
fn a_tower_shield_is_said_to_slow_the_blows_beside_it() {
    let c = content();
    let words = described(&c, "tower_shield");
    assert!(
        words.contains(&"Slows the blows and throws beside it".to_string()),
        "{words:?}"
    );
}

#[test]
fn a_buckler_is_not_said_to_slow_the_blows_beside_it() {
    let c = content();
    let words = described(&c, "buckler");
    assert!(
        !words.contains(&"Slows the blows and throws beside it".to_string()),
        "{words:?}"
    );
}

/// A spell scroll is among loot's bases from its own item level on, and not below it: the deep
/// spells come only deep. Which spell each scroll teaches and how common it is are data.
#[test]
fn a_spell_scroll_is_found_from_its_own_item_level_and_not_below() {
    let c = content();
    let among = |id: ObjectId, level: u8| {
        let spec = loot::Spec::new(loot::Origin::Floor, level);
        loot::bases(&c, &spec).iter().any(|&(o, _)| o == id)
    };
    let scrolls = (c.object_defs().iter().enumerate())
        .filter(|(_, o)| o.frequency > 0 && o.read.as_ref().is_some_and(|r| r.spell().is_some()));
    for (i, def) in scrolls {
        let id = ObjectId(i as u16);
        assert!(among(id, def.level.max(1)), "{} at {}", def.id, def.level);
        if def.level > 1 {
            assert!(!among(id, def.level - 1), "{} below {}", def.id, def.level);
        }
    }
}

/// Fixture affixes for the system effects: no shipped file has
/// them yet, so the tests bring their own.
const SYSTEM_AFFIXES: &str = r#"
[[prefix]]
id = "fixture_tireless"
name = "Tireless"
effect = "resource_max"
resource = "stamina"
category = "stamina"
bases = ["ring", "body"]
tiers = [{ level = 1, min = 1, max = 5 }]

[[prefix]]
id = "fixture_mage_wrought"
name = "Mage-wrought"
effect = "spell_ease"
category = "spell_armour"
bases = ["body", "helmet", "shield"]
tiers = [{ level = 1, min = 4, max = 20 }]

[[suffix]]
id = "fixture_of_fury"
name = "of Fury"
effect = "resource_max"
resource = "rage"
category = "rage"
bases = ["ring"]
tiers = [{ level = 1, min = 2, max = 8 }]

[[suffix]]
id = "fixture_of_thrift"
name = "of Thrift"
effect = "mana_cost"
category = "mana_cost"
bases = ["ring"]
tiers = [{ level = 1, min = 4, max = 16 }]
"#;

fn system_content() -> Content {
    let mut files = crate::content::ContentFiles::builtin();
    files.insert("data/affixes/zz_fixture.toml", SYSTEM_AFFIXES);
    Content::load(&files).expect("fixture affixes are valid")
}

/// The system effects sum like the rest; a pooled one by its resource, never into another
/// pool's; Mage-wrought is the piece's own.
#[test]
fn system_effects_sum_and_pooled_ones_by_their_resource() {
    let c = system_content();
    let ring = |affixes: &[(&str, u8, i32)]| item(&c, "iron_ring", affixes, None);
    let inventory = vec![
        ring(&[("fixture_tireless", 1, 2), ("fixture_of_thrift", 1, 5)]),
        ring(&[("fixture_tireless", 1, 3), ("fixture_of_fury", 1, 4)]),
        item(&c, "chain_mail", &[("fixture_mage_wrought", 1, 7)], None),
    ];
    let mut worn = crate::equipment::Equipment::default();
    for (slot, i) in [("left_ring", 0), ("right_ring", 1), ("body", 2)] {
        worn.put(&[c.slot_id(slot).unwrap()], i);
    }
    let mods = Mods::worn(&inventory, &worn, &c);
    let pool = |id: &str| c.resource_id(id).expect(id);
    let max = |id: &str| mods.resource(Effect::ResourceMax, pool(id));
    assert_eq!(max("stamina"), 5, "two Tireless rings add");
    assert_eq!(max("rage"), 4);
    assert_eq!(max("inspiration"), 0);
    assert_eq!(mods.resource(Effect::ResourceRate, pool("stamina")), 0);
    assert_eq!(mods.get(Effect::ResourceMax), 0, "only by a pool");
    assert_eq!(mods.get(Effect::ManaCost), 5);
    assert_eq!(mods.get(Effect::SpellEase), 0, "local: not the wearer's");
    assert_eq!(Mods::local(&inventory[2], &c).get(Effect::SpellEase), 7);
    // In words, once identified.
    let mut known = inventory[1].clone();
    known.identify();
    let mut armour = inventory[2].clone();
    armour.identify();
    let words: Vec<String> = [known, armour]
        .iter()
        .flat_map(|s| describe::lines(s, &c))
        .map(|l| l.english(&c))
        .collect();
    for phrase in [
        "+3 to maximum stamina",
        "+4 to maximum rage",
        "hinders casting 7 points less",
    ] {
        assert!(
            words.iter().any(|w| w.contains(phrase)),
            "{phrase} in {words:?}"
        );
    }
    // Mage-wrought rolls only on a piece that hinders casting: every armour piece with a weight,
    // light armour too.
    let a = c.affixes().get("fixture_mage_wrought").expect("fixture");
    let body = |id: &str| c.object(object(&c, id));
    assert!(may_roll(&c, a, ItemKind::Body, body("chain_mail")));
    assert!(may_roll(&c, a, ItemKind::Body, body("leather_jerkin")));
    let weightless = crate::content::ObjectDef {
        weight: 0,
        ..body("leather_jerkin").clone()
    };
    assert!(!may_roll(&c, a, ItemKind::Body, &weightless));
}

/// Mage-wrought eases only a piece that hinders casting: clothing (a robe) and a pipe weigh
/// something but are of no armour class (`[somatic] classes`), so it never rolls on them.
#[test]
fn mage_wrought_never_rolls_on_clothing_or_a_pipe() {
    let c = content();
    let a = c.affixes().get("mage_wrought").expect("mage_wrought");
    let def = |id: &str| c.object(object(&c, id));
    assert!(may_roll(&c, a, ItemKind::Body, def("chain_mail")));
    assert!(!may_roll(&c, a, ItemKind::Body, def("robe")), "a robe");
    assert!(!may_roll(&c, a, ItemKind::Pipe, def("pipe")), "a pipe");
}

/// The flat roll: evenly among every tier the item level reaches, tier 1 to the highest; past
/// the last tier the whole ladder.
#[test]
fn tiers_roll_flat_over_every_tier_the_item_level_reaches() {
    use crate::content::Tier;
    let ladder = |levels: &[u8]| AffixDef {
        id: "x".into(),
        name: "X".into(),
        kind: AffixKind::Prefix,
        effect: Effect::Damage,
        category: "x".into(),
        skill: None,
        damage_type: None,
        resource: None,
        tag: None,
        bases: vec![ItemKind::Weapon],
        weight: 100,
        cursed: false,
        tiers: (levels.iter())
            .map(|&level| Tier {
                level,
                dice: 1,
                min: 1,
                max: 1,
                light: None,
            })
            .collect(),
    };
    let a = ladder(&[1, 4, 8, 12, 16, 20, 24, 28, 32, 36, 40]);
    let rolled = |a: &AffixDef, level| loot::tiers_rolled(a, level);
    assert_eq!(rolled(&a, 1), 0..1, "level 1: tier 1");
    assert_eq!(rolled(&a, 7), 0..2, "level 7: tiers 1 and 2");
    assert_eq!(rolled(&a, 12), 0..4, "level 12: tiers 1 to 4");
    assert_eq!(rolled(&a, 40), 0..11, "level 40: the whole ladder");
    assert_eq!(
        rolled(&a, 60),
        0..11,
        "past the last: the whole ladder still"
    );
    let gap = ladder(&[3, 12]);
    assert_eq!(rolled(&gap, 2), 0..0, "none found");
    assert_eq!(rolled(&gap, 9), 0..1, "a gap: the first");
}

/// An affix's tier is one even draw among those the item level reaches: the first on the
/// lowest draw, the top one on the highest (a long sword's first prefix of more than one tier at
/// item level 40, picked on the first draw of its band).
#[test]
fn loot_rolls_an_affixes_tier_evenly_from_the_first_to_the_top() {
    let c = crate::test_support::builtin();
    let sword = c.object(object(&c, "long_sword"));
    let mut open: Vec<&AffixDef> = (c.affixes().all().iter())
        .filter(|a| a.kind == AffixKind::Prefix && a.weight > 0 && a.tiers_at(40) > 0)
        .filter(|a| may_roll(&c, a, sword.kind.expect("a weapon"), sword))
        .collect();
    open.sort_by(|a, b| a.id.cmp(&b.id));
    let total: u32 = open.iter().map(|a| a.weight).sum();
    let (mut from, mut chosen) = (0, None);
    for a in &open {
        if loot::tiers_rolled(a, 40).len() > 1 {
            chosen = Some(*a);
            break;
        }
        from += a.weight;
    }
    let a = chosen.expect("a prefix of several tiers");
    let tiers = u32::try_from(loot::tiers_rolled(a, 40).len()).expect("few");
    for (draw, tier) in [(0, 1), (tiers - 1, tiers)] {
        let rng = &mut crate::test_support::drawing("tier", &[(total, from), (tiers, draw)]);
        let got = loot::roll_affix(&c, rng, sword, 40, AffixKind::Prefix, &[]).expect("an affix");
        assert_eq!(
            (got.id.as_str(), u32::from(got.tier)),
            (a.id.as_str(), tier)
        );
    }
}

/// The module that reads each effect, and its source. An exhaustive match, so a new effect has
/// to name its hook here.
fn reader(effect: Effect) -> (&'static str, &'static str) {
    const MODS: (&str, &str) = ("magic/mods.rs", include_str!("mods.rs"));
    const ACTOR: (&str, &str) = (
        "world/turn/actor.rs",
        include_str!("../world/turn/actor.rs"),
    );
    match effect {
        Effect::ToHit
        | Effect::Damage
        | Effect::ExtraDamage
        | Effect::Elemental
        | Effect::Threat
        | Effect::Crit
        | Effect::Bane
        | Effect::Resistance
        | Effect::Stat(_)
        | Effect::Light
        | Effect::Range
        | Effect::Skill => MODS,
        Effect::Draw
        | Effect::Parry
        | Effect::Armour
        | Effect::Shield
        | Effect::MaxDex
        | Effect::Dodge
        | Effect::Deflection
        | Effect::Natural
        | Effect::MaxHp
        | Effect::MaxMana => ACTOR,
        Effect::Weight | Effect::Protection => ("object.rs", include_str!("../object.rs")),
        Effect::Proof => ("magic/worked.rs", include_str!("worked.rs")),
        Effect::AttackSpeed | Effect::MoveSpeed => (
            "world/turn/schedule.rs",
            include_str!("../world/turn/schedule.rs"),
        ),
        Effect::Durability => (
            "world/combat/shoot.rs",
            include_str!("../world/combat/shoot.rs"),
        ),
        Effect::Regeneration => (
            "world/health/status.rs",
            include_str!("../world/health/status.rs"),
        ),
        Effect::ManaRegeneration | Effect::ManaCost => (
            "world/magic/mana.rs",
            include_str!("../world/magic/mana.rs"),
        ),
        Effect::Carry => ("burden.rs", include_str!("../burden.rs")),
        Effect::Stealth => ("noise.rs", include_str!("../noise.rs")),
        Effect::SpellEase => (
            "world/magic/hindrance.rs",
            include_str!("../world/magic/hindrance.rs"),
        ),
        Effect::SpellToHit | Effect::SpellThreat => (
            "world/magic/spell_rung.rs",
            include_str!("../world/magic/spell_rung.rs"),
        ),
        Effect::SpellRungs
        | Effect::SpellBonus
        | Effect::SpellSides
        | Effect::SpellDice
        | Effect::SpellReroll
        | Effect::SpellReach
        | Effect::SpellDuration
        | Effect::WandRungs => (
            "world/magic/spell_mods.rs",
            include_str!("../world/magic/spell_mods.rs"),
        ),
        Effect::ManaOnKill | Effect::ResourceOnKill => (
            "world/items/siphon.rs",
            include_str!("../world/items/siphon.rs"),
        ),
        Effect::ResourceMax | Effect::ResourceRate => (
            "world/character/resource.rs",
            include_str!("../world/character/resource.rs"),
        ),
        Effect::ActiveStamina => (
            "world/combat/weapon_active.rs",
            include_str!("../world/combat/weapon_active.rs"),
        ),
        Effect::DoorKick => (
            "world/fixtures/door.rs",
            include_str!("../world/fixtures/door.rs"),
        ),
        Effect::DigPercent => (
            "world/crafting/dig.rs",
            include_str!("../world/crafting/dig.rs"),
        ),
        Effect::Hunger => (
            "world/health/hunger.rs",
            include_str!("../world/health/hunger.rs"),
        ),
        Effect::TrapDamage => (
            "world/fixtures/trap.rs",
            include_str!("../world/fixtures/trap.rs"),
        ),
        Effect::DiseaseCheck => (
            "world/health/disease.rs",
            include_str!("../world/health/disease.rs"),
        ),
        Effect::PotionKept => (
            "world/health/potion.rs",
            include_str!("../world/health/potion.rs"),
        ),
    }
}

/// Every shipped affix's effect is read by its hook: a file whose effect nothing reads
/// (a dead effect) fails here, naming the affix and the module that should.
#[test]
fn every_shipped_affix_effect_is_read_by_its_hook() {
    let c = content();
    for a in c.affixes().all() {
        let (file, source) = reader(a.effect);
        let name = match a.effect {
            Effect::Stat(_) => "Stat".to_string(),
            other => format!("{other:?}"),
        };
        let needle = format!("Effect::{name}");
        assert!(
            source.contains(&needle),
            "{}'s effect `{}` is not read in {file} ({needle})",
            a.id,
            a.effect.id()
        );
    }
}

/// The module that reads each skill benefit through `Actor::skill_effect` (so magic items' skill
/// affixes count), and its source. An exhaustive match, so a new benefit has to name its hook.
fn skill_reader(effect: crate::skills::Effect) -> (&'static str, &'static str) {
    use crate::skills::Effect as S;
    const ACTOR: (&str, &str) = (
        "world/turn/actor.rs",
        include_str!("../world/turn/actor.rs"),
    );
    const SEARCH: (&str, &str) = (
        "world/skills/search.rs",
        include_str!("../world/skills/search.rs"),
    );
    const SCHEDULE: (&str, &str) = (
        "world/turn/schedule.rs",
        include_str!("../world/turn/schedule.rs"),
    );
    match effect {
        S::Dodge | S::Listen | S::Speed | S::Quiet | S::Hide => ACTOR,
        S::Search | S::SearchReach | S::Spot | S::DetectTraps => SEARCH,
        S::Study => (
            "world/magic/learn.rs",
            include_str!("../world/magic/learn.rs"),
        ),
        S::Cast | S::Ward => (
            "world/magic/miscast.rs",
            include_str!("../world/magic/miscast.rs"),
        ),
        S::School => (
            "world/magic/school.rs",
            include_str!("../world/magic/school.rs"),
        ),
        S::Decipher => (
            "world/magic/decipher.rs",
            include_str!("../world/magic/decipher.rs"),
        ),
        S::Disarm => (
            "world/skills/disarm.rs",
            include_str!("../world/skills/disarm.rs"),
        ),
        S::Sidestep => (
            "world/skills/sidestep.rs",
            include_str!("../world/skills/sidestep.rs"),
        ),
        S::Fall => (
            "world/skills/fall.rs",
            include_str!("../world/skills/fall.rs"),
        ),
        S::Burden | S::Travel | S::Wade | S::Footing => SCHEDULE,
        S::Forage => (
            "world/skills/forage.rs",
            include_str!("../world/skills/forage.rs"),
        ),
        S::Wedge => (
            "world/skills/wedge.rs",
            include_str!("../world/skills/wedge.rs"),
        ),
        S::Freshness => (
            "world/health/freshness.rs",
            include_str!("../world/health/freshness.rs"),
        ),
        S::Bargain => (
            "world/people/shop.rs",
            include_str!("../world/people/shop.rs"),
        ),
        S::Identify | S::IdentifyPotion | S::IdentifyMagic => (
            "world/skills/appraise.rs",
            include_str!("../world/skills/appraise.rs"),
        ),
        S::Herbs => (
            "world/skills/forage.rs",
            include_str!("../world/skills/forage.rs"),
        ),
        S::Dig => (
            "world/crafting/dig.rs",
            include_str!("../world/crafting/dig.rs"),
        ),
        S::Kick => (
            "world/fixtures/door.rs",
            include_str!("../world/fixtures/door.rs"),
        ),
        S::Lookout | S::Stalk | S::Evade => (
            "world/levels/encounter.rs",
            include_str!("../world/levels/encounter.rs"),
        ),
        S::Steal => (
            "world/skills/steal.rs",
            include_str!("../world/skills/steal.rs"),
        ),
        S::Feint => (
            "world/skills/feint.rs",
            include_str!("../world/skills/feint.rs"),
        ),
        S::TalkPast => (
            "world/levels/talk_past.rs",
            include_str!("../world/levels/talk_past.rs"),
        ),
        // A gate of no points: `Ability::had_by` asks whether it is trained.
        S::ThrowVoice => ("ability.rs", include_str!("../ability.rs")),
        S::Heal => (
            "world/health/heal.rs",
            include_str!("../world/health/heal.rs"),
        ),
        S::Tame => (
            "world/allies/tame.rs",
            include_str!("../world/allies/tame.rs"),
        ),
        S::Intimidate => (
            "world/classes/war_cry.rs",
            include_str!("../world/classes/war_cry.rs"),
        ),
        S::SongDegrees | S::SongCraft => (
            "world/skills/song.rs",
            include_str!("../world/skills/song.rs"),
        ),
        S::Escape => (
            "world/health/hold.rs",
            include_str!("../world/health/hold.rs"),
        ),
        S::Climb => (
            "world/fixtures/trap.rs",
            include_str!("../world/fixtures/trap.rs"),
        ),
        S::Pick => (
            "world/skills/lockpick.rs",
            include_str!("../world/skills/lockpick.rs"),
        ),
        S::Craft => ACTOR,
        S::EnchantLevel => (
            "world/crafting/enchant.rs",
            include_str!("../world/crafting/enchant.rs"),
        ),
        S::Swim => (
            "world/levels/ice.rs",
            include_str!("../world/levels/ice.rs"),
        ),
        S::Resist => (
            "world/skills/knowledge.rs",
            include_str!("../world/skills/knowledge.rs"),
        ),
        S::SteadyEase => (
            "world/levels/footing.rs",
            include_str!("../world/levels/footing.rs"),
        ),
        S::ManaRegen | S::MaxMana => (
            "world/magic/concentration.rs",
            include_str!("../world/magic/concentration.rs"),
        ),
    }
}

/// Every shipped skill suffix raises a skill with a benefit, and every benefit of it is read
/// through `Actor::skill_effect`: a suffix of a skill nothing reads yet,
/// or a benefit read past the items' bonus (the shops' bargain once was), fails here.
#[test]
fn every_shipped_skill_suffix_raises_a_read_benefit() {
    let c = content();
    let suffixes: Vec<_> = (c.affixes().all().iter())
        .filter(|a| a.effect == Effect::Skill)
        .collect();
    assert!(suffixes.len() >= 15, "the skill suffixes ship");
    for a in suffixes {
        let skill = c.skill(a.skill.expect("a skill affix names its skill"));
        assert!(
            !skill.benefits.is_empty(),
            "{} raises {}, which gives nothing yet",
            a.id,
            skill.name
        );
        for b in &skill.benefits {
            let (file, source) = skill_reader(b.effect);
            let needle = format!("Effect::{:?})", b.effect);
            // A profession's craft is read for its one skill (`skill_effect_of`), affixes counted.
            let read = (source.lines()).any(|l| {
                (l.contains("skill_effect(") || l.contains("skill_effect_of("))
                    && l.contains(&needle)
            });
            assert!(
                read,
                "{}'s skill {} gives `{}`, not read through skill_effect in {file}",
                a.id,
                skill.name,
                b.effect.id()
            );
        }
    }
}

/// Every element (a damage type that is not physical) has a typed resistance suffix, and every
/// one but force an elemental weapon prefix: force stays the spells' kind.
#[test]
fn every_element_has_a_resistance_and_all_but_force_a_weapon_prefix() {
    let c = content();
    let of = |effect: Effect, kind: crate::content::DamageTypeId| {
        (c.affixes().all().iter())
            .filter(|a| a.effect == effect && a.damage_type == Some(kind))
            .count()
    };
    for (i, t) in c.damage_types().iter().enumerate() {
        let kind = crate::content::DamageTypeId(i as u8);
        if t.physical {
            assert_eq!(
                of(Effect::Elemental, kind) + of(Effect::Resistance, kind),
                0
            );
            continue;
        }
        assert_eq!(of(Effect::Resistance, kind), 1, "a suffix resists {}", t.id);
        let prefixes = if t.id == "force" { 0 } else { 1 };
        assert_eq!(of(Effect::Elemental, kind), prefixes, "{}'s prefixes", t.id);
    }
}

/// Whether of Proof may roll on a long sword at item level `level` (one of the suffixes a pick
/// draws among there).
fn proof_may_roll(c: &Content, level: u8) -> bool {
    let sword = c.object(object(c, "long_sword"));
    let proof = c.affixes().get("of_proof").expect("of Proof");
    proof.weight > 0
        && proof.tiers_at(level) > 0
        && may_roll(c, proof, sword.kind.expect("a weapon"), sword)
}

/// Of Proof rolls in loot from its first tier's item level, and never below it.
#[test]
fn of_proof_may_roll_from_its_first_tiers_level_and_not_below() {
    let c = content();
    let first = c.affixes().get("of_proof").expect("of Proof").tiers[0].level;
    assert!(proof_may_roll(&c, first));
    assert!(!proof_may_roll(&c, first - 1));
}

/// Unidentified, a sword of Proof says nothing of it.
#[test]
fn of_proof_is_unsaid_while_unidentified() {
    let c = content();
    let sword = item(&c, "long_sword", &[("of_proof", 1, 1)], None);
    assert!(!(describe::lines(&sword, &c).iter()).any(|l| l.english(&c).contains("damage it")));
}

/// Identified, it is named for it.
#[test]
fn of_proof_is_named_once_identified() {
    let c = content();
    let mut sword = item(&c, "long_sword", &[("of_proof", 1, 1)], None);
    sword.identify();
    assert_eq!(sword.describe(&c), "a long sword of Proof");
}

/// Identified, it says that nothing can damage it.
#[test]
fn of_proof_says_nothing_can_damage_it_once_identified() {
    let c = content();
    let mut sword = item(&c, "long_sword", &[("of_proof", 1, 1)], None);
    sword.identify();
    let lines: Vec<String> = describe::lines(&sword, &c)
        .iter()
        .map(|l| l.english(&c))
        .collect();
    assert!(
        lines.iter().any(|l| l == "of Proof: nothing can damage it"),
        "{lines:?}"
    );
}

/// A tier's `dice`: Heavy's top tier adds 2d10 and Flaming's
/// 2d8 fire; dice summed come to as many as the most and sides as great as all of them at best
/// (2d10 and 1d12: 2d16; one die each sums as ever, 1d8 and 1d6: 1d14); the description and the
/// effect both say so.
#[test]
fn a_tier_of_two_dice_adds_two_dice() {
    use crate::combat::Profile;
    use crate::dice::Dice;
    let c = content();
    let top = |id: &str| {
        let a = c.affixes().get(id).expect(id);
        let t = a.tiers.last().expect("tiers");
        (u8::try_from(a.tiers.len()).expect("tiers"), t.dice, t.max)
    };
    let (heavy, flaming) = (top("heavy"), top("flaming"));
    assert_eq!((heavy.1, heavy.2), (2, 10), "Heavy's top: 2d10");
    assert_eq!((flaming.1, flaming.2), (2, 8), "Flaming's top: 2d8");
    let profile = |affixes: &[(&str, u8, i32)]| {
        let sword = item(&c, "long_sword", affixes, Some("Test Bite"));
        let mut p = Profile::bare(&sword.attack(&c).expect("a weapon"));
        mods::Mods::local(&sword, &c).sharpen(&mut p);
        p
    };
    let p = profile(&[("heavy", heavy.0, 10), ("flaming", flaming.0, 8)]);
    assert_eq!(p.extra, Some(Dice::of(2, 10)));
    assert_eq!(p.riders.last().map(|r| r.dice), Some(Dice::of(2, 8)));
    // Dice of one family from two pieces (a bow's and its arrows'), or an attack's own and an
    // affix's: as many dice as the most, sides as great as all of them at best.
    assert_eq!(mods::summed_dice(20 + 12, 2), Some(Dice::of(2, 16)));
    assert_eq!(
        mods::summed_dice(8 + 6, 1),
        Some(Dice::of(1, 14)),
        "the sides add up"
    );
    assert_eq!(mods::summed_dice(1, 1), None, "no die of one side");
    let sword = item(&c, "long_sword", &[("heavy", heavy.0, 10)], None);
    let line = (sword.magic().expect("magic").rolled(&c).first())
        .map(|r| crate::messages::english_msg(&c, &describe::phrase(r, ItemKind::Weapon, &c)));
    assert_eq!(line.as_deref(), Some("adds 2d10 damage"));
}
