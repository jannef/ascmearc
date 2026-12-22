//! What the two sides of a fight bring to it: each actor owns its powers (its talents, what it
//! wields and wears, its weapon skills, its creature type) and is asked at each [`Moment`] of a
//! blow which of them can trigger ([`Actor::powers`]). [`World::trigger`] asks, and lets each act
//! in turn. The rule of a power stands in its own file.
//!
//! A new power is a line in [`CombatPower`], one in [`Actor::powers`], and one in
//! [`World::trigger`]. An actor is asked anew at each moment, never once for a whole blow: an
//! earlier power may have killed it or eaten what it wears.

use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile, Strike};
use crate::content::{
    Content, Corrodes, CorrodesWhat, ObjectId, Pilfer, ResourceCost, ResourceId, SlotId, Trigger,
    WeaponAbilityId,
};
use crate::world::{Actor, ActorId, AttackSkills, World};

/// When an actor is asked for its powers. A blow asks in this order.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) enum Moment<'a> {
    /// It aims a blow of this profile, not yet rolled.
    Aim(&'a Profile),
    /// It is hit, and nothing has come of the hit yet.
    Avert,
    /// The hit on it has landed, its harm not yet done.
    Struck,
    /// Something its weapon abilities may fire on happened.
    On(Trigger),
    /// Its hit has landed and may kill next.
    BeforeHarm,
    /// Its hit has done its harm.
    HarmDone,
    /// A hit on it has done its harm; it may have fallen.
    HarmTaken,
}

/// The attack an actor is asked about: the other side of it, its kind, what it is made with (as
/// [`World::resolve`] names it), the skills concerned, and what it came to, once rolled.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) struct Fired {
    pub(in crate::world) other: ActorId,
    pub(in crate::world) kind: AttackKind,
    pub(in crate::world) with: Option<ObjectId>,
    pub(in crate::world) skills: AttackSkills,
    pub(in crate::world) blow: Option<Blow>,
}

/// A power that can trigger now, with its numbers. **Those of one moment act in the order of
/// this list.**
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::world) enum CombatPower {
    /// To hit by the blows before it at the same foe, at `most` so much, and damage for every
    /// so many (`character/gifts.rs`).
    Relentless { most: u8, damage_every: u8 },
    /// To hit and damage against this foe (`bane.rs`).
    Bane(i32),
    /// Plucks the missile from the air, at a cost (`classes/ascetic.rs`).
    Catch(ResourceCost),
    /// The helm rings (`struck.rs`).
    Ring {
        cells: u8,
        stagger: u16,
        difficulty: i32,
    },
    /// Pays so much into a pool (`struck.rs`).
    Pain { resource: ResourceId, paid: u16 },
    /// The piece worn at this pack position takes a scar (`struck.rs`).
    Scars(usize),
    /// A weapon ability, and what it fired on (`weapon_ability.rs`).
    Weapon(WeaponAbilityId, Trigger),
    /// Picks the foe's pocket (`pilfer.rs`): the slot of the unique whose power it is.
    Pilfer(SlotId, Pilfer),
    /// Eats at the player's gear, on this side of it (`corrode.rs`).
    Corrode(CorrodesWhat, Corrodes),
}

/// What the powers asked make of the blow under way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::world) struct Change {
    pub(in crate::world) to_hit: i32,
    pub(in crate::world) damage: i32,
    /// The hit comes to nothing.
    pub(in crate::world) averted: bool,
}

impl Actor {
    /// Its powers that can trigger at `moment` of the attack `on`, whose other side is `them`
    /// (`None` once gone), in the order they act.
    pub(super) fn powers(
        &self,
        content: &Content,
        moment: Moment,
        on: Fired,
        them: Option<&Actor>,
    ) -> Vec<CombatPower> {
        let mut powers = Vec::new();
        match moment {
            Moment::Aim(profile) => {
                powers.extend(self.relentless(content, on.kind));
                powers.extend(them.and_then(|them| profile.bane_of(content, them)));
            }
            Moment::Avert => powers.extend(self.catches(content, on.kind)),
            Moment::Struck => powers.extend(self.armour_answers(content, on)),
            Moment::On(trigger) => powers.extend(self.abilities_on(content, trigger, on.skills)),
            Moment::BeforeHarm => powers.extend(self.pilfers(content, on)),
            Moment::HarmDone => {
                powers.extend(self.corrodes(content, on.kind, CorrodesWhat::Armour, them));
            }
            Moment::HarmTaken => {
                powers.extend(self.corrodes(content, on.kind, CorrodesWhat::Weapon, them));
            }
        }
        powers.sort();
        powers
    }
}

impl World {
    /// Asks actor `by` for its powers at `moment` of the attack `on` and lets each act, until the
    /// player dies; and what they make of the blow.
    pub(in crate::world) fn trigger(
        &mut self,
        by: ActorId,
        moment: Moment,
        on: Fired,
        events: &mut Vec<Event>,
    ) -> Change {
        let asked = match moment {
            Moment::HarmDone | Moment::HarmTaken => self.actor_or_fallen(by),
            _ => self.state.actors.get(&by),
        };
        let them = self.actor_or_fallen(on.other);
        let powers = asked.map_or_else(Vec::new, |a| a.powers(&self.content, moment, on, them));
        let mut change = Change::default();
        for power in powers {
            if self.state.death.is_some() {
                break;
            }
            match power {
                CombatPower::Relentless { most, damage_every } => {
                    change.sharpen(self.strike_on(by, on.other, (most, damage_every)));
                }
                CombatPower::Bane(more) => change.sharpen((more, more)),
                CombatPower::Catch(cost) => change.averted = self.catch_shot(by, cost, on, events),
                CombatPower::Ring {
                    cells,
                    stagger,
                    difficulty,
                } => self.ring(by, on, (cells, stagger, difficulty), events),
                CombatPower::Pain { resource, paid } => self.pained(by, resource, paid),
                CombatPower::Scars(item) => self.scarred(by, item),
                CombatPower::Weapon(id, trigger) => self.use_ability(by, (id, trigger), on, events),
                CombatPower::Pilfer(_, pilfer) => self.pilfer(on, pilfer),
                CombatPower::Corrode(what, harm) => self.corrode(by, (what, harm), on),
            }
        }
        change
    }
}

impl Change {
    /// So much more to hit and to damage.
    fn sharpen(&mut self, (to_hit, damage): (i32, i32)) {
        self.to_hit += to_hit;
        self.damage += damage;
    }
}

impl Fired {
    /// Whether it came to a critical hit.
    pub(super) fn critical(self) -> bool {
        (self.blow).is_some_and(|b| b.strike == Strike::Hit { critical: true })
    }
}
