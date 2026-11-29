//! Defiled ground (#2197, slice R3; the design `docs/design/defile.md` §4): where Defile finds no
//! altar to take (`defile.rs`), it curses the ground, Consecrate's lifting reversed. The effect
//! it lays and how far it reaches are data (`[rite] ground`, `reach` of `data/prayer.toml`; the
//! cursed room, 4 steps).
//!
//! - **On ground no special room covers**, it makes a special room of that effect over the
//!   walkable cells within `reach` steps of the player ([`Dir::ALL`] steps) that no door, wall, or
//!   other special room cuts off; the player stands in it, so it is entered (look mode names it).
//! - **Inside an unholy room** (one it made, or any cursed, draining, or haunted room), it lays
//!   the effect over the whole level (`LevelState::pervading`).
//! - **Refused** free otherwise: in a special room of another kind, on a level a whole effect
//!   already covers, on the overworld, and on a town's levels (`Content::town_at`) until the
//!   town's outrage exists (slice R2).
//!
//! Defiled ground is that effect like any other: the dead rise there (`world/fixtures/curse.rs`)
//! and Consecrate lifts it. The first curse on a level is the deed `desecrate`
//! (`LevelState::desecrated`, once a level). Nothing here draws at random.

use crate::content::LevelKind;
use crate::content::SpecialRoom;
use crate::geom::{Dir, Pos};
use crate::msg;
use crate::world::{Deed, World};
use std::collections::BTreeSet;

/// What Defile curses where the player stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Curse {
    /// These cells become a room of the effect (sorted).
    Room(Vec<Pos>),
    /// The effect covers the whole level.
    Level,
}

impl World {
    /// What Defile would curse where the player stands (module docs); `None` where it is refused.
    pub(super) fn cursable(&self) -> Option<Curse> {
        let rules = self.content.prayer()?.rite;
        let level = self.state.current();
        let refused = level.kind == LevelKind::Overworld
            || level.pervading.is_some()
            || self.content.town_at(&level.id).is_some();
        if refused {
            return None;
        }
        let here = self.player_pos();
        if let Some(room) = level.room_at(here) {
            return self
                .content
                .room_effect(room.effect)
                .unholy
                .then_some(Curse::Level);
        }
        Some(Curse::Room(self.cursed_reach(here, rules.reach)))
    }

    /// The walkable cells within `reach` steps of `from`, reached by steps through walkable
    /// cells that are no door and in no special room; `from` among them.
    fn cursed_reach(&self, from: Pos, reach: u8) -> Vec<Pos> {
        let level = self.state.current();
        let open = |p: Pos| {
            level.is_walkable(&self.content, p)
                && !level.is_door(&self.content, p)
                && level.room_at(p).is_none()
        };
        let mut seen = BTreeSet::from([from]);
        let mut edge = vec![from];
        for _ in 0..reach {
            let next: Vec<Pos> = (edge.iter())
                .flat_map(|&p| Dir::ALL.iter().map(move |&d| p.step(d)))
                .filter(|&p| open(p) && seen.insert(p))
                .collect();
            edge = next;
        }
        seen.into_iter().collect()
    }

    /// The rite is done on ground: `curse` is laid, and the first curse on the level is a deed.
    pub(super) fn defile_ground(&mut self, curse: Curse) {
        let Some(ground) = self.content.prayer().map(|r| r.rite.ground) else {
            return;
        };
        let level = self.state.current_mut();
        let line = match curse {
            Curse::Room(cells) => {
                let mut room = SpecialRoom::blob(ground, cells);
                // Made around the player: they are inside it, and know it.
                (room.entered, room.glimpsed) = (true, true);
                level.rooms.push(room);
                msg::classes::GROUND_DEFILED
            }
            Curse::Level => {
                level.pervading = Some(ground);
                msg::classes::LEVEL_DEFILED
            }
        };
        let first = !std::mem::replace(&mut level.desecrated, true);
        self.say(line);
        if first {
            self.player_did(Deed::Desecrated);
        }
    }
}
