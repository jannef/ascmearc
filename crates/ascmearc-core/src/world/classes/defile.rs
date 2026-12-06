//! Defile (#2197; the designs `docs/design/defile.md` and
//! `docs/design/faithless-priest-paladin.md` §1; a spell since #3120, `data/spells/defile.toml`,
//! cast by `rite.rs`), `use:defile`, Consecrate's mirror. On or beside an altar that is not
//! already old (`rite.rs`), the caster works a dark rite for the spell's casts; done, the altar is old,
//! faithless. With no such altar, it curses the ground (`defile_ground.rs`: a cursed room about
//! the player, or inside unholy ground the whole level; in a town, the town turns). An altar is
//! taken before the ground: laying a curse beside an altar is never what was meant. Anywhere
//! else it is refused with no time spent.

use super::rite::Rite;
use crate::world::World;

impl World {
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
