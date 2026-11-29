//! Consecrate (#408): the priest's and the
//! paladin's class active, `use:consecrate`. Standing inside an unholy special room
//! ([`crate::content::RoomEffectDef::unholy`]: a cursed, a draining, or a haunted room), or anywhere on a
//! level an unholy effect covers whole, the player spends the ability's mana and prays for its
//! time ([`World::keep_at`], the rest's loop: anything that would stop a rest stops it, and an
//! interrupted prayer lifts nothing, its mana and time spent). Done, the room becomes a plain
//! room for good (it leaves the level's special rooms), or the whole level's effect is gone; the
//! risings that no longer lie under a curse are dropped, and it is a [`Deed::Consecrated`].
//!
//! Its second target is an altar on or beside the player, which it gives to their goodly faith
//! (`rite.rs`, shared with Defile, its wicked mirror: the gate and the altars it takes). Where
//! both an unholy place and such an altar are, the place is lifted first, the altar on the next
//! use. Anywhere else it is refused with no time spent. Nothing here draws at random.

use super::rite::{Rite, Taking};
use crate::msg;
use crate::world::{Deed, Spent, World};

/// What a consecration lifts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hallow {
    /// The special room at this index of the level's rooms.
    Room(usize),
    /// The effect that covers the whole level.
    Level,
    /// An altar to give the player's faith (`rite.rs`).
    Altar(Taking),
}

impl World {
    /// What Consecrate would lift where the player stands: the unholy room they stand in, else
    /// the level's unholy effect, else an altar to give the player's faith.
    fn hallowable(&self) -> Option<Hallow> {
        self.unholy_here()
            .or_else(|| self.rite_altar(Rite::Consecrate).map(Hallow::Altar))
    }

    /// The unholy room the player stands in, else the level's unholy effect.
    fn unholy_here(&self) -> Option<Hallow> {
        let (level, here) = (self.state.current(), self.player_pos());
        let unholy = |id| self.content.room_effect(id).unholy;
        if let Some(i) = (level.rooms.iter()).position(|r| r.contains(here) && unholy(r.effect)) {
            return Some(Hallow::Room(i));
        }
        level
            .pervading
            .filter(|&id| unholy(id))
            .map(|_| Hallow::Level)
    }

    /// `use:consecrate`: the player begins to pray, its mana spent, or is refused with no time
    /// where there is nothing to consecrate (`rite.rs`: the gate).
    pub(super) fn begin_consecrate(&mut self) -> Spent {
        let has_work = self.hallowable().is_some();
        self.begin_rite(Rite::Consecrate, has_work)
    }

    /// The prayer is done: what is unholy here is lifted for good, else the altar is taken.
    pub(super) fn consecrated(&mut self) {
        let Some(hallow) = self.hallowable() else {
            self.say(Rite::Consecrate.nothing());
            return;
        };
        if let Hallow::Altar(taking) = hallow {
            self.take_altar(Rite::Consecrate, taking);
            return;
        }
        let content = self.content.clone();
        let level = self.state.current_mut();
        let text = match hallow {
            Hallow::Room(i) => {
                level.rooms.remove(i);
                msg::classes::ROOM_CONSECRATED
            }
            _ => {
                level.pervading = None;
                msg::classes::LEVEL_CONSECRATED
            }
        };
        // The dead no longer under a curse lie still.
        let kept = (level.risings.iter())
            .filter(|r| level.effects_at(&content, r.pos).rise().is_some())
            .copied()
            .collect();
        level.risings = kept;
        self.say(text);
        self.player_did(Deed::Consecrated);
    }
}
