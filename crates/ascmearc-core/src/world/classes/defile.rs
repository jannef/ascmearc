//! Defile (#2197; the designs `docs/design/defile.md` and
//! `docs/design/faithless-priest-paladin.md` §1): the evil priest's class active, `use:defile`,
//! Consecrate's mirror. On or beside an altar that is not already old (`rite.rs`), the player
//! spends the ability's mana and works a dark rite for its time; done, the altar is old,
//! faithless. With no such altar, it curses the ground (`defile_ground.rs`: a cursed room about
//! the player, or inside unholy ground the whole level; in a town, the town turns). An altar is
//! taken before the ground: laying a curse beside an altar is never what was meant. Anywhere
//! else it is refused with no time spent.

use super::rite::Rite;
use crate::world::{Spent, World};

impl World {
    /// `use:defile`: the player begins the rite, its mana spent, or is refused with no time where
    /// there is no altar to make old and no ground to curse (`rite.rs`).
    pub(super) fn begin_defile(&mut self) -> Spent {
        let has_work = self.rite_altar().is_some() || self.cursable().is_some();
        self.begin_rite(Rite::Defile, has_work)
    }

    /// The rite is done: the altar is made old if it is still there, else the ground is cursed.
    pub(super) fn defiled(&mut self) {
        if let Some(at) = self.rite_altar() {
            self.make_old(Rite::Defile, at);
        } else if let Some(curse) = self.cursable() {
            self.defile_ground(curse);
        } else {
            self.say(Rite::Defile.nothing());
        }
    }
}
