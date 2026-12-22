//! Armour skills (the spell components design §7): an attack aimed at the player marks
//! the armour skill of each kind of piece worn, a gestured spell cast in armour marks the
//! armour that hinders it, and a value raises a piece's Dexterity cap and, for the body armour's
//! skill, Protection.

use crate::action::AttackKind;
use crate::combat::{Category, Strike};
use crate::content::{MarkRules, WeaponSkillId};
use crate::object::Stack;
use crate::stats::{PerStat, Stats};
use crate::test_support::{
    Rolled, kobold_at, no_miscasts, rig_blow, run, scene, showcase_caster, spell_id,
};
use crate::weapon_skills::Trained;
use crate::world::*;

/// A human wizard (every score 14) wearing and holding nothing, a kobold beside them; the
/// world and the kobold.
fn bare() -> (World, ActorId) {
    let mut w = alone();
    let kobold = kobold_at(&mut w, (1, 0), 1000);
    (w, kobold)
}

/// A human wizard (every score 14) wearing and holding nothing, no kobold to strike them as
/// they cast.
fn alone() -> World {
    // Marks worth whole, so an attack's marks are its earned marks.
    let content = scene("").without_miscasts().whole_weapon_marks().content();
    let mut w = showcase_caster(content.clone(), "wizard");
    let me = w.player_mut();
    for (_, item) in me.equipment().items().collect::<Vec<_>>() {
        me.edit(&content).inventory.take_off(item, &content);
    }
    w
}

/// The player carries one `object` and wears it in `slot`.
fn wear(w: &mut World, slot: &str, object: &str) {
    let content = w.content().clone();
    let me = w.player_mut();
    me.edit(&content).inventory.push(
        Stack::new(content.object_id(object).expect(object), 1),
        &content,
    );
    let item = me.inventory.len() - 1;
    let slot = content.slot_id(slot).expect("slot");
    let taken = crate::equipment::slots_taken(&content, me.inventory[item].object, slot);
    me.edit(&content).inventory.put_on(&taken, item, &content);
}

fn skill(w: &World, id: &str) -> WeaponSkillId {
    w.content().weapon_skills().id(id).expect(id)
}

fn trained(w: &World, id: &str) -> Trained {
    w.state.player().weapon_skills.get(skill(w, id))
}

fn rules(w: &World) -> MarkRules {
    *w.content().weapon_skills().marks().expect("mark rules")
}

/// One blow of `attacker` at `target`, rigged to come to `rolled`.
fn blow(w: &mut World, (attacker, target): (ActorId, ActorId), rolled: Rolled) -> Strike {
    rig_blow(w, (attacker, target), rolled);
    let profile = w.state.actors[&attacker].melee(w.content());
    let mut events = Vec::new();
    let blow = w.attack_with(
        attacker,
        target,
        AttackKind::Melee,
        Some(profile),
        &mut events,
    );
    blow.expect("a blow").strike
}

#[test]
fn a_blow_at_a_player_in_chain_mail_trains_heavy_armour() {
    let (mut w, kobold) = bare();
    wear(&mut w, "body", "chain_mail");
    let player = w.state.player;
    blow(&mut w, (kobold, player), Rolled::Miss);
    assert!(trained(&w, "heavy_armour").marks > 0);
}

#[test]
fn a_blow_that_hits_earns_the_marks_of_a_hit() {
    let (mut w, kobold) = bare();
    wear(&mut w, "body", "chain_mail");
    let player = w.state.player;
    let level = w.level_of(kobold);
    let strike = blow(&mut w, (kobold, player), Rolled::Hit);
    assert!(strike.is_hit());
    assert_eq!(
        u32::from(trained(&w, "heavy_armour").marks),
        rules(&w).earned(true, level, 0)
    );
}

#[test]
fn two_heavy_pieces_earn_one_attacks_marks() {
    let (mut w, kobold) = bare();
    wear(&mut w, "body", "chain_mail");
    wear(&mut w, "head", "great_helm");
    let player = w.state.player;
    let level = w.level_of(kobold);
    blow(&mut w, (kobold, player), Rolled::Miss);
    assert_eq!(
        u32::from(trained(&w, "heavy_armour").marks),
        rules(&w).earned(false, level, 0)
    );
}

#[test]
fn a_blow_at_chain_mail_leaves_light_armour_unheld() {
    let (mut w, kobold) = bare();
    wear(&mut w, "body", "chain_mail");
    let player = w.state.player;
    blow(&mut w, (kobold, player), Rolled::Miss);
    assert!(
        !w.state
            .player()
            .weapon_skills
            .holds(skill(&w, "light_armour"))
    );
}

#[test]
fn the_players_own_blow_marks_no_armour() {
    let (mut w, kobold) = bare();
    wear(&mut w, "body", "chain_mail");
    let player = w.state.player;
    blow(&mut w, (player, kobold), Rolled::Miss);
    assert!(
        !w.state
            .player()
            .weapon_skills
            .holds(skill(&w, "heavy_armour"))
    );
}

#[test]
fn a_gestured_spell_cast_in_a_jerkin_trains_light_armour() {
    let mut w = alone();
    wear(&mut w, "body", "leather_jerkin");
    w.player_mut()
        .spells
        .insert(spell_id("blink"), crate::skills::Trained::at(10));
    let out = run(&mut w, "use:blink").remove(0);
    assert!(out.took_turn, "cast");
    assert!(trained(&w, "light_armour").marks > 0);
}

#[test]
fn a_gestured_casts_marks_weigh_its_difficulty_less_spell_from() {
    let mut w = alone();
    wear(&mut w, "body", "leather_jerkin");
    w.player_mut()
        .spells
        .insert(spell_id("blink"), crate::skills::Trained::at(10));
    run(&mut w, "use:blink");
    let rules = rules(&w);
    let difficulty = w.content().spell(spell_id("blink")).difficulty;
    assert_eq!(
        u32::from(trained(&w, "light_armour").marks),
        rules.earned(false, rules.spell_level(difficulty), 0)
    );
}

#[test]
fn a_spoken_spell_cast_in_a_jerkin_trains_no_armour() {
    let mut w = alone();
    wear(&mut w, "body", "leather_jerkin");
    w.player_mut()
        .spells
        .insert(spell_id("blessing"), crate::skills::Trained::at(10));
    let out = run(&mut w, "use:blessing").remove(0);
    assert!(out.took_turn, "cast");
    assert!(
        !w.state
            .player()
            .weapon_skills
            .holds(skill(&w, "light_armour"))
    );
}

/// The player's Dexterity bonus to Defence, every score 20, in `body`, with `armour` at value
/// `value`.
fn dexterity_in(body: &str, armour: &str, value: u16) -> i32 {
    let (mut w, _) = bare();
    w.edit_player().stats = Stats::new(PerStat::splat(20), PerStat::splat(20));
    wear(&mut w, "body", body);
    let id = skill(&w, armour);
    w.player_mut().weapon_skills.set(
        id,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    );
    let content = w.content().clone();
    let me = w.state.player();
    me.defence(&content, Burden::Unburdened, None)
        .bonus(Category::Dexterity)
}

#[test]
fn heavy_armour_at_100_raises_plates_dexterity_cap_by_its_max_dex() {
    let content = no_miscasts();
    let table = content.weapon_skills();
    let heavy = table.id("heavy_armour").expect("heavy armour");
    let more = i32::from(table.benefit(heavy, 100).max_dex);
    assert!(more > 0, "the premise: a master's cap is higher");
    assert_eq!(
        dexterity_in("plate_armour", "heavy_armour", 100),
        dexterity_in("plate_armour", "heavy_armour", 0) + more
    );
}

#[test]
fn light_armour_leaves_plates_dexterity_cap() {
    assert_eq!(
        dexterity_in("plate_armour", "light_armour", 100),
        dexterity_in("plate_armour", "light_armour", 0)
    );
}

/// The player's Protection in `body` with `armour` at value `value`.
fn protection_in(body: &str, armour: &str, value: u16) -> i32 {
    let (mut w, _) = bare();
    wear(&mut w, "body", body);
    let id = skill(&w, armour);
    w.player_mut().weapon_skills.set(
        id,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    );
    let content = w.content().clone();
    w.state.player().protection(&content, None).against(None)
}

#[test]
fn heavy_armour_gives_its_protection_in_chain_mail() {
    let content = no_miscasts();
    let table = content.weapon_skills();
    let heavy = table.id("heavy_armour").expect("heavy armour");
    let more = table.benefit(heavy, 100).protection;
    assert!(more > 0, "the premise: a master's Protection");
    assert_eq!(
        protection_in("chain_mail", "heavy_armour", 100),
        protection_in("chain_mail", "heavy_armour", 0) + more
    );
}

#[test]
fn heavy_armour_gives_no_protection_in_a_jerkin() {
    assert_eq!(
        protection_in("leather_jerkin", "heavy_armour", 100),
        protection_in("leather_jerkin", "heavy_armour", 0)
    );
}

#[test]
fn a_creatures_spell_that_rolls_to_hit_trains_the_armour_it_meets() {
    let (mut w, kobold) = bare();
    wear(&mut w, "body", "chain_mail");
    let content = w.content().clone();
    let def = content.spell(spell_id("ray_of_frost"));
    let (from, at) = (w.state.actors[&kobold].pos, w.player_pos());
    let shot = ("ray_of_frost", def.damage.expect("a roll"), 0);
    let by = (def, Some(AttackSkills::default()));
    w.cast_single(kobold, (from, at, 6), shot, by, &mut Vec::new());
    assert!(trained(&w, "heavy_armour").marks > 0);
}

/// The marks each shield style has after a kobold's blow missed the player by `by`, with
/// `held` in the main and the off hand.
fn shield_styles_after(held: [Option<&str>; 2], by: Category) -> [u32; 2] {
    let (mut w, kobold) = bare();
    for (slot, object) in ["main_hand", "off_hand"].into_iter().zip(held) {
        if let Some(object) = object {
            wear(&mut w, slot, object);
        }
    }
    let player = w.state.player;
    let profile = w.state.actors[&kobold].melee(w.content());
    let strike = |w: &mut World| {
        let mut events = Vec::new();
        w.attack_with(
            kobold,
            player,
            AttackKind::Melee,
            Some(profile.clone()),
            &mut events,
        )
    };
    let missed = Strike::Missed { by: Some(by) };
    crate::test_support::rig_trial(&mut w, &strike, |_, b| {
        b.is_some_and(|b| b.strike == missed)
    });
    strike(&mut w);
    ["sword_and_board", "two_shields"].map(|id| u32::from(trained(&w, id).marks))
}

#[test]
fn a_block_trains_the_shield_style_as_a_hit_does() {
    let (w, kobold) = bare();
    let hit = rules(&w).earned(true, w.level_of(kobold), 0);
    let (sword, shield) = (Some("long_sword"), Some("small_shield"));
    for (held, by, marks) in [
        ([sword, shield], Category::Shield, [hit, 0]),
        ([shield, shield], Category::Shield, [0, hit]),
        // A shield alone is no style; what the shield did not stop teaches nothing.
        ([None, shield], Category::Shield, [0, 0]),
        ([sword, shield], Category::Dexterity, [0, 0]),
        ([sword, None], Category::Dexterity, [0, 0]),
    ] {
        assert_eq!(shield_styles_after(held, by), marks, "{held:?} {by:?}");
    }
}
