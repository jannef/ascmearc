//! Defile (#2197; the design `docs/design/defile.md`): the wicked priest's class active,
//! `use:defile`, Consecrate's mirror. On or beside an altar it can take (`rite.rs`: a spent one,
//! another church's of the wicked side, an old one that still answers, or a hallowed one), the
//! player spends the ability's mana and works a dark rite for its time; done, the altar is their
//! faith's (a hallowed one only if the attempt is won), and the priced rows roll divine wrath
//! (`rite.rs`). Anywhere else it is refused with no time spent (cursing the ground is a later
//! slice, R3).

use super::rite::Rite;
use crate::action::Event;
use crate::world::{Spent, World};

impl World {
    /// `use:defile`: the player begins the rite, its mana spent, or is refused with no time where
    /// there is no altar to take (`rite.rs`: the gate).
    pub(super) fn begin_defile(&mut self) -> Spent {
        let has_work = self.rite_altar(Rite::Defile).is_some();
        self.begin_rite(Rite::Defile, has_work)
    }

    /// The rite is done: the altar is taken, if it is still there to take.
    pub(super) fn defiled(&mut self, events: &mut Vec<Event>) {
        match self.rite_altar(Rite::Defile) {
            Some(taking) => self.rite_at_altar(Rite::Defile, taking, events),
            None => self.say(Rite::Defile.nothing()),
        }
    }
}
