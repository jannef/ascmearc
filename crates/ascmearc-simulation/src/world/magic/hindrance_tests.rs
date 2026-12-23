//! Armour by weight (the spell components design §5): every worn piece of an armour class
//! hinders a spell's gestures by its real weight, 2 % a kilogram; only a spell with a somatic
//! component pays it, in mana and in miscast difficulty; from 10 % before any ease, every spell
//! is cast in the armoured grip. The armour skills ease it (§7.3): each skill's `hinder`
//! takes its percent off its own pieces' shares; Battle caster eases nothing (§7.5).

use crate::content::{Grip, SpellData};
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::test_support::{no_miscasts, scene, showcase_caster, wear};
use crate::weapon_skills::WeaponSkills;
use crate::world::*;

/// A wizard (14 in every score) wearing and holding nothing, with `content`.
fn bare_with(content: Arc<Content>) -> World {
    let mut w = showcase_caster(content.clone(), "wizard");
    let me = w.player_mut();
    for (_, item) in me.equipment().items().collect::<Vec<_>>() {
        me.edit(&content).inventory.take_off(item, &content);
    }
    w
}

/// [`bare_with`] the built-in content without miscasts.
fn bare() -> World {
    bare_with(no_miscasts())
}

/// The player carries `stack` and wears it, or holds it.
fn put_on(w: &mut World, stack: Stack) {
    wear(w, w.state.player, stack);
}

/// The hindrance of `stack` alone, in tenths of a percent, by its weight.
fn share(content: &Content, stack: &Stack) -> u64 {
    let rules = content.spell_rules().somatic.as_ref().expect("[somatic]");
    rules.share(stack.weight(content))
}

/// Tenths of a percent as the whole percent they come to.
fn percent(tenths: u64) -> u32 {
    u32::try_from(tenths / 10).expect("a percent")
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
    put_on(&mut w, piece(&content, "full_plate"));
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
    put_on(&mut w, piece(&content, "full_plate"));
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
    let bare = spark(&w);
    put_on(&mut w, piece(&content, "plate_armour"));
    let points = w.state.player().armour_spell_cost(&content) / 10;
    assert!(points > 0);
    assert_eq!(spark(&w), bare + i32::try_from(points).expect("points"));
}

#[test]
fn plate_of_another_metal_hinders_by_its_own_weight() {
    let mut w = bare();
    let content = w.content().clone();
    let plate = piece_of(&content, "plate_armour", "mithril");
    let hinders = percent(share(&content, &plate));
    let steel = percent(share(&content, &piece(&content, "plate_armour")));
    assert_ne!(hinders, steel);
    put_on(&mut w, plate);
    assert_eq!(w.state.player().armour_spell_cost(&content), hinders);
}

#[test]
fn a_buckler_alone_makes_a_gestured_spell_dearer() {
    let mut w = bare();
    let content = w.content().clone();
    // A costly spell: a cheap one's few percent round away.
    let fireball = spell(&w, "fireball").clone();
    assert_eq!(w.state.player().spell_hindrance(&content, &fireball), 0);
    let buckler = piece(&content, "buckler");
    let hinders = percent(share(&content, &buckler));
    put_on(&mut w, buckler);
    let me = w.state.player();
    assert!(hinders > 0);
    assert_eq!(me.spell_hindrance(&content, &fireball), hinders);
    let plain = content.spell_rules().mana(&fireball, 0);
    assert!(me.spell_cost(&content, &fireball) > plain);
}

#[test]
fn the_pieces_shares_are_summed_then_rounded_down_once() {
    // Boots of 2.5 %, beside gloves of half a percent.
    let boots = include_str!("../../../../../assets/data/objects/leather_boots.toml");
    let boots = boots.replacen("weight = 1000\n", "weight = 1250\n", 1);
    let place = scene("").without_miscasts();
    let mut w = bare_with(
        place
            .file("data/objects/leather_boots.toml", &boots)
            .content(),
    );
    let content = w.content().clone();
    let pieces = ["leather_gloves", "leather_cap", "leather_boots"].map(|p| piece(&content, p));
    let shares = pieces.each_ref().map(|p| share(&content, p));
    let rounded_each: u32 = shares.iter().map(|&s| percent(s)).sum();
    let once = percent(shares.iter().sum());
    assert_ne!(once, rounded_each, "the pieces tell the two apart");
    for piece in pieces {
        put_on(&mut w, piece);
    }
    assert_eq!(w.state.player().armour_spell_cost(&content), once);
}

#[test]
fn a_held_weapon_and_clothing_do_not_hinder() {
    let mut w = bare();
    let content = w.content().clone();
    put_on(&mut w, piece(&content, "long_sword"));
    put_on(&mut w, piece(&content, "wool_cloak"));
    assert_eq!(w.state.player().armour_spell_cost(&content), 0);
}

#[test]
fn studded_leather_casts_every_spell_in_the_armoured_grip() {
    let mut w = bare();
    let content = w.content().clone();
    // 6.5 kg: 13 %, past `grip_at` 10. A spoken spell too.
    put_on(&mut w, piece(&content, "studded_leather"));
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
    put_on(&mut w, piece(&content, "leather_jerkin"));
    let me = w.state.player();
    let grip_at = content
        .spell_rules()
        .somatic
        .as_ref()
        .expect("[somatic]")
        .grip_at;
    assert!((1..grip_at).contains(&me.armour_spell_cost(&content)));
    let grip = me.spell_grip(&content, spell(&w, "ray_of_frost"));
    assert_eq!(grip, Some(Grip::RangedSpell));
}

#[test]
fn light_armour_rank_10_casts_spark_in_studded_leather_at_the_unarmoured_cost() {
    let mut w = bare();
    let content = w.content().clone();
    let unarmoured = w.state.player().spell_cost(&content, spell(&w, "spark"));
    put_on(&mut w, piece(&content, "studded_leather"));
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
    let (leather_share, helm_share) = (share(&content, &leather), share(&content, &helm));
    put_on(&mut w, leather);
    put_on(&mut w, helm);
    values(&mut w, &[("heavy_armour", 100)]);
    let heavy = content.weapon_skills().id("heavy_armour");
    let hinder = u64::from(w.state.player().benefit(&content, heavy).hinder);
    assert!(hinder > 0, "Heavy armour eases at rank 10");
    // Tenths of a percent, the helm's share eased, rounded down once to whole percent.
    let tenths = leather_share * 100 + helm_share * (100 - hinder);
    let percent = percent(tenths / 100);
    assert_eq!(w.state.player().armour_spell_cost(&content), percent);
}

#[test]
fn battle_caster_eases_no_hindrance() {
    let mut w = bare();
    let content = w.content().clone();
    let plate = piece(&content, "plate_armour");
    let hinders = percent(share(&content, &plate));
    put_on(&mut w, plate);
    values(&mut w, &[("battle_caster", 100)]);
    assert_eq!(w.state.player().armour_spell_cost(&content), hinders);
}

#[test]
fn the_armoured_grip_reads_the_hindrance_before_the_skills_ease() {
    let mut w = bare();
    let content = w.content().clone();
    put_on(&mut w, piece(&content, "studded_leather"));
    values(&mut w, &[("light_armour", 100)]);
    assert_eq!(
        (w.state.player()).spell_grip(&content, spell(&w, "ray_of_frost")),
        Some(Grip::ArmouredSpell)
    );
}
