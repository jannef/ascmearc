//! Armour by weight (#2820, the spell components design §5): every worn piece of an armour class
//! hinders a spell's gestures by its real weight, 2 % a kilogram; only a spell with a somatic
//! component pays it, in mana and in miscast difficulty; from 10 % before any ease, every spell
//! is cast in the armoured grip. The armour skills ease it (#2822, §7.3): each skill's `hinder`
//! takes its percent off its own pieces' shares; Battle caster eases nothing (§7.5).

use super::caster_tests::{quiet, world_with};
use crate::content::{Grip, SpellData};
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::weapon_skills::WeaponSkills;
use crate::world::*;

/// A wizard (14 in every score) wearing and holding nothing, with `content`.
fn bare_with(content: Arc<Content>) -> World {
    let mut w = world_with(content.clone(), "wizard");
    let me = w.player_mut();
    for (_, item) in me.equipment().items().collect::<Vec<_>>() {
        me.edit(&content).inventory.take_off(item, &content);
    }
    w
}

/// [`bare_with`] the built-in content without miscasts.
fn bare() -> World {
    bare_with(Arc::new(quiet()))
}

/// The player carries `stack` and wears it in `slot`.
fn wear(w: &mut World, slot: &str, stack: Stack) {
    let content = w.content().clone();
    let me = w.player_mut();
    me.edit(&content).inventory.push(stack, &content);
    let item = me.inventory.len() - 1;
    let slot = content.slot_id(slot).expect("slot");
    let taken = crate::equipment::slots_taken(&content, me.inventory[item].object, slot);
    me.edit(&content).inventory.put_on(&taken, item, &content);
}

/// One `object` of its own material.
fn piece(content: &Content, object: &str) -> Stack {
    Stack::new(content.object_id(object).expect(object), 1)
}

/// One `object` made of `material`.
fn piece_of(content: &Content, object: &str, material: &str) -> Stack {
    let m = content.material_id(material).expect(material);
    piece(content, object).with_parts(vec![ItemPart::material(content, None, m)])
}

/// The player's skill values (rank × 10), every other skill at 0.
fn values(w: &mut World, values: &[(&str, u16)]) {
    let content = w.content().clone();
    let table = content.weapon_skills();
    let ids: Vec<_> = (values.iter())
        .map(|&(name, value)| (table.id(name).expect(name), value))
        .collect();
    w.player_mut().weapon_skills = WeaponSkills::from_values(ids);
}

fn spell<'a>(w: &'a World, id: &str) -> &'a SpellData {
    let content = w.content();
    content.spell(content.spell_id(id).expect(id))
}

#[test]
fn blessing_costs_the_same_in_full_plate_as_unarmoured() {
    let mut w = bare();
    let content = w.content().clone();
    let bare = w.state.player().spell_cost(&content, spell(&w, "blessing"));
    wear(&mut w, "body", piece(&content, "full_plate"));
    assert!(
        w.state.player().armour_spell_cost(&content) > 0,
        "plate hinders"
    );
    let plated = w.state.player().spell_cost(&content, spell(&w, "blessing"));
    assert_eq!(plated, bare, "a spoken spell makes no gesture");
}

#[test]
fn a_spoken_spells_miscast_difficulty_ignores_armour() {
    let mut w = bare_with(crate::test_support::builtin());
    let content = w.content().clone();
    let blessing = |w: &World| {
        let id = content.spell_id("blessing").expect("blessing");
        (w.state.player()).cast_difficulty(&content, (id, content.spell(id)))
    };
    let bare = blessing(&w);
    assert!(bare.is_some(), "the miscast rules are in");
    wear(&mut w, "body", piece(&content, "full_plate"));
    assert_eq!(blessing(&w), bare);
}

#[test]
fn a_gestured_spells_miscast_difficulty_rises_a_point_per_ten_percent() {
    let mut w = bare_with(crate::test_support::builtin());
    let content = w.content().clone();
    let spark = |w: &World| {
        let id = content.spell_id("spark").expect("spark");
        (w.state.player()).cast_difficulty(&content, (id, content.spell(id)))
    };
    let bare = spark(&w).expect("the miscast rules are in");
    // Plate armour, 22 kg: 44 %, four points.
    wear(&mut w, "body", piece(&content, "plate_armour"));
    assert_eq!(spark(&w), Some(bare + 4));
}

#[test]
fn plate_of_another_metal_hinders_by_its_own_weight() {
    let mut w = bare();
    let content = w.content().clone();
    let plate = piece_of(&content, "plate_armour", "mithril");
    let grams = plate.weight(&content);
    assert_ne!(grams, piece(&content, "plate_armour").weight(&content));
    wear(&mut w, "body", plate);
    let rules = (content.spell_rules())
        .and_then(|r| r.somatic.as_ref())
        .expect("[somatic]");
    // Its share of `per_kg` tenths of a percent a kilogram, rounded down to whole percent.
    let percent = u32::try_from(rules.share(grams) / 10).expect("a percent");
    assert_eq!(w.state.player().armour_spell_cost(&content), percent);
}

#[test]
fn a_buckler_alone_raises_sparks_cost() {
    let mut w = bare();
    let content = w.content().clone();
    assert_eq!(
        (w.state.player()).spell_hindrance(&content, spell(&w, "spark")),
        0
    );
    // A buckler, 1.5 kg: Spark costs 3 % more (its 4 mana × 1.03 rounds back to 4: a costlier
    // spell shows it, Fireball's 22 × 1.03 rounding to 23).
    wear(&mut w, "off_hand", piece(&content, "buckler"));
    let me = w.state.player();
    assert_eq!(me.spell_hindrance(&content, spell(&w, "spark")), 3);
    let rules = content.spell_rules().expect("the cost table");
    let fireball = spell(&w, "fireball");
    assert!(me.spell_cost(&content, fireball) > rules.mana(fireball, 0));
}

#[test]
fn the_pieces_shares_are_summed_then_rounded_down_once() {
    let mut w = bare();
    let content = w.content().clone();
    // Leather gloves 0.5 %, a leather cap 1.2 %, leather boots 2 %: 3.7, so 3.
    wear(&mut w, "hands", piece(&content, "leather_gloves"));
    wear(&mut w, "head", piece(&content, "leather_cap"));
    wear(&mut w, "feet", piece(&content, "leather_boots"));
    assert_eq!(w.state.player().armour_spell_cost(&content), 3);
}

#[test]
fn a_held_weapon_and_clothing_do_not_hinder() {
    let mut w = bare();
    let content = w.content().clone();
    wear(&mut w, "main_hand", piece(&content, "long_sword"));
    wear(&mut w, "cloak", piece(&content, "wool_cloak"));
    assert_eq!(w.state.player().armour_spell_cost(&content), 0);
}

#[test]
fn studded_leather_casts_every_spell_in_the_armoured_grip() {
    let mut w = bare();
    let content = w.content().clone();
    // 6.5 kg: 13 %, past `grip_at` 10. A spoken spell too.
    wear(&mut w, "body", piece(&content, "studded_leather"));
    let me = w.state.player();
    for id in ["ray_of_frost", "blessing"] {
        assert_eq!(
            me.spell_grip(&content, spell(&w, id)),
            Some(Grip::ArmouredSpell),
            "{id}"
        );
    }
}

#[test]
fn a_leather_jerkin_hinders_but_leaves_a_ray_in_the_sniper_grip() {
    let mut w = bare();
    let content = w.content().clone();
    // 3.5 kg: 7 %, short of `grip_at`.
    wear(&mut w, "body", piece(&content, "leather_jerkin"));
    let me = w.state.player();
    assert_eq!(me.armour_spell_cost(&content), 7);
    assert_eq!(
        me.spell_grip(&content, spell(&w, "ray_of_frost")),
        Some(Grip::RangedSpell)
    );
}

#[test]
fn light_armour_rank_10_casts_spark_in_studded_leather_at_the_unarmoured_cost() {
    let mut w = bare();
    let content = w.content().clone();
    let unarmoured = w.state.player().spell_cost(&content, spell(&w, "spark"));
    wear(&mut w, "body", piece(&content, "studded_leather"));
    values(&mut w, &[("light_armour", 100)]);
    assert_eq!(
        w.state.player().spell_cost(&content, spell(&w, "spark")),
        unarmoured
    );
}

#[test]
fn an_armour_skill_eases_only_the_pieces_that_name_it() {
    let mut w = bare();
    let content = w.content().clone();
    // Studded leather (light) and a great helm (heavy), Heavy armour at rank 10.
    let leather = piece(&content, "studded_leather");
    let helm = piece(&content, "great_helm");
    let rules = (content.spell_rules())
        .and_then(|r| r.somatic.as_ref())
        .expect("[somatic]");
    let (leather_share, helm_share) = (
        rules.share(leather.weight(&content)),
        rules.share(helm.weight(&content)),
    );
    wear(&mut w, "body", leather);
    wear(&mut w, "head", helm);
    values(&mut w, &[("heavy_armour", 100)]);
    let heavy = content.weapon_skills().id("heavy_armour");
    let hinder = u64::from(w.state.player().benefit(&content, heavy).hinder);
    assert!(hinder > 0, "Heavy armour eases at rank 10");
    // Tenths of a percent, the helm's share eased, rounded down once to whole percent.
    let tenths = leather_share * 100 + helm_share * (100 - hinder);
    let percent = u32::try_from(tenths / 1000).expect("a percent");
    assert_eq!(w.state.player().armour_spell_cost(&content), percent);
}

#[test]
fn battle_caster_eases_no_hindrance() {
    let mut w = bare();
    let content = w.content().clone();
    wear(&mut w, "body", piece(&content, "plate_armour"));
    values(&mut w, &[("battle_caster", 100)]);
    let me = w.state.player();
    assert_eq!(me.armour_spell_cost(&content), me.worn_hindrance(&content));
}

#[test]
fn the_armoured_grip_reads_the_hindrance_before_the_skills_ease() {
    let mut w = bare();
    let content = w.content().clone();
    wear(&mut w, "body", piece(&content, "studded_leather"));
    values(&mut w, &[("light_armour", 100)]);
    assert_eq!(
        (w.state.player()).spell_grip(&content, spell(&w, "ray_of_frost")),
        Some(Grip::ArmouredSpell)
    );
}
