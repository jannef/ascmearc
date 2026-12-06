//! Which place the player is in (`docs/design/continuous-world.md` §3.2, §13 S3): on a dense
//! level the level itself, on a chunked one the place of the chunk they stand in (its record,
//! [`crate::world::LevelState::record_at`]). A step across a chunk line into another place is an
//! arrival there ([`World::cross_place`]): reach quests there are reached and its arrival line is
//! said, as on arriving on a level (`travel.rs`).

use crate::geom::Pos;
use crate::lang::Arg;
use crate::world::World;

impl World {
    /// The player stepped from `from` to `to` on the current level: on a chunked level, into a
    /// chunk of another place, they arrive there. A dense level is one place: one check, and the
    /// chunked work out of line.
    pub(in crate::world) fn cross_place(&mut self, from: Pos, to: Pos) {
        if !self.state.current().chunks.is_empty() {
            self.cross_chunk(from, to);
        }
    }

    #[cold]
    #[inline(never)]
    fn cross_chunk(&mut self, from: Pos, to: Pos) {
        let level = self.state.current();
        let place = &level.record_at(to).id;
        if *place == level.record_at(from).id {
            return;
        }
        let place = place.clone();
        self.reach(&place);
        self.arrival_line(&place);
    }

    /// Says the line of arriving in place `place`, if it has one
    /// ([`crate::content::data_line::arrival`]).
    pub(in crate::world) fn arrival_line(&mut self, place: &str) {
        if let Some(key) = crate::content::data_line::arrival(&self.content, place) {
            self.say(crate::lang::data_line(Arg::said(key)));
        }
    }
}
