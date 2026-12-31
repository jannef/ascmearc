//! Which place the player is in (`docs/design/continuous-world.md` §3.2): on a dense level the
//! level itself, on a chunked one the place of the chunk they stand in (its record,
//! [`crate::world::LevelState::record_at`]). A move across a chunk line into another place (a step,
//! a teleport, a shove) is an arrival there ([`World::cross_place`]): the first pays, meets the
//! reach quests there ([`World::reach`]), and says the place's own line ([`World::arrival_lines`]),
//! and an escort home completes its quest, as on arriving on a level (`travel.rs`). A hidden place
//! come to so, or from the map, is marked on the map ([`World::mark_way_into`]); an entrance as its
//! mouth is seen ([`World::find_mouths`]).

use crate::geom::Pos;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::world::fixtures::{rooms::pervade_line, treasury::arrive_lines};
use crate::world::{ActorId, World};

impl World {
    /// Actor `id` moved from `from` to `to` over a chunk's line of the current level
    /// ([`World::move_actor`]): the player, into another place, arrives there.
    #[cold]
    pub(in crate::world) fn cross_place(&mut self, id: ActorId, from: Pos, to: Pos) {
        let level = self.state.current();
        let (was, now) = (level.record_at(from), level.record_at(to));
        let place = now.id;
        if place == was.id {
            // Another square of the same place (a town's outskirts), with a curse of its own.
            if id == self.state.player && now.pervading != was.pervading {
                self.pervade_line();
            }
            return;
        }
        if id == self.state.player {
            // An entrance is arrived in at its mouth ([`World::cave_step`]), and found by it
            // ([`World::find_mouths`]).
            if !self.content.is_entrance(&place) {
                self.arrive_in(&place);
                self.mark_way_into(&place);
            }
        } else if self.state.actors[&id].escorting().is_none() {
            return;
        }
        // An escort comes home as the last of the two crosses.
        self.escorts_home();
    }

    /// The player walked into place `place`: the first time pays and says its own line.
    fn arrive_in(&mut self, place: &str) {
        let first = self.reach(place);
        self.arrival_lines(place, first);
    }

    /// Whether the player, come to place `place`, stands on the land before a branch's entrance:
    /// in its square, not in it yet ([`World::cave_step`]).
    pub(super) fn before_entrance(&self, place: &str) -> bool {
        self.content.is_entrance(place) && !self.state.current().in_cave(self.player_pos())
    }

    /// The player moved from `from` to `to` on their level: in under the rock of a branch's
    /// entrance (`LevelState::caves`), they arrive there, once: they go in and out of it at will.
    pub(in crate::world) fn cave_step(&mut self, from: Pos, to: Pos) {
        let level = self.state.current();
        if level.in_cave(to) && !level.in_cave(from) {
            let place = level.record_at(to).id;
            if self.reach(&place) {
                self.arrival_lines(&place, true);
            }
        }
    }

    /// Phase 4, after perception: a hidden entrance is found by the sight of its mouth, or from
    /// within, however the player came there.
    pub(in crate::world) fn find_mouths(&mut self) {
        let (level, me) = (self.state.current(), self.player_pos());
        let found: Vec<String> = (level.caves.iter())
            .filter(|cave| level.hidden.contains_key(&cave.landing))
            .filter(|c| self.perception.is_visible(c.landing) || c.area.contains(me))
            .map(|cave| level.record_at(cave.landing).id.to_string())
            .collect();
        for place in found {
            self.mark_way_into(&place);
        }
    }

    /// Marks the hidden location that leads to place `place`, come to on a world's level, and says
    /// so; nothing if none is hidden.
    pub(super) fn mark_way_into(&mut self, place: &str) {
        if let Some(name) = self.reveal_way_into(place) {
            self.say(Msg::new(msg::levels::MARK_FOUND).role("place", name));
        }
    }

    /// The name of the place the player is in, as the game says it.
    pub(in crate::world) fn here_called(&self) -> Arg {
        Arg::from(self.state.current().record_at(self.player_pos()).name)
    }

    /// Says the lines of arriving in place `place`, those it has: its own
    /// ([`crate::content::data_line::arrival`]) if `greets`, as it does by stairs and from the
    /// map, and the first time the player walks in; that of the effect that covers it whole, and
    /// those of its sealed treasure rooms (`treasury.rs`).
    pub(in crate::world) fn arrival_lines(&mut self, place: &str, greets: bool) {
        let own = || crate::content::data_line::arrival(&self.content, place);
        if let Some(key) = greets.then(own).flatten() {
            self.say(crate::lang::data_line(Arg::said(key)));
        }
        self.pervade_line();
        for line in arrive_lines(&self.state, &self.content) {
            self.say(line);
        }
    }

    fn pervade_line(&mut self) {
        if let Some(line) = pervade_line(&self.state, &self.content) {
            self.say(line);
        }
    }
}
