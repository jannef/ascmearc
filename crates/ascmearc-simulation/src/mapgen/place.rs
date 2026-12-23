//! The one placement step for blocking things: every generator stands a thing that is
//! not walked through (a special room's dressing or feature, a chest, a statue) through
//! [`blocking`], so no placement cuts a way the level needs.
//!
//! A placement **cuts a way** when, with its cell blocked, something reached from the level's `<`
//! is no longer reached: a staircase, a key, a creature, or any walkable cell. Ways are the
//! level's [`super::connect::Ways`], 4-connected, as `connect::validate` counts them; on a level with a
//! lock or a secret door, the cells reached without a key or a search must stay reached too. The
//! `<` itself, a staircase, a hidden way, a creature's cell or a cell of its patrol, a cell where
//! something lies, and the four cells beside a seal-stone are never taken.
//!
//! On the valid level ([`Level`]) a placement also cuts a way when it lengthens the floor's walks
//! so that a key lying on it comes nearer a door it opens than a third of the floor's longest walk,
//! where it lay that far before (`rooms::key_far`, the rule `rooms::keep_key_far` placed it by;
//! A chest across the diagonal the longest walk took).
//!
//! The check is cheap where it can be: a cell whose walkable neighbours are joined round it (by
//! the eight cells about it) cuts nothing, and only a cell that could cut is flooded, once with it
//! and once without.
//!
//! A placement that would cut a way is **nudged** to the nearest cell (by walking distance from
//! where it was drawn, ties in row order) of the thing's allowed area that cuts none, or dropped
//! when there is none. Nudging draws nothing, so a floor whose placements cut nothing is exactly
//! what it was without the step. `connect::validate` (and `local::reach::validate` outdoors)
//! stays the final check. Hand-authored content (vault interiors, hand-made levels) is exempt.

use super::Canvas;
use super::connect::{distances, flood};
use crate::content::{Content, LevelTemplate, RoomEffectDef};
use crate::door::Key;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;

/// A level being generated, as the placement step sees it.
pub(super) trait Placing {
    /// Width and height.
    fn size(&self) -> (i32, i32);
    /// The `<`, where the ways are counted from (none: nothing to keep yet).
    fn arrival(&self) -> Option<Pos>;
    /// A way ([`super::connect::Ways::passable`] on a level).
    fn passable(&self, p: Pos) -> bool;
    /// Whether the level has a lock or a secret door, so [`Placing::unlocked`] is narrower than
    /// [`Placing::passable`].
    fn has_locks(&self) -> bool;
    /// A way taken without a key or a search: no lock and no secret door.
    fn unlocked(&self, p: Pos) -> bool;
    /// A cell a blocking thing never takes: a staircase, a hidden way, a creature or its patrol,
    /// something lying.
    fn kept(&self, p: Pos) -> bool;
    /// Whether blocking `p` would leave a key lying on the floor nearer a door it opens than a
    /// third of the floor's longest walk, where it lay that far before (module docs).
    fn brings_key_near(&self, _p: Pos) -> bool {
        false
    }
}

/// Where a blocking thing drawn for `at` stands (module docs): `at` when it cuts no way, else the
/// nearest cell `allowed` lets it take that cuts none, else nowhere (`None`: drop it).
pub(super) fn blocking(map: &impl Placing, at: Pos, allowed: impl Fn(Pos) -> bool) -> Option<Pos> {
    if !cuts(map, at) {
        return Some(at);
    }
    let (w, h) = map.size();
    let dist = distances(w, h, at, |q| map.passable(q));
    let mut near: Vec<(u32, Pos)> = (dist.iter())
        .filter(|&(q, d)| *d != u32::MAX && q != at && allowed(q))
        .map(|(q, d)| (*d, q))
        .collect();
    near.sort_by_key(|&(d, q)| (d, q.y, q.x));
    near.into_iter().map(|(_, q)| q).find(|&q| !cuts(map, q))
}

/// Whether a blocking thing on `p` would cut a way (module docs).
pub(super) fn cuts(map: &impl Placing, p: Pos) -> bool {
    let Some(from) = map.arrival() else {
        return false;
    };
    if p == from || map.kept(p) {
        return true;
    }
    if !map.passable(p) {
        return false;
    }
    if map.brings_key_near(p) {
        return true;
    }
    let passable = |q: Pos| map.passable(q);
    let unlocked = |q: Pos| map.unlocked(q);
    let cut = |way: &dyn Fn(Pos) -> bool| !joined_round(p, way) && cut_off(map, from, p, way);
    cut(&passable) || (map.has_locks() && cut(&unlocked))
}

/// The eight cells about a cell, in turn round it: each 4-connected to the next.
const RING: [Dir; 8] = [
    Dir::N,
    Dir::NE,
    Dir::E,
    Dir::SE,
    Dir::S,
    Dir::SW,
    Dir::W,
    Dir::NW,
];

/// Whether the ways beside `p` (its four neighbours where `way` holds) are joined to each other
/// round it, through the eight cells about it, so blocking `p` cuts nothing between them.
fn joined_round(p: Pos, way: &dyn Fn(Pos) -> bool) -> bool {
    let open = RING.map(|d| way(p.step(d)));
    // The cardinals are the even places of the ring.
    if (0..8).step_by(2).filter(|&i| open[i]).count() < 2 {
        return true;
    }
    let Some(start) = (0..8).find(|&i| !open[i]) else {
        return true;
    };
    // Runs of open cells round the ring, counting those that hold a cardinal.
    let (mut runs, mut cardinal) = (0, false);
    for k in 1..=8 {
        let i = (start + k) % 8;
        if open[i] {
            cardinal |= i % 2 == 0;
        } else if cardinal {
            runs += 1;
            cardinal = false;
        }
    }
    runs <= 1
}

/// Whether blocking `p` leaves a cell reached from `from` through `way` no longer reached.
fn cut_off(map: &impl Placing, from: Pos, p: Pos, way: &dyn Fn(Pos) -> bool) -> bool {
    let (w, h) = map.size();
    let before = flood(w, h, from, way);
    let after = flood(w, h, from, |q| q != p && way(q));
    before.iter().any(|(q, &b)| b && q != p && !after[q])
}

/// A cell beside a seal-stone (one of its four), where the player stands to strike it.
fn beside_stone(seals: &crate::content::Seals, p: Pos) -> bool {
    super::CARDINALS
        .iter()
        .any(|d| seals.stones.contains_key(&p.step(*d)))
}

/// The cells creatures stand on and walk.
fn walked(creatures: &[crate::content::CreatureSpawn], p: Pos) -> bool {
    creatures.iter().any(|c| {
        let mut at = c.pos;
        at == p
            || c.route.iter().any(|d| {
                at = at.step(*d);
                at == p
            })
    })
}

impl Placing for Canvas<'_> {
    fn size(&self) -> (i32, i32) {
        (self.width(), self.height())
    }

    fn arrival(&self) -> Option<Pos> {
        self.up
    }

    fn passable(&self, p: Pos) -> bool {
        self.ways().passable(p)
    }

    fn has_locks(&self) -> bool {
        self.ways().has_locks()
    }

    fn unlocked(&self, p: Pos) -> bool {
        self.ways().unlocked(p)
    }

    fn kept(&self, p: Pos) -> bool {
        self.down == Some(p)
            || self.lair.is_some_and(|(at, _)| at == p)
            || self.objects.contains_key(&p)
            || walked(&self.creatures, p)
            || beside_stone(&self.seals, p)
    }
}

/// A valid level, before its later steps lay their things on it, with its vaults' cells.
pub(super) struct Level<'a> {
    pub level: &'a LevelTemplate,
    pub content: &'a Content,
    pub stamped: &'a Grid<bool>,
}

impl Level<'_> {
    /// Each key lying on the level that opens a lock of its own id, with where it lies and the
    /// doors it opens.
    fn keys(&self) -> Vec<(Pos, Vec<Pos>)> {
        let mut keys = Vec::new();
        for (&at, pile) in &self.level.objects {
            for stack in pile {
                let Some(key @ Key::Lock(_)) = &self.content.object(stack.object).key else {
                    continue;
                };
                let doors: Vec<Pos> = (self.level.locks.iter())
                    .filter(|(_, lock)| key.opens(lock))
                    .map(|(&door, _)| door)
                    .collect();
                if !doors.is_empty() {
                    keys.push((at, doors));
                }
            }
        }
        keys
    }

    /// What the key's walks are measured over, as `rooms::keep_key_far` measured them: walkable
    /// or a door that opens; a secret door hidden since was a door then and counts, a vault's
    /// (on a stamped cell) had its wall's look already and does not.
    fn key_way(&self, p: Pos) -> bool {
        let open = (self.level.terrain.get(p)).is_some_and(|t| self.content.terrain(*t).is_way());
        open || (self.level.secrets.contains_key(&p)
            && !self.stamped.get(p).copied().unwrap_or(false))
    }
}

impl Placing for Level<'_> {
    fn size(&self) -> (i32, i32) {
        (self.level.terrain.width(), self.level.terrain.height())
    }

    fn arrival(&self) -> Option<Pos> {
        self.level.player_start
    }

    fn passable(&self, p: Pos) -> bool {
        self.level.ways(self.content).passable(p)
    }

    fn has_locks(&self) -> bool {
        self.level.ways(self.content).has_locks()
    }

    fn unlocked(&self, p: Pos) -> bool {
        self.level.ways(self.content).unlocked(p)
    }

    fn kept(&self, p: Pos) -> bool {
        self.level.stairs.iter().any(|s| s.pos == p)
            || self.level.hidden.contains_key(&p)
            || self.level.objects.contains_key(&p)
            || walked(&self.level.creatures, p)
            || beside_stone(&self.level.seals, p)
    }

    fn brings_key_near(&self, p: Pos) -> bool {
        let Some(up) = self.arrival() else {
            return false;
        };
        let size = self.size();
        let way = |q: Pos| self.key_way(q);
        let blocked = |q: Pos| q != p && self.key_way(q);
        (self.keys().iter()).any(|(at, doors)| {
            super::rooms::key_far(size, up, (*at, doors), way)
                && !super::rooms::key_far(size, up, (*at, doors), blocked)
        })
    }
}

/// What a generator lays on a cell, by what it may share the cell with
/// ([`LevelTemplate::free_for`]).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Thing {
    /// A creature's start: it may stand on a pile.
    Creature,
    /// A pile, a trap, a chest, a hidden way: alone on its cell.
    Laid,
}

impl LevelTemplate {
    /// Whether `p` lies in a special room whose effect `is` so.
    pub(super) fn in_room(
        &self,
        content: &Content,
        p: Pos,
        is: impl Fn(&RoomEffectDef) -> bool,
    ) -> bool {
        (self.rooms.iter()).any(|r| r.contains(p) && is(content.room_effect(r.effect)))
    }

    /// Whether `thing` may go on `p`: the level's floor (no wall, door, stairs, or chest), where
    /// no light hangs, no trap lies, no shop is kept, and no creature starts or pile lies but
    /// one it may share ([`Thing`]). Every placer on the template asks it; what it keeps clear
    /// of besides (a patrol, the stairs, a room, the way: [`blocking`]) is its own.
    pub(super) fn free_for(&self, thing: Thing, p: Pos) -> bool {
        self.floor.is_some_and(|f| self.terrain.get(p) == Some(&f))
            && !self.lights.contains_key(&p)
            && !self.traps.contains_key(&p)
            && !self.shops.iter().any(|s| s.contains(p))
            && (thing == Thing::Creature || !self.objects.contains_key(&p))
            && !self.creatures.iter().any(|c| c.pos == p)
    }
}
