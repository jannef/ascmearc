//! The dev action `blood:X,Y` ([`crate::action::Action::Blood`]): blood put on a cell of the
//! player's level at once, so a test or capture of a stain starts with one, with no fight waited
//! out for a blow to spill it (#2931). No time passes and nothing is said.

use crate::blood::{RED, Spatter};
use crate::geom::Pos;
use crate::msg;
use crate::world::{Spent, World};

/// How much blood the action puts down: "blood-stained" on a floor ([`crate::blood::Stain::word`]).
const AMOUNT: u8 = 50;

impl World {
    /// Puts [`AMOUNT`] of dark red blood on cell `at` of the player's level, as a blow's would
    /// land (a terrain that holds no stain, such as water, takes none). Takes no time; refused
    /// for a cell off the level.
    pub(in crate::world) fn blood_dev(&mut self, at: Pos) -> Spent {
        let level = self.state.current();
        if at.x < 0 || at.y < 0 || at.x >= level.width() || at.y >= level.height() {
            self.say(msg::creatures::OFF_THE_LEVEL_DEV);
            return Spent::Nothing;
        }
        let (now, content) = (self.state.time, &self.content);
        let spatter = Spatter {
            at,
            amount: AMOUNT,
            face: None,
        };
        self.state.current_mut().stain(content, spatter, RED, now);
        Spent::NoTime
    }
}
