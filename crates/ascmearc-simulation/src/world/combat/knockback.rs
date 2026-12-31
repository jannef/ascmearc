//! The knockback: a foe someone's knockback blow
//! (a `knockback` weapon active, Breaker's kick) hits is driven back cell by cell along the
//! blow's direction.
//!
//! - **The drive** ([`World::knock_back`]): up to its `cells` (1 to 10), each one a
//!   [`World::drive_back`] (walkable, no trap, no ice, nobody there; no draw). The first cell it
//!   cannot be driven into stops it. One that holds its ground (rooted, or planted: the Plant
//!   power, a planting stance) is not moved at all. "The orc is driven back." once, if it moved.
//! - **The slam**: stopped short by a body or something solid (a wall, a closed door, a fixture,
//!   the level's edge; not by a trap, ice, or a brink of deep water, lava, or open air
//!   (`TerrainDef::is_soft_stop`), nor by holding its ground), it takes the ability's `slam` dice once for every cell it did not travel, one draw
//!   (`weapon_ability/slam/<striker>/<foe>`), doubled when the blow was a critical (a critical
//!   Protection soaked whole is none), of the ability's `damage` kind (else the blow's),
//!   resisted but never soaked. "The orc crashes to a halt." Without `slam`, nothing.
//! - **The words**: the player's own are said at once, as their blow is; a creature's are told from
//!   [`Event::Driven`] and [`Event::Slammed`], after its blow.
//! - **The status**: moved or slammed, and still alive, it suffers the ability's `status` (one
//!   degree); held where it stood, it suffers nothing.

use super::fight::{Harm, death_message, driven_message, slammed_message};
use super::weapon_active::Stopped;
use crate::action::Event;
use crate::combat::{Blow, Strike};
use crate::content::{DamageTypeId, StatusId, WeaponDoes};
use crate::damage::Damage;
use crate::dice::Dice;
use crate::geom::Dir;
use crate::rng::draw;
use crate::world::{ActorId, World};

/// What a knockback does past its blow (module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Knock {
    pub cells: u8,
    pub status: Option<StatusId>,
    pub slam: Option<Dice>,
    pub kind: Option<DamageTypeId>,
}

impl Knock {
    /// A drive of one cell, no slam, no status: Breaker's kick.
    pub const PACE: Knock = Knock {
        cells: 1,
        status: None,
        slam: None,
        kind: None,
    };

    /// A `knockback` effect's.
    pub fn of(effect: WeaponDoes) -> Option<Knock> {
        match effect {
            WeaponDoes::Knockback {
                cells,
                status,
                slam,
                kind,
                ..
            } => Some(Knock {
                cells,
                status,
                slam,
                kind,
            }),
            _ => None,
        }
    }
}

impl World {
    /// A foe actor `by`'s knockback `blow` hit is driven back along `dir` as `knock` says
    /// (module docs). A blow that missed drives nothing, nor does one whose striker died of it.
    pub(in crate::world) fn knock_back(
        &mut self,
        (by, target): (ActorId, ActorId),
        dir: Dir,
        blow: Option<Blow>,
        knock: Knock,
        events: &mut Vec<Event>,
    ) {
        let Some(blow) = blow.filter(|b| b.strike.is_hit()) else {
            return;
        };
        if self.state.death.is_some() || !self.state.actors.contains_key(&by) {
            return;
        }
        let mut first = None;
        let mut left = knock.cells;
        let mut stopped = None;
        while left > 0 {
            match self.drive_step(target, dir, events) {
                Ok(from) => {
                    first.get_or_insert(from);
                    left -= 1;
                }
                Err(why) => {
                    stopped = Some(why);
                    break;
                }
            }
        }
        if let Some(from) = first {
            if by != self.state.player {
                events.push(Event::Driven {
                    actor: target,
                    from,
                });
            } else if self.sees_doer(target, from) {
                self.say(driven_message(&self.end_of(target, true)));
            }
        }
        let slammed = match (stopped, knock.slam) {
            (Some(Stopped::Hard), Some(dice)) => {
                let critical = matches!(blow.strike, Strike::Hit { critical: true });
                let kind = knock.kind.or(blow.kind);
                self.slam((by, target), (dice, left, critical), kind, events);
                true
            }
            _ => false,
        };
        if let Some(status) = knock.status
            && (first.is_some() || slammed)
            && self.state.actors.contains_key(&target)
            && self.state.death.is_none()
        {
            self.afflict(target, status, 1, Some(by), events);
        }
        // Raging with Kinbane, the player may step into the first cell left (`trample.rs`).
        if let Some(from) = first {
            self.trample_after_drive(by, from, events);
        }
    }

    /// The slam (module docs): `dice` rolled once for each of `cells`, doubled on a `critical`,
    /// of `kind`, resisted but never soaked, on `target` from actor `by`.
    fn slam(
        &mut self,
        (by, target): (ActorId, ActorId),
        (dice, cells, critical): (Dice, u8, bool),
        kind: Option<DamageTypeId>,
        events: &mut Vec<Event>,
    ) {
        let Some(them) = self.state.actors.get(&target) else {
            return;
        };
        let (at, type_id) = (them.pos, them.creature);
        let mut rng = draw!(
            self,
            "weapon_ability/slam/{}/{}",
            self.state.actors.key(by),
            self.state.actors.key(target)
        );
        let rolled: i32 = (0..cells).map(|_| dice.roll(&mut rng).max(0)).sum();
        let amount = if critical { 2 * rolled } else { rolled };
        let amount = self.taken_or_absorbed(target, Damage { amount, kind }, events);
        // A creature's is told by the events (`perceive_events`).
        let tells = by == self.state.player;
        let seen = !tells || self.sees_doer(target, at);
        let end = self.end_of(target, seen);
        if !tells {
            events.push(Event::Slammed { actor: target, at });
        } else if seen {
            self.say(slammed_message(&end));
        }
        if amount <= 0 {
            return;
        }
        let mut made = Vec::new();
        let died = self.hurt_by(
            target,
            &Blow::plain(amount, kind),
            Harm::Actor(by),
            &mut made,
        );
        if died && seen && tells {
            let dies = self.content.creature(type_id).dies_arg();
            self.say(death_message(&end, dies));
            self.action.told.push(target);
        }
        if seen {
            events.extend(made);
        }
    }
}
