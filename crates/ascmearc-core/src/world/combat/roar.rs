//! A unique weapon's Roar power (Gorthak; `content/unique.rs` [`Power::Roar`]): its
//! wielder's every kill with it is a shout that frightens the foes who see it.
//!
//! - **When**: a melee blow struck with the weapon itself (not a kick, not another hand's)
//!   kills ([`Roar`]).
//! - **The shout**: a noise of the power's loudness (a roar, where the wielder stands; a
//!   special room scales it as any noise), and a line for the player.
//! - **Who quails**: every foe of the wielder (hostile to them) within the power's radius (the
//!   fov's round radius) that sees the wielder now ([`World::sees_now`]) and has not heard a
//!   roar this fight, in actor-id order, takes it by the fear rule ([`World::frighten`]: the
//!   fearless pay no heed, the rest check Willpower) against the Intimidate rules'
//!   `difficulty` plus the wielder's Strength modifier and Intimidate (`war_cry.rs::threat`).
//!   Failed, it suffers the power's status (Frightened, which flees) for its rolled `turns` in
//!   degrees, at most the status's `max`, caused by the wielder, and has heard the roar
//!   ([`crate::world::Mind::heard_roar`]): it is not checked again until the fight is over for
//!   it (it goes back to its routine).
//!
//! Determinism: the fear rule's stream, `fear/roar/<foe>`, for each foe checked (its check,
//! then its degrees), made only for a kill with the weapon, so nothing else's draws move.
//!
//! [`Power::Roar`]: crate::content::Power::Roar

use super::powers::{CombatPower, Moments, Situation, Ways};
use crate::action::Event;
use crate::content::{Power, RoarPower, Trigger};
use crate::fov::radius2;
use crate::lang::Msg;
use crate::msg;
use crate::noise::{MAX_LOUDNESS, Noise, SoundKind};
use crate::world::health::fear::{Degrees, Fear, Fright};
use crate::world::{ActorId, World};

/// A Roar power, of the weapon at pack position `item`.
#[derive(Debug)]
pub(super) struct Roar {
    power: RoarPower,
    item: usize,
}

impl Roar {
    pub(super) fn of(item: usize, power: &Power) -> Option<Self> {
        match *power {
            Power::Roar(power) => Some(Self { power, item }),
            _ => None,
        }
    }
}

impl CombatPower for Roar {
    fn when(&self) -> Moments {
        Moments::on(Trigger::Kill)
    }

    fn how(&self) -> Ways {
        Ways::MELEE
    }

    fn act(&self, world: &mut World, on: &mut Situation, events: &mut Vec<Event>) {
        let me = world.state.actors.get(&on.owner);
        if me.is_some_and(|me| me.struck_with(on.made.hand) == Some(self.item)) {
            world.roar(on.owner, self.power, events);
        }
    }
}

impl World {
    /// `wielder`'s blow with a weapon of `power` killed: a roar (module docs).
    fn roar(&mut self, wielder: ActorId, power: RoarPower, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let Some(me) = self.state.actors.get(&wielder) else {
            return;
        };
        let rules = content.intimidate();
        let difficulty = crate::world::classes::war_cry::threat(me, &content, rules.difficulty);
        let (pos, level) = (me.pos, me.level);
        // Said after the blow's own lines, as a kill's news is.
        let outer = self.action.held.replace(Vec::new());
        if wielder == self.state.player {
            self.say(msg::uniques::ROAR_YOURS);
        } else if self.perception.sees_actors_at(pos) {
            let who = self.called_phrase(&self.state.actors[&wielder]);
            self.say(Msg::new(msg::uniques::ROAR).role("who", who));
        }
        let loudness = u32::from(power.noise).min(u32::from(MAX_LOUDNESS));
        if loudness > 0 {
            self.spread_noise(Noise {
                kind: SoundKind::Roar,
                at: pos,
                loudness: loudness as u16,
                maker: Some(wielder),
            });
        }
        let reach = radius2(i32::from(power.radius));
        let ids = self.state.in_focus(&level);
        let near: Vec<ActorId> = (self.state.actors.of(&ids))
            .filter(|a| a.id != wielder && a.pos.dist2(pos) <= reach)
            .map(|a| a.id)
            .collect();
        for id in near {
            let heard = (self.state.actors.get(&id)).is_none_or(|a| a.mind.heard_roar);
            if !self.may_strike(wielder, id) || heard || !self.sees_now(id, wielder) {
                continue;
            }
            self.quail(id, wielder, (power, difficulty), events);
        }
        let lines = std::mem::replace(&mut self.action.held, outer).unwrap_or_default();
        self.action.news.extend(lines);
    }

    /// `id` takes `wielder`'s roar of `power` at `difficulty` by the fear rule (`fear.rs`):
    /// failed, it suffers the power's status for its rolled degrees and has heard the roar.
    fn quail(
        &mut self,
        id: ActorId,
        wielder: ActorId,
        (power, difficulty): (RoarPower, i32),
        events: &mut Vec<Event>,
    ) {
        let fear = Fear {
            source: "roar",
            status: power.status,
            difficulty,
            degrees: Degrees::Rolled(power.turns),
            mindless: false,
        };
        let fright = self.frighten(Some(wielder), id, fear, events);
        let Some(them) = self.state.actors.get_mut(&id) else {
            return;
        };
        if fright == Fright::Quails {
            them.mind.heard_roar = true;
        }
        let pos = them.pos;
        if fright == Fright::NoHeed
            || id == self.state.player
            || !self.perception.sees_actors_at(pos)
        {
            return;
        }
        let who = self.called_phrase(&self.state.actors[&id]);
        let line = match fright {
            Fright::Quails => msg::uniques::ROAR_QUAILS,
            _ => msg::uniques::ROAR_STANDS,
        };
        self.say(Msg::new(line).role("who", who));
    }
}
