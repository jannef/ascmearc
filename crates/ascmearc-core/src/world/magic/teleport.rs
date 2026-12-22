//! Teleports (docs/dev/magic.md "Chokepoints"): every magical move goes through
//! [`World::teleport`], the one entry point: a potion of blinking, a spell's or a lesson's mishap,
//! a feature's outcome, and a rod ([`World::teleport_away`], anywhere on
//! the level); the Blink spell (within its reach); a creature's blink (beside its target); and a
//! miscast's swap (two at once). A random landing is drawn one way only ([`World::draw_landing`]).
//!
//! - **The anchor**: one holding the anchor status (`data/rules/tuning.toml` `[teleport]`) is never
//!   moved, and the failure is said. A place where teleports fail lays it on everyone there
//!   (`no_teleport`, [`World::level_anchor`]). Nothing else holds anyone: a rooted type is moved
//!   too, and every status that blocks a step (a hold, a web, a pin) ends.
//! - **The landing**: any walkable cell in focus, traps and ice too, or one only the lander may
//!   stand on (a ghost's wall, a flyer's deep water); sent to any other, it is set down on the
//!   nearest free cell one could walk to from where it was (any, if there is none). One that lands
//!   on a creature is set down on the nearest free cell one could walk to from there
//!   (`travel.rs::free_cell_within`, in ring order: deterministic, cascading past a crowd), and
//!   each of the two loses the rule's share of its own maximum hit points, rounded up.

use crate::action::Event;
use crate::content::{ActionKind, Trait};
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::world::combat::fight::{Cause, Harm};
use crate::world::levels::travel::walk_from;
use crate::world::{ActorId, World};

impl World {
    /// Whether actor `id` holds the anchor status, or is where teleports fail, which lays it as
    /// time next passes (module docs).
    pub(in crate::world) fn anchored(&self, id: ActorId) -> bool {
        let anchor = self.content.tuning().teleport.map(|t| t.anchor);
        let here = self.state.current();
        (self.state.actors.get(&id)).is_some_and(|a| {
            a.level == here.record.id && here.record_at(a.pos).no_teleport
                || anchor.is_some_and(|s| a.effects.has(s))
        })
    }

    /// Where teleports fail (its place's `no_teleport`), `id` holds the anchor, its easing begun
    /// anew by each stretch of time (`World::pass_time`), so it eases only once they leave.
    pub(in crate::world) fn level_anchor(&mut self, id: ActorId, events: &mut Vec<Event>) {
        let level = self.state.current();
        let no_teleport =
            (self.state.actors.get(&id)).is_some_and(|a| level.record_at(a.pos).no_teleport);
        if let Some(t) = self.content.tuning().teleport.filter(|_| no_teleport) {
            self.afflict(id, t.anchor, 1, None, events);
        }
    }

    /// Whether any of `ids` is anchored; the first one's failure is said, for the player or a
    /// creature the player sees.
    pub(in crate::world) fn held_by_anchor(&mut self, ids: &[ActorId]) -> bool {
        let Some(&id) = ids.iter().find(|&&id| self.anchored(id)) else {
            return false;
        };
        let actor = &self.state.actors[&id];
        if id == self.state.player {
            self.say(msg::fixtures::TELEPORT_FAILS);
        } else if self.perception.sees_actors_at(actor.pos) {
            let who = self.called_phrase(actor);
            self.say(Msg::new(msg::fixtures::TELEPORT_FAILS_WHO).role("who", who));
        }
        true
    }

    /// Whether a teleport may land on cell `p` of the current level: walkable and in the margin
    /// (a frozen chunk of a world never, `docs/design/continuous-world.md` §5.2).
    pub(in crate::world) fn lands_on(&self, p: Pos) -> bool {
        let level = self.state.current();
        level.margin().contains(p) && level.is_walkable(&self.content, p)
    }

    /// One of `cells` (in their order) drawn evenly for `victim` to land on; `None` if there is
    /// none.
    pub(in crate::world) fn draw_landing(&mut self, victim: ActorId, cells: &[Pos]) -> Option<Pos> {
        let i = match cells.len() {
            0 => return None,
            1 => 0,
            n => draw!(self, "teleport/landing/{}", self.state.actors.key(victim)).index(n),
        };
        Some(cells[i])
    }

    /// `victim` is teleported to a cell of the level's margin (`world/turn/focus.rs`: the whole of
    /// a dense level) drawn from every one it may land on but its own. Whether the anchor let it
    /// go.
    pub(in crate::world) fn teleport_away(
        &mut self,
        victim: ActorId,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(from) = self.state.actors.get(&victim).map(|a| a.pos) else {
            return true;
        };
        let cells: Vec<Pos> = (self.state.current().margin().cells())
            .filter(|&p| p != from && self.lands_on(p))
            .collect();
        let to = self.draw_landing(victim, &cells).unwrap_or(from);
        self.teleport(&[(victim, to)], events)
    }

    /// Moves each of `moves` to its cell at once, in order: no step, no tread (module docs). If any
    /// is anchored, that is said and none moves: `false`.
    pub(in crate::world) fn teleport(
        &mut self,
        moves: &[(ActorId, Pos)],
        events: &mut Vec<Event>,
    ) -> bool {
        let ids: Vec<ActorId> = moves.iter().map(|&(id, _)| id).collect();
        if self.held_by_anchor(&ids) {
            return false;
        }
        for &(id, to) in moves {
            let Some(from) = self.state.actors.get(&id).map(|a| a.pos) else {
                continue;
            };
            self.unhold(id, events);
            let there = self.state.actor_at(&self.state.current_level, to);
            let struck = there.map(|a| a.id).filter(|o| !ids.contains(o));
            let to = self.landing((id, from), to, struck.is_some());
            let to = to.unwrap_or(from);
            // A creature goes on from where it lands (back to its post, if it had left one).
            self.move_actor(id, to);
            events.push(Event::ActorMoved {
                actor: id,
                from,
                to,
            });
            if let Some(other) = struck {
                self.collide(id, other, events);
            }
        }
        true
    }

    /// Where actor `id`, sent from `from` to `to`, comes down: there, or, `taken` by another, on
    /// the free cell nearest it. No walk leads out of a wall or a lake: sent where it may not
    /// stand, it lands on the nearest free cell on the side it came from, so a swap never shuts it
    /// in behind the wall. `None` where there is no cell for it.
    fn landing(&self, (id, from): (ActorId, Pos), to: Pos, taken: bool) -> Option<Pos> {
        let level = &self.state.current_level;
        let here = self.state.current();
        let stands = (here.terrain.get(to))
            .is_some_and(|t| self.open_to(id, self.content.terrain(*t)))
            || self.has_trait(id, Trait::Incorporeal) && here.phaseable(&self.content, to);
        if stands && !taken {
            return Some(to);
        }
        if stands {
            let reach = here.focus_reach() - 1;
            return self.free_cell_within(level, to, reach, |q| self.lands_on(q));
        }
        let walk = walk_from(here, &self.content, from);
        (here.margin().cells())
            .filter(|&q| self.lands_on(q) && self.state.actor_at(level, q).is_none())
            .min_by_key(|&q| (walk.get(q) != Some(&true), q.chebyshev(to)))
    }

    /// Every status on `id` that blocks a step ends: a teleport frees it.
    fn unhold(&mut self, id: ActorId, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let Some(me) = self.state.actors.get_mut(&id) else {
            return;
        };
        let ended: Vec<_> = (me.effects.iter())
            .filter(|e| content.status(e.status).blocks.contains(&ActionKind::Step))
            .copied()
            .collect();
        for e in &ended {
            me.edit(&content).effects.remove(e.status);
        }
        self.ended(id, &ended, events);
    }

    /// `lander` came down on `struck` (module docs): said where the player sees either, then each
    /// loses the rule's share of its own maximum hit points.
    fn collide(&mut self, lander: ActorId, struck: ActorId, events: &mut Vec<Event>) {
        let percent = self
            .content
            .tuning()
            .teleport
            .map_or(0, |t| t.collision_percent);
        let at = self.state.actors[&struck].pos;
        if self.perception.sees_actors_at(at) {
            let line = Msg::new(msg::magic::TELEPORT_COLLIDES).role("who", self.phrase_of(lander));
            self.say(line.role("struck", self.phrase_of(struck)));
        }
        for id in [lander, struck] {
            let Some(max) = self.state.actors.get(&id).map(|a| a.max_hp()) else {
                continue;
            };
            let harm = crate::damage::share(max, percent);
            if harm > 0
                && self.hurt(id, harm, Harm::Place, events)
                && id == self.state.player
                && let Some(death) = &mut self.state.death
            {
                death.cause = Some(Cause::Teleport);
            }
        }
    }
}
