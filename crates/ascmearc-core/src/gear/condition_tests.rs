//! The condition creature gear spawns in (`gear/condition.rs`, #1193): the shares by tribe
//! over many creatures, the kind by the material, protected items untouched, the loader's checks,
//! and a damaged weapon in a creature's hand; the make by item level (#1436).

use super::condition::{apply, conditioned, kind, stream};
use crate::content::{Content, ContentFiles, CreatureId, ItemHarm, ObjectId, PER_MILLE};
use crate::gear;
use crate::item_parts::ItemPart;
use crate::kit::Pack;
use crate::magic::Worked;
use crate::magic::make::make;
use crate::object::Stack;
use crate::rng::Rng;
use crate::test_support::{CONTENT, drawing};
use crate::world::*;
use std::collections::BTreeSet;

fn creature(id: &str) -> CreatureId {
    CONTENT.creature_id(id).expect(id)
}

/// A long sword (or `object`) of `material`.
fn of(object: &str, material: &str) -> Stack {
    let m = CONTENT.material_id(material).expect(material);
    Stack::one(CONTENT.object_id(object).expect(object))
        .with_parts(vec![ItemPart::material(&CONTENT, None, m)])
}

/// The bands of `odds`: each condition's first and last draw (of `PER_MILLE`) and what it gives
/// (`None` damaged, else the improvements), the as-made rest last.
fn bands(odds: &crate::content::Odds) -> Vec<(u32, u32, Option<u8>)> {
    let mut from = 0;
    let mut bands = Vec::new();
    let each = [
        (None, odds.damaged),
        (Some(1), odds.fine),
        (Some(2), odds.marvellous),
        (Some(3), odds.masterwork),
    ];
    for (gives, chance) in each {
        if chance > 0 {
            bands.push((from, from + u32::from(chance) - 1, gives));
        }
        from += u32::from(chance);
    }
    if from < PER_MILLE {
        bands.push((from, PER_MILLE - 1, Some(0)));
    }
    bands
}

/// What an iron long sword comes to in the gear of creature `id` on a level of item level
/// `level`, its condition drawn on `draw`.
fn sword_on(id: &str, level: u8, draw: u32) -> Stack {
    let mut pack = Pack {
        items: vec![of("long_sword", "iron")],
        ..Pack::default()
    };
    let rng = &mut drawing("condition", &[(PER_MILLE, draw)]);
    apply(&CONTENT, rng, (creature(id), level, ""), &mut pack);
    pack.items.remove(0)
}

/// What a piece came to: `None` damaged, else its improvements (0 as made).
fn came_to(stack: &Stack) -> Option<u8> {
    match stack.worked() {
        None => Some(0),
        Some(w) if w.damaged => None,
        Some(w) => Some(u8::try_from(w.improvements()).expect("few")),
    }
}

/// A piece of a creature's gear takes the condition its draw falls in, by the odds of its
/// tribe with the item level's row: on the first and the last draw of each band, for creatures
/// of several tribes. How often each comes is the odds themselves, data.
#[test]
fn a_piece_takes_the_condition_its_draw_falls_in() {
    let rules = CONTENT.gear_condition();
    for id in [
        "skeleton_warrior",
        "kobold",
        "duergar_warrior",
        "hobgoblin",
        "footpad",
    ] {
        let tribe = rules.odds(&CONTENT.creature(creature(id)).tags);
        let odds = tribe.with_row(&rules.at_item_level(1));
        for (first, last, gives) in bands(&odds) {
            for draw in [first, last] {
                assert_eq!(came_to(&sword_on(id, 1, draw)), gives, "{id}, draw {draw}");
            }
        }
    }
}

/// A creature takes the odds of the first tribe whose tag it has: a hobgoblin, a goblin too,
/// the hobgoblins'.
#[test]
fn a_creature_takes_the_odds_of_the_first_tribe_whose_tag_it_has() {
    let rules = CONTENT.gear_condition();
    let tags = &CONTENT.creature(creature("hobgoblin")).tags;
    let first = (rules.tribes.iter())
        .find(|t| tags.contains(&t.tag))
        .expect("a tribe");
    assert_eq!(rules.odds(tags), first.odds);
}

#[test]
fn the_kind_is_one_the_material_can_suffer() {
    let kinds = [
        ("long_sword", "iron", ItemHarm::Rust),
        ("long_sword", "steel", ItemHarm::Rust),
        ("long_sword", "bronze", ItemHarm::Acid),
        ("long_sword", "silver", ItemHarm::Acid),
        ("long_sword", "mithril", ItemHarm::Acid),
        ("long_sword", "adamantium", ItemHarm::Work),
        ("quarterstaff", "wood", ItemHarm::Work),
        ("leather_jerkin", "leather", ItemHarm::Work),
    ];
    for (object, material, harm) in kinds {
        assert_eq!(
            kind(&CONTENT, &of(object, material)),
            harm,
            "{object} of {material}"
        );
    }
    // Every material: never a kind it always withstands.
    for m in CONTENT.materials() {
        let stack = of("long_sword", &m.id);
        let k = kind(&CONTENT, &stack);
        assert!(k == ItemHarm::Work || m.resists().of(k) < 100, "{}", m.id);
    }
}

/// A long sword of no make, a unique, one of Proof, and one with another affix.
fn protected() -> [Stack; 3] {
    use crate::magic::{Affix, Magic, Rarity};
    let sword = CONTENT.object_id("long_sword").expect("sword");
    let magic = |unique: Option<&str>, affixes: &[&str]| Magic {
        rarity: if unique.is_some() {
            Rarity::Unique
        } else {
            Rarity::Rare
        },
        level: 6,
        affixes: (affixes.iter())
            .map(|id| Affix {
                id: (*id).into(),
                tier: 1,
                value: 1,
            })
            .collect(),
        name: unique.map(|_| "Widowmaker".into()),
        identified: false,
        carried: 0,
        curse_known: false,
        unique: unique.map(Into::into),
    };
    [
        Stack::with_magic(sword, 1, magic(Some("widowmaker"), &[])),
        Stack::with_magic(sword, 1, magic(None, &["of_proof"])),
        Stack::with_magic(sword, 1, magic(None, &["sharp"])),
    ]
}

/// A unique never takes a condition.
#[test]
fn a_unique_takes_no_condition() {
    assert!(!conditioned(&CONTENT, &BTreeSet::new(), &protected()[0]));
}

/// An item of Proof never takes one.
#[test]
fn an_item_of_proof_takes_no_condition() {
    assert!(!conditioned(&CONTENT, &BTreeSet::new(), &protected()[1]));
}

/// Another affix protects nothing.
#[test]
fn another_affix_protects_nothing() {
    assert!(conditioned(&CONTENT, &BTreeSet::new(), &protected()[2]));
}

/// A plain sword takes a condition, unless a quest may ask for it.
#[test]
fn a_quests_object_takes_no_condition() {
    let plain = of("long_sword", "iron");
    assert!(conditioned(&CONTENT, &BTreeSet::new(), &plain));
    assert!(!conditioned(
        &CONTENT,
        &BTreeSet::from([plain.object]),
        &plain
    ));
}

/// On a draw that damages, the protected pieces stay as made and the other is damaged.
#[test]
fn a_draw_that_damages_leaves_the_protected_as_made() {
    let mut pack = Pack {
        items: protected().to_vec(),
        ..Pack::default()
    };
    let skeleton = creature("skeleton_warrior");
    let rules = CONTENT.gear_condition();
    let odds = (rules.odds(&CONTENT.creature(skeleton).tags)).with_row(&rules.at_item_level(1));
    assert!(odds.damaged > 0, "the skeleton's gear may be damaged");
    // The draw the one unprotected piece takes: the first, damaged.
    apply(
        &CONTENT,
        &mut drawing("condition", &[(PER_MILLE, 0)]),
        (skeleton, 1, ""),
        &mut pack,
    );
    assert!(pack.items[..2].iter().all(|s| s.worked().is_none()));
    assert!(pack.items[2].worked().is_some_and(|w| w.damaged));
}

/// Every fixed quest's object is among the protected.
#[test]
fn every_fixed_quests_object_is_protected() {
    for q in CONTENT.quests().iter().filter(|q| !q.is_rolled()) {
        if let Some((o, _)) = q.hand_in() {
            assert!(CONTENT.quest_objects("").contains(&o), "{}", q.id);
        }
    }
}

/// #3367: the quest objects gathered at load are those of the whole loaded content: every
/// quest's, fixed or rolled from any branch's creatures, and every quest unique's, walked
/// here as the gear's condition walked them on every roll before.
#[test]
fn the_quest_objects_gathered_at_load_are_the_whole_contents() {
    let open = |_: &str| true;
    let walked: BTreeSet<ObjectId> = (CONTENT.quests().iter())
        .flat_map(|def| {
            let fixed = (!def.is_rolled()).then(|| def.hand_in().map(|(o, _)| o));
            let rolled = (def.candidates(&CONTENT, &open).into_iter())
                .filter_map(|c| CONTENT.object_id(&c.target));
            fixed.flatten().into_iter().chain(rolled)
        })
        .chain(CONTENT.quest_unique_objects())
        .collect();
    assert!(!walked.is_empty(), "the built-in quests ask for objects");
    assert_eq!(CONTENT.quest_objects(""), walked);
}

/// #3593: another campaign's quest object keeps no item from its condition roll: the apples
/// Three apples (the test world's) asks for are quest objects of its own campaign only.
#[test]
fn another_campaigns_quest_object_takes_its_condition() {
    let apple = CONTENT.object_id("apple").expect("apple");
    assert!(CONTENT.quest_objects("showcase").contains(&apple));
    assert!(!CONTENT.quest_objects("ceaptun").contains(&apple));
}

/// #1444: adamantium drawn damaged stays as made.
#[test]
fn adamantium_drawn_damaged_stays_as_made() {
    let skeleton = creature("skeleton_warrior");
    let mut pack = Pack {
        items: vec![of("long_sword", "adamantium")],
        ..Pack::default()
    };
    apply(
        &CONTENT,
        &mut drawing("condition", &[(PER_MILLE, 0)]),
        (skeleton, 1, ""),
        &mut pack,
    );
    assert!(pack.items[0].worked().is_none());
}

/// The draws are the same with or without it: an iron sword after it fares as after another
/// iron one (an invariant of each stream).
#[test]
fn adamantium_draws_as_any_other_piece() {
    let skeleton = creature("skeleton_warrior");
    for seed in 0..50 {
        let after = |first: &str| {
            let mut pack = Pack {
                items: vec![of("long_sword", first), of("long_sword", "iron")],
                ..Pack::default()
            };
            apply(
                &CONTENT,
                &mut stream(seed, "test"),
                (skeleton, 1, ""),
                &mut pack,
            );
            pack.items[1].clone()
        };
        assert_eq!(after("adamantium"), after("iron"), "seed {seed}");
    }
}

#[test]
fn a_damaged_weapon_is_weaker_in_a_creatures_hand() {
    let content = crate::test_support::builtin();
    let w = World::new(CONTENT.clone(), "traps", None).expect("traps");
    let kobold = CONTENT.creature_id("kobold").expect("kobold");
    let actor = (w.state().actors.values())
        .find(|a| a.creature == kobold)
        .expect("a kobold");
    let armed = |worked: Option<Worked>| {
        let mut a = actor.clone();
        let mut sword = of("long_sword", "iron");
        if let Some(worked) = worked {
            sword.set_worked(worked);
        }
        let mut pack = Pack::default();
        let at = pack.put(sword, &CONTENT);
        pack.equip(at, &CONTENT);
        a.edit(&content).inventory.set_stacks(pack.items, &content);
        a.edit(&content)
            .inventory
            .set_equipment(pack.equipment, &content);
        a.melee(&CONTENT)
    };
    let mut rusted = Worked::default();
    rusted.damage(ItemHarm::Rust);
    let (plain, worse) = (armed(None), armed(Some(rusted)));
    assert_eq!(worse.bonus, plain.bonus - 1, "a point less damage");
    assert_eq!(worse.to_hit, plain.to_hit);
}

#[test]
fn the_loader_refuses_odds_past_1000() {
    let load = |text: &str| {
        let mut files = ContentFiles::builtin();
        files.insert("data/gear_condition.toml", text);
        Content::load(&files).map(|_| ()).map_err(|e| e.to_string())
    };
    let default = "[default]\ndamaged = 300\nfine = 40\nmarvellous = 8\nmasterwork = 2\n";
    assert_eq!(load(default), Ok(()));
    let over = "[default]\ndamaged = 990\nfine = 40\nmarvellous = 8\nmasterwork = 2\n";
    assert!(load(over).expect_err("over").contains("1000"));
}

/// Without the file every piece spawns as made, and nothing is drawn.
#[test]
fn without_the_file_gear_is_as_made() {
    let mut files = ContentFiles::builtin();
    files.remove("data/gear_condition.toml");
    let content = Content::load(&files).expect("valid");
    let skeleton = content.creature_id("skeleton_warrior").expect("skeleton");
    let mut pack = gear::roll(&content, &mut Rng::gear(1, "test"), skeleton, 10);
    let made = pack.clone();
    let mut rng = stream(1, "test");
    let before = rng.clone();
    apply(&content, &mut rng, (skeleton, 10, ""), &mut pack);
    assert_eq!((pack.items, rng), (made.items, before));
}

/// The levels whose row gives loot no make.
fn plain_levels() -> Vec<u8> {
    (1..=crate::content::MAX_ITEM_LEVEL)
        .filter(|&l| CONTENT.gear_condition().at_item_level(l).odds().improved() == 0)
        .collect()
}

/// Loot's make draws nothing where the item level's row gives nothing.
#[test]
fn loot_of_a_plain_level_draws_no_make() {
    let sword = Stack::one(CONTENT.object_id("long_sword").expect("long sword"));
    for level in plain_levels() {
        let mut rng = Rng::stream(1, "make");
        let before = rng.clone();
        let mut made = sword.clone();
        make(&CONTENT, &mut rng, level, &mut made);
        assert_eq!((&made, rng), (&sword, before), "level {level}");
    }
}

/// Nor for what takes no make (a ring), however high the item level.
#[test]
fn a_ring_takes_no_make() {
    let ring = (CONTENT.object_defs().iter())
        .position(|o| o.is_jewellery())
        .map(|i| Stack::one(crate::content::ObjectId(i as u16)))
        .expect("a ring");
    let mut rng = Rng::stream(1, "make");
    let before = rng.clone();
    let mut made = ring.clone();
    make(
        &CONTENT,
        &mut rng,
        crate::content::MAX_ITEM_LEVEL,
        &mut made,
    );
    assert_eq!((&made, rng), (&ring, before));
}

/// A long sword found at item level 20 takes the make its draw falls in (the row's bands: never
/// damaged), on the first and the last draw of each. How often each comes is a balance probe
/// (`cargo xtask balance --only make_long_sword`).
#[test]
fn loot_takes_the_make_its_draw_falls_in() {
    let sword = Stack::one(CONTENT.object_id("long_sword").expect("long sword"));
    let odds = CONTENT.gear_condition().at_item_level(20).odds();
    assert!(odds.improved() > 0);
    for (first, last, gives) in bands(&odds) {
        for draw in [first, last] {
            let mut made = sword.clone();
            make(
                &CONTENT,
                &mut drawing("make", &[(PER_MILLE, draw)]),
                20,
                &mut made,
            );
            assert_eq!(came_to(&made), gives, "draw {draw}");
        }
    }
}

/// Creature gear adds the row of its item level to its tribe's odds: a draw that leaves a
/// skeleton's sword as made at item level 1 improves it at item level 20.
#[test]
fn creature_gear_adds_its_item_levels_row() {
    let rules = CONTENT.gear_condition();
    let tribe = rules.odds(&CONTENT.creature(creature("skeleton_warrior")).tags);
    let (shallow, deep) = (
        tribe.with_row(&rules.at_item_level(1)),
        tribe.with_row(&rules.at_item_level(20)),
    );
    let draw = (0..PER_MILLE)
        .find(|&d| shallow.of(d) == Some(0) && deep.of(d).is_some_and(|n| n > 0))
        .expect("a draw the row improves");
    assert_eq!(came_to(&sword_on("skeleton_warrior", 1, draw)), Some(0));
    assert!(came_to(&sword_on("skeleton_warrior", 20, draw)).is_some_and(|n| n > 0));
}
