//! A unique armour's Negate power (the Masterpiece; docs/dev/items.md "Unique
//! items"): a hit on its wearer comes to nothing by a chance. Asked only once an attack rolled
//! against Defence has hit (a blow, a shot, a throw: `World::resolve`; a trap's strike), and
//! before anything comes of it, so a hit it negates does nothing at all: no damage, no status, no
//! on-hit effect, no grab, no weapon ability, no knockback, no acid on gear. The hit becomes a
//! miss by Armour ("The kobold's spear glances off your armour."). A miss never rolls; a spell, a
//! breath, a blast, and every other harm not rolled against Defence never meets it.

use super::powers::{CombatPower, Moments, Situation};
use crate::action::Event;
use crate::combat::{Blow, Category};
use crate::content::{Content, Power, data_line};
use crate::lang::Arg;
use crate::rng::draw;
use crate::world::{Actor, ActorId, World};

/// The chance in a hundred that a hit on its wearer comes to nothing, and the key of what they
/// are told then.
#[derive(Debug)]
pub(super) struct Negate(u8, String);

impl Negate {
    /// `actor`'s, if a unique item it wears has the power.
    pub(super) fn of(actor: &Actor, content: &Content) -> Option<Self> {
        actor.equipment().items().find_map(|(_, item)| {
            let id = actor.inventory.get(item)?.magic()?.unique.as_deref()?;
            match content.unique(id)?.power.as_ref()? {
                Power::Negate { chance, .. } => Some(Self(*chance, data_line::ward(id))),
                _ => None,
            }
        })
    }
}

impl CombatPower for Negate {
    fn when(&self) -> Moments {
        Moments::AVERT
    }

    fn act(&self, world: &mut World, on: &mut Situation, _: &mut Vec<Event>) {
        on.blow = on.blow.map(|blow| world.negated(on.owner, self, blow));
    }
}

impl World {
    /// `blow`, a hit on actor `target`, as `negate` leaves it (one draw from the stream
    /// `negate/<target>`): negated, it is a miss by Armour, and the player wearing it is told so
    /// after the attack's own line.
    fn negated(&mut self, target: ActorId, negate: &Negate, blow: Blow) -> Blow {
        let mut rng = draw!(self, "negate/{}", self.state.actors.key(target));
        if !rng.chance(u32::from(negate.0)) {
            return blow;
        }
        if target == self.state.player {
            let line = crate::lang::data_line(Arg::said(negate.1.clone()));
            self.action.news.push(line);
        }
        Blow::missed(Some(Category::Armour))
    }

    /// `blow`, a trap's at actor `target`, once a Negate power it wears has had its say.
    pub(in crate::world) fn negated_trap(&mut self, target: ActorId, blow: Blow) -> Blow {
        let me = self.state.actors.get(&target);
        match me.and_then(|me| Negate::of(me, &self.content)) {
            Some(negate) if blow.strike.is_hit() => self.negated(target, &negate, blow),
            _ => blow,
        }
    }
}
