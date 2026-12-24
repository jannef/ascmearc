//! The castle (`docs/dev/mapgen.md` "The castle"):
//! a built place with an outside and an inside, a front and a back, laid from the outside in.
//! You move through rooms, never along corridors, and the rooms grow more private the more
//! doors lie between them and the way in.
//!
//! 1. **The site** (`site.rs`, the same on every floor): the curtain with its wall passage, the
//!    towers, the gatehouse, the plot, and which towers this floor's stairs stand in. The
//!    floor's named vaults are stamped in the plot first, side by side under the inner wall;
//!    the rows from them to the great spaces are masonry.
//! 2. **The great spaces** (everything from here draws from the floor's map stream): the range
//!    depths of the two long sides (five to eight cells; the plot's side at least as deep as
//!    its vaults), the great hall and the ward between them along the floor's length, the hall
//!    the larger share, in a drawn order.
//! 3. **The ranges**, cut by cross walls into rooms (`tower.rs`'s rule, one way only), cut at
//!    the vaults' sides first. Every walled-off piece of floor is a room of the plan.
//! 4. **The doors**: the passage runs through every tower by open doorways; each tower and the
//!    gatehouse open into the bailey behind them; the rooms of a range open into each other by
//!    doors in a line along the curtain, and each run of them has one to three doors onto its
//!    great space; the hall and the ward one or two between them; a few doors from the wall
//!    passage into the rooms behind it; every vault entrance cut through to the room beyond. A
//!    room nothing joins then gets a door to a joined neighbour (none: the attempt fails).
//! 5. **The stairs** it is given (`stairs.rs`), on the site's cells: the `<` in the gatehouse on
//!    the first floor, else in the tower of the floor above's `>`; the `>` in this floor's tower
//!    of the walk. A castle that climbs has a gate for the first floor's `<` (`gate.rs`).
//! 6. **Roles by depth** (`roles.rs`): doors from the way in over the room graph (`graph.rs`),
//!    the ranges' rooms taking the roles of `[[castle.roles]]` in their depth bands, each dressed
//!    as its room effect where one fits, else with its furniture.
//! 7. **The ward's pillars** past the first floor, each where it cuts no way (`place.rs`).
//! 8. **Ruin** (`ruin.rs`, [`CastleParams::ruin`]): pillars fallen, walls between rooms fallen to
//!    rubble (never into the towers of this floor's stairs, the gatehouse, the passage, or a
//!    vault), heaps; then blocks of fallen masonry in the wall passage, each where it cuts no way.
//! 9. **Loops** (`loops.rs`, at most two), sconces, patrols (one walks the wall passage's lap,
//!    a few walk across rooms), locked dead ends (the branch's key), and the special rooms and
//!    a shop on the rooms the roles left plain.
//!
//! The plan of rooms and links is kept on the canvas (`Canvas::plan`; `ascmearc-cli gen` prints
//! it, roles included). Every blocking thing stands through `place::blocking`.

mod doors;
mod finish;
pub(super) mod gate;
mod roles;
pub(super) mod roof;
pub(super) mod site;

use super::graph::{self, Link, Opening, Plan, Role};
use super::place;
use super::stairs::Given;
use super::{CARDINALS, Canvas, Needs, Palette, ruin, special, vault, voronoi};
use crate::content::{CastleParams, CastleSpec, TerrainId};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;
use site::{BAILEY, CastleSite, NONE, PASSAGE};

/// What a room of the plan is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The gatehouse.
    Gate,
    /// A tower (its index in the site).
    Tower(usize),
    /// A stretch of the wall passage between two towers.
    Passage,
    Hall,
    Ward,
    /// A room of the north range, or of the south.
    Range(bool),
    Vault,
}

impl Kind {
    fn label(self) -> &'static str {
        // lang: dev
        match self {
            Kind::Gate => "gatehouse",
            Kind::Tower(_) => "tower",
            Kind::Passage => "wall passage",
            Kind::Hall => "hall",
            Kind::Ward => "ward",
            Kind::Range(_) => "range",
            Kind::Vault => "vault",
        }
    }
}

/// A room of the floor: a walled-off piece of floor.
#[derive(Clone, Debug)]
struct Room {
    /// Its cells, in row order.
    cells: Vec<Pos>,
    kind: Kind,
    min: Pos,
    max: Pos,
    /// Its role (`roles.rs`), an index into [`CastleSpec::roles`].
    role: Option<usize>,
    /// Its links from the way in when the roles were given (`u32::MAX`: not reached).
    depth: u32,
}

impl Room {
    fn contains(&self, p: Pos) -> bool {
        self.cells.binary_search_by_key(&(p.y, p.x), row).is_ok()
    }

    /// Whether it fills its box.
    fn is_box(&self) -> bool {
        let (w, h) = (self.max.x - self.min.x + 1, self.max.y - self.min.y + 1);
        self.cells.len() == (w * h) as usize
    }
}

fn row(p: &Pos) -> (i32, i32) {
    (p.y, p.x)
}

/// The floor as it is laid out: its rooms, which room holds each cell, and the links made.
struct Floor<'s> {
    site: &'s CastleSite,
    rooms: Vec<Room>,
    at: Grid<usize>,
    links: Vec<Link>,
    /// The rows of the walls between the ranges and the great spaces, and the hall's and
    /// ward's dividing column.
    great: (i32, i32),
    split: i32,
    hall_west: bool,
    pillars: Vec<Pos>,
    vault_doors: Vec<(Pos, Dir)>,
}

impl Floor<'_> {
    fn room_at(&self, p: Pos) -> Option<usize> {
        self.at.get(p).copied().filter(|i| *i != NONE)
    }

    /// The rooms on either side of `at` along `d` (from the first into the second), if both
    /// are rooms and differ.
    fn across(&self, at: Pos, d: Dir) -> Option<(usize, usize)> {
        let a = self.room_at(at.step(d.opposite()))?;
        let b = self.room_at(at.step(d))?;
        (a != b).then_some((a, b))
    }

    /// Opens the wall cell `at` between the rooms either side along `d` as `terrain`, and links
    /// them; false if it does not part two rooms.
    fn open(&mut self, canvas: &mut Canvas, at: Pos, d: Dir, terrain: TerrainId) -> bool {
        let Some((a, b)) = self.across(at, d) else {
            return false;
        };
        canvas.set(at, terrain);
        self.link(canvas, (a, b), at, d);
        true
    }

    fn link(&mut self, canvas: &Canvas, (a, b): (usize, usize), at: Pos, out: Dir) {
        self.links.push(Link {
            room: a,
            corridor: b,
            at,
            out,
            opening: opening(canvas, at),
        });
    }

    /// The rooms' doors: each link's cell with the way out of `r`.
    fn doors(&self, r: usize) -> Vec<(Pos, Dir)> {
        (self.links.iter())
            .filter_map(|l| match (l.room == r, l.corridor == r) {
                (true, _) => Some((l.at, l.out)),
                (_, true) => Some((l.at, l.out.opposite())),
                _ => None,
            })
            .collect()
    }

    /// Whether `p` is just inside a door of any room.
    fn by_door(&self, p: Pos) -> bool {
        self.links.iter().any(|l| l.at.chebyshev(p) <= 1)
    }
}

/// What stands on a link's cell.
fn opening(canvas: &Canvas, at: Pos) -> Opening {
    let def = canvas.content.terrain(canvas.get(at));
    if def.is_closed_door() || def.is_open_door() {
        Opening::Door
    } else {
        Opening::Gap
    }
}

/// A door between rooms: closed, open, or a bare doorway, by the castle's odds.
fn door(pal: Palette, rng: &mut Rng, s: &CastleSpec) -> TerrainId {
    let roll = rng.below(100);
    if roll < s.closed_door_odds {
        pal.door_closed
    } else if roll < s.closed_door_odds + s.open_door_odds {
        pal.door_open
    } else {
        pal.floor
    }
}

pub(super) fn build(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given, site, depth): (Needs, &Given, &CastleSite, u32),
    p: &CastleParams,
) -> Option<()> {
    let s = &p.spec;
    let stones = ruin::Stones {
        rubble: canvas.content.terrain_id("rubble")?,
        marsh: canvas.content.terrain_id("marsh")?,
        reeds: canvas.content.terrain_id("reeds")?,
    };
    let (vault_doors, held) = stamp_vaults(canvas, rng, site, needs)?;
    let mut floor = lay_out(canvas, rng, site, s, held)?;
    floor.vault_doors = vault_doors;
    doors::join(canvas, rng, &mut floor, s)?;
    let stairs = [given.up.first(), given.down.first().filter(|_| needs.down)];
    let laid = |at: &Pos| canvas.get(*at) == canvas.pal.floor && !canvas.is_stamped(*at);
    if !stairs.into_iter().flatten().all(laid) {
        return None;
    }
    voronoi::place_stairs(canvas, needs, given);
    let up = given.up[0];
    let up_room = floor.room_at(up)?;
    let down_room = stairs[1].and_then(|at| floor.room_at(*at));
    let depths = plan(canvas, &floor, None).depths(up_room);
    for (room, depth) in floor.rooms.iter_mut().zip(&depths) {
        room.depth = *depth;
    }
    roles::assign(rng, &mut floor, (&depths, s), (up_room, down_room));
    if depth > 1 {
        pillars(canvas, &mut floor, s);
    }
    let stairs = [Some(up_room), down_room];
    fall(
        canvas,
        rng,
        &mut floor,
        stones,
        (p.ruin, s.block_per_ruin, stairs),
    );
    finish::cut_loops(canvas, rng, &mut floor, (up, s));
    finish::light(canvas, rng, &floor, up_room, s);
    finish::patrols(canvas, rng, &floor, up_room, needs);
    if let Some(key) = needs.key {
        finish::lock_rooms(canvas, rng, &floor, stairs, (key, s.max_locked));
    }
    // The floor's special rooms, its roles' first (`special.rs`).
    let budget = special::budget(canvas, rng);
    roles::dress(canvas, rng, (&floor, s), budget);
    finish::special_rooms(canvas, rng, (&floor, up_room, s), budget);
    finish::shops(canvas, rng, &floor, up_room);
    canvas.plan = Some(plan(canvas, &floor, Some(s)));
    Some(())
}

/// The box a floor's named vaults hold in the plot, with the plot's side (north: true).
type Held = (bool, Pos, Pos);

/// Vault entrances, each with the way out.
type Entrances = Vec<(Pos, Dir)>;

/// The floor's named vaults side by side in the plot (step 1), at a drawn place in its slack;
/// their entrances, and the box they hold with the plot's side. `None` when one does not fit.
pub(super) fn stamp_vaults(
    canvas: &mut Canvas,
    rng: &mut Rng,
    site: &CastleSite,
    needs: Needs,
) -> Option<(Entrances, Option<Held>)> {
    let vaults = vault::named(canvas, needs.vaults);
    if vaults.is_empty() {
        return Some((Vec::new(), None));
    }
    let plot = site.plot?;
    let wide: i32 = vaults.iter().map(|v| v.width()).sum::<i32>() + vaults.len() as i32 - 1;
    let tall = vaults.iter().map(|v| v.height()).max().unwrap_or(0);
    let slack = plot.max.x - plot.min.x + 1 - wide;
    let mut x = plot.min.x + rng.range(0, slack);
    let mut doors = Vec::new();
    let (x0, top) = (x, if plot.north { plot.min.y } else { plot.max.y });
    for v in vaults {
        let y = if plot.north {
            top
        } else {
            top - v.height() + 1
        };
        let at = Pos::new(x, y);
        if !vault::fits(canvas, v, at) {
            return None;
        }
        doors.extend(vault::stamp(canvas, v, at));
        x += v.width() + 1;
    }
    let (y0, y1) = if plot.north {
        (top, top + tall - 1)
    } else {
        (top - tall + 1, top)
    };
    let held = (plot.north, Pos::new(x0, y0), Pos::new(x - 2, y1));
    Some((doors, Some(held)))
}

/// Steps 1 to 3: the site carved, the great spaces, the ranges' cross walls, and the rooms.
fn lay_out<'s>(
    canvas: &mut Canvas,
    rng: &mut Rng,
    site: &'s CastleSite,
    s: &CastleSpec,
    held: Option<Held>,
) -> Option<Floor<'s>> {
    let floor_t = canvas.pal.floor;
    let void = canvas.pal.void;
    let set = |canvas: &mut Canvas, p: Pos, t: TerrainId| {
        if !canvas.is_stamped(p) && canvas.is_inner(p) {
            canvas.set(p, t);
        }
    };
    for p in canvas.cells() {
        if matches!(site.ring[p], PASSAGE | BAILEY) {
            set(canvas, p, floor_t);
        }
    }
    for t in &site.towers {
        for &p in &t.walls {
            set(canvas, p, void);
        }
        for &p in &t.interior {
            set(canvas, p, floor_t);
        }
    }
    let bailey = |p: Pos| site.ring.get(p) == Some(&BAILEY) && site.tower_at[p] == NONE;
    let (b0, b1) = site.bailey;
    let rows = b1.y - b0.y + 1;
    let [least, most] = s.range_depth;
    let mut depth = [rng.range(least, most), rng.range(least, most)];
    // The plot's side is as deep as its vaults; the rows from them to the great wall are masonry.
    if let Some((north, min, max)) = held {
        let side = usize::from(!north);
        depth[side] = (max.y - min.y + 1).max(least);
        let rows = if north {
            max.y + 1..b0.y + depth[side]
        } else {
            b1.y - depth[side] + 1..min.y
        };
        for y in rows.chain([if north { max.y + 1 } else { min.y - 1 }]) {
            for x in min.x - 1..=max.x + 1 {
                set(canvas, Pos::new(x, y), void);
            }
        }
        for y in min.y..=max.y {
            set(canvas, Pos::new(min.x - 1, y), void);
            set(canvas, Pos::new(max.x + 1, y), void);
        }
    }
    let plot_side = held.map(|(north, ..)| usize::from(!north));
    while rows - depth[0] - depth[1] - 2 < s.great_least {
        let k = match plot_side {
            Some(k) => 1 - k,
            None => usize::from(depth[1] > depth[0]),
        };
        if depth[k] <= least {
            return None;
        }
        depth[k] -= 1;
    }
    let great = (b0.y + depth[0], b1.y - depth[1]);
    for x in b0.x..=b1.x {
        for y in [great.0, great.1] {
            let p = Pos::new(x, y);
            if bailey(p) {
                set(canvas, p, void);
            }
        }
    }
    let len = b1.x - b0.x + 1;
    let hall = len * rng.range(s.hall_share[0], s.hall_share[1]) / 100;
    let hall_west = rng.chance(50);
    let split = if hall_west { b0.x + hall } else { b1.x - hall };
    for y in great.0 + 1..great.1 {
        set(canvas, Pos::new(split, y), void);
    }
    for north in [true, false] {
        let forced: Vec<i32> = held
            .filter(|h| h.0 == north)
            .map(|(_, min, max)| vec![min.x - 1, max.x + 1])
            .unwrap_or_default();
        let mut cuts = forced.clone();
        let mut from = b0.x;
        for f in forced.iter().step_by(2) {
            divide(rng, (from, f - 1), s, &mut cuts);
            from = f + 1;
        }
        if let Some(&last) = forced.last() {
            from = last + 1;
        }
        divide(rng, (from, b1.x), s, &mut cuts);
        for c in cuts {
            let range = |p: &Pos| match north {
                true => p.y < great.0,
                false => p.y > great.1,
            };
            let column = (0..canvas.height()).map(|y| Pos::new(c, y));
            for p in column.filter(range).filter(|p| bailey(*p)) {
                set(canvas, p, void);
            }
        }
    }
    let mut floor = Floor {
        site,
        rooms: Vec::new(),
        at: Grid::new(canvas.width(), canvas.height(), NONE),
        links: Vec::new(),
        great,
        split,
        hall_west,
        pillars: Vec::new(),
        vault_doors: Vec::new(),
    };
    label(canvas, &mut floor, s);
    Some(floor)
}

/// Cuts the stretch of columns `a..=b` by cross walls (`tower.rs`'s rule, one way): a stretch
/// longer than `hall_side` always, one longer than `room_side` by `split_odds`, each piece at
/// least `room_least` long. The walls' columns go to `cuts`.
fn divide(rng: &mut Rng, (a, b): (i32, i32), s: &CastleSpec, cuts: &mut Vec<i32>) {
    let mut stack = vec![(a, b)];
    while let Some((a, b)) = stack.pop() {
        let len = b - a + 1;
        let split = len > s.hall_side || (len > s.room_side && rng.chance(s.split_odds));
        let (lo, hi) = (a + s.room_least, b - s.room_least);
        if !split || lo > hi {
            continue;
        }
        let c = rng.range(lo, hi);
        cuts.push(c);
        stack.push((a, c - 1));
        stack.push((c + 1, b));
    }
}

/// Every walled-off piece of floor a room (step 3): a vault's stamped ground, else the piece's
/// place says what it is. A piece of a range too small for a room is walled in.
fn label(canvas: &mut Canvas, floor: &mut Floor, s: &CastleSpec) {
    let site = floor.site;
    for p in canvas.cells() {
        if floor.at[p] != NONE || !canvas.is_passable(p) {
            continue;
        }
        let stamped = canvas.is_stamped(p);
        let id = floor.rooms.len();
        let mut cells = vec![p];
        floor.at[p] = id;
        let mut i = 0;
        while i < cells.len() {
            let q = cells[i];
            i += 1;
            for d in CARDINALS {
                let r = q.step(d);
                if floor.at.get(r) == Some(&NONE)
                    && canvas.is_passable(r)
                    && canvas.is_stamped(r) == stamped
                {
                    floor.at[r] = id;
                    cells.push(r);
                }
            }
        }
        cells.sort_by_key(row);
        let kind = match site.tower_at[p] {
            _ if stamped => Kind::Vault,
            0 => Kind::Gate,
            NONE if site.ring[p] == PASSAGE => Kind::Passage,
            NONE if p.y < floor.great.0 => Kind::Range(true),
            NONE if p.y > floor.great.1 => Kind::Range(false),
            NONE if (p.x < floor.split) == floor.hall_west => Kind::Hall,
            NONE => Kind::Ward,
            t => Kind::Tower(t),
        };
        if matches!(kind, Kind::Range(_)) && cells.len() < (s.room_least * 2) as usize {
            for &c in &cells {
                canvas.set(c, canvas.pal.void);
                floor.at[c] = NONE;
            }
            continue;
        }
        let min = cells
            .iter()
            .fold(cells[0], |m, c| Pos::new(m.x.min(c.x), m.y.min(c.y)));
        let max = cells
            .iter()
            .fold(cells[0], |m, c| Pos::new(m.x.max(c.x), m.y.max(c.y)));
        floor.rooms.push(Room {
            cells,
            kind,
            min,
            max,
            role: None,
            depth: u32::MAX,
        });
    }
}

/// The floor's room graph: each room with its role in the plan (the arrival's, the `>`'s, a
/// vault, the passage a corridor) and its name (its role in the castle, else its kind), and
/// the links as they stand now.
fn plan(canvas: &Canvas, floor: &Floor, s: Option<&CastleSpec>) -> Plan {
    let rooms = (floor.rooms.iter())
        .map(|r| {
            let has = |p: Option<Pos>| p.is_some_and(|p| r.contains(p));
            let role = match r.kind {
                Kind::Vault => Role::Vault,
                Kind::Passage => Role::Corridor,
                _ if has(canvas.up) => Role::Arrival,
                _ if has(canvas.down) => Role::Down,
                _ => Role::Room,
            };
            let label = match (r.role, s) {
                (Some(k), Some(s)) => s.roles[k].id.clone(),
                _ => r.kind.label().to_string(),
            };
            graph::Room {
                cells: r.cells.clone(),
                role,
                region: None,
                label: Some(label),
                depth: (r.depth != u32::MAX).then_some(r.depth),
            }
        })
        .collect();
    let links = (floor.links.iter())
        .map(|l| Link {
            opening: opening(canvas, l.at),
            ..l.clone()
        })
        .collect();
    Plan { rooms, links }
}

/// The ward's pillars (step 7): every `pillar_every` cells each way, a cell in from its walls,
/// none by a door, each only where it cuts no way.
fn pillars(canvas: &mut Canvas, floor: &mut Floor, s: &CastleSpec) {
    let Some(ward) = floor.rooms.iter().position(|r| r.kind == Kind::Ward) else {
        return;
    };
    let e = s.pillar_every;
    let (min, max) = (floor.rooms[ward].min, floor.rooms[ward].max);
    let spots: Vec<Pos> = (floor.rooms[ward].cells.iter().copied())
        .filter(|p| (p.x - min.x) % e == 1 && (p.y - min.y) % e == 1)
        .filter(|p| p.x < max.x && p.y < max.y)
        .collect();
    for at in spots {
        if !canvas.is_free_floor(at) || floor.by_door(at) {
            continue;
        }
        if place::blocking(&*canvas, at, |_| false) == Some(at) {
            canvas.set(at, canvas.pal.void);
            floor.pillars.push(at);
        }
    }
    let pillars = &floor.pillars;
    floor.rooms[ward].cells.retain(|p| !pillars.contains(p));
}

/// The ruin (step 8): `ruin.rs` over the rooms but the passage, the gatehouse, the vaults, and
/// the rooms of this floor's stairs; a fallen wall links its two rooms. Then blocks of fallen
/// masonry in the wall passage, one per `block_per_ruin`, each where it cuts no way.
fn fall(
    canvas: &mut Canvas,
    rng: &mut Rng,
    floor: &mut Floor,
    stones: ruin::Stones,
    (ruin, per_block, stairs): (i32, i32, [Option<usize>; 2]),
) {
    let keep: Vec<usize> = (0..floor.rooms.len())
        .filter(|&i| !stairs.contains(&Some(i)))
        .filter(|&i| {
            matches!(
                floor.rooms[i].kind,
                Kind::Range(_) | Kind::Hall | Kind::Ward | Kind::Tower(_)
            )
        })
        .collect();
    let boxes: Vec<(Pos, Pos)> = (keep.iter())
        .map(|&i| (floor.rooms[i].min, floor.rooms[i].max))
        .collect();
    let outer = vec![false; boxes.len()];
    let site = ruin::Site {
        rooms: &boxes,
        outer: &outer,
        pillars: &floor.pillars,
        courts: &[],
    };
    ruin::lay(canvas, rng, &site, stones, ruin);
    for p in canvas.cells() {
        if canvas.get(p) != stones.rubble || floor.at[p] != NONE {
            continue;
        }
        if let Some(d) = [Dir::E, Dir::S]
            .into_iter()
            .find(|d| floor.across(p, *d).is_some())
            && let Some(pair) = floor.across(p, d)
        {
            floor.link(canvas, pair, p, d);
        }
    }
    let passage = |floor: &Floor, q: Pos| {
        (floor.room_at(q)).is_some_and(|r| floor.rooms[r].kind == Kind::Passage)
    };
    for _ in 0..ruin / per_block {
        let spots: Vec<Pos> = (canvas.cells())
            .filter(|&q| passage(floor, q) && canvas.is_free_floor(q) && !floor.by_door(q))
            .collect();
        let Some(&at) = rng.pick(&spots) else {
            break;
        };
        let near = |q: Pos| {
            q.chebyshev(at) <= 4
                && passage(floor, q)
                && canvas.is_free_floor(q)
                && !floor.by_door(q)
        };
        if let Some(to) = place::blocking(&*canvas, at, near) {
            canvas.set(to, canvas.pal.void);
        }
    }
}

#[cfg(test)]
mod heretogaburg_tests;
#[cfg(test)]
mod tests;
