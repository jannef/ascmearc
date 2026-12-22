//! Who has which power when (`powers.rs`): what one lists by the attack's kind, and the order
//! powers act in. Each power's own rule is tested beside it.

use super::powers::{Change, CombatPower, Fired, Moment};
use crate::action::AttackKind;
use crate::combat::Profile;
use crate::content::{CorrodesWhat, ResourceCost, ResourceId, Trigger, WeaponAbilityId};
use crate::object::Stack;
use crate::test_support::{CONTENT, scene};
use crate::world::*;

/// An attack of `kind` at (or by) `other` with what the player holds, not yet rolled.
fn attack(w: &World, other: ActorId, kind: AttackKind) -> Fired {
    Fired {
        other,
        kind,
        with: None,
        skills: w.skills_of(w.state.player, kind, None),
        blow: None,
    }
}

/// What the powers of `attacker` make of a blow of `kind` and `profile` it aims at `target`.
pub(in crate::world) fn aimed(
    w: &mut World,
    (attacker, target): (ActorId, ActorId),
    kind: AttackKind,
    profile: &Profile,
) -> Change {
    let on = attack(w, target, kind);
    w.trigger(attacker, Moment::Aim(profile), on, &mut Vec::new())
}

#[test]
fn a_thief_in_the_fambles_lists_pilfer_for_a_knife_and_not_for_a_shot() {
    let mut w = scene("####\n#@.#\n####").character("kobold,thief").world();
    let content = w.content().clone();
    let worn = [
        (
            "main_hand",
            Stack::one(content.object_id("dagger").expect("daggers")),
        ),
        (
            "hands",
            content
                .unique("fambles")
                .expect("the Fambles")
                .stack
                .clone(),
        ),
    ];
    let mut me = w.edit_player();
    (me.inventory).set_equipment(Default::default(), &content);
    (me.inventory).set_stacks(worn.iter().map(|(_, s)| s.clone()).collect(), &content);
    for (item, (slot, _)) in worn.iter().enumerate() {
        let slot = content.slot_id(slot).expect(slot);
        me.inventory.put_on(&[slot], item, &content);
    }
    drop(me);
    let foe = ActorId(999);
    let lists = |kind| {
        let powers =
            (w.state.player()).powers(&content, Moment::BeforeHarm, attack(&w, foe, kind), None);
        (powers.iter())
            .filter(|p| matches!(p, CombatPower::Pilfer(..)))
            .count()
    };
    assert_eq!(
        (lists(AttackKind::Melee), lists(AttackKind::Ranged)),
        (1, 0)
    );
}

#[test]
fn powers_act_in_one_order_however_they_were_gathered() {
    let harm = (CONTENT
        .creature(CONTENT.creature_id("hezrou").expect("a hezrou"))
        .corrodes)
        .expect("it corrodes");
    let pool = ResourceId(0);
    let order = [
        CombatPower::Relentless {
            most: 3,
            damage_every: 0,
        },
        CombatPower::Bane(-1),
        CombatPower::Catch(ResourceCost {
            resource: pool,
            amount: 1,
        }),
        CombatPower::Ring {
            cells: 1,
            stagger: 1,
            difficulty: 1,
        },
        CombatPower::Pain {
            resource: pool,
            paid: 1,
        },
        CombatPower::Scars(0),
        CombatPower::Weapon(WeaponAbilityId(0), Trigger::Hit),
        CombatPower::Corrode(CorrodesWhat::Armour, harm),
    ];
    for first in 0..order.len() {
        let mut gathered = order;
        gathered.rotate_left(first);
        gathered.sort();
        assert_eq!(gathered, order);
    }
}
