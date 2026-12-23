//! The condition creature gear spawns in (`gear/condition.rs`): the shares by tribe
//! over many creatures, the kind by the material, protected items untouched, the loader's checks,
//! and a damaged weapon in a creature's hand; the make by item level.

use super::condition::{apply, conditioned, kind};
use crate::content::{CreatureId, ItemHarm, ObjectId, PER_MILLE};
use crate::item_parts::ItemPart;
use crate::kit::Pack;
use crate::magic::Worked;
use crate::magic::make::make;
use crate::object::Stack;
use crate::rng::Rng;
use crate::test_support::{CONTENT, affixed, drawing, refused_files, rigged_stream, scene};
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
        let tribe = rules.odds(|t| CONTENT.kind_is(creature(id), t));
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
    let of = |tag: &str| {
        (rules.tribes.iter())
            .find(|t| t.tag == tag)
            .expect(tag)
            .odds
    };
    assert_ne!(of("hobgoblin"), of("goblin"));
    let is = |t: &str| CONTENT.kind_is(creature("hobgoblin"), t);
    assert!(is("goblin") && is("hobgoblin"));
    assert_eq!(rules.odds(is), of("hobgoblin"));
}

/// Damaged gear shows the harm its material withstands least of those its group lists, never
/// one it always withstands: worn by work when there is none.
#[test]
fn the_kind_is_one_the_material_can_suffer() {
    let mut worn = [0, 0];
    for m in CONTENT.materials() {
        let harm = kind(&CONTENT, &of("long_sword", &m.id));
        let resists = m.resists();
        let listed = CONTENT.gear_condition().kinds(m.group.as_deref());
        let least = listed
            .iter()
            .map(|&k| resists.of(k))
            .filter(|&r| r < 100)
            .min();
        match least {
            Some(least) => assert_eq!(resists.of(harm), least, "{}", m.id),
            None => assert_eq!(harm, ItemHarm::Work, "{}", m.id),
        }
        worn[usize::from(least.is_none())] += 1;
    }
    assert!(!worn.contains(&0), "{worn:?}");
}

/// Long swords: a unique, one of Proof, and one with another affix, which protects nothing.
fn protected() -> [Stack; 3] {
    let with = |affixes: &[(&str, i32)]| affixed(&CONTENT, "long_sword", affixes);
    let mut unique = with(&[]);
    let mut magic = unique.magic().cloned().expect("magic");
    (magic.rarity, magic.unique) = (crate::magic::Rarity::Unique, Some("widowmaker".into()));
    unique.set_magic(Some(magic));
    [unique, with(&[("of_proof", 1)]), with(&[("sharp", 1)])]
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
    let odds = (rules.odds(|t| CONTENT.kind_is(skeleton, t))).with_row(&rules.at_item_level(1));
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

/// The quest objects gathered at load are those of the whole loaded content: every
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
    let gathered: BTreeSet<ObjectId> = (CONTENT.campaigns().iter())
        .flat_map(|c| CONTENT.view(&c.id).quest_objects())
        .collect();
    assert_eq!(gathered, walked);
}

/// What a quest asks for keeps as made in its own campaign alone: the showcase's quest of three
/// apples asks for swords here.
#[test]
fn another_campaigns_quest_object_takes_its_condition() {
    let quests = "campaigns/showcase/data/quests/showcase.toml";
    let content = (scene(""))
        .edit(quests, "target = \"apple\"", "target = \"long_sword\"")
        .content();
    for (campaign, damaged) in [("showcase", false), ("ascmearc", true)] {
        let mut pack = Pack {
            items: vec![of("long_sword", "iron")],
            ..Pack::default()
        };
        let rng = &mut drawing("condition", &[(PER_MILLE, 0)]);
        apply(
            &content,
            rng,
            (creature("skeleton_warrior"), 1, campaign),
            &mut pack,
        );
        let harmed = pack.items[0].worked().is_some_and(|w| w.damaged);
        assert_eq!(harmed, damaged, "{campaign}");
    }
}

/// Adamantium drawn damaged stays as made, its draw taken as any piece's: the iron sword after
/// it takes the next one, which leaves it as made too.
#[test]
fn adamantium_drawn_damaged_stays_as_made() {
    let skeleton = creature("skeleton_warrior");
    let mut rng = rigged_stream("condition", |r| {
        r.below(PER_MILLE) == 0 && r.below(PER_MILLE) == PER_MILLE - 1
    });
    for damaged in ["iron", "adamantium"] {
        let mut pack = Pack {
            items: vec![of("long_sword", damaged), of("long_sword", "iron")],
            ..Pack::default()
        };
        apply(&CONTENT, &mut rng.clone(), (skeleton, 1, ""), &mut pack);
        let [first, second] = [0, 1].map(|i| came_to(&pack.items[i]));
        assert_eq!(first, (damaged == "adamantium").then_some(0), "{damaged}");
        assert_eq!(second, Some(0), "after {damaged}");
    }
    assert_eq!(rng.below(PER_MILLE), 0, "the draw that damages");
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
    let over = "[default]\ndamaged = 990\nfine = 40\nmarvellous = 8\nmasterwork = 2\n";
    refused_files(&[("data/gear_condition.toml", over, "1000")]);
}

/// Loot's make draws nothing where the item level's row gives nothing: below the first row's
/// level, 5 here.
#[test]
fn loot_of_a_plain_level_draws_no_make() {
    let rows = "[default]\ndamaged = 300\nfine = 0\nmarvellous = 0\nmasterwork = 0\n\
                [[item_level]]\nlevel = 5\nfine = 1000\nmarvellous = 0\nmasterwork = 0\n";
    let content = scene("").file("data/gear_condition.toml", rows).content();
    let sword = of("long_sword", "iron");
    for (level, made_fine) in [(1, false), (4, false), (5, true)] {
        let mut rng = Rng::stream(1, "make");
        let before = rng.clone();
        let mut made = sword.clone();
        make(&content, &mut rng, level, &mut made);
        assert_eq!(made != sword, made_fine, "level {level}");
        assert_eq!(rng != before, made_fine, "level {level}: draws");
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
    let tribe = rules.odds(|t| CONTENT.kind_is(creature("skeleton_warrior"), t));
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
