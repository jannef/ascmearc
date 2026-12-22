//! What the two sides of a fight bring to it. Each actor owns its powers and lists all it has now
//! ([`Actor::powers`]): from its talents, what it wields and wears, its weapon skills, its
//! statuses, and its creature type. Each power says when it works, in what kinds of attack, and
//! what it does ([`CombatPower`]), in its own file. [`World::trigger`] asks, filters, and lets them
//! act; it knows none by name.
//!
//! **Order.** Where one moment asks both fighters, the attacker goes first. The powers of one actor
//! act by their kind, in the order of the lines of [`Actor::powers`], then by their source: worn
//! and wielded things by slot, weapon abilities by path, statuses in the data's order. Never by a
//! power's numbers, nor by when its thing was picked up or put on.
//!
//! A new power is a file and its line in [`Actor::powers`].

use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Strike};
use crate::content::{Content, Power, Trigger};
use crate::world::classes::ascetic::Catch;
use crate::world::creatures::snatch::Snatch;
use crate::world::creatures::split::Halves;
use crate::world::{Actor, ActorId, World};

use super::blow::Made;
use super::corrode::Corrode;
use super::knock_away::KnockAway;
use super::negate::Negate;
use super::pilfer::Pickpocket;
use super::roar::Roar;
use super::strike_back::{Barbs, Retaliation};
use super::struck::{Pain, Ring, Scars};
use super::weapon_ability::Triggered;

/// Moments of a fight, a bit each: when a power works, or the one moment it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::world) struct Moments(u32);

impl Moments {
    /// It is hit, and nothing has come of the hit yet.
    pub(in crate::world) const AVERT: Self = Self::after_triggers(0);
    /// The hit on it has landed, its harm not yet done.
    pub(in crate::world) const LANDED: Self = Self::after_triggers(1);
    /// Its own hit has landed and may kill next.
    pub(in crate::world) const BEFORE_HARM: Self = Self::after_triggers(2);
    /// Its own hit has done its harm.
    pub(in crate::world) const HARM_DONE: Self = Self::after_triggers(3);
    /// A hit on it has done its harm; it may have fallen.
    pub(in crate::world) const HARM_TAKEN: Self = Self::after_triggers(4);
    /// A hit on it did harm and left it alive. Before the attacker's [`Self::WOUND_DEALT`], so
    /// what strikes back may kill a thief before it steals.
    pub(in crate::world) const WOUND_TAKEN: Self = Self::after_triggers(5);
    /// Its own hit did harm and left the other alive.
    pub(in crate::world) const WOUND_DEALT: Self = Self::after_triggers(6);

    /// The moment `trigger` of the data is raised.
    pub(in crate::world) const fn on(trigger: Trigger) -> Self {
        Self(1 << trigger as u32)
    }

    const fn after_triggers(n: usize) -> Self {
        Self(1 << (Trigger::ALL.len() + n))
    }

    pub(in crate::world) const fn and(self, more: Self) -> Self {
        Self(self.0 | more.0)
    }

    const fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

/// Kinds of attack, a bit each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Ways(u8);

impl Ways {
    pub(in crate::world) const MELEE: Self = Self::of(AttackKind::Melee);
    pub(in crate::world) const MISSILE: Self =
        Self(Self::of(AttackKind::Ranged).0 | Self::of(AttackKind::Thrown).0);
    pub(in crate::world) const ANY: Self = Self(u8::MAX);

    const fn of(kind: AttackKind) -> Self {
        Self(1 << kind as u8)
    }

    const fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

/// What an actor is asked about: the `owner` of the powers asked for (the attacker or the one
/// attacked) and when, the other side of the attack, what the attack is made of (its skills those
/// concerned: the one struck's are what it holds), and what it came to, if it was rolled.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) struct Situation {
    pub(in crate::world) owner: ActorId,
    pub(in crate::world) moment: Moments,
    pub(in crate::world) other: ActorId,
    pub(in crate::world) made: Made,
    pub(in crate::world) blow: Option<Blow>,
}

impl Situation {
    /// Whether it came to a critical hit.
    pub(super) fn critical(self) -> bool {
        (self.blow).is_some_and(|b| b.strike == Strike::Hit { critical: true })
    }
}

/// A power an actor has, with its numbers.
pub(in crate::world) trait CombatPower: std::fmt::Debug {
    /// The moments it works at.
    fn when(&self) -> Moments;

    /// The kinds of attack it works in: any, unless it says otherwise.
    fn how(&self) -> Ways {
        Ways::ANY
    }

    /// Acts. What no bit says is checked first, before anything is drawn or changed; what it makes
    /// of the blow under way is written to `on.blow`.
    fn act(&self, world: &mut World, on: &mut Situation, events: &mut Vec<Event>);
}

/// Adds the powers of one kind.
fn add<P: CombatPower + 'static>(
    all: &mut Vec<Box<dyn CombatPower>>,
    powers: impl IntoIterator<Item = P>,
) {
    all.extend((powers.into_iter()).map(|p| Box::new(p) as Box<dyn CombatPower>));
}

impl Actor {
    /// Every power it has now, whatever the moment, in the order they act (the module docs).
    pub(super) fn powers(&self, content: &Content) -> Vec<Box<dyn CombatPower>> {
        let mut all = Vec::new();
        // The powers of the uniques it wears and wields, by slot, with their pack positions.
        let worn: Vec<(usize, &Power)> = (self.equipment().items())
            .filter_map(|(_, item)| {
                let id = self.inventory.get(item)?.magic()?.unique.as_deref()?;
                Some((item, content.unique(id)?.power.as_ref()?))
            })
            .collect();
        // Negate costs nothing, so it is asked before the catch.
        add(&mut all, Negate::of(self, content));
        add(&mut all, Catch::of(self, content));
        add(&mut all, worn.iter().filter_map(|&(_, p)| Ring::of(p)));
        add(&mut all, worn.iter().filter_map(|&(_, p)| Pain::of(p)));
        add(&mut all, worn.iter().filter_map(|&(i, p)| Scars::of(i, p)));
        add(&mut all, Triggered::all_of(self, content));
        add(&mut all, worn.iter().filter_map(|&(i, p)| Roar::of(i, p)));
        add(
            &mut all,
            worn.iter().filter_map(|&(i, p)| Pickpocket::of(i, p)),
        );
        add(&mut all, Retaliation::all_of(self, content));
        add(&mut all, Barbs::of(self, content));
        let creature = content.creature(self.creature);
        add(&mut all, creature.splits.clone().map(Halves));
        add(&mut all, creature.steals.clone().map(Snatch));
        add(&mut all, creature.disarms.map(KnockAway));
        add(&mut all, creature.corrodes.map(Corrode));
        all
    }
}

impl World {
    /// The powers of `on`'s owner (alive, or fallen this action) that work in that situation
    /// act in turn, until the player dies. Asked anew at each moment: an earlier power may
    /// have eaten what the next came from. Returns the blow as they leave it.
    pub(in crate::world) fn trigger(
        &mut self,
        mut on: Situation,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let owner = self.actor_or_fallen(on.owner);
        let mut powers = owner.map_or_else(Vec::new, |a| a.powers(&self.content));
        powers.retain(|p| p.when().meets(on.moment) && p.how().meets(Ways::of(on.made.kind)));
        for power in powers {
            if self.state.death.is_some() {
                break;
            }
            power.act(self, &mut on, events);
        }
        on.blow
    }
}
