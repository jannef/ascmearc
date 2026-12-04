//! The room graph (docs/design/level-generators.md §2.3): a floor as rooms and the links between
//! them, for the passes that reason about the way through it rather than its cells (the seal
//! planner, `seals.rs`).
//!
//! A **room** is its cells and a role: a room of the kind's layout (the arrival room, the room of
//! the `>`, a vault, any other), or a **corridor**, one 8-connected run of walkable ground outside
//! every room (corridors dug for different pairs of rooms that meet or cross are one). A **link**
//! joins a room to a corridor at a cell of the room's wall, and says what stands there: a gap (a
//! plain doorway), a door, a seal gate, or a secret door. On a rooms floor rooms never touch
//! (`gap` rock between them), so every way between two rooms runs room, link, corridor, link,
//! room, and a link's cell, walled up, cuts that way and no other.
//!
//! A castle (`castle/`) has no corridors: it makes its plan itself, every room joined to the next
//! through the wall they share, so a link's `corridor` is there the room beyond, and its wall
//! passage is its corridor. A room may carry the kind's own name for it (`label`: a castle
//! room's role), and [`Plan::depths`] counts the links from a room to every other.
//!
//! Rooms are numbered as the kind made them, corridors after them in row order of their first
//! cell, links in the rooms' order and each room's doors' order, so a walk of the graph is
//! deterministic.

use super::Canvas;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use std::collections::VecDeque;

/// What a room of the graph is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The room of the `<`.
    Arrival,
    /// The room of the `>`.
    Down,
    /// Any other room of the layout.
    Room,
    /// A stamped vault.
    Vault,
    /// Walkable ground outside every room: corridors.
    Corridor,
}

/// What stands on a link's cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    /// A plain doorway.
    Gap,
    /// A door, shut or open.
    Door,
    /// A seal gate (`seals.rs`).
    Seal,
    /// A secret door.
    Secret,
}

/// A room of the graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    /// Its walkable cells, in row order (a layout room's interior, a corridor's ground).
    pub cells: Vec<Pos>,
    pub role: Role,
    /// The region a seal plan put it in (0: the arrival's side of every gate); `None` without
    /// one.
    pub region: Option<u8>,
    /// The kind's own name for it, if it gives one (a castle room's role: `ascmearc-cli gen`).
    pub label: Option<String>,
    /// The links from the way in the kind counted it at, if it counts them (a castle's, for its
    /// roles: before its ruin and its loops).
    pub depth: Option<u32>,
}

/// A link: a room joined to a corridor at a cell of the room's wall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The room (a layout room or a vault).
    pub room: usize,
    /// The corridor.
    pub corridor: usize,
    /// The cell in the room's wall.
    pub at: Pos,
    /// The way from `at` out of the room, toward the corridor.
    pub out: Dir,
    pub opening: Opening,
}

impl Link {
    /// The other end of the link from `node`.
    pub fn other(&self, node: usize) -> usize {
        if node == self.room {
            self.corridor
        } else {
            self.room
        }
    }
}

/// A floor's room graph.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub rooms: Vec<Room>,
    pub links: Vec<Link>,
}

/// A layout room as the graph is made from it: its bounds (walls included), its doors with the
/// way out of each, and whether it is a vault.
pub(super) struct Bounds<'a> {
    pub min: Pos,
    pub max: Pos,
    pub doors: &'a [(Pos, Dir)],
    pub vault: bool,
}

impl Bounds<'_> {
    fn contains(&self, p: Pos) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
    }
}

impl Plan {
    /// The graph of `canvas` as laid out in `boxes` (the kind's rooms, in its order), with the
    /// stairs where the canvas has them.
    pub(super) fn of(canvas: &Canvas, boxes: &[Bounds]) -> Plan {
        let (w, h) = (canvas.width(), canvas.height());
        let inside = |p: Pos| boxes.iter().any(|b| b.contains(p));
        let ground = |p: Pos| canvas.is_passable(p) || canvas.secrets.contains_key(&p);
        let stairs = |cells: &[Pos], at: Option<Pos>| at.is_some_and(|s| cells.contains(&s));
        let mut rooms: Vec<Room> = (boxes.iter())
            .map(|b| {
                let doors: Vec<Pos> = b.doors.iter().map(|(p, _)| *p).collect();
                let cells: Vec<Pos> = (b.min.y..=b.max.y)
                    .flat_map(|y| (b.min.x..=b.max.x).map(move |x| Pos::new(x, y)))
                    .filter(|p| ground(*p) && !doors.contains(p))
                    .collect();
                let role = if b.vault {
                    Role::Vault
                } else if stairs(&cells, canvas.up) {
                    Role::Arrival
                } else if stairs(&cells, canvas.down) {
                    Role::Down
                } else {
                    Role::Room
                };
                Room {
                    cells,
                    role,
                    region: None,
                    label: None,
                    depth: None,
                }
            })
            .collect();
        // The corridors: 8-connected runs of ground outside every room, as the player walks.
        let mut corridor = Grid::new(w, h, usize::MAX);
        for p in canvas.cells() {
            if corridor[p] != usize::MAX || !ground(p) || inside(p) {
                continue;
            }
            let id = rooms.len();
            let mut cells = Vec::new();
            corridor[p] = id;
            let mut queue = VecDeque::from([p]);
            while let Some(q) = queue.pop_front() {
                cells.push(q);
                for d in Dir::ALL {
                    let r = q.step(d);
                    if corridor.get(r) == Some(&usize::MAX) && ground(r) && !inside(r) {
                        corridor[r] = id;
                        queue.push_back(r);
                    }
                }
            }
            cells.sort_by_key(|c| (c.y, c.x));
            rooms.push(Room {
                cells,
                role: Role::Corridor,
                region: None,
                label: None,
                depth: None,
            });
        }
        let mut links = Vec::new();
        for (i, b) in boxes.iter().enumerate() {
            for &(at, out) in b.doors {
                let mut ends: Vec<usize> = (Dir::ALL.iter())
                    .map(|d| at.step(*d))
                    .filter(|p| !b.contains(*p))
                    .filter_map(|p| corridor.get(p).copied().filter(|c| *c != usize::MAX))
                    .collect();
                ends.sort_unstable();
                ends.dedup();
                for c in ends {
                    links.push(Link {
                        room: i,
                        corridor: c,
                        at,
                        out,
                        opening: opening(canvas, at),
                    });
                }
            }
        }
        Plan { rooms, links }
    }

    /// The links of `node`, by index, in link order.
    pub fn links_of(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.links.len())
            .filter(move |&l| self.links[l].room == node || self.links[l].corridor == node)
    }

    /// The first room of `role`.
    pub fn find(&self, role: Role) -> Option<usize> {
        self.rooms.iter().position(|r| r.role == role)
    }

    /// The shortest way (fewest links) from `from` to `to` over links `usable` lets through, as
    /// the links in order; links are tried in index order, so it is deterministic. `None` if
    /// `to` is not reached.
    pub fn path(
        &self,
        from: usize,
        to: usize,
        usable: impl Fn(usize) -> bool,
    ) -> Option<Vec<usize>> {
        let mut via = vec![None; self.rooms.len()];
        let mut seen = vec![false; self.rooms.len()];
        seen[from] = true;
        let mut queue = VecDeque::from([from]);
        while let Some(n) = queue.pop_front() {
            if n == to {
                break;
            }
            for l in self.links_of(n).filter(|l| usable(*l)) {
                let m = self.links[l].other(n);
                if !seen[m] {
                    seen[m] = true;
                    via[m] = Some(l);
                    queue.push_back(m);
                }
            }
        }
        if !seen[to] {
            return None;
        }
        let mut way = Vec::new();
        let mut n = to;
        while let Some(l) = via[n] {
            way.push(l);
            n = self.links[l].other(n);
        }
        way.reverse();
        Some(way)
    }

    /// The fewest links from `from` to each room (`u32::MAX`: not reached), over every link.
    pub fn depths(&self, from: usize) -> Vec<u32> {
        let mut depth = vec![u32::MAX; self.rooms.len()];
        depth[from] = 0;
        let mut queue = VecDeque::from([from]);
        while let Some(n) = queue.pop_front() {
            for l in self.links_of(n) {
                let m = self.links[l].other(n);
                if depth[m] == u32::MAX {
                    depth[m] = depth[n] + 1;
                    queue.push_back(m);
                }
            }
        }
        depth
    }

    /// The rooms reached from `from` over links `usable` lets through, never entering a room
    /// `barred` holds.
    pub fn reach(
        &self,
        from: usize,
        usable: impl Fn(usize) -> bool,
        barred: impl Fn(usize) -> bool,
    ) -> Vec<bool> {
        let mut seen = vec![false; self.rooms.len()];
        seen[from] = true;
        let mut stack = vec![from];
        while let Some(n) = stack.pop() {
            for l in self.links_of(n).filter(|l| usable(*l)) {
                let m = self.links[l].other(n);
                if !seen[m] && !barred(m) {
                    seen[m] = true;
                    stack.push(m);
                }
            }
        }
        seen
    }
}

/// What stands on the cell `at` of a room's wall.
fn opening(canvas: &Canvas, at: Pos) -> Opening {
    if canvas.secrets.contains_key(&at) {
        return Opening::Secret;
    }
    if canvas.seals.gates.contains_key(&at) {
        return Opening::Seal;
    }
    let def = canvas.content.terrain(canvas.get(at));
    if def.is_closed_door() || def.is_open_door() {
        Opening::Door
    } else {
        Opening::Gap
    }
}

#[cfg(test)]
#[path = "graph_tests.rs"]
mod tests;
