//! What walks after the player for the rest of the run (trait `pursuer`: the Follower, #3934).
//!
//! **In the world** ([`World::pursuer_turn`]) it always knows where the player is and takes the
//! shortest way there, whoever stands on it: it strikes who is on its next cell and steps when
//! the cell is free. A closed door it opens, a locked or wedged one it kicks in
//! ([`World::step`]). Nothing turns it aside: it rests for no resting player
//! (`world/turn/stride.rs`), shuns no sanctuary, and looks at nothing.
//!
//! **It sets out** ([`World::sets_out`]) after a bargain (The Follower, `world/fixtures/boons.rs`):
//! left behind, as it were, by the altar.
//!
//! **Left behind** (the player left its level, its chunk froze, or no way leads to them) it leaves
//! the world and is an [`Away`]: it stands at `at` of the player's level at the moment `when`.
//! Each level the player leaves meanwhile adds the walk across it from `at` to where they left it,
//! at its own pace, and `at` becomes where they arrived ([`World::pursuers_cross`]); a step on the
//! map adds the step at its own pace ([`World::pursuers_journey`]). So its distance is a time, and
//! nothing is simulated for it.
//!
//! **It comes back** ([`World::pursuers_come`], after every turn) once `when` has passed and it
//! has walked from `at` to the land in focus: on the free cell nearest there, or beside a player
//! shut in where none leads to them, in the very wall, never on open air. On the map it brings
//! the player down onto the walk [`WARNING`] before it is there.
//!
//! Its kills are the player's to earn and nobody's crime (`World::dies`).

use crate::content::{ActionKind, BASE_TURN, CreatureId, CreatureSpawn, LevelKind, Trait, price};
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::msg;
use crate::time::{Duration, GameTime};
use crate::world::creatures::ai::{DOOR, WEDGE};
use crate::world::creatures::path::{Cost, Search};
use crate::world::levels::encounter_area::nearest;
use crate::world::levels::travel::make_creature;
use crate::world::turn::plan::Plan;
use crate::world::{ActorId, World};
use serde::{Deserialize, Serialize};

/// How long before it reaches a traveller on the map they are brought down to meet it: some
/// twenty of its steps.
const WARNING: Duration = Duration::seconds(140);

/// One that walks after the player where nothing is simulated (module docs).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Away {
    pub(crate) creature: CreatureId,
    /// Where on the player's level it stands...
    pub(crate) at: Pos,
    /// ...at this moment, which may be to come.
    pub(crate) when: GameTime,
}

impl World {
    /// Creature `id`'s action, a pursuer's: a blow at whoever stands on its way, else a step.
    /// Returns its price.
    pub(super) fn pursuer_turn(
        &mut self,
        id: ActorId,
        events: &mut Vec<crate::action::Event>,
    ) -> i64 {
        let me = &self.state.actors[&id];
        let (from, creature) = (me.pos, me.creature);
        let to = self.player_pos();
        let Some(dir) = self.pursuit(from, to).and_then(|way| way.first().copied()) else {
            // Shut out: it comes to where the player is now, by a way of its own.
            let when = self.state.time + self.walk_time(creature, from, to);
            self.goes_away(id, to, when);
            return 0;
        };
        let next = from.step(dir);
        let there = self.state.actor_at(&self.state.current_level, next);
        match there.map(|a| a.id) {
            Some(target) => self.carry_out(id, Plan::Strike(target), events),
            None => self.carry_out(id, Plan::Step(dir), events),
        }
    }

    /// The shortest way from `from` to `to` on the current level for a pursuer: over ground and
    /// water, through doors, and through anyone who can be killed; onto `to` whatever it is, as
    /// the player may stand where it cannot (lava, a wall).
    fn pursuit(&self, from: Pos, to: Pos) -> Option<Vec<Dir>> {
        if from == to {
            return Some(Vec::new());
        }
        let level = self.state.current();
        let here = (self.state.actors).in_focus(level.id(), level.focus_bound());
        let blocks: Vec<Pos> = (self.state.actors.of(&here))
            .filter(|a| self.deathless(a.id) && a.pos != from)
            .map(|a| a.pos)
            .collect();
        let cost = |p: Pos| {
            let terrain = level.terrain.get(p).filter(|_| level.in_focus(p));
            let Some(def) = terrain.map(|t| self.content.terrain(*t)) else {
                return Cost::Impassable;
            };
            let shut = level.locks.contains_key(&p) || level.wedged.contains_key(&p);
            if blocks.contains(&p) {
                Cost::Impassable
            } else if p == to || def.walkable || def.swim {
                Cost::Steps(1)
            } else if def.is_closed_door() && !shut {
                Cost::Steps(1 + DOOR)
            } else if def.is_closed_door() && def.kicked_in.is_some() {
                Cost::Steps(1 + DOOR + WEDGE)
            } else {
                Cost::Impassable
            }
        };
        let search = Search {
            from,
            target: to,
            reach: 0,
            bound: level.focus_reach(),
        };
        search.path(cost, |p| p == to)
    }

    /// How long `creature` walks from `from` to `to` on the current level: along its way there,
    /// each cell at its terrain's price, or as the crow flies where there is none (out of focus).
    fn walk_time(&self, creature: CreatureId, from: Pos, to: Pos) -> Duration {
        let level = self.state.current();
        let step = self.content.action_cost(creature, ActionKind::Step);
        let energy = match self.pursuit(from, to) {
            Some(way) => {
                let mut at = from;
                let prices = way.into_iter().map(|dir| {
                    at = at.step(dir);
                    level.step_price(self.content.terrain(level.terrain[at]), step)
                });
                prices.sum()
            }
            None => i64::from(from.chebyshev(to)) * price(step, BASE_TURN),
        };
        self.at_pace_of(creature, energy)
    }

    /// How long `energy` takes `creature` at its speed.
    fn at_pace_of(&self, creature: CreatureId, energy: i64) -> Duration {
        let speed = u64::from(self.content.creature(creature).speed.max(1));
        Duration::seconds(u64::try_from(energy).unwrap_or(0).div_ceil(speed))
    }

    /// A pursuer of type `creature` sets out after the player from where they stand, `lead` from
    /// now.
    pub(in crate::world) fn sets_out(&mut self, creature: CreatureId, lead: Duration) {
        let (at, when) = (self.player_pos(), self.state.time + lead);
        self.state.away.push(Away { creature, at, when });
    }

    /// Pursuer `id` leaves the world, to stand at `at` of the player's level at `when`.
    fn goes_away(&mut self, id: ActorId, at: Pos, when: GameTime) {
        if let Some(actor) = self.state.actors.remove(&id) {
            let creature = actor.creature;
            self.state.away.push(Away { creature, at, when });
        }
    }

    /// The pursuers on the player's level (`frozen`: only those whose chunk is out of focus)
    /// leave the world where they stand.
    fn pursuers_leave(&mut self, frozen: bool) {
        let now = self.state.time;
        let level = &self.state.current_level;
        let left: Vec<(ActorId, Pos)> = (self.state.actors.values())
            .filter(|a| a.is(Trait::Pursuer) && a.level == level.as_str())
            .filter(|a| !frozen || a.frozen_at.is_some())
            .map(|a| (a.id, a.pos))
            .collect();
        for (id, at) in left {
            self.goes_away(id, at, now);
        }
    }

    /// The player leaves their level (still the current one) from `old` for another, where they
    /// arrive at `arrival`: what walks after them comes the same way.
    pub(in crate::world) fn pursuers_cross(&mut self, old: Pos, arrival: Pos) {
        self.pursuers_leave(false);
        let now = self.state.time;
        for i in 0..self.state.away.len() {
            let Away { creature, at, when } = self.state.away[i];
            let there = when + self.walk_time(creature, at, old);
            let away = &mut self.state.away[i];
            (away.at, away.when) = (arrival, there.max(now));
        }
    }

    /// The player stepped to `to` on the map, for `price` energy: what walks after them walks it
    /// too, at its own pace.
    pub(in crate::world) fn pursuers_journey(&mut self, to: Pos, price: i64) {
        for i in 0..self.state.away.len() {
            let walk = self.at_pace_of(self.state.away[i].creature, price);
            let away = &mut self.state.away[i];
            away.when += walk;
            away.at = to;
        }
    }

    /// Those whose way is walked come back into the world (module docs), after a turn.
    pub(in crate::world) fn pursuers_come(&mut self, events: &mut Vec<crate::action::Event>) {
        // Nobody is left behind but by a freeze.
        let freezes = Some(self.counts.freezes);
        if self.counts.left_behind != freezes {
            self.pursuers_leave(true);
            self.counts.left_behind = freezes;
        }
        let now = self.state.time;
        if self.state.current().kind() == LevelKind::Overworld {
            let near = self.state.away.iter().any(|a| a.when <= now + WARNING);
            // A meeting on the way is settled first (`encounter.rs`).
            if near && self.state.encounter.is_none() {
                let steps = Msg::new(msg::creatures::PURSUER_NEARS);
                self.descend_onto_walk((self.player_pos(), false), steps, events);
            }
            return;
        }
        for away in std::mem::take(&mut self.state.away) {
            let focus = self.state.current().focus();
            let edge = Pos::new(
                away.at.x.clamp(focus.min.x, focus.max.x),
                away.at.y.clamp(focus.min.y, focus.max.y),
            );
            let there = away.when + self.walk_time(away.creature, away.at, edge);
            let level = self.state.current();
            let free = |p: Pos| level.in_focus(p) && self.state.actor_at(level.id(), p).is_none();
            let open = |p: Pos| free(p) && level.is_walkable(&self.content, p);
            let firm = |p: Pos| free(p) && level.terrain.get(p).copied() != self.content.air();
            let (reach, to) = (level.focus_reach(), self.player_pos());
            let cell = (there <= now).then(|| {
                nearest(edge, open, reach)
                    .filter(|&p| edge != to || self.pursuit(p, to).is_some())
                    .or_else(|| nearest(edge, firm, reach))
            });
            let cell = cell.flatten();
            let Some(cell) = cell else {
                self.state.away.push(away);
                continue;
            };
            let spawn = CreatureSpawn::bare(away.creature, cell);
            let here = self.state.current_level.clone();
            make_creature(&mut self.state, &self.content, &here, &spawn);
        }
    }
}
