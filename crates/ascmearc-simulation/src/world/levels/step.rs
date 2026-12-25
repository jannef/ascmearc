//! The step (`Plan::Step`), whoever takes it: may it be taken, the free blows of turning to go,
//! the ice underfoot, its price, the cell entered (`enter.rs`), and the free blows of stepping up.
//!
//! What the player alone is asked or told comes before it (`travel.rs::player_moves`): whom they
//! strike instead, a barter, a wriggle past, the shore, a stroke in deep water, and why they
//! cannot go, in words. The checks here are then met already.

use super::enter::Entry;
use crate::action::Event;
use crate::content::{ActionKind, Trait};
use crate::geom::{Dir, Pos};
use crate::world::{ActorId, World};

/// What a step does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Stepped {
    /// Moved, for this energy price.
    Moved(i64),
    /// Did not get there, for this energy price: opened or kicked at the closed door in the way
    /// (priced before the door swings: a trap on it may kill the opener), bumped into one it does
    /// not see on the cell (`swing.rs`), or was struck down as it turned to go.
    Spent(i64),
    Blocked,
}

impl World {
    /// Actor `id` steps in `dir` ([`World::step`]); returns what it did and its price: a blocked
    /// one waits.
    pub(in crate::world) fn step_or_wait(
        &mut self,
        id: ActorId,
        dir: Dir,
        events: &mut Vec<Event>,
    ) -> (Stepped, i64) {
        let stepped = self.step(id, dir, events);
        let price = match stepped {
            Stepped::Moved(price) | Stepped::Spent(price) => price,
            Stepped::Blocked => self.price_of(id, ActionKind::Wait),
        };
        (stepped, price)
    }

    /// Whether actor `id`, incorporeal, slips through what is solid at `to`, a closed door too,
    /// left shut.
    fn slips_through(&self, id: ActorId, to: Pos) -> bool {
        self.state.actors[&id].is(Trait::Incorporeal)
            && self.state.current().phaseable(&self.content, to)
    }

    /// What a step of actor `id` onto `to` is: opening the closed door there, for one who opens
    /// doors, or a step.
    pub(in crate::world) fn step_kind(&self, id: ActorId, to: Pos) -> ActionKind {
        let terrain = self.state.current().terrain.get(to);
        let shut = terrain.is_some_and(|t| self.content.terrain(*t).is_closed_door());
        if shut && self.state.actors[&id].is(Trait::OpensDoors) && !self.slips_through(id, to) {
            ActionKind::OpenDoor
        } else {
            ActionKind::Step
        }
    }

    /// Actor `id` steps in `dir`: onto ground it may step on ([`World::may_step_on`]) where no one
    /// stands, or one who makes way for it and swaps places ([`World::makes_way_for`]). One that
    /// opens doors opens a closed one there instead ([`World::unlock_and_open`]). An overloaded
    /// actor opens doors but does not step. A creature hostile to the player does not step (or
    /// open a door) into a sanctuary ([`World::shuns`]).
    pub(in crate::world) fn step(
        &mut self,
        id: ActorId,
        dir: Dir,
        events: &mut Vec<Event>,
    ) -> Stepped {
        let level = self.state.current();
        let actor = &self.state.actors[&id];
        let (from, to) = (actor.pos, actor.pos.step(dir));
        let Some(def) = level.terrain.get(to).map(|t| self.content.terrain(*t)) else {
            return Stepped::Blocked;
        };
        // Held fast, it cannot step, but its hands are free (a status that `blocks` the one or
        // the other; `lucky.rs`).
        let kind = self.step_kind(id, to);
        let held = actor.effects.blocking(&self.content, kind);
        if self.shuns(id)(to) || held.is_some() {
            return Stepped::Blocked;
        }
        let through = self.slips_through(id, to);
        if kind == ActionKind::OpenDoor {
            // A wedged door it cannot open: it kicks at it (`wedge.rs`), and so does a pursuer
            // at a locked one.
            let locked_out = (level.locks.get(&to))
                .is_some_and(|lock| actor.key_for(&self.content, lock).is_none());
            let kicks = match locked_out {
                true => actor.is(Trait::Pursuer),
                false => level.wedged.contains_key(&to),
            };
            if kicks {
                return Stepped::Spent(self.creature_kicks_wedge(id, to, events));
            }
            return match self.unlock_and_open(id, to, events) {
                Some((price, _)) => Stepped::Spent(price),
                None => Stepped::Blocked,
            };
        }
        let overloaded = !self.load_of(id).penalty().can_move();
        if !(self.may_step_on(id, def) || through) || overloaded {
            return Stepped::Blocked;
        }
        let mut swap = None;
        if let Some(there) = self.state.actor_at(level.id(), to).map(|a| a.id) {
            // One it does not see there, it bumps into (`swing.rs`).
            if let Some(price) = self.bump_into(id, to) {
                return Stepped::Spent(price);
            }
            // Whoever is in the player's way has made way: they asked, and may have wriggled past.
            swap = match id == self.state.player {
                true => Some(there),
                false => self.makes_way_for(id, to),
            };
            if swap.is_none() {
                return Stepped::Blocked;
            }
        }
        let fleeing = self.flees(id, to);
        // Stepping away from beside a hostile opportunist, it is struck as it turns to go
        // (`free_blow.rs`), and may not live to take the step: a creature is gone, with nothing
        // to price.
        if !self.step_away(id, to, events) {
            let gone = !self.state.actors.contains_key(&id);
            return Stepped::Spent(if gone {
                0
            } else {
                self.step_price_at(id, to, fleeing)
            });
        }
        // Ice there may give way (then it is a step into the water); climbing out onto it from
        // the water takes longer.
        let footing = self.tread(id, from, to);
        let price = self.step_price_at(id, to, fleeing);
        // Slip away: a step out of reach, cheaper.
        let price = self.slipped(id, to, price) + self.tread_price(id, footing);
        let entry = Entry {
            from,
            to,
            footing,
            fleeing,
            noise: 100,
            price,
            willing: true,
            swap,
        };
        let climb = self.enter_cell(id, entry, events);
        // Stepping up beside a hostile that braces or shoots point-blank, it is met as it comes
        // (`free_blow.rs`).
        if self.stands(id) {
            self.step_up(id, from, events);
        }
        Stepped::Moved(price + climb)
    }
}
