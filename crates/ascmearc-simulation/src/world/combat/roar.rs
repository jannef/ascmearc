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
//!   it: a creature goes back to its routine, the player sees no foe any more.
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

/// The Roar power of the weapon that struck.
#[derive(Debug)]
pub(super) struct Roar(RoarPower);

impl Roar {
    pub(super) fn of(power: &Power) -> Option<Self> {
        match *power {
            Power::Roar(power) => Some(Self(power)),
            _ => None,
        }
    }
}

impl CombatPower for Roar {
    const WHEN: Moments = Moments::on(Trigger::Kill);
    const HOW: Ways = Ways::MELEE;

    fn act(&self, world: &mut World, on: &mut Situation, events: &mut Vec<Event>) {
        world.roar(on.owner, self.0, events);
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
        // The player's is said after the blow's own lines, as a kill's news is; a creature's is
        // told in its place among the turn's events.
        self.told_after(|w| {
            if wielder == w.state.player {
                w.say(msg::uniques::ROAR_YOURS);
            } else if w.sees_doer(wielder, pos) {
                let who = w.called_phrase(&w.state.actors[&wielder]);
                let line = Msg::new(msg::uniques::ROAR).role("who", who);
                events.push(Event::Told { line, at: pos });
            }
            let loudness = u32::from(power.noise).min(u32::from(MAX_LOUDNESS));
            if loudness > 0 {
                w.spread_noise(Noise {
                    kind: SoundKind::Roar,
                    at: pos,
                    loudness: loudness as u16,
                    maker: Some(wielder),
                });
            }
            let reach = radius2(i32::from(power.radius));
            let ids = w.state.in_focus(&level);
            let near: Vec<ActorId> = (w.state.actors.of(&ids))
                .filter(|a| a.id != wielder && a.pos.dist2(pos) <= reach)
                .map(|a| a.id)
                .collect();
            for id in near {
                let heard = (w.state.actors.get(&id)).is_none_or(|a| a.mind.heard_roar);
                if !w.may_strike(wielder, id) || heard || !w.sees_now(id, wielder) {
                    continue;
                }
                w.quail(id, wielder, (power, difficulty), events);
            }
        });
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
        let line = Msg::new(line).role("who", who);
        match wielder == self.state.player {
            true => self.say(line),
            false => events.push(Event::Told { line, at: pos }),
        }
    }
}
