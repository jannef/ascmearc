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
//!   already covers, and on the overworld.
//! - **In a town** (`Content::town_at`) it curses as anywhere, and the town turns on the player
//!   (`world/people/town_outrage.rs`, the design §6).
//!
//! Defiled ground is that effect like any other: the dead rise there (`world/fixtures/curse.rs`)
//! and Consecrate lifts it. The first curse on a level is the deed `desecrate`
//! (`LevelState::desecrated`, once a level). Nothing here draws at random.

use crate::content::{Content, LevelKind, SpecialRoom};
use crate::geom::{Dir, Pos};
use crate::msg;
use crate::world::{Deed, LevelState, World};
use std::collections::BTreeSet;

/// What Defile curses where the player stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Curse {
    /// These cells become a room of the effect (sorted).
    Room(Vec<Pos>),
    /// The effect covers the whole level.
    Level,
}

/// What Defile would curse on `level` for a player at `here` (module docs); `None` where it is
/// refused. Shared by the rite and its question (`rite.rs`).
pub(super) fn curse_at(level: &LevelState, content: &Content, here: Pos) -> Option<Curse> {
    let rules = content.prayer()?.rite;
    if level.kind == LevelKind::Overworld || level.pervading.is_some() {
        return None;
    }
    if let Some(room) = level.room_at(here) {
        return (content.room_effect(room.effect).unholy).then_some(Curse::Level);
    }
    Some(Curse::Room(cursed_reach(level, content, here, rules.reach)))
}

/// The walkable cells within `reach` steps of `from`, reached by steps through walkable cells
/// that are no door and in no special room; `from` among them.
fn cursed_reach(level: &LevelState, content: &Content, from: Pos, reach: u8) -> Vec<Pos> {
    let open = |p: Pos| {
        level.is_walkable(content, p) && !level.is_door(content, p) && level.room_at(p).is_none()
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

impl World {
    /// What Defile would curse where the player stands ([`curse_at`]).
    pub(super) fn cursable(&self) -> Option<Curse> {
        curse_at(self.state.current(), &self.content, self.player_pos())
    }

    /// The rite is done on ground: `curse` is laid, the first curse on the level is a deed, and a
    /// town's ground turns the town.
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
        self.outrage_town_here();
    }
}
