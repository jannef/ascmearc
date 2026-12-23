//! Item damage (`world/combat/item_damage.rs`): every material's `resists` reviewed and loaded,
//! the one check by the material's chance, never a material against a failed attempt, damaged
//! then destroyed.

use super::item_damage::Harmed;
use crate::content::{ContentFiles, ItemHarm};
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::test_support::{at_the_edge, draws, object};
use crate::world::classes::class_active_tests::world;
use crate::world::*;

/// A world whose player carries only a long sword of `material`, in the pack's first place.
fn sword_of(material: &str) -> World {
    let mut w = world("warrior");
    let content = w.content().clone();
    let m = content.material_id(material).expect(material);
    let stack = Stack::one(content.object_id("long_sword").expect("sword"))
        .with_parts(vec![ItemPart::material(&content, None, m)]);
    let mut me = w.edit_player();
    me.inventory.set_equipment(Default::default(), &content);
    me.inventory.set_stacks(vec![stack], &content);
    drop(me);
    w
}

#[test]
fn an_item_withstands_harm_by_its_main_materials_chance() {
    use ItemHarm::{Acid, Fire, Rust, Work};
    let mut chances = std::collections::BTreeSet::new();
    for material in ["cloth", "iron", "steel", "gold", "mithril"] {
        let sword = sword_of(material);
        let id = sword.content().material_id(material).expect(material);
        for harm in [Acid, Fire, Rust, Work] {
            let own = sword.content().material(id).resists().of(harm);
            assert_eq!(sword.withstand(0, harm), own, "{material}, {harm:?}");
            chances.insert(own);
        }
    }
    assert!(chances.len() > 2, "{chances:?}");
}

#[test]
fn a_chance_between_is_one_draw_of_it() {
    let w = sword_of("steel");
    let chance = u32::from(w.withstand(0, ItemHarm::Acid));
    let label = "item_damage/withstands/player";
    let came = (Harmed::Withstood, Harmed::Damaged);
    at_the_edge(&w, label, chance, |w| w.harm_item(0, ItemHarm::Acid), came);
}

#[test]
fn no_material_withstands_a_failed_attempt_and_the_extremes_draw_nothing() {
    // Mithril withstands rust at 100, but not a failed attempt.
    let mut w = sword_of("mithril");
    let rng = draws(&w);
    assert_eq!(w.harm_item(0, ItemHarm::Rust), Harmed::Withstood);
    assert_eq!(w.harm_item(0, ItemHarm::Work), Harmed::Damaged);
    assert_eq!(draws(&w), rng, "0 and 100 draw nothing");
    let worked = w.state.player().inventory[0]
        .worked()
        .cloned()
        .expect("worked");
    assert_eq!((worked.damaged, worked.by), (true, None));
    assert_eq!(w.harm_item(0, ItemHarm::Work), Harmed::Destroyed);
    assert!(w.state.player().inventory.is_empty());
}

#[test]
fn a_proof_material_withstands_a_failed_attempt_but_is_not_protected() {
    // It may still be salvaged or set.
    let mut w = sword_of("adamantium");
    assert!(!w.item_protected(&w.state.player().inventory[0]));
    let before = draws(&w);
    assert_eq!(w.harm_item(0, ItemHarm::Work), Harmed::Withstood);
    assert_eq!(draws(&w), before);
    assert!(w.state.player().inventory[0].worked().is_none());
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

/// What `harm` does to the pack's first item from undamaged, by no draw.
fn harmed(w: &World, harm: ItemHarm) -> Harmed {
    let mut v = w.clone();
    let came = v.harm_item(0, harm);
    assert_eq!(draws(&v), draws(w), "{harm:?}");
    came
}

#[test]
fn uniques_proof_and_quest_objects_withstand_every_harm() {
    let plain = sword_of("iron");
    let magic = |unique, affixes: &[&str]| {
        let mut w = plain.clone();
        make_magic(&mut w, unique, affixes);
        w
    };
    // The showcase's apples quest asks for apples.
    let mut apples = plain.clone();
    let apple = Stack::new(object(&apples, "apple"), 5);
    let content = plain.content.clone();
    (apples.edit_player().inventory).change(0, &content, |s| *s = apple);
    for (what, w, protected) in [
        ("plain", &plain, false),
        ("another affix", &magic(None, &["sharp"]), false),
        ("a unique", &magic(Some("widowmaker"), &[]), true),
        ("proof", &magic(None, &["of_proof"]), true),
        ("a quest's", &apples, true),
    ] {
        let item = &w.state.player().inventory[0];
        assert_eq!(w.item_protected(item), protected, "{what}");
        if protected {
            for harm in [
                ItemHarm::Acid,
                ItemHarm::Fire,
                ItemHarm::Rust,
                ItemHarm::Work,
            ] {
                assert_eq!(harmed(w, harm), Harmed::Withstood, "{what}, {harm:?}");
            }
        } else {
            // A failed attempt, which no iron withstands.
            assert_eq!(harmed(w, ItemHarm::Work), Harmed::Damaged, "{what}");
        }
    }
}

/// Over the run's campaign's quests and the shared ones: what a fixed quest asks to be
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
    let kept: BTreeSet<_> = content.quest_unique_objects().collect();
    let mut unneeded = 0;
    for q in content.quests() {
        for s in &q.reward.items {
            let needed = asked.contains(&s.object) || kept.contains(&s.object);
            let plain = Stack::new(s.object, 1);
            let what = &content.object(s.object).id;
            assert_eq!(w.item_protected(&plain), needed, "{}'s reward {what}", q.id);
            unneeded += usize::from(!needed);
        }
    }
    assert!(unneeded > 0, "some reward is an ordinary item");
}
