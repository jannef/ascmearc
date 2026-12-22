//! Which place the player is in (`docs/design/continuous-world.md` §3.2): on a dense
//! level the level itself, on a chunked one the place of the chunk they stand in (its record,
//! [`crate::world::LevelState::record_at`]). A move across a chunk line into another place (a
//! step, a teleport, a shove) is an arrival there ([`World::cross_place`]): reach quests there are
//! reached, its lines are said, and an escort home completes its quest, as on arriving on a level
//! (`travel.rs`).

use crate::geom::Pos;
use crate::lang::Arg;
use crate::world::{ActorId, World};

impl World {
    /// Actor `id` moved from `from` to `to` over a chunk's line of the current level
    /// ([`World::move_actor`]): the player, into another place, arrives there.
    #[cold]
    pub(in crate::world) fn cross_place(&mut self, id: ActorId, from: Pos, to: Pos) {
        let level = self.state.current();
        let place = level.record_at(to).id;
        if place == level.record_at(from).id {
            return;
        }
        if id == self.state.player {
            self.reach(&place);
            self.arrival_line(&place);
        } else if self.state.actors[&id].escorting().is_none() {
            return;
        }
        // An escort comes home as the last of the two crosses.
        self.escorts_home();
    }

    /// Says the line of arriving in place `place`, if it has one
    /// ([`crate::content::data_line::arrival`]).
    pub(in crate::world) fn arrival_line(&mut self, place: &str) {
        if let Some(key) = crate::content::data_line::arrival(&self.content, place) {
            self.say(crate::lang::data_line(Arg::said(key)));
        }
    }
}
