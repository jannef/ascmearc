//! Seals of the level: the planner that sets a
//! floor's seal gates and seal-stones on its room graph (`graph.rs`), and the validator that
//! checks the finished grid without trusting it. The rules of a gate and a stone are
//! `world/fixtures/seal.rs`.
//!
//! **The planner** runs inside the kind's `build` after the `>` (a floor of rooms asks for it
//! with the level's `seals = [fewest, most]`):
//!
//! 1. The **spine**: the fewest links from the arrival room to the room of the `>` (on a floor
//!    without one, its first vault's), links tried in index order.
//! 2. **Gates**: the spine links at a layout room's wall (a doorway or a door; never a vault's
//!    entrance) may take one. The spine's candidates are cut into as many runs as gates are
//!    drawn, and each run gives the candidate with the smallest **cut**: every link from the
//!    side of the arrival (the rooms reached from it without entering the spine beyond the link)
//!    to the rest, found by one walk of the graph in link order. Equal cuts are drawn among. The
//!    candidate gets the gate; the cut's other links are walled up (a loop that crosses the gate's
//!    line goes with them; a loop inside one region stays). A candidate whose region before it
//!    has no room for its stone is passed over. Where that leaves too few gates (the `>` is close
//!    by), the fewest asked stand on the last neighbouring candidates that leave every stone a
//!    room before its gate, in whatever region.
//! 3. **Regions**: the gates cut the floor into regions 0 (the arrival's) to *k*, in order along
//!    the spine; the `>` is in region *k*.
//! 4. **Stones**: the stone of gate *i* stands in region *i − 1* (with the kind's `backtrack`
//!    percent, or where that region has no room, in an earlier one, drawn), in the room of that
//!    region farthest to walk from the gate, a room off the spine before one on it (never the
//!    arrival's, the `>`'s, or a vault, never two stones in one), on a free spot of it drawn and
//!    stood through the placement step (`place.rs`), so it cuts no way. Gate *i* takes
//!    the *i*-th mark of scope `level` in `data/seals.toml`'s order, and its stone the same.
//!
//! The planner draws from the floor's map stream, after the `>`, so a failed attempt redraws it.
//! Nothing it cannot fit is forced: too few candidates or no room for a stone fails the attempt.
//!
//! **The validator** ([`validate`], called by `connect::validate` on a level with seals) reads
//! the grid, doors, locks, and secret doors as `connect::validate` does:
//!
//! 1. Flood from the `<`, eight ways as the player walks (a diagonal between two walls too),
//!    with every shut gate a wall; open each `level` gate whose stone the flood
//!    reaches (a walkable cell beside it); repeat until nothing opens. Every `level` gate must
//!    open, and every stair and creature be reached. The same must hold with locked and secret
//!    doors walls too, so no stone waits behind a lock or a door to be found.
//! 2. When a gate opens, the cell on its inner side was not yet in the flood: its inner side is
//!    true, and the open-from-inside rule never lets a gate be skipped from the front.
//! 3. With every gate passable from its inner side only, every walkable cell reaches the `<`: the
//!    way out, from anywhere.
//! 4. A `run` gate (a vault's or a hand-made level's, `content/seal_run.rs`) never opens in check
//!    1: what lies behind it is an extra, its cells exempt from being reached (`connect::validate`
//!    reaches them through the gate), but no stair, creature, `level` stone, or key to a door's
//!    lock may be among them, and its inner side is the side the flood did not reach.

use super::Canvas;
use super::graph::{Opening, Plan, Role};
use crate::content::{Content, LevelTemplate, SealGate, SealScope, SealStone, StairsDir};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;
use ascmearc_floors::search::{reach, walks};
use std::collections::BTreeSet;

/// What a floor asks of the planner: how many gates, fewest and most, and the percent of stones
/// drawn into an earlier region than their gate's.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ask {
    pub count: [u8; 2],
    pub backtrack: u32,
}

/// Plans the seals of the floor on `canvas` from its room `graph` (module docs): sets the gates
/// and stones on the canvas and the regions on the graph, and walls up the cut links. Returns
/// the cells walled up, which are no door of their rooms any longer; `None` when the floor
/// cannot take what is asked.
pub(super) fn plan(
    canvas: &mut Canvas,
    rng: &mut Rng,
    graph: &mut Plan,
    ask: Ask,
) -> Option<Vec<Pos>> {
    let rules = canvas.content.seals();
    let (gate, stone) = (rules.gate, rules.stone);
    let marks: Vec<String> = (rules.marks.iter())
        .filter(|m| m.scope == SealScope::Level)
        .map(|m| m.id.clone())
        .collect();
    let arrival = graph.find(Role::Arrival)?;
    let goal = (graph.find(Role::Down)).or_else(|| graph.find(Role::Vault))?;
    let spine_links = graph.path(arrival, goal, |_| true)?;
    let mut spine = vec![arrival];
    for &l in &spine_links {
        let next = graph.links[l].other(*spine.last()?);
        spine.push(next);
    }
    let candidates: Vec<usize> = (0..spine_links.len())
        .filter(|&i| {
            let link = &graph.links[spine_links[i]];
            graph.rooms[link.room].role != Role::Vault
                && matches!(link.opening, Opening::Gap | Opening::Door)
        })
        .collect();
    let [fewest, most] = ask.count.map(usize::from);
    let drawn = rng.range(fewest as i32, most as i32) as usize;
    let k = drawn.min(candidates.len()).min(marks.len());
    if k == 0 || k < fewest {
        return None;
    }
    let on_spine = |n: usize| spine.contains(&n);
    let mut walled = vec![false; graph.links.len()];
    let mut gates: Vec<usize> = Vec::new();
    for run in 0..k {
        let n = candidates.len();
        let mut order: Vec<(usize, usize)> = candidates[run * n / k..(run + 1) * n / k]
            .iter()
            .map(|&i| (cut(graph, &walled, &spine, i).len(), i))
            .collect();
        rng.shuffle(&mut order);
        order.sort_by_key(|&(size, _)| size);
        for (_, i) in order {
            let mut trial = walled.clone();
            for l in cut(graph, &walled, &spine, i) {
                trial[l] = l != spine_links[i];
            }
            let mut tried: Vec<usize> = gates.iter().map(|&g| spine_links[g]).collect();
            tried.push(spine_links[i]);
            let Some(regions) = regions(graph, &trial, &tried, arrival) else {
                continue;
            };
            let region = (tried.len() - 1) as u8;
            if stone_rooms(graph, &regions, region, (&on_spine, &[])).is_empty() {
                continue;
            }
            walled = trial;
            gates.push(i);
            break;
        }
    }
    if gates.len() < fewest.max(1) {
        (gates, walled) = (candidates.windows(fewest).rev())
            .find_map(|run| Some((run.to_vec(), last_gates(graph, &spine, &spine_links, run)?)))?;
    }
    let gate_links: Vec<usize> = gates.iter().map(|&i| spine_links[i]).collect();
    let regions = regions(graph, &walled, &gate_links, arrival)?;
    for (room, region) in graph.rooms.iter_mut().zip(&regions) {
        room.region = *region;
    }
    // The gates: each link's side past it from the arrival is its inner side.
    let mut shut = Vec::new();
    for (n, &l) in gate_links.iter().enumerate() {
        let link = &mut graph.links[l];
        let inner = match regions[link.room] == Some(n as u8 + 1) {
            true => link.out.opposite(),
            false => link.out,
        };
        link.opening = Opening::Seal;
        let (at, mark) = (link.at, marks[n].clone());
        canvas.set(at, gate);
        canvas.seals.gates.insert(at, SealGate { mark, inner });
        shut.push(at);
    }
    let mut cells = Vec::new();
    for l in (0..walled.len()).filter(|&l| walled[l]) {
        let at = graph.links[l].at;
        canvas.set(at, canvas.pal.wall);
        cells.push(at);
    }
    let mut kept = walled.iter().map(|w| !w);
    graph.links.retain(|_| kept.next().unwrap_or(true));
    // The stones, gate by gate.
    let mut taken: Vec<usize> = Vec::new();
    for (n, &at) in shut.iter().enumerate() {
        let open = |r: u8| !stone_rooms(graph, &regions, r, (&on_spine, &taken)).is_empty();
        let mut region = n as u8;
        if n > 0 && (!open(region) || rng.chance(ask.backtrack)) {
            let earlier: Vec<u8> = (0..n as u8).filter(|r| open(*r)).collect();
            if let Some(&r) = rng.pick(&earlier) {
                region = r;
            }
        }
        let (w, h) = (canvas.width(), canvas.height());
        let ways = canvas.ways();
        let walk = walks(w, h, [at], |p| ways.passable(p));
        let farthest = |m: usize| {
            (free_spots(canvas, graph, m).iter())
                .map(|p| walk[*p])
                .filter(|d| *d != u32::MAX)
                .max()
                .unwrap_or(0)
        };
        let rooms = stone_rooms(graph, &regions, region, (&on_spine, &taken));
        let room = (rooms.iter().copied()).max_by_key(|&m| (farthest(m), std::cmp::Reverse(m)))?;
        let spots = free_spots(canvas, graph, room);
        let &drawn = rng.pick(&spots)?;
        let stand = super::place::blocking(&*canvas, drawn, |q| spots.contains(&q))?;
        canvas.set(stand, stone);
        let mark = marks[n].clone();
        let struck = false;
        canvas
            .seals
            .stones
            .insert(stand, SealStone { mark, struck });
        taken.push(room);
    }
    Some(cells)
}

/// The links walled up for gates on `run` of the spine, if each gate then has a room for its stone
/// before it: as many rooms as gates up to there, so every stone finds one, whichever the others
/// take.
fn last_gates(
    graph: &Plan,
    spine: &[usize],
    spine_links: &[usize],
    run: &[usize],
) -> Option<Vec<bool>> {
    let mut walled = vec![false; graph.links.len()];
    for &i in run {
        for l in cut(graph, &walled, spine, i) {
            walled[l] = l != spine_links[i];
        }
    }
    let gates: Vec<usize> = run.iter().map(|&i| spine_links[i]).collect();
    let regions = regions(graph, &walled, &gates, spine[0])?;
    let rooms = |r: usize| stone_rooms(graph, &regions, r as u8, (&|_| false, &[])).len();
    let enough = (0..run.len()).all(|n| (0..=n).map(rooms).sum::<usize>() > n);
    enough.then_some(walled)
}

/// The free cells of room `m` a stone may stand on: free floor, not just inside a door.
fn free_spots(canvas: &Canvas, graph: &Plan, m: usize) -> Vec<Pos> {
    let fronts: Vec<Pos> = (graph.links.iter())
        .filter(|l| l.room == m)
        .map(|l| l.at.step(l.out.opposite()))
        .collect();
    (graph.rooms[m].cells.iter().copied())
        .filter(|p| canvas.is_free_floor(*p) && !fronts.contains(p))
        .collect()
}

/// The cut of spine link `i` on the graph as `walled` leaves it: the links from the rooms
/// reached from the arrival (never entering the spine past the link) to the rest, in link
/// order. The spine link itself is among them.
fn cut(graph: &Plan, walled: &[bool], spine: &[usize], i: usize) -> Vec<usize> {
    let beyond: BTreeSet<usize> = spine[i + 1..].iter().copied().collect();
    let near = graph.reach(spine[0], |l| !walled[l], |m| beyond.contains(&m));
    (0..graph.links.len())
        .filter(|&l| !walled[l])
        .filter(|&l| {
            let link = &graph.links[l];
            near[link.room] != near[link.corridor]
        })
        .collect()
}

/// Each room's region with `gates` (links, in order along the spine) shut and `walled` links
/// gone: 0 for those reached from the arrival, *r* for those first reached past gate *r*.
/// `None` when a gate does not divide (both its sides were reached before it).
fn regions(
    graph: &Plan,
    walled: &[bool],
    gates: &[usize],
    arrival: usize,
) -> Option<Vec<Option<u8>>> {
    let pass = |l: usize| !walled[l] && !gates.contains(&l);
    let mut region: Vec<Option<u8>> = vec![None; graph.rooms.len()];
    let mut from = arrival;
    for r in 0..=gates.len() {
        if r > 0 {
            let link = &graph.links[gates[r - 1]];
            from = match (region[link.room], region[link.corridor]) {
                (None, Some(_)) => link.room,
                (Some(_), None) => link.corridor,
                _ => return None,
            };
        }
        let seen = graph.reach(from, pass, |m| region[m].is_some());
        for (m, s) in seen.iter().enumerate() {
            if *s && region[m].is_none() {
                region[m] = Some(r as u8);
            }
        }
    }
    Some(region)
}

/// The rooms of `region` a stone may stand in, those off the spine first if there are any:
/// layout rooms that are neither the arrival's nor the `>`'s, and hold no stone yet (`taken`).
fn stone_rooms(
    graph: &Plan,
    regions: &[Option<u8>],
    region: u8,
    (on_spine, taken): (&impl Fn(usize) -> bool, &[usize]),
) -> Vec<usize> {
    let rooms: Vec<usize> = (0..graph.rooms.len())
        .filter(|&n| graph.rooms[n].role == Role::Room && regions[n] == Some(region))
        .filter(|n| !taken.contains(n))
        .collect();
    let off: Vec<usize> = rooms.iter().copied().filter(|n| !on_spine(*n)).collect();
    if off.is_empty() { rooms } else { off }
}

/// Why a level's seals are not sound (module docs, the validator's checks).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    /// A gate or stone of a mark `data/seals.toml` does not have.
    Unknown(Pos),
    /// A `level` gate that never opens (check 1).
    Shut(Pos),
    /// A stair, a creature, or a `level` stone not reached by opening the gates in order
    /// (checks 1 and 4).
    Behind(Pos),
    /// A gate whose inner side was reached before it opened (check 2), or a `run` gate's
    /// reached at all (check 4).
    Skipped(Pos),
    /// A door's lock whose key lies behind a `run` gate (check 4), at the lock.
    NoKey(Pos),
    /// A walkable cell with no way out to the `<` (check 3), in no sealed room.
    NoWayOut(Pos),
}

/// Checks the seals of a finished level (module docs: checks 1 to 4).
pub(super) fn validate(level: &LevelTemplate, content: &Content) -> Result<(), Fault> {
    let terrain = &level.terrain;
    let rules = content.seals();
    let scope = |mark: &str| rules.mark(mark).map(|m| m.scope);
    let marked = (level.seals.gates.iter().map(|(p, g)| (p, &g.mark)))
        .chain(level.seals.stones.iter().map(|(p, s)| (p, &s.mark)));
    for (p, mark) in marked {
        if scope(mark).is_none() {
            return Err(Fault::Unknown(*p));
        }
    }
    let Some(up) = (level.stairs.iter())
        .find(|s| s.dir == StairsDir::Up)
        .map(|s| s.pos)
    else {
        return Ok(());
    };
    let shut_gate = |p: Pos| terrain.get(p) == Some(&rules.gate);
    // A shut gate is a wall to these, until a flood opens it.
    let passable = |p: Pos| level.ways(content).passable(p);
    let unlocked = |p: Pos| level.ways(content).unlocked(p);
    let ways: Vec<Pos> = (level.stairs.iter().map(|s| s.pos))
        .chain(level.hidden.keys().copied())
        .collect();
    for (strict, way) in [
        (false, &passable as &dyn Fn(Pos) -> bool),
        (true, &unlocked),
    ] {
        let reached = open_in_order(level, (up, way, &shut_gate), &|m| {
            scope(m) == Some(SealScope::Level)
        })?;
        let shut = (level.seals.gates.iter())
            .filter(|(p, g)| scope(&g.mark) == Some(SealScope::Level) && !reached.opened(**p));
        if let Some((p, _)) = shut.into_iter().next() {
            return Err(Fault::Shut(*p));
        }
        let creatures = (level.creatures.iter())
            .filter(|c| !super::connect::found_with_its_room(level, content, c))
            .map(|c| c.pos);
        let needed: Vec<Pos> = match strict {
            true => ways.clone(),
            false => ways.iter().copied().chain(creatures).collect(),
        };
        if let Some(p) = needed.into_iter().find(|p| !reached.cells[*p]) {
            return Err(Fault::Behind(p));
        }
        let unstruck = (level.seals.stones.iter())
            .filter(|(_, s)| scope(&s.mark) == Some(SealScope::Level))
            .find(|(p, _)| !beside(&reached.cells, **p));
        if let Some((p, _)) = unstruck {
            return Err(Fault::Behind(*p));
        }
        // A `run` gate stays shut: its inner side is the side not reached.
        let run = (level.seals.gates.iter())
            .filter(|(_, g)| scope(&g.mark) == Some(SealScope::Run))
            .find(|(p, g)| reached.cells.get(p.step(g.inner)) == Some(&true));
        if let Some((p, _)) = run {
            return Err(Fault::Skipped(*p));
        }
        // A key to every door's lock, reached without a key or a search (`connect::validate`'s
        // rule), with every `run` gate shut.
        if strict {
            let chest =
                |p: Pos| (terrain.get(p)).is_some_and(|t| content.terrain(*t).is_shut_chest());
            let keyless = (level.locks.iter()).find(|(p, lock)| {
                !chest(**p) && !level.has_key_for(content, lock, |q| reached.cells[q])
            });
            if let Some((p, _)) = keyless {
                return Err(Fault::NoKey(*p));
            }
        }
    }
    let out = way_out(level, (up, &passable, &shut_gate));
    // A sealed room waits in the rock to be dug to (`connect::validate` checks its breach).
    let sealed = |p: Pos| level.in_room(content, p, |e| e.sealed.is_some());
    match (terrain.iter()).find(|(p, _)| passable(*p) && !shut_gate(*p) && !out[*p] && !sealed(*p))
    {
        Some((p, _)) => Err(Fault::NoWayOut(p)),
        None => Ok(()),
    }
}

/// Which cells a flood passes.
type Way<'a> = &'a dyn Fn(Pos) -> bool;

/// What a flood that opens gates in order reached: its cells, and the gates it opened.
struct Opened {
    cells: Grid<bool>,
    gates: BTreeSet<Pos>,
}

impl Opened {
    fn opened(&self, p: Pos) -> bool {
        self.gates.contains(&p)
    }
}

/// Check 1's flood from `up` over `way`, eight ways as the player walks, a shut gate a wall until a stone of its mark is beside
/// a reached cell, if its mark `opens`; check 2 as each gate opens.
fn open_in_order(
    level: &LevelTemplate,
    (up, way, shut_gate): (Pos, Way, Way),
    opens: &dyn Fn(&str) -> bool,
) -> Result<Opened, Fault> {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let mut gates: BTreeSet<Pos> = BTreeSet::new();
    loop {
        let cells = reach(w, h, [up], |p| {
            gates.contains(&p) || (way(p) && !shut_gate(p))
        });
        let struck: BTreeSet<&str> = (level.seals.stones.iter())
            .filter(|(p, _)| beside(&cells, **p))
            .map(|(_, s)| s.mark.as_str())
            .collect();
        let now: Vec<(&Pos, &SealGate)> = (level.seals.gates.iter())
            .filter(|(p, g)| {
                shut_gate(**p)
                    && !gates.contains(p)
                    && opens(&g.mark)
                    && struck.contains(g.mark.as_str())
            })
            .collect();
        if now.is_empty() {
            return Ok(Opened { cells, gates });
        }
        for (p, g) in now {
            if cells.get(p.step(g.inner)) == Some(&true) {
                return Err(Fault::Skipped(*p));
            }
            gates.insert(*p);
        }
    }
}

/// Whether a cell beside `p` (any of the eight) is reached: a stone there can be struck.
fn beside(cells: &Grid<bool>, p: Pos) -> bool {
    Dir::ALL
        .iter()
        .any(|d| cells.get(p.step(*d)) == Some(&true))
}

/// Check 3: the cells from which the `<` is reached, every gate passable from its inner side
/// only (a walk backwards from the `<`, eight ways as the player walks: a gate is entered only
/// from across its line on its inner side, [`SealGate::from_inside`]).
fn way_out(level: &LevelTemplate, (up, passable, shut_gate): (Pos, Way, Way)) -> Grid<bool> {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let gate = |p: Pos| level.seals.gates.get(&p);
    let mut out = Grid::new(w, h, false);
    out[up] = true;
    let mut stack = vec![up];
    while let Some(u) = stack.pop() {
        for d in Dir::ALL {
            let v = u.step(d);
            if out.get(v) != Some(&false) || !passable(v) {
                continue;
            }
            // The step v -> u: into a gate only from its inner side.
            if gate(u).is_some_and(|g: &SealGate| !g.from_inside(u, v)) && shut_gate(u) {
                continue;
            }
            out[v] = true;
            stack.push(v);
        }
    }
    out
}

#[cfg(test)]
#[path = "seals_tests.rs"]
mod tests;
