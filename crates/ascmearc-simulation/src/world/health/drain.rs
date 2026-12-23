//! Drains: the touch of some undead takes points off a stat
//! for good.
//!
//! A natural attack's `on_hit` may name a drain ([`crate::content::Drain`]); a hit that lands,
//! leaves its target alive, and wins its chance comes here ([`World::drain`], from
//! `after_blow`):
//! - **The check**: the target rolls a check of the drain's `check` stat (its effective
//!   modifier, what its talents add to every check of that stat (Iron will), and its talents'
//!   `drain_checks` (Unbroken soul, Divine grace)), and for the player against a creature's
//!   drain what Knowledge gives (`knowledge.rs`), against the drain's `difficulty`. Made, nothing
//!   is lost, and it trains the stat as a disease resisted does, and for the player Willpower
//!   for holding out (`held_out`, a drain's alone).
//! - **The loss**: failed, the drain's `points` come off the stat's **score**
//!   ([`crate::stats::Stats::drain`]), one of the six drawn for a `random` drain. The potential
//!   stays, so lost points may be won back the slow way (training, corpses), and
//!   [`Rare::drained`](crate::world::turn::actor_rare::Rare::drained) counts them for a temple's
//!   mending (`World::mend`), which gives them all back.
//! - **Never a kill-lock**: no score falls below [`DRAIN_FLOOR`], nor so low that it could not
//!   carry the actor's stat damage. Hit points and mana are cut down to the new maxima (a
//!   Toughness drain lowers the most hit points), never below 1: a drain never kills.
//!
//! The player hears of their own drains in words ([`drained_message`]), never the points.
//! Draws of the gameplay stream: the check's two, and one before it for a `random` stat.

use crate::action::Event;
use crate::check::check;
use crate::content::Drain;
use crate::rng::{Rng, draw};
use crate::stats::{DRAIN_FLOOR, Stat};
use crate::world::{ActorId, World};

impl World {
    /// Whether actor `target` resists what `by` (if anyone) put on it with a check of `stat`
    /// against `difficulty`: its effective modifier, what its talents add to every check of the
    /// stat (Iron will), `extra` (a drain's `drain_checks`), and Knowledge against a creature
    /// (`knowledge.rs`). Made, it trains the stat as a disease resisted does. A drain's check,
    /// and a status rider's with a `check` (a basilisk's stiffening, `status.rs`). Two draws.
    pub(in crate::world) fn resists(
        &mut self,
        target: ActorId,
        by: Option<ActorId>,
        stat: Stat,
        difficulty: i32,
        extra: i32,
    ) -> bool {
        let Some(key) = self.state.actors.get(&target).map(|a| a.key) else {
            return false;
        };
        let mut rng = draw!(self, "drain/resist/{key}");
        self.resists_on(&mut rng, target, by, stat, difficulty, extra)
    }

    /// [`World::resists`], its two draws from `rng`; made, it trains the stat too: the one shape
    /// of a check against what someone put on `target`, shared with the fear rule (`fear.rs`).
    pub(in crate::world) fn resists_on(
        &mut self,
        rng: &mut Rng,
        target: ActorId,
        by: Option<ActorId>,
        stat: Stat,
        difficulty: i32,
        extra: i32,
    ) -> bool {
        let content = self.content.clone();
        let Some(actor) = self.state.actors.get(&target) else {
            return false;
        };
        let modifier = actor
            .check_modifier(&content, stat)
            .saturating_add(extra)
            .saturating_add(self.resisting(target, by));
        let made = check(rng, modifier, difficulty);
        if made {
            self.train_resisting(target, stat);
        }
        made
    }

    /// Actor `target` was hit by a drain of `by`'s (a creature's touch; `None`: no creature's,
    /// a scroll's backlash) (module docs).
    pub(in crate::world) fn drain(
        &mut self,
        target: ActorId,
        drain: Drain,
        by: Option<ActorId>,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let Some(actor) = self.state.actors.get(&target) else {
            return;
        };
        let stat = match drain.stat {
            Some(stat) => stat,
            None => {
                let i = draw!(self, "drain/stat/{}", actor.key).below(Stat::COUNT as u32) as usize;
                Stat::ALL[i]
            }
        };
        let extra = actor.talent_mods(&content).vigour.drain_checks;
        if self.resists(target, by, drain.check, drain.difficulty, extra) {
            // Holding out is a drain's alone (not a rider's, `resists_on`'s other callers).
            if target == self.state.player {
                self.train_stat(crate::content::StatUse::HeldOut);
            }
            events.push(Event::Drained {
                actor: target,
                stat: None,
            });
            return;
        }
        let lost = self.drain_points(target, stat, drain.points);
        events.push(Event::Drained {
            actor: target,
            stat: (lost > 0).then_some(stat),
        });
    }

    /// Up to `points` come off actor `target`'s score in `stat` for good, with no check (the
    /// loss of a drain failed, or a brewer's blunder's outcome, `outcome.rs`), counted in
    /// [`Rare::drained`](crate::world::turn::actor_rare::Rare::drained) and never below the floor
    /// (module docs). Returns the points taken.
    pub(in crate::world) fn drain_points(&mut self, target: ActorId, stat: Stat, points: u8) -> u8 {
        let content = self.content.clone();
        let Some(actor) = self.state.actors.get_mut(&target) else {
            return 0;
        };
        // A score always carries the stat damage on it (saves refuse one that does not).
        let floor = DRAIN_FLOOR.max(actor.rare().damage.get(stat).saturating_add(1));
        let lost = actor.edit(&content).stats.drain(stat, points, floor);
        actor.rare_mut().drained[stat] = actor.rare().drained[stat].saturating_add(lost);
        // The most hit points and mana may have fallen with it: what is left is cut down to
        // them (at least 1 each way: a drain never kills).
        actor.hp = actor.hp.min(actor.max_hp()).max(1);
        actor.mana = actor.mana.min(actor.max_mana());
        lost
    }

    /// Every drained point of actor `id`'s comes back (a temple's mending, with its stat
    /// damage): the scores rise by what drains took, and nothing is counted any more.
    pub(in crate::world) fn restore_drained(&mut self, id: ActorId) {
        if let Some(actor) = self.state.actors.get_mut(&id) {
            for stat in Stat::ALL {
                let points = std::mem::take(&mut actor.rare_mut().drained[stat]);
                actor.edit(&self.content).stats.restore(stat, points);
            }
        }
    }
}

/// What the player is told of a drain of theirs: the stat it took from, or a chill that passes.
pub(in crate::world) fn drained_message(stat: Option<Stat>) -> crate::lang::Msg {
    use crate::{lang::Msg, msg};
    match stat {
        Some(stat) => Msg::new(msg::health::DRAINED).role("stat", stat.name()),
        None => msg::health::DEATHLY_CHILL.into(),
    }
}
