//! The dev action `goto:X,Y` ([`crate::action::Action::Goto`]): the player put on a cell of the
//! level they are on at once, so a test, replay, or capture starts beside a person, in a shop,
//! or on a pile without walking there (#2931). No time passes, nothing on the way is met, and
//! nothing is said.

use crate::geom::Pos;
use crate::msg;
use crate::world::{Spent, World};

impl World {
    /// Puts the player on cell `at` of their level. Takes no time; refused for a cell off the
    /// level, one not walkable, or one someone stands on.
    pub(in crate::world) fn goto_dev(&mut self, at: Pos) -> Spent {
        let level = self.state.current();
        if at.x < 0 || at.y < 0 || at.x >= level.width() || at.y >= level.height() {
            self.say(msg::creatures::OFF_THE_LEVEL_DEV);
            return Spent::Nothing;
        }
        let here = self.state.current_level.clone();
        let free = level.is_walkable(&self.content, at) && self.state.actor_at(&here, at).is_none();
        if !free {
            self.say(msg::creatures::NO_ROOM_DEV);
            return Spent::Nothing;
        }
        let me = self.state.player;
        self.state.actors.get_mut(&me).expect("the player").pos = at;
        Spent::NoTime
    }
}
