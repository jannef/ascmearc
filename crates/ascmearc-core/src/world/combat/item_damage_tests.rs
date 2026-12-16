//! Item damage (`world/combat/item_damage.rs`, #1168): every material's `resists` reviewed and loaded,
//! the one check by the material's chance over seeds, never a material against a failed
//! attempt, damaged then destroyed.

use super::item_damage::Harmed;
use crate::content::{ContentFiles, ItemHarm};
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::test_support::draws;
use crate::world::classes::class_active_tests::world;
use crate::world::*;

/// A world whose player carries only a long sword of `material`, in the pack's first place.
fn sword_of(material: &str) -> World {
    let mut w = world("warrior");
    let content = w.content().clone();
    let m = content.material_id(material).expect(material);
    let stack = Stack::one(content.object_id("long_sword").expect("sword"))
        .with_parts(vec![ItemPart::material(&content, None, m)]);
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).inventory.push(stack, &content);
    w
}

/// What `harm` does to an undamaged sword of `material`.
fn harmed(material: &str, harm: ItemHarm) -> Harmed {
    sword_of(material).harm_item(0, harm)
}

#[test]
fn a_materials_sure_ends_decide_with_no_draw() {
    // Adamantium withstands everything, cloth nothing but rust; iron always rusts.
    for harm in ItemHarm::RESISTED {
        assert_eq!(harmed("adamantium", harm), Harmed::Withstood, "{harm:?}");
    }
    assert_eq!(harmed("cloth", ItemHarm::Acid), Harmed::Damaged);
    assert_eq!(harmed("cloth", ItemHarm::Fire), Harmed::Damaged);
    assert_eq!(harmed("cloth", ItemHarm::Rust), Harmed::Withstood);
    assert_eq!(harmed("iron", ItemHarm::Rust), Harmed::Damaged);
}

#[test]
fn a_materials_chance_between_is_one_draw_of_it() {
    // Steel withstands acid 20 in 100, gold 95.
    let content = sword_of("steel").content().clone();
    let acid = |id: &str| {
        let m = content.material_id(id).expect(id);
        content.material(m).resists().of(ItemHarm::Acid)
    };
    assert_eq!((acid("steel"), acid("gold")), (20, 95));
    for (material, chance) in [("steel", 20), ("gold", 95)] {
        for withstood in [true, false] {
            let mut w = sword_of(material);
            crate::test_support::rig(&mut w, "item_damage/withstands/player", |r| {
                r.chance(chance) == withstood
            });
            let expected = if withstood {
                Harmed::Withstood
            } else {
                Harmed::Damaged
            };
            assert_eq!(w.harm_item(0, ItemHarm::Acid), expected, "{material}");
        }
    }
}

#[test]
fn no_material_withstands_a_failed_attempt_and_the_extremes_draw_nothing() {
    // Mithril withstands rust at 100, but not a failed attempt.
    let mut w = sword_of("mithril");
    let rng = draws(&w);
    assert!(w.withstands(0, ItemHarm::Rust));
    assert!(!w.withstands(0, ItemHarm::Work));
    assert_eq!(draws(&w), rng, "0 and 100 draw nothing");
    assert_eq!(w.harm_item(0, ItemHarm::Work), Harmed::Damaged);
    let worked = w.state.player().inventory[0]
        .worked()
        .cloned()
        .expect("worked");
    assert_eq!((worked.damaged, worked.by), (true, None));
    assert_eq!(w.harm_item(0, ItemHarm::Work), Harmed::Destroyed);
    assert!(w.state.player().inventory.is_empty());
}

#[test]
fn adamantium_is_never_damaged_by_anything() {
    // #1444: a proof material withstands every harm, a failed attempt too, drawing nothing; it is
    // not protected (it may still be salvaged or set).
    let w = sword_of("adamantium");
    assert!(!w.item_protected(&w.state.player().inventory[0]));
    for harm in [
        ItemHarm::Acid,
        ItemHarm::Rust,
        ItemHarm::Fire,
        ItemHarm::Work,
    ] {
        let mut v = w.clone();
        let rng = draws(&v);
        assert_eq!(v.harm_item(0, harm), Harmed::Withstood, "{harm:?}");
        assert_eq!(draws(&v), rng, "{harm:?}: nothing drawn");
        assert!(v.state.player().inventory[0].worked().is_none());
    }
    assert!(harmed_by_all(&w).iter().all(|h| *h == Harmed::Withstood));
}

#[test]
fn a_damaged_item_damaged_again_is_destroyed_whatever_the_kind() {
    let mut w = sword_of("iron");
    assert_eq!(w.harm_item(0, ItemHarm::Rust), Harmed::Damaged);
    assert_eq!(
        w.lore().describe(&w.state.player().inventory[0]),
        "a rusted iron long sword"
    );
    let mut cloth = sword_of("cloth");
    assert_eq!(cloth.harm_item(0, ItemHarm::Fire), Harmed::Damaged);
    assert_eq!(cloth.harm_item(0, ItemHarm::Acid), Harmed::Destroyed);
    assert_eq!(w.harm_item(0, ItemHarm::Work), Harmed::Destroyed);
}

/// The built-in content with tin's file edited by `edit`: the load's error.
fn tin_with(edit: impl Fn(&str) -> String) -> String {
    let mut files = ContentFiles::builtin();
    let path = "data/materials/tin.toml";
    let text = (files.table("materials"))
        .find(|(p, _)| *p == path)
        .map(|(_, t)| t.to_string())
        .expect("tin");
    files.insert(path, &edit(&text));
    Content::load(&files).expect_err("refused").to_string()
}

#[test]
fn the_loader_refuses_an_unknown_key_and_a_kind_left_out() {
    let err = tin_with(|t| t.replace("group = \"metal\"", "group = \"metal\"\ncorrodes = true"));
    assert!(err.contains("corrodes"), "{err}");
    let err = tin_with(|t| t.replace(", fire = 30", ""));
    assert!(err.contains("fire"), "every kind is given: {err}");
}

/// The pack's first place made a long sword of the base material with `affixes` (each at its
/// first tier, value 1), `unique` if given.
fn make_magic(w: &mut World, unique: Option<&str>, affixes: &[&str]) {
    let content = w.content.clone();
    use crate::magic::{Affix, Magic, Rarity};
    let magic = Magic {
        rarity: if unique.is_some() {
            Rarity::Unique
        } else {
            Rarity::Magic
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
    let sword = w.content().object_id("long_sword").expect("sword");
    w.edit_player()
        .inventory
        .change(0, &content, |s| *s = Stack::with_magic(sword, 1, magic));
}

/// What every harm does to the pack's first item, from undamaged, over fates.
fn harmed_by_all(w: &World) -> Vec<Harmed> {
    let harms = [
        ItemHarm::Acid,
        ItemHarm::Rust,
        ItemHarm::Fire,
        ItemHarm::Work,
    ];
    (0..20u64)
        .flat_map(|n| harms.map(|h| (n, h)))
        .map(|(n, harm)| {
            let mut v = w.clone();
            v.reseed(n);
            let rng = draws(&v);
            let protected = v.item_protected(&v.state.player().inventory[0]);
            let came = v.harm_item(0, harm);
            if protected {
                assert_eq!(draws(&v), rng, "protection draws nothing");
            }
            came
        })
        .collect()
}

#[test]
fn uniques_proof_and_quest_objects_withstand_every_harm() {
    // #1170: iron rusts nearly always, and no material withstands a failed attempt.
    let plain = sword_of("iron");
    let content = plain.content.clone();
    assert!(harmed_by_all(&plain).contains(&Harmed::Damaged));
    let mut unique = plain.clone();
    make_magic(&mut unique, Some("widowmaker"), &[]);
    let mut proof = plain.clone();
    make_magic(&mut proof, None, &["of_proof"]);
    let mut sharp = plain.clone();
    make_magic(&mut sharp, None, &["sharp"]);
    assert!(
        harmed_by_all(&sharp).contains(&Harmed::Damaged),
        "another affix protects nothing"
    );
    // The showcase's apples quest asks for apples.
    let mut apples = plain.clone();
    let apple = apples.content().object_id("apple").expect("apple");
    apples
        .player_mut()
        .edit(&content)
        .inventory
        .change(0, &content, |s| *s = Stack::new(apple, 5));
    for w in [&unique, &proof, &apples] {
        assert!(w.item_protected(&w.state.player().inventory[0]));
        assert!(harmed_by_all(w).iter().all(|h| *h == Harmed::Withstood));
    }
}

/// Over the run's campaign's quests and the shared ones (#1170): what a fixed quest asks to be
/// brought or delivered is protected from the run's start, and a reward only when some quest
/// asks for it. Another campaign's quests protect nothing
/// (`quest_protected_tests::another_campaigns_quest_protects_nothing`).
#[test]
fn the_runs_quest_objects_are_protected_and_rewards_only_when_needed() {
    use std::collections::BTreeSet;
    let w = world("warrior");
    let content = w.content().clone();
    let quest = w.quest_objects();
    let ours = |q: &&crate::content::QuestDef| {
        (q.campaign.as_deref()).is_none_or(|c| c == w.state.campaign)
    };
    let asked: BTreeSet<_> = (content.quests().iter())
        .filter(ours)
        .filter(|q| !q.is_rolled())
        .filter_map(|q| q.hand_in())
        .map(|(o, _)| o)
        .collect();
    assert!(!asked.is_empty());
    for o in &asked {
        assert!(quest.contains(o), "{}", content.object(*o).id);
    }
    let mut unneeded = 0;
    for q in content.quests() {
        for s in &q.reward.items {
            let plain = Stack::new(s.object, 1);
            assert_eq!(
                w.item_protected(&plain),
                quest.contains(&s.object),
                "{}'s reward {}",
                q.id,
                content.object(s.object).id
            );
            unneeded += usize::from(!quest.contains(&s.object));
        }
    }
    assert!(unneeded > 0, "some reward is an ordinary item");
}
