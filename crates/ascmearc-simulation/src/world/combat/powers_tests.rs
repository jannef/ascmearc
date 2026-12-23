//! When each kind of power works, and the order they act in (`powers.rs`). Each power's own rule is
//! tested beside it.

use std::collections::BTreeSet;

use super::powers::{CombatPower, Moments, Ways};
use crate::content::Trigger;
use crate::object::Stack;
use crate::test_support::{CONTENT, Noticed, beside};
use crate::world::classes::class_active_tests::{reach, world};
use crate::world::*;

/// The name of its type.
fn name(power: &dyn CombatPower) -> String {
    let all = format!("{power:?}");
    let end = all.find(|c: char| !c.is_alphanumeric());
    all[..end.unwrap_or(all.len())].to_owned()
}

/// A level-40 ascetic, with Diamond soul's catch.
fn ascetic() -> World {
    let mut w = world("ascetic");
    reach(&mut w, 40);
    w
}

/// `w`'s player carries these uniques in this order, each worn or wielded in its slot.
fn wears(w: &mut World, uniques: &[(&str, &str)]) {
    let mut me = w.edit_player();
    let stacks = (uniques.iter()).map(|(_, id)| CONTENT.unique(id).expect(id).stack.clone());
    (me.inventory).set_equipment(Default::default(), &CONTENT);
    (me.inventory).set_stacks(stacks.collect::<Vec<Stack>>(), &CONTENT);
    for (item, (slot, _)) in uniques.iter().enumerate() {
        let slot = CONTENT.slot_id(slot).expect(slot);
        me.inventory.put_on(&[slot], item, &CONTENT);
    }
}

const GEAR: [(&str, &str); 5] = [
    ("main_hand", "snaffle"),
    ("hands", "fambles"),
    ("body", "scarhide"),
    ("cloak", "haersceorp"),
    ("head", "kettle_hat"),
];

#[test]
fn every_kind_of_power_works_at_its_moments_and_in_its_kinds_of_attack() {
    // Every power the content's talents, weapon skills, uniques, creatures, and statuses give. A
    // weapon ability's moments are its data's.
    let mut found = BTreeSet::new();
    let mut note = |w: &World| {
        for p in w.state.player().powers(&CONTENT) {
            let when = match name(&*p).as_str() {
                "Triggered" => Moments::default(),
                _ => p.when(),
            };
            found.insert((name(&*p), format!("{when:?} {:?}", p.how())));
        }
    };
    let mut w = world("ascetic");
    // Every talent but the bargain to which a unique's power is dead (`world/magic/hole.rs`).
    let talents = CONTENT.talents().iter().map(|(_, t)| &t.id);
    for id in talents.filter(|id| *id != "hole_in_the_world") {
        w.player_mut().take_talent(&CONTENT, id, None);
    }
    for (skill, _) in CONTENT.weapon_skills().ids() {
        w.player_mut().weapon_skills.raise_to(skill, 100);
    }
    for unique in CONTENT.uniques() {
        wears(&mut w, &[("main_hand", &unique.id)]);
        note(&w);
    }
    for def in CONTENT.creature_defs() {
        w.edit_player().creature = CONTENT.creature_id(&def.id).expect("its id");
        note(&w);
    }
    for (status, def) in CONTENT.status_ids() {
        (w.edit_player().effects).add(status, def, 1, None);
    }
    note(&w);
    let either = Moments::HARM_DONE.and(Moments::HARM_TAKEN);
    let stated = [
        ("Negate", Moments::AVERT, Ways::ANY),
        ("Catch", Moments::AVERT, Ways::MISSILE),
        ("Ring", Moments::LANDED, Ways::ANY),
        ("Pain", Moments::LANDED, Ways::ANY),
        ("Scars", Moments::LANDED, Ways::ANY),
        ("Triggered", Moments::default(), Ways::ANY),
        ("Roar", Moments::on(Trigger::Kill), Ways::MELEE),
        ("Pickpocket", Moments::BEFORE_HARM, Ways::MELEE),
        ("Retaliation", Moments::WOUND_TAKEN, Ways::MELEE),
        ("Barbs", Moments::WOUND_TAKEN, Ways::MELEE),
        ("Halves", Moments::WOUND_TAKEN, Ways::ANY),
        ("Snatch", Moments::WOUND_DEALT, Ways::MELEE),
        ("KnockAway", Moments::WOUND_DEALT, Ways::MELEE),
        ("Corrode", Moments::HARM_DONE, Ways::MELEE),
        ("Corrode", Moments::HARM_TAKEN, Ways::MELEE),
        ("Corrode", either, Ways::MELEE),
    ];
    let stated = stated.map(|(name, when, how)| (name.to_owned(), format!("{when:?} {how:?}")));
    assert_eq!(found, BTreeSet::from(stated));
}

#[test]
fn powers_act_by_kind_then_slot_however_the_gear_was_put_on() {
    let listed = |gear: &[(&str, &str)]| -> Vec<String> {
        let mut w = ascetic();
        wears(&mut w, gear);
        w.edit_player().creature = CONTENT.creature_id("black_pudding").expect("a pudding");
        let me = w.state.player();
        // Which unique each pack position is, so two of a kind are told apart.
        (me.powers(&CONTENT).iter())
            .filter(|p| name(&***p) != "Triggered")
            .map(|p| match format!("{p:?}").split_once("item: ") {
                Some((_, item)) => gear[item[..1].parse::<usize>().expect("an item")]
                    .1
                    .to_owned(),
                None => name(&**p),
            })
            .collect()
    };
    let order = "Catch Ring Pain Scars snaffle fambles Halves Corrode";
    let mut gear = GEAR;
    for _ in 0..gear.len() {
        gear.rotate_left(1);
        assert_eq!(listed(&gear).join(" "), order);
    }
}

#[test]
fn the_same_gear_put_on_in_another_order_gives_the_same_fight() {
    let fight = |gear: &[(&str, &str)]| {
        let mut w = ascetic();
        wears(&mut w, gear);
        w.player_mut().hp = 10_000;
        let foe = beside(&mut w, "goblin_chief", Dir::E, 10_000, Noticed::ByPlayer);
        let loot = ["gold_coin", "apple", "short_sword", "dagger", "bread"];
        let loot = loot.map(|id| Stack::new(CONTENT.object_id(id).expect(id), 1));
        let foe = w.state.actors.get_mut(&foe).expect("the goblin");
        (foe.edit(&CONTENT).inventory).set_stacks(loot.to_vec(), &CONTENT);
        let mut told = Vec::new();
        for _ in 0..20 {
            let out = w.apply(&Action::Move(Dir::E));
            let hp: Vec<i32> = w.state.actors.values().map(|a| a.hp).collect();
            told.push(format!("{:?} {hp:?} {:?}", out.events, w.state.messages));
        }
        told
    };
    let mut other = GEAR;
    other.reverse();
    assert_eq!(fight(&GEAR), fight(&other));
}
