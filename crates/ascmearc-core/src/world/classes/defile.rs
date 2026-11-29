//! Defile (#2197; the design `docs/design/defile.md`): the wicked priest's class active,
//! `use:defile`, Consecrate's mirror. On or beside an altar it can take (`rite.rs`: a spent one,
//! another church's of the wicked side, an old one that still answers, or a hallowed one), the
//! player spends the ability's mana and works a dark rite for its time; done, the altar is their
//! faith's (a hallowed one only if the attempt is won), and the priced rows roll divine wrath
//! (`rite.rs`). With no such altar, it curses the ground (`defile_ground.rs`: a cursed room about
//! the player, or inside unholy ground the whole level; in a town, the town turns). An altar is
//! taken before the ground: laying a curse beside an altar is never what was meant. Anywhere
//! else it is refused with no time spent.

use super::rite::Rite;
use crate::action::Event;
use crate::world::{Spent, World};

impl World {
    /// `use:defile`: the player begins the rite, its mana spent, or is refused with no time where
    /// there is no altar to take and no ground to curse (`rite.rs`: the gate).
    pub(super) fn begin_defile(&mut self) -> Spent {
        let has_work = self.rite_altar(Rite::Defile).is_some() || self.cursable().is_some();
        self.begin_rite(Rite::Defile, has_work)
    }

    /// The rite is done: the altar is taken if it is still there to take, else the ground is
    /// cursed.
    pub(super) fn defiled(&mut self, events: &mut Vec<Event>) {
        if let Some(taking) = self.rite_altar(Rite::Defile) {
            self.rite_at_altar(Rite::Defile, taking, events);
        } else if let Some(curse) = self.cursable() {
            self.defile_ground(curse);
        } else {
            self.say(Rite::Defile.nothing());
        }
    }
}
