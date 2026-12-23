//! What the two sides of a fight bring to it. Each actor owns its powers and lists those that work
//! in a [`Situation`] ([`Actor::powers`]): from its talents, what it wields and wears, its weapon
//! skills, its statuses, and its creature type. Each power says when it works, in what kinds of
//! attack, and what it does ([`CombatPower`]), in its own file, or in the data
//! (`content/power.rs`, [`Written`]). [`World::trigger`] asks and lets them act; it knows none by
//! name.
//!
//! **Order.** Where one moment asks both fighters, the attacker goes first. The powers of one actor
//! act by their kind, in the order of the lines of [`Actor::powers`], then by their source: worn
//! and wielded things by slot, statuses in the data's order. Those of the data act by what they do
//! ([`PowerDoes::order`](crate::content::PowerDoes::order)), then by source (its creature type, its
//! talents, its weapon skills, what it wears by slot, what it holds by hand), then by name. Never by
//! when a thing was picked up or put on, nor by the order of the files.
//!
//! **A chain ends.** A power set off by what another did sets off no more ([`CHAIN`]).
//!
//! A new rule is a file and its line in [`Actor::powers`]; one of the data needs neither.

use crate::action::Event;
use crate::combat::{Blow, Strike};
pub(in crate::world) use crate::content::Ways;
use crate::content::{Content, Power, Trigger, Triggers};
use crate::world::classes::ascetic::Catch;
use crate::world::creatures::snatch::Snatch;
use crate::world::creatures::split::Halves;
use crate::world::{Actor, ActorId, World};

use super::blow::Made;
use super::corrode::Corrode;
use super::negate::Negate;
use super::pilfer::Pickpocket;
use super::roar::Roar;
use super::strike_back::{Barbs, Retaliation};
use super::struck::{Ring, Scars};
use super::weapon_ability::Written;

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
    pub(in crate::world) const WOUND_TAKEN: Self = Self::on(Trigger::Wounded);
    /// Its own hit did harm and left the other alive.
    pub(in crate::world) const WOUND_DEALT: Self = Self::on(Trigger::Wounds);

    /// Every moment the data names.
    pub(in crate::world) const OF_DATA: Self = Self((1 << Trigger::ALL.len()) - 1);

    /// The moments of `when`.
    pub(in crate::world) const fn of(when: Triggers) -> Self {
        Self(when.0)
    }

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

    pub(super) const fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

/// What an actor is asked about: the `owner` of the powers asked for (the attacker or the one
/// attacked) and when, the other side of the attack, what the attack is made of (its skills those
/// concerned: the one struck's are what it holds), the power of the unique weapon it is made with
/// (`Profile::power`), and what it came to, if it was rolled.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) struct Situation<'p> {
    pub(in crate::world) owner: ActorId,
    pub(in crate::world) moment: Moments,
    pub(in crate::world) other: ActorId,
    pub(in crate::world) made: Made,
    pub(in crate::world) power: Option<&'p Power>,
    pub(in crate::world) blow: Option<Blow>,
}

impl Situation<'_> {
    /// Whether it came to a critical hit.
    pub(super) fn critical(self) -> bool {
        (self.blow).is_some_and(|b| b.strike == Strike::Hit { critical: true })
    }
}

/// How deep powers go: one a blow sets off, and one that sets off in turn.
const CHAIN: u8 = 2;

/// A power an actor has, with its numbers.
pub(in crate::world) trait CombatPower: std::fmt::Debug {
    /// The moments it works at.
    const WHEN: Moments;
    /// The kinds of attack it works in.
    const HOW: Ways = Ways::ANY;

    /// Acts. What no bit says is checked first, before anything is drawn or changed; what it makes
    /// of the blow under way is written to `on.blow`.
    fn act(&self, world: &mut World, on: &mut Situation, events: &mut Vec<Event>);
}

/// A [`CombatPower`] in a list.
pub(super) trait Listed: std::fmt::Debug {
    fn acts(&self, world: &mut World, on: &mut Situation, events: &mut Vec<Event>);
}

impl<P: CombatPower> Listed for P {
    fn acts(&self, world: &mut World, on: &mut Situation, events: &mut Vec<Event>) {
        self.act(world, on, events);
    }
}

/// Adds the powers of one kind, looked for only if that kind works in `on`.
fn add<P: CombatPower + 'static, I: IntoIterator<Item = P>>(
    all: &mut Vec<Box<dyn Listed>>,
    on: &Situation,
    powers: impl FnOnce() -> I,
) {
    if P::WHEN.meets(on.moment) && P::HOW.meets(Ways::of(on.made.kind)) {
        all.extend((powers().into_iter()).map(|p| Box::new(p) as Box<dyn Listed>));
    }
}

impl Actor {
    /// Its powers that work in `on`, in the order they act (the module docs).
    pub(super) fn powers(&self, content: &Content, on: &Situation) -> Vec<Box<dyn Listed>> {
        let mut listed = Vec::new();
        let all = &mut listed;
        // The powers of the uniques it wears and wields, by slot, with their pack positions.
        let worn = || {
            (self.equipment().items())
                .filter_map(|(_, item)| Some((item, self.inventory.get(item)?.power(content)?)))
        };
        let creature = content.creature(self.creature);
        // Negate costs nothing, so it is asked before the catch.
        add(all, on, || Negate::of(self, content));
        add(all, on, || Catch::of(self, content));
        add(all, on, || worn().filter_map(|(_, p)| Ring::of(p)));
        add(all, on, || worn().filter_map(|(i, p)| Scars::of(i, p)));
        add(all, on, || Written::all_of(self, content, on));
        add(all, on, || Roar::of(on.power?));
        add(all, on, || Pickpocket::all_of(worn().map(|(_, p)| p), on));
        add(all, on, || Retaliation::all_of(self, content));
        add(all, on, || Barbs::of(self, content));
        add(all, on, || creature.splits.clone().map(Halves));
        add(all, on, || creature.steals.clone().map(Snatch));
        add(all, on, || Corrode::at(creature.corrodes?, on.moment));
        listed
    }
}

impl World {
    /// The powers of `on`'s owner (alive, or fallen this action) that work in it act in turn,
    /// until the player dies. Asked anew at each moment: an earlier power may have eaten what the
    /// next came from. Returns the blow as they leave it.
    pub(in crate::world) fn trigger(
        &mut self,
        mut on: Situation,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        if self.blow.chain == CHAIN {
            return on.blow;
        }
        self.blow.chain += 1;
        let owner = self.actor_or_fallen(on.owner);
        let powers = owner.map_or_else(Vec::new, |a| a.powers(&self.content, &on));
        for power in powers {
            if self.state.death.is_some() {
                break;
            }
            power.acts(self, &mut on, events);
        }
        self.blow.chain -= 1;
        on.blow
    }
}
