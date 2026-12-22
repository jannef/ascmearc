//! The knockback: a foe the player's knockback blow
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
//!   (`weapon_ability/slam/<player>/<foe>`), doubled when the blow was a critical (a critical
//!   Protection soaked whole is none), of the ability's `damage` kind (else the blow's),
//!   resisted but never soaked. "The orc crashes to a halt." Without `slam`, nothing.
//! - **The status**: moved or slammed, and still alive, it suffers the ability's `status` (one
//!   degree); held where it stood, it suffers nothing.

use super::fight::{End, Harm, creature, death_message};
use super::weapon_active::Stopped;
use crate::action::Event;
use crate::combat::{Blow, Strike};
use crate::content::{DamageTypeId, StatusId, WeaponDoes};
use crate::damage::Damage;
use crate::dice::Dice;
use crate::geom::Dir;
use crate::lang::{Msg, Phrase};
use crate::msg;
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
    /// A foe the player's knockback `blow` hit is driven back along `dir` as `knock` says
    /// (module docs). A blow that missed drives nothing.
    pub(in crate::world) fn knock_back(
        &mut self,
        target: ActorId,
        dir: Dir,
        blow: Option<Blow>,
        knock: Knock,
        events: &mut Vec<Event>,
    ) {
        let Some(blow) = blow.filter(|b| b.strike.is_hit()) else {
            return;
        };
        if self.state.death.is_some() {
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
        if let Some(from) = first
            && self.perception.sees_actors_at(from)
        {
            let creature = self.state.actors[&target].creature;
            let who = creature_of(self, creature);
            self.say(Msg::new(msg::combat::DRIVEN_BACK).role("who", who));
        }
        let slammed = match (stopped, knock.slam) {
            (Some(Stopped::Hard), Some(dice)) => {
                let critical = matches!(blow.strike, Strike::Hit { critical: true });
                let kind = knock.kind.or(blow.kind);
                self.slam(target, (dice, left, critical), kind, events);
                true
            }
            _ => false,
        };
        if let Some(status) = knock.status
            && (first.is_some() || slammed)
            && self.state.actors.contains_key(&target)
            && self.state.death.is_none()
        {
            self.afflict(target, status, 1, Some(self.state.player), events);
        }
        // Raging with Kinbane, the player may step into the first cell left (`trample.rs`).
        if let Some(from) = first {
            self.trample_after_drive(self.state.player, from, events);
        }
    }

    /// The slam (module docs): `dice` rolled once for each of `cells`, doubled on a `critical`,
    /// of `kind`, resisted but never soaked, on `target` from the player.
    fn slam(
        &mut self,
        target: ActorId,
        (dice, cells, critical): (Dice, u8, bool),
        kind: Option<DamageTypeId>,
        events: &mut Vec<Event>,
    ) {
        let player = self.state.player;
        let Some(them) = self.state.actors.get(&target) else {
            return;
        };
        let (at, type_id) = (them.pos, them.creature);
        let mut rng = draw!(
            self,
            "weapon_ability/slam/{}/{}",
            self.state.actors.key(player),
            self.state.actors.key(target)
        );
        let rolled: i32 = (0..cells).map(|_| dice.roll(&mut rng).max(0)).sum();
        let amount = if critical { 2 * rolled } else { rolled };
        let amount = self.resisted(target, Damage { amount, kind });
        let seen = self.perception.sees_actors_at(at);
        let end = if seen {
            End::Seen(creature_of(self, type_id))
        } else {
            End::Unseen
        };
        if seen {
            self.say(Msg::new(msg::combat::SLAMS).role("who", end.phrase()));
        }
        if amount <= 0 {
            return;
        }
        let mut made = Vec::new();
        let died = self.hurt(target, amount, Harm::Actor(player), &mut made);
        if died && seen {
            let dies = self.content.creature(type_id).dies_arg();
            self.say(death_message(&end, dies));
            self.action.told.push(target);
        }
        if seen {
            events.extend(made);
        }
    }
}

/// How creature type `id` is named in a line.
fn creature_of(w: &World, id: crate::content::CreatureId) -> Phrase {
    creature(w.content.creature(id))
}
