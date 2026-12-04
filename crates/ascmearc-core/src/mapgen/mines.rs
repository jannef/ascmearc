//! Mines (#1836, #2689): a worked mine, read from the ore. Nobody dug here for the fun of it:
//! every tunnel goes to ore or comes back from it. [`MinesParams`] drive it: `openness` (narrow
//! galleries and small worked chambers at 0; wide galleries, wide stopes, and big natural hollows
//! at 100), `lava` (none at 0, pools and channels, more and wider, up to 100), and `worked` (how
//! much of each lode is dug out).
//!
//! 1. The site (`site.rs`), the same on every floor of the branch: the shaft and its station (the
//!    `<` stands in its middle), two to five lodes (bent bands through the rock, leaning up to
//!    a cell a floor), and the plot. The branch level's named vaults are stamped in the plot (else
//!    the attempt fails), then perhaps one or two others into untouched rock off the lodes and
//!    the station.
//! 2. The haulage: from the station one wide drive to each lode, the cheapest way, bends dear, so
//!    it runs straight; it is timbered all along.
//! 3. The stopes: along each lode, round where the haulage meets it, `worked` percent of its
//!    length is dug out, the lode's cells open ground (its edge cells now and then left, more
//!    broken away the more open), and pillars of rock left standing in it where it is three or
//!    more wide (`place::blocking`). The rest of each lode stays in the rock, where the floor's
//!    veins lie (`vein.rs`).
//! 4. Cross-cuts between neighbouring lodes' stopes; a tunnel from every vault entrance; dead-end
//!    headings off the galleries, each ending at its face (rubble on it, now and then).
//! 5. Walled chambers off the galleries and the stopes: a box of floor behind a one-cell wall, entered by one
//!    doorway or door.
//! 6. Natural hollows break through (with `openness`): cellular-automata caverns inside a few
//!    ellipses, never into a chamber, a vault, or a lode.
//! 7. Join what is cut off to the rest by a tunnel; a tiny pocket is filled in instead.
//! 8. The down staircase in a stope far from the shaft by walking (a roomy spot if a stope has
//!    one): the way down is through the workings.
//! 9. Lava (with `lava`): pools grown in the hollows and the rock beside the galleries, and from
//!    `lava` 31 channels wandering across the level, wider deeper. It never lies on a gallery, a
//!    chamber, a stope, a tunnel, a vault, a lode, or within two cells of a staircase (a channel
//!    crossing a gallery leaves it as a bridge), and a feature that would cut any walkable cell
//!    off is undone. Lava out of sight of any floor is rock again.
//! 10. Light: torches in two corners of the station and of most chambers, lamps hung along the
//!     galleries and the stopes, glowing fungus in the hollows; lava lights itself.
//! 11. A few creatures patrolling out and back; with the branch's key, up to two chambers locked
//!     and the key left where the player can reach it; now and then a chamber special
//!     (`special.rs`), and one with the branch's shop odds a shop (`shop.rs`).
//! 12. Last, the timber: sets of props along the haulage, and along some other galleries
//!     (oftener near the top), where a gallery runs straight and at most three wide.
//!
//! Everything but the site draws from the level's map stream.

use super::connect::{cheapest_path, distances, flood};
use super::site::MineFloor;
use super::{CARDINALS, Canvas, Needs, out_and_back, place, shop, special, vault};
use crate::content::{MinesParams, ObjectId, RoomEffectDef, SpecialRoom, StairsDir, TerrainId};
use crate::door::{Key, Lock};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::object::Stack;
use crate::rng::Rng;

/// A worked chamber: its interior (inclusive) and its one way in, with the way out of it.
#[derive(Clone, Copy, Debug)]
struct Chamber {
    min: Pos,
    max: Pos,
    door: Pos,
    out: Dir,
}

impl Chamber {
    fn contains(&self, p: Pos) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
    }

    /// Its interior, row by row.
    fn cells(&self) -> impl Iterator<Item = Pos> + use<> {
        let (min, max) = (self.min, self.max);
        (min.y..=max.y).flat_map(move |y| (min.x..=max.x).map(move |x| Pos::new(x, y)))
    }
}

/// What the generator knows of the mine as it cuts it.
struct Mine {
    /// Galleries, tunnels, headings, stopes, and chambers' interiors and doors: lava never lies
    /// there.
    worked: Grid<bool>,
    /// Chambers with their walls: nothing else is dug there.
    walled: Grid<bool>,
    /// The natural hollows' floor.
    hollow: Grid<bool>,
    /// The lodes' cells: only the haulage, a cross-cut, or a stope digs there.
    lode: Grid<bool>,
    /// The stopes' floor.
    stope: Grid<bool>,
    /// The haulage as dug, one line to each lode: timbered all along.
    haulage: Vec<Vec<Pos>>,
    /// The other galleries as dug (cross-cuts, tunnels), for lamps, headings, and timber.
    runs: Vec<Vec<Pos>>,
    /// Each lode's stope: its cells, and its stretch of the lode's line (for lamps).
    stopes: Vec<(Vec<Pos>, Vec<Pos>)>,
    chambers: Vec<Chamber>,
    /// The cells just outside the stamped vaults' entrances.
    entrances: Vec<Pos>,
    /// The floor's parameters.
    p: MinesParams,
}

impl Mine {
    fn new(w: i32, h: i32, p: MinesParams) -> Self {
        Self {
            p,
            worked: Grid::new(w, h, false),
            walled: Grid::new(w, h, false),
            hollow: Grid::new(w, h, false),
            lode: Grid::new(w, h, false),
            stope: Grid::new(w, h, false),
            haulage: Vec::new(),
            runs: Vec::new(),
            stopes: Vec::new(),
            chambers: Vec::new(),
            entrances: Vec::new(),
        }
    }
}

pub(super) fn build(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, site): (Needs, &MineFloor),
    p: &MinesParams,
) -> Option<()> {
    let open = u32::from(p.openness);
    let mut mine = Mine::new(canvas.width(), canvas.height(), p.clone());
    for lode in &site.lodes {
        for (q, _) in &lode.band {
            mine.lode[*q] = true;
        }
    }
    named_vaults(canvas, rng, &mut mine, site, needs.vaults)?;
    random_vaults(canvas, rng, &mut mine, site);
    station(canvas, &mut mine, site);
    let hits = haulage(canvas, &mut mine, site, open)?;
    stopes(canvas, rng, &mut mine, site, &hits);
    cross_cuts(canvas, rng, &mut mine, open);
    for start in mine.entrances.clone() {
        if !canvas.is_walkable(start) {
            let goal = |p: Pos| canvas.is_walkable(p) && !canvas.is_stamped(p);
            let goal: Grid<bool> = Grid::from_vec(
                canvas.width(),
                canvas.height(),
                canvas.cells().map(goal).collect(),
            );
            let tunnel = dig(canvas, &mut mine, &[(start, 0)], |p| goal[p], 1)?;
            mine.runs.push(tunnel);
        }
    }
    headings(canvas, rng, &mut mine);
    chambers(canvas, rng, &mut mine, open);
    hollows(canvas, rng, &mut mine, open);
    join_all(canvas, &mut mine)?;
    pillars(canvas, &mine, site);
    let up = canvas.up?;
    place_down(canvas, rng, &mine, needs)?;
    lava(canvas, rng, &mut mine, p.lava, up);
    light(canvas, rng, &mine, site);
    patrols(canvas, rng, up, needs);
    if let Some(key) = needs.key {
        lock_chambers(canvas, rng, &mine, key);
    }
    special_rooms(canvas, rng, &mine);
    shops(canvas, rng, &mine);
    timber(canvas, rng, &mine, open);
    // What is left of the lodes in the rock, where the veins lie.
    canvas.lodes = (canvas.cells())
        .filter(|q| mine.lode[*q] && canvas.get(*q) == canvas.pal.void)
        .collect();
    Some(())
}

/// Stamps `v` at `at` and notes the cells outside its entrances, which tunnels join.
fn stamp_vault(canvas: &mut Canvas, mine: &mut Mine, v: &crate::content::Vault, at: Pos) {
    for (door, out) in vault::stamp(canvas, v, at) {
        mine.entrances.push(door.step(out));
    }
}

/// The vaults the branch level names, side by side in the site's plot, each with its ring of rock
/// round it: `None` if they do not fit (the site's check and the load's make sure they do).
fn named_vaults(
    canvas: &mut Canvas,
    rng: &mut Rng,
    mine: &mut Mine,
    site: &MineFloor,
    names: &[String],
) -> Option<()> {
    let vaults = vault::named(canvas, names);
    if vaults.is_empty() {
        return Some(());
    }
    let (min, max) = site.plot?;
    let ring = MinesParams::PLOT_RING;
    let gaps = ring * (vaults.len() as i32 - 1);
    let wide = vaults.iter().map(|v| v.width()).sum::<i32>() + gaps;
    let slack = (max.x - min.x + 1) - 2 * ring - wide;
    let mut x = min.x + ring + rng.range(0, slack.max(0));
    for v in vaults {
        let slack = (max.y - min.y + 1) - 2 * ring - v.height();
        let at = Pos::new(x, min.y + ring + rng.range(0, slack.max(0)));
        if slack < 0 || !vault::fits(canvas, v, at) {
            return None;
        }
        stamp_vault(canvas, mine, v, at);
        x += v.width() + ring;
    }
    Some(())
}

/// Perhaps one or two random vaults, into untouched rock clear of the lodes and the station.
fn random_vaults(canvas: &mut Canvas, rng: &mut Rng, mine: &mut Mine, site: &MineFloor) {
    let count = if rng.chance(mine.p.vault_chance) {
        1 + usize::from(rng.chance(mine.p.second_vault_chance))
    } else {
        0
    };
    let (smin, smax) = site.station;
    let mut placed = 0;
    for v in vault::shuffled(canvas, rng) {
        if placed == count {
            break;
        }
        let v = vault::turned(v, rng);
        let clear = |at: Pos| {
            let (x0, x1, y0, y1) = (at.x - 1, at.x + v.width(), at.y - 1, at.y + v.height());
            let off_station =
                x1 < smin.x - 1 || x0 > smax.x + 1 || y1 < smin.y - 1 || y0 > smax.y + 1;
            off_station && (y0..=y1).all(|y| (x0..=x1).all(|x| !mine.lode[Pos::new(x, y)]))
        };
        let spots: Vec<Pos> = (vault::spots(canvas, &v).into_iter())
            .filter(|at| clear(*at))
            .collect();
        if let Some(&at) = rng.pick(&spots) {
            stamp_vault(canvas, mine, &v, at);
            placed += 1;
        }
    }
}

/// Whether `p` is untouched rock where a gallery or chamber may be dug: not a lode's.
fn diggable(canvas: &Canvas, mine: &Mine, p: Pos) -> bool {
    canvas.is_inner(p)
        && canvas.get(p) == canvas.pal.void
        && !canvas.is_stamped(p)
        && !mine.walled[p]
        && !mine.lode[p]
}

/// Makes `p` floor of the workings.
fn carve(canvas: &mut Canvas, mine: &mut Mine, p: Pos) {
    if canvas.get(p) == canvas.pal.void {
        canvas.set(p, canvas.pal.floor);
    }
    mine.worked[p] = true;
}

/// Digs a gallery `width` cells wide along the cheapest way from `starts` to a cell `goal`
/// accepts, through rock (3 a cell) and floor (1), never through a vault or a chamber, a bend
/// costing `turn`; a wide one widens to the south of an east-west stretch, to the east of a
/// north-south one, never into a lode. Returns its line; `None` if no way fits.
fn dig(
    canvas: &mut Canvas,
    mine: &mut Mine,
    starts: &[(Pos, u32)],
    goal: impl Fn(Pos) -> bool,
    width: i32,
) -> Option<Vec<Pos>> {
    let cost = |p: Pos| {
        if !canvas.is_inner(p) || canvas.is_stamped(p) || mine.walled[p] {
            None
        } else if canvas.get(p) == canvas.pal.void {
            Some(3)
        } else {
            canvas.is_walkable(p).then_some(1)
        }
    };
    let path = cheapest_path(
        canvas.width(),
        canvas.height(),
        starts,
        cost,
        goal,
        mine.p.turn,
    )?;
    for (i, &p) in path.iter().enumerate() {
        carve(canvas, mine, p);
        let along = path
            .get(i + 1)
            .or(i.checked_sub(1).and_then(|j| path.get(j)));
        let side = match along {
            Some(q) if q.y == p.y => Dir::S,
            _ => Dir::E,
        };
        let mut q = p;
        for _ in 1..width {
            q = q.step(side);
            if diggable(canvas, mine, q) {
                carve(canvas, mine, q);
            }
        }
    }
    Some(path)
}

/// How wide a gallery is: one cell at openness 0, more and more often two (and from 60 three)
/// the more open.
fn gallery_width(rng: &mut Rng, open: u32) -> i32 {
    1 + i32::from(rng.chance(open)) + i32::from(open >= 60 && rng.chance(open - 50))
}

/// The shaft's station: a box of floor, the `<` in its middle.
fn station(canvas: &mut Canvas, mine: &mut Mine, site: &MineFloor) {
    let (min, max) = site.station;
    for y in min.y..=max.y {
        for x in min.x..=max.x {
            let p = Pos::new(x, y);
            if canvas.is_inner(p) && !canvas.is_stamped(p) {
                carve(canvas, mine, p);
            }
        }
    }
    canvas.place_stairs(site.shaft, StairsDir::Up);
}

/// The haulage: from the station one drive to each lode, `haulage` cells wide (from its first
/// number at openness 0 to its second at 100). Returns where each meets its lode; `None` if one
/// cannot be dug.
fn haulage(canvas: &mut Canvas, mine: &mut Mine, site: &MineFloor, open: u32) -> Option<Vec<Pos>> {
    let (narrow, wide) = mine.p.haulage;
    let width = narrow + (wide - narrow) * open as i32 / 100;
    let (min, max) = site.station;
    let starts: Vec<(Pos, u32)> = (min.y..=max.y)
        .flat_map(|y| (min.x..=max.x).map(move |x| (Pos::new(x, y), 0)))
        .filter(|(p, _)| canvas.is_walkable(*p))
        .collect();
    let mut hits = Vec::new();
    for lode in &site.lodes {
        let mut goal = Grid::new(canvas.width(), canvas.height(), false);
        for (q, _) in &lode.band {
            goal[*q] = true;
        }
        let line = dig(canvas, mine, &starts, |p| goal[p], width)?;
        hits.push(*line.last()?);
        mine.haulage.push(line);
    }
    Some(hits)
}

/// The stopes: along each lode, `worked` percent of its line round where the haulage meets it is
/// dug out, its edge cells now and then left as rough wall (less the more open), and the rock
/// beside it broken away now and then, in two rings (more the more open).
fn stopes(canvas: &mut Canvas, rng: &mut Rng, mine: &mut Mine, site: &MineFloor, hits: &[Pos]) {
    let open = u32::from(mine.p.openness);
    let keep_edge = 40 - open * 3 / 10;
    for (lode, hit) in site.lodes.iter().zip(hits) {
        let len = lode.line.len();
        let at = (lode.band.iter())
            .find(|(q, _)| q == hit)
            .map_or(len / 2, |(_, i)| *i);
        let worked = (len * usize::from(mine.p.worked) / 100).clamp(1, len);
        let start = at.saturating_sub(worked / 2).min(len - worked);
        let stretch = start..start + worked;
        let mut cells = Vec::new();
        for &(q, i) in &lode.band {
            if !stretch.contains(&i) || canvas.is_stamped(q) || mine.walled[q] {
                continue;
            }
            let edge = lode.half > 0 && q.chebyshev(lode.line[i]) == lode.half;
            if edge && rng.chance(keep_edge) {
                continue;
            }
            carve(canvas, mine, q);
            mine.stope[q] = true;
            cells.push(q);
        }
        // Two rings of the rock beside it, the outer half as likely.
        for k in 1..=2 {
            for q in cells.clone() {
                for d in CARDINALS {
                    let r = q.step(d);
                    if diggable(canvas, mine, r) && rng.chance(open / (2 * k)) {
                        carve(canvas, mine, r);
                        mine.stope[r] = true;
                        cells.push(r);
                    }
                }
            }
        }
        mine.stopes.push((cells, lode.line[stretch].to_vec()));
    }
}

/// Pillars of rock left standing in the stopes where they are three or more wide: about every
/// `pillar_every` cells along a lode's line, on a cell of stope with stope all round it, through
/// the placement step (`place.rs`), so none cuts a way.
fn pillars(canvas: &mut Canvas, mine: &Mine, site: &MineFloor) {
    let every = mine.p.pillar_every.max(1) as usize;
    for lode in site.lodes.iter().filter(|l| l.half > 0) {
        for &c in lode.line.iter().skip(every / 2).step_by(every) {
            let wide = (Dir::ALL.iter()).all(|d| mine.stope.get(c.step(*d)) == Some(&true));
            if !mine.stope[c] || !wide || !canvas.is_free_floor(c) {
                continue;
            }
            if let Some(at) = place::blocking(canvas, c, |q| q == c) {
                canvas.set(at, canvas.pal.void);
            }
        }
    }
}

/// Cross-cuts between neighbouring lodes' stopes, `cross_cuts` of them a pair.
fn cross_cuts(canvas: &mut Canvas, rng: &mut Rng, mine: &mut Mine, open: u32) {
    let (w, h) = (canvas.width(), canvas.height());
    let stopes: Vec<Vec<Pos>> = mine.stopes.iter().map(|(c, _)| c.clone()).collect();
    for pair in stopes.windows(2) {
        let (from, to) = (&pair[0], &pair[1]);
        let mut goal = Grid::new(w, h, false);
        for q in to {
            goal[*q] = true;
        }
        for _ in 0..rng.range(mine.p.cross_cuts.0, mine.p.cross_cuts.1) {
            let Some(&start) = rng.pick(from) else {
                break;
            };
            let width = gallery_width(rng, open / 2);
            if let Some(line) = dig(canvas, mine, &[(start, 0)], |p| goal[p], width) {
                mine.runs.push(line);
            }
        }
    }
}

/// Dead-end headings off the galleries, three to eight cells into the rock and touching nothing
/// else on the way; now and then rubble lies at the face.
fn headings(canvas: &mut Canvas, rng: &mut Rng, mine: &mut Mine) {
    let rubble = canvas.content.terrain_id("rubble");
    let (w, h) = (canvas.width(), canvas.height());
    let want = (w * h / 600).max(2) as usize;
    let from: Vec<Pos> = (mine.haulage.iter().chain(&mine.runs))
        .flatten()
        .copied()
        .collect();
    let mut made = 0;
    for _ in 0..want * 6 {
        if made == want {
            break;
        }
        let (Some(&start), dir) = (rng.pick(&from), CARDINALS[rng.index(4)]) else {
            return;
        };
        let len = rng.range(3, 8);
        let sides = match dir {
            Dir::N | Dir::S => [Dir::W, Dir::E],
            _ => [Dir::N, Dir::S],
        };
        let mut cells = Vec::new();
        let mut p = start;
        for _ in 0..len {
            let q = p.step(dir);
            let clear = diggable(canvas, mine, q)
                && sides.iter().all(|s| diggable(canvas, mine, q.step(*s)))
                && diggable(canvas, mine, q.step(dir));
            if !clear {
                break;
            }
            cells.push(q);
            p = q;
        }
        if cells.len() < 3 {
            continue;
        }
        for &q in &cells {
            carve(canvas, mine, q);
        }
        if let (Some(rubble), Some(&face)) = (rubble, cells.last())
            && rng.chance(50)
        {
            canvas.set(face, rubble);
        }
        made += 1;
    }
}

/// Worked chambers beside the galleries and the stopes, each behind a wall of rock with one way
/// in: small near the top, wide the more open.
fn chambers(canvas: &mut Canvas, rng: &mut Rng, mine: &mut Mine, open: u32) {
    let (w, h) = (canvas.width(), canvas.height());
    let open = open as i32;
    let target = (w * h / (mine.p.chamber_area + 3 * open)).clamp(3, 40) as usize;
    let galleries: Vec<Pos> = (canvas.cells())
        .filter(|p| mine.worked[*p] && canvas.get(*p) == canvas.pal.floor)
        .collect();
    let door_chance = 40 - open * 3 / 10;
    for _ in 0..target * 30 {
        if mine.chambers.len() >= target {
            break;
        }
        let (Some(&g), d) = (rng.pick(&galleries), CARDINALS[rng.index(4)]) else {
            return;
        };
        let (iw, ih) = (rng.range(3, 5 + open / 7), rng.range(3, 4 + open / 20));
        let door = g.step(d);
        let (min, max) = match d {
            Dir::N | Dir::S => {
                let x0 = door.x - rng.range(0, iw - 1);
                let (y0, y1) = match d {
                    Dir::N => (door.y - ih, door.y - 1),
                    _ => (door.y + 1, door.y + ih),
                };
                (Pos::new(x0, y0), Pos::new(x0 + iw - 1, y1))
            }
            _ => {
                let y0 = door.y - rng.range(0, ih - 1);
                let (x0, x1) = match d {
                    Dir::W => (door.x - iw, door.x - 1),
                    _ => (door.x + 1, door.x + iw),
                };
                (Pos::new(x0, y0), Pos::new(x1, y0 + ih - 1))
            }
        };
        // The chamber with its walls on untouched rock, and a cell from any other.
        let ring = |k: i32| {
            (min.y - k..=max.y + k)
                .flat_map(move |y| (min.x - k..=max.x + k).map(move |x| Pos::new(x, y)))
        };
        let fits = ring(1).all(|p| diggable(canvas, mine, p))
            && ring(2).all(|p| !mine.walled.get(p).copied().unwrap_or(false));
        if !fits {
            continue;
        }
        for p in ring(1) {
            mine.walled[p] = true;
        }
        let chamber = Chamber {
            min,
            max,
            door,
            out: d.opposite(),
        };
        for p in chamber.cells() {
            carve(canvas, mine, p);
        }
        carve(canvas, mine, door);
        if rng.chance(door_chance.max(0) as u32) {
            let t = match rng.below(3) {
                0 => canvas.pal.door_open,
                _ => canvas.pal.door_closed,
            };
            canvas.set(door, t);
        }
        mine.chambers.push(chamber);
    }
}

/// The natural hollows: cellular-automata caverns inside a few ellipses, the more and the bigger
/// the more open; never in a chamber, a vault, or a lode.
fn hollows(canvas: &mut Canvas, rng: &mut Rng, mine: &mut Mine, open: u32) {
    let (w, h) = (canvas.width(), canvas.height());
    let count = open as i32 * w * h / (100 * mine.p.hollow_area);
    if count == 0 {
        return;
    }
    let mut cave = Grid::new(w, h, false);
    for p in canvas.cells() {
        if canvas.is_inner(p) && !rng.chance(mine.p.hollow_rock) {
            cave[p] = true;
        }
    }
    for _ in 0..mine.p.smoothing {
        let next: Vec<bool> = (cave.iter())
            .map(|(p, &o)| {
                let rock = (Dir::ALL.iter())
                    .filter(|d| !cave.get(p.step(**d)).copied().unwrap_or(false))
                    .count();
                canvas.is_inner(p) && !(rock >= 5 || (!o && rock >= 4))
            })
            .collect();
        cave = Grid::from_vec(w, h, next);
    }
    let (rx, ry) = (4 + open as i32 / 7, 2 + open as i32 / 14);
    for _ in 0..count {
        let (ax, ay) = (rng.range(rx / 2 + 1, rx), rng.range(ry / 2 + 1, ry));
        let c = Pos::new(rng.range(1, w - 2), rng.range(1, h - 2));
        for y in c.y - ay..=c.y + ay {
            for x in c.x - ax..=c.x + ax {
                let p = Pos::new(x, y);
                let (dx, dy) = (i64::from(x - c.x), i64::from(y - c.y));
                let (ax, ay) = (i64::from(ax), i64::from(ay));
                let inside = (dx * ay).pow(2) + (dy * ax).pow(2) <= (ax * ay).pow(2);
                if inside && cave.get(p) == Some(&true) && diggable(canvas, mine, p) {
                    canvas.set(p, canvas.pal.floor);
                    mine.hollow[p] = true;
                }
            }
        }
    }
}

/// Joins every part of the level cut off from the shaft to it by a tunnel, or fills a tiny pocket
/// in; `None` if a part cannot be reached.
fn join_all(canvas: &mut Canvas, mine: &mut Mine) -> Option<()> {
    let (w, h) = (canvas.width(), canvas.height());
    let root = canvas.up?;
    for _ in 0..400 {
        let main = flood(w, h, root, |p| canvas.is_passable(p));
        let Some(stray) = canvas.cells().find(|p| canvas.is_passable(*p) && !main[*p]) else {
            return Some(());
        };
        let part = flood(w, h, stray, |p| canvas.is_passable(p));
        let cells: Vec<Pos> = part.iter().filter(|(_, r)| **r).map(|(p, _)| p).collect();
        if cells.len() < mine.p.min_pocket && !cells.iter().any(|p| canvas.is_stamped(*p)) {
            for p in cells {
                canvas.set(p, canvas.pal.void);
                mine.hollow[p] = false;
                mine.worked[p] = false;
                mine.stope[p] = false;
            }
            continue;
        }
        let starts: Vec<(Pos, u32)> = cells.iter().map(|p| (*p, 0)).collect();
        let cost = |p: Pos| {
            if part[p] {
                Some(1)
            } else if !canvas.is_inner(p) || canvas.is_stamped(p) || mine.walled[p] {
                None
            } else if canvas.get(p) == canvas.pal.void {
                Some(2)
            } else {
                canvas.is_walkable(p).then_some(1)
            }
        };
        let path = cheapest_path(w, h, &starts, cost, |p| main[p], 4)?;
        for p in path {
            if !part[p] && !main[p] {
                carve(canvas, mine, p);
            }
        }
    }
    None
}

/// The down staircase (if needed) in a stope, among the farthest from the `<` by walking: a
/// roomy spot of a stope if one has any, else any free cell of one, else any roomy spot.
fn place_down(canvas: &mut Canvas, rng: &mut Rng, mine: &Mine, needs: Needs) -> Option<()> {
    if !needs.down {
        return Some(());
    }
    let up = canvas.up?;
    let dist = distances(canvas.width(), canvas.height(), up, |p| {
        canvas.is_passable(p)
    });
    let reached = |p: &Pos| dist[*p] != u32::MAX;
    let stope = |p: &Pos| mine.stope[*p];
    let sets: [Vec<Pos>; 3] = [
        (canvas.cells())
            .filter(|p| stope(p) && reached(p) && canvas.is_open_area(*p))
            .collect(),
        (canvas.cells())
            .filter(|p| stope(p) && reached(p) && canvas.is_free_floor(*p))
            .collect(),
        (canvas.cells())
            .filter(|p| reached(p) && canvas.is_open_area(*p))
            .collect(),
    ];
    let cells = sets.into_iter().find(|s| !s.is_empty())?;
    let far = cells.iter().map(|p| dist[*p]).max()?;
    let candidates: Vec<Pos> = (cells.into_iter())
        .filter(|p| u64::from(dist[*p]) * 10 >= u64::from(far) * 7)
        .collect();
    let down = *rng.pick(&candidates)?;
    canvas.place_stairs(down, StairsDir::Down);
    Some(())
}

/// Lava pools and channels (see the module docs), about one cell for every `lava_share`
/// walkable cells at `lava` 100. The rock beside a feature opens into banks of floor (a natural
/// hollow round it); banks cut off from the up staircase are rock again, and a feature that
/// cuts anything else off is undone.
fn lava(canvas: &mut Canvas, rng: &mut Rng, mine: &mut Mine, lava: u8, up: Pos) {
    let Some(molten) = canvas.content.terrain_id("lava") else {
        return;
    };
    if lava == 0 {
        return;
    }
    let walkable = canvas.cells().filter(|p| canvas.is_walkable(*p)).count() as i64;
    let mut budget = walkable * i64::from(lava) / (100 * mine.p.lava_share);
    let stairs: Vec<Pos> = [canvas.up, canvas.down].into_iter().flatten().collect();
    let near_stairs = |p: Pos| stairs.iter().any(|s| s.chebyshev(p) <= mine.p.lava_stairs);
    let free = |canvas: &Canvas, mine: &Mine, p: Pos| {
        canvas.is_inner(p)
            && !canvas.is_stamped(p)
            && !mine.worked[p]
            && !mine.walled[p]
            && !mine.lode[p]
            && !canvas.objects.contains_key(&p)
            && !near_stairs(p)
            && (canvas.get(p) == canvas.pal.void || canvas.is_free_floor(p))
    };
    // Where lava wells up: the hollows' floor, and the rock beside the galleries.
    let seeds: Vec<Pos> = (canvas.cells())
        .filter(|&p| free(canvas, mine, p))
        .filter(|&p| mine.hollow[p] || CARDINALS.iter().any(|d| canvas.is_walkable(p.step(*d))))
        .collect();
    let lava = i32::from(lava);
    for _ in 0..mine.p.lava_tries {
        if budget < i64::from(mine.p.min_pool) {
            break;
        }
        let Some(&start) = rng.pick(&seeds) else {
            return;
        };
        let mut laid: Vec<(Pos, TerrainId)> = Vec::new();
        let mut lay = |canvas: &mut Canvas, mine: &Mine, p: Pos| {
            if free(canvas, mine, p) {
                laid.push((p, canvas.get(p)));
                canvas.set(p, molten);
            }
        };
        if rng.chance((lava - 30).max(0) as u32) {
            // A channel: a wandering line across the level, wider the more lava.
            let reach = lava / 45;
            let len = rng.range(12, 12 + lava / 2);
            let heading = rng.index(8);
            let mut p = start;
            for _ in 0..len {
                for dy in -reach..=reach {
                    for dx in -reach..=reach {
                        if dx * dx + dy * dy <= reach * reach {
                            lay(canvas, mine, Pos::new(p.x + dx, p.y + dy));
                        }
                    }
                }
                let veer = match rng.below(10) {
                    0 | 1 => 7,
                    2 | 3 => 1,
                    _ => 0,
                };
                p = p.step(Dir::ALL[(heading + veer) % 8]);
                if !canvas.is_inner(p) {
                    break;
                }
            }
        } else {
            // A pool grown from its seed.
            let size = rng
                .range(mine.p.min_pool, mine.p.min_pool + lava / 4)
                .min(budget as i32);
            let mut frontier = vec![start];
            let mut count = 0;
            while count < size && !frontier.is_empty() {
                let p = frontier.swap_remove(rng.index(frontier.len()));
                if free(canvas, mine, p) {
                    lay(canvas, mine, p);
                    count += 1;
                    frontier.extend(CARDINALS.map(|d| p.step(d)));
                }
            }
        }
        // Its banks.
        let mut banks = Vec::new();
        for &(p, _) in &laid {
            for q in Dir::ALL.map(|d| p.step(d)) {
                if diggable(canvas, mine, q) && !near_stairs(q) {
                    canvas.set(q, canvas.pal.floor);
                    banks.push(q);
                }
            }
        }
        let reached = flood(canvas.width(), canvas.height(), up, |p| {
            canvas.is_passable(p)
        });
        for &q in &banks {
            if !reached[q] {
                canvas.set(q, canvas.pal.void);
            }
        }
        let cut_off = canvas.cells().any(|p| !reached[p] && canvas.is_passable(p));
        if cut_off {
            for q in banks {
                canvas.set(q, canvas.pal.void);
            }
            for (p, t) in laid.into_iter().rev() {
                canvas.set(p, t);
            }
        } else {
            budget -= laid.len() as i64;
            for q in banks.into_iter().filter(|q| reached[*q]) {
                mine.hollow[q] = true;
            }
        }
    }
    // Lava out of sight of any floor is rock again: it must touch walkable ground, or lava that
    // does.
    let touches = |canvas: &Canvas, p: Pos| Dir::ALL.iter().any(|d| canvas.is_walkable(p.step(*d)));
    let hidden: Vec<Pos> = (canvas.cells())
        .filter(|&p| canvas.get(p) == molten && !touches(canvas, p))
        .filter(|&p| {
            !(Dir::ALL.iter())
                .map(|d| p.step(*d))
                .any(|q| canvas.get(q) == molten && touches(canvas, q))
        })
        .collect();
    for p in hidden {
        canvas.set(p, canvas.pal.void);
    }
}

/// Torches in two opposite corners of the station, through the placement step, and in the
/// corners of most chambers (one in a small chamber, two in opposite corners of a big one; a lamp
/// where no corner is free), lamps along the galleries and the stopes, and patches of glowing
/// fungus in the hollows.
fn light(canvas: &mut Canvas, rng: &mut Rng, mine: &Mine, site: &MineFloor) {
    let (min, max) = site.station;
    let corners = [min, Pos::new(max.x, min.y), max, Pos::new(min.x, max.y)];
    for c in [corners[0], corners[2]] {
        if canvas.is_free_floor(c)
            && let Some(at) = place::blocking(canvas, c, |q| corners.contains(&q))
            && canvas.is_free_floor(at)
        {
            canvas.set(at, canvas.pal.sconce);
        }
    }
    for chamber in &mine.chambers {
        if !rng.chance(mine.p.lit_chance) {
            continue;
        }
        let (min, max) = (chamber.min, chamber.max);
        let want = if (max.x - min.x + 1) * (max.y - min.y + 1) < 24 {
            1
        } else {
            2
        };
        let corners = [min, Pos::new(max.x, min.y), max, Pos::new(min.x, max.y)];
        let front = chamber.door.step(chamber.out.opposite());
        let first = rng.index(4);
        let mut placed = 0;
        for c in [0, 2, 1, 3].map(|k| corners[(first + k) % 4]) {
            if placed < want && canvas.is_free_floor(c) && c != front {
                canvas.set(c, canvas.pal.sconce);
                placed += 1;
            }
        }
        if placed == 0 {
            let spots: Vec<Pos> = (chamber.cells())
                .filter(|p| canvas.is_free_floor(*p) && *p != front)
                .collect();
            if let Some(&p) = rng.pick(&spots) {
                canvas.lights.insert(p, canvas.pal.lamp);
            }
        }
    }
    let stope_lines = mine.stopes.iter().map(|(_, line)| line);
    for run in (mine.haulage.iter()).chain(&mine.runs).chain(stope_lines) {
        for p in run
            .iter()
            .skip(mine.p.lamp_every / 2)
            .step_by(mine.p.lamp_every)
        {
            if rng.chance(50) && canvas.is_free_floor(*p) {
                canvas.lights.insert(*p, canvas.pal.lamp);
            }
        }
    }
    let hollow: Vec<Pos> = (canvas.cells())
        .filter(|p| mine.hollow[*p] && canvas.is_free_floor(*p))
        .collect();
    let fungus = canvas.pal.fungus;
    for _ in 0..hollow.len() / 80 {
        let Some(&p) = rng.pick(&hollow) else { break };
        if !canvas.is_free_floor(p) {
            continue;
        }
        canvas.set(p, fungus);
        for _ in 0..rng.below(4) {
            let q = p.step(Dir::ALL[rng.index(Dir::ALL.len())]);
            if mine.hollow.get(q) == Some(&true) && canvas.is_free_floor(q) {
                canvas.set(q, fungus);
            }
        }
    }
}

/// Two to four creatures, away from the arrival point, walking out and back.
fn patrols(canvas: &mut Canvas, rng: &mut Rng, up: Pos, needs: Needs) {
    if needs.creatures.is_empty() {
        return;
    }
    let (w, h) = (canvas.width(), canvas.height());
    let dist = distances(w, h, up, |p| canvas.is_passable(p));
    let want = rng.range(2, 4);
    let mut placed = 0;
    for _ in 0..60 {
        if placed == want {
            break;
        }
        let start = Pos::new(rng.range(1, w - 2), rng.range(1, h - 2));
        if !canvas.is_free_floor(start) || dist[start] == u32::MAX || dist[start] < 12 {
            continue;
        }
        let len = rng.range(4, 10);
        let Some(route) = out_and_back(rng, start, len, |p| canvas.is_walkable(p)) else {
            continue;
        };
        let Some(&creature) = rng.pick(needs.creatures) else {
            return;
        };
        if canvas.add_patrol(creature, start, route) {
            placed += 1;
        }
    }
}

/// Locks the way into up to `max_locked` chambers (none with a staircase) with the lock `key`
/// opens, and leaves the key on a free cell of a chamber not locked, so the player can always
/// reach it. A doorway or an open door becomes a closed door to be locked.
fn lock_chambers(canvas: &mut Canvas, rng: &mut Rng, mine: &Mine, key: ObjectId) {
    let lock = match canvas.content.object(key).key {
        Some(Key::Lock(ref id)) => Lock::new(Some(id)),
        _ => Lock::new(None),
    };
    let stairs = [canvas.up, canvas.down];
    let mut candidates: Vec<usize> = (0..mine.chambers.len())
        .filter(|&i| {
            !stairs
                .iter()
                .flatten()
                .any(|p| mine.chambers[i].contains(*p))
        })
        .collect();
    rng.shuffle(&mut candidates);
    let count = rng.range(0, mine.p.max_locked as i32) as usize;
    let locked: Vec<usize> = candidates.into_iter().take(count).collect();
    if locked.is_empty() {
        return;
    }
    let spots: Vec<Pos> = (0..mine.chambers.len())
        .filter(|i| !locked.contains(i))
        .flat_map(|i| {
            let c = mine.chambers[i];
            let front = c.door.step(c.out.opposite());
            c.cells().filter(move |p| *p != front)
        })
        .filter(|p| canvas.is_free_floor(*p) && !canvas.objects.contains_key(p))
        .collect();
    let Some(&at) = rng.pick(&spots) else {
        return;
    };
    canvas.objects.insert(at, vec![Stack::one(key)]);
    for i in locked {
        let door = mine.chambers[i].door;
        canvas.set(door, canvas.pal.door_closed);
        canvas.locks.insert(door, lock.clone());
    }
}

/// Chambers may be special, each with the content's chance: the chamber with its walls and way
/// in, its effect's floor over its own.
fn special_rooms(canvas: &mut Canvas, rng: &mut Rng, mine: &Mine) {
    for chamber in &mine.chambers {
        if !special::roll(canvas, rng) {
            continue;
        }
        let (min, max) = (chamber.min.step(Dir::NW), chamber.max.step(Dir::SE));
        let floor = (chamber.cells()).filter(|p| canvas.is_walkable(*p)).count();
        let doors = [chamber.door];
        // A sealed room (a greater treasure room) is a box of its own in the rock
        // (`treasury.rs`).
        let sealable = |e: &RoomEffectDef| {
            (e.secret_doors.is_none() || super::treasury::fits_room(canvas, (min, max), &doors))
                && (e.sealed.is_none() || super::treasury::fits_box(canvas, e))
        };
        let Some((effect, whole)) = special::pick(canvas, rng, floor, sealable) else {
            continue;
        };
        if canvas.content.room_effect(effect).sealed.is_some() {
            super::treasury::stamp(canvas, rng, effect);
            continue;
        }
        special::place(canvas, rng, SpecialRoom::rect(effect, min, max), whole);
    }
}

/// Chambers not locked may become a shop, rarely and last of all (`shop.rs`).
fn shops(canvas: &mut Canvas, rng: &mut Rng, mine: &Mine) {
    let candidates: Vec<shop::Candidate> = (mine.chambers.iter())
        .filter(|c| !canvas.locks.contains_key(&c.door))
        .map(|c| shop::Candidate {
            min: c.min,
            max: c.max,
            door: c.door,
            out: c.out,
        })
        .collect();
    shop::place(canvas, rng, &candidates);
}

/// Timber sets along the haulage, and along some of the other galleries (three in four at
/// openness 0, fewer the more open): on every third cell where a gallery runs straight and at
/// most three wide, a prop of `timber_wall` in the rock either side.
fn timber(canvas: &mut Canvas, rng: &mut Rng, mine: &Mine, open: u32) {
    let Some(timber) = canvas.content.terrain_id("timber_wall") else {
        return;
    };
    let chance = 75u32.saturating_sub(open * 6 / 10);
    let rock = |canvas: &Canvas, q: Pos| {
        canvas.get(q) == canvas.pal.void
            && !canvas.is_stamped(q)
            && canvas.is_inner(q)
            && !mine.lode[q]
    };
    let runs = (mine.haulage.iter().map(|r| (r, true))).chain(mine.runs.iter().map(|r| (r, false)));
    for (run, haulage) in runs {
        if !haulage && !rng.chance(chance) {
            continue;
        }
        let offset = rng.index(3);
        for i in (offset.max(1)..run.len().saturating_sub(1)).step_by(3) {
            let (a, p, b) = (run[i - 1], run[i], run[i + 1]);
            let across = if a.y == p.y && b.y == p.y {
                [Dir::N, Dir::S]
            } else if a.x == p.x && b.x == p.x {
                [Dir::W, Dir::E]
            } else {
                continue;
            };
            // The gallery's width here: floor out to the rock either side.
            let mut wide = 1;
            let ends = across.map(|d| {
                let mut q = p.step(d);
                while canvas.is_walkable(q) && wide <= 3 {
                    wide += 1;
                    q = q.step(d);
                }
                q
            });
            if wide <= 3 && canvas.is_walkable(p) && ends.iter().all(|q| rock(canvas, *q)) {
                for q in ends {
                    canvas.set(q, timber);
                }
            }
        }
    }
}
