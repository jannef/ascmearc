//! Connectivity: what the player reaches ([`Ways`]), and the validation every generated level must
//! pass. The searches themselves are `ascmearc_floors::search`.

use super::Canvas;
use crate::content::{
    Content, CreatureSpawn, LevelTemplate, Seals, Secret, TerrainId, breach_fault, validate_route,
};
use crate::door::Lock;
use crate::geom::Pos;
use crate::grid::Grid;
use ascmearc_floors::search::{flood, reach};
use std::collections::BTreeMap;

/// A level's ways, the one definition every check and placement asks of what the player reaches:
/// walkable ground, every closed door (a locked one too), a secret door, and a seal gate (the order
/// gates open in is `seals.rs`'s). Two reaches, as a generator is held stricter than the player's
/// 8-way walk ([`Ways::reached`], 4-connected) while a hand-made level's drawn diagonal causeways
/// are walked as drawn ([`Ways::walked`], 8-connected).
#[derive(Clone, Copy)]
pub(crate) struct Ways<'a> {
    content: &'a Content,
    terrain: &'a Grid<TerrainId>,
    secrets: &'a BTreeMap<Pos, Secret>,
    seals: &'a Seals,
    locks: &'a BTreeMap<Pos, Lock>,
}

impl Ways<'_> {
    pub(crate) fn passable(&self, p: Pos) -> bool {
        self.secrets.contains_key(&p)
            || self.seals.gates.contains_key(&p)
            || (self.terrain.get(p)).is_some_and(|t| self.content.terrain(*t).is_way())
    }

    /// A way taken without a key or a search: no lock and no secret door.
    pub(crate) fn unlocked(&self, p: Pos) -> bool {
        self.passable(p) && !self.locks.contains_key(&p) && !self.secrets.contains_key(&p)
    }

    /// Whether the level has a lock or a secret door, so [`Ways::unlocked`] is narrower than
    /// [`Ways::passable`].
    pub(crate) fn has_locks(&self) -> bool {
        !self.locks.is_empty() || !self.secrets.is_empty()
    }

    /// The cells reached from `from`, 4-connected ([`flood`]), as a generator must reach them.
    pub(crate) fn reached(&self, from: Pos) -> Grid<bool> {
        let (w, h) = (self.terrain.width(), self.terrain.height());
        flood(w, h, [from], |p| self.passable(p))
    }

    /// The cells walked to from `from`, 8-connected ([`reach`]): a hand-made level's diagonal
    /// causeway is a way.
    pub(crate) fn walked(&self, from: Pos) -> Grid<bool> {
        let (w, h) = (self.terrain.width(), self.terrain.height());
        reach(w, h, [from], |p| self.passable(p))
    }
}

impl LevelTemplate {
    pub(crate) fn ways<'a>(&'a self, content: &'a Content) -> Ways<'a> {
        let (terrain, secrets, seals, locks) =
            (&self.terrain, &self.secrets, &self.seals, &self.locks);
        Ways {
            content,
            terrain,
            secrets,
            seals,
            locks,
        }
    }
}

impl Canvas<'_> {
    pub(crate) fn ways(&self) -> Ways<'_> {
        let (terrain, secrets, seals, locks) =
            (&self.terrain, &self.secrets, &self.seals, &self.locks);
        Ways {
            content: self.content,
            terrain,
            secrets,
            seals,
            locks,
        }
    }
}

/// Why a generated level is not acceptable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Invalid {
    NoUpStairs,
    Unreachable(Pos),
    /// Reached only through a locked door or a secret one.
    LockedAway(Pos),
    /// A lock on something other than a closed door.
    BadLock(Pos),
    /// No key to the lock here within reach (without unlocking or finding a door).
    NoKey(Pos),
    BadPatrol(String),
    Dark,
    /// A sealed room (`sealed = "dig"`) with no breach, at its corner.
    NoBreach(Pos),
    /// A sealed room's breach that does not open it ([`breach_fault`]).
    BadBreach(Pos),
    /// Seal gates and stones that do not open in order or leave a cell no way out
    /// (`seals.rs`).
    Seal(super::seals::Fault),
}

/// Whether `spawn` is a mimic standing in for a sealed room's chest, or one of a hidden cave's dead
/// (its effect's `dwellers`, placed by `hidden_cave.rs`): found with the room, never needed.
pub(super) fn found_with_its_room(
    level: &LevelTemplate,
    content: &Content,
    spawn: &CreatureSpawn,
) -> bool {
    level.in_room(content, spawn.pos, |e| {
        e.sealed.is_some() && (content.is_mimic(spawn.creature) || e.dwellers.is_some())
    })
}

/// Checks a generated level: it has a staircase at its player start (the arrival point: an up
/// staircase, or a climbing castle's way back down, `>`), or a way from there off its edge (such a
/// castle's gate), and
/// every stair and every cell of its [`Ways`] is reachable from it; locks lie only on
/// closed doors and shut chests, and the stairs and a key to every door's lock (lying, or carried by a creature) are
/// reachable without unlocking any door or finding any secret door, so no level needs a key it does
/// not give or a door the player may never find; every patrol stays on walkable terrain and loops;
/// and at least one cell emits light. The one exception to reaching every cell: a sealed room (a
/// greater treasure room, `sealed = "dig"`), whose cells are reached by breaking its breach,
/// provided the breach opens it ([`breach_fault`]); nothing the level needs (stairs, a key, a
/// creature) is ever inside one; a mimic in a chest's place may be, and a hidden cave's dead. On
/// a level with seals, `seals::validate` checks that they open in order and that every cell has
/// a way out.
pub(super) fn validate(level: &LevelTemplate, content: &Content) -> Result<(), Invalid> {
    let terrain = &level.terrain;
    let up = level.player_start.ok_or(Invalid::NoUpStairs)?;
    let ways = level.ways(content);
    let reached = ways.reached(up);
    let (east, south) = (terrain.width() - 1, terrain.height() - 1);
    let edge = |p: Pos| p.x == 0 || p.y == 0 || p.x == east || p.y == south;
    let gate = || reached.iter().any(|(p, r)| *r && edge(p));
    let stairs = level.stairs.iter().any(|s| s.pos == up) || level.hidden.contains_key(&up);
    if !stairs && !gate() {
        return Err(Invalid::NoUpStairs);
    }
    let mut sealed = Vec::new();
    for room in &level.rooms {
        if content.room_effect(room.effect).sealed.is_none() {
            continue;
        }
        let breach = room.breach.ok_or(Invalid::NoBreach(room.min))?;
        let reach = |p: Pos| reached.get(p) == Some(&true);
        if breach_fault(terrain, content, room, breach, reach).is_some() {
            return Err(Invalid::BadBreach(breach));
        }
        sealed.push(room);
    }
    let walled = |p: Pos| sealed.iter().any(|r| r.contains(p));
    if let Some((p, _)) =
        (terrain.iter()).find(|(p, _)| ways.passable(*p) && !reached[*p] && !walled(*p))
    {
        return Err(Invalid::Unreachable(p));
    }
    // A lair's hidden way down is as good as stairs (`world/levels/layer_boss.rs`).
    let outs = (level.stairs.iter().map(|s| s.pos)).chain(level.hidden.keys().copied());
    if let Some(p) = outs.clone().find(|p| !reached[*p]) {
        return Err(Invalid::Unreachable(p));
    }
    if ways.has_locks() {
        let chest = |p: Pos| (terrain.get(p)).is_some_and(|t| content.terrain(*t).is_shut_chest());
        let closed = |p: Pos| {
            terrain
                .get(p)
                .is_some_and(|t| content.terrain(*t).is_closed_door())
        };
        if let Some(p) = level.locks.keys().find(|p| !closed(**p) && !chest(**p)) {
            return Err(Invalid::BadLock(*p));
        }
        let open = flood(terrain.width(), terrain.height(), [up], |p| {
            ways.unlocked(p)
        });
        if let Some(p) = outs.clone().find(|p| !open[*p]) {
            return Err(Invalid::LockedAway(p));
        }
        let keyless = |lock: &Lock| !level.has_key_for(content, lock, |p| open[p]);
        // A generated chest's lock wants no key: Pick lock, Knock, or a kick open it, and a
        // chest is never in the way.
        let needs_key = |(p, lock): (&Pos, &Lock)| !chest(*p) && keyless(lock);
        if let Some((p, _)) = level.locks.iter().find(|&entry| needs_key(entry)) {
            return Err(Invalid::NoKey(*p));
        }
    }
    for spawn in &level.creatures {
        validate_route(level, content, spawn).map_err(Invalid::BadPatrol)?;
        if !reached[spawn.pos] && !found_with_its_room(level, content, spawn) {
            return Err(Invalid::Unreachable(spawn.pos));
        }
    }
    let emits = terrain
        .cells()
        .iter()
        .any(|t| content.terrain(*t).light.is_some());
    if level.lights.is_empty() && !emits {
        return Err(Invalid::Dark);
    }
    if !level.seals.is_empty() {
        super::seals::validate(level, content).map_err(Invalid::Seal)?;
    }
    Ok(())
}
