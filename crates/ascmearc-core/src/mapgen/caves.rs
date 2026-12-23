//! Caves: cellular-automata caverns, or branching ones (`growth = "branching"`).
//!
//! 1. The cave grows one of two ways (`CavesParams::growth`):
//!    - **automata** (the default): random noise (55 % floor), smoothed five times with the 4-5
//!      rule: a cell becomes rock with at least five rock neighbors and stays rock with at least
//!      four;
//!    - **branching** (`growth.rs`): a few seeds grown one cell at a time, the tips of branches
//!      weighing more than their flanks, until the cave covers `cover` percent of the inner
//!      area; then each piece is joined to the largest by the cheapest tunnel. Thin, forking
//!      passages, one wide, with many dead ends.
//!    - **regions** (`voronoi/caves.rs`): round the stairs the floor is given, with its vaults;
//!      steps 2, 3, and 5 are not for it.
//! 2. Keep the largest 4-connected cave; everything else is rock. Too small a cave is a failed
//!    attempt.
//! 3. Stamp the vaults the branch level names (each for certain: where no rock is left big
//!    enough, the spot that takes the least of the cave is filled with rock first; else the
//!    attempt fails), then perhaps one or two others, into solid rock (a random spot among all that fit)
//!    and tunnel from each entrance to the cave.
//! 4. A few pools of shallow water.
//! 5. The up staircase in a roomy spot (on a branching cave, a dead end); the down staircase in
//!    such a spot far from it (by walking distance).
//! 6. Light: a lamp beside the up staircase, lamps scattered over about half of the 16×16 blocks,
//!    and patches of faintly glowing fungus.
//! 7. A few creatures patrolling out and back along random walks.
//! 8. Now and then a chamber away from the arrival is special (`special.rs`): a blob of floor.

use super::connect::{cheapest_path, distances, flood, walks};
use super::growth::{self, Branching};
use super::stairs::Given;
use super::{Canvas, Needs, out_and_back, special, vault, voronoi};
use crate::content::{CavesParams, Growth, StairsDir, Vault};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;

// The tunables are [`CavesParams`] (`content/generator.rs`, `data/generators.toml`); the
// helpers others share (`light`) take theirs as arguments.

pub(super) fn build(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (needs, given): (Needs, Option<&Given>),
    p: &CavesParams,
) -> Option<()> {
    let up = if p.growth == Growth::Regions {
        voronoi::caves::build(canvas, rng, (needs, given?), p)?;
        if !p.one_way {
            pools(canvas, rng);
        }
        canvas.up?
    } else {
        whole(canvas, rng, needs, p)?
    };
    light(canvas, rng, up, p.lamp_block);
    patrols(canvas, rng, up, needs);
    special::cave_rooms(canvas, rng, up);
    Some(())
}

/// Steps 1 to 5: one cave over the whole floor, by the automata or by branching. The way up.
fn whole(canvas: &mut Canvas, rng: &mut Rng, needs: Needs, p: &CavesParams) -> Option<Pos> {
    let branching = p.growth == Growth::Branching;
    match branching {
        false => {
            noise(canvas, rng, p.rock);
            for _ in 0..p.smoothing {
                smooth(canvas);
            }
        }
        true => branch(canvas, rng, p),
    }
    let least = if branching { p.cover } else { p.min_cave };
    keep_largest_cave(canvas, least)?;
    for v in vault::named(canvas, needs.vaults) {
        if vault::spots(canvas, v).is_empty() {
            make_room(canvas, rng, v, least)?;
        }
        if place_vaults(canvas, rng, &[v], 1, p.max_tunnel) < 1 {
            return None;
        }
    }
    let vaults = random_vaults(rng, p);
    let shuffled = vault::shuffled(canvas, rng);
    place_vaults(canvas, rng, &shuffled, vaults, p.max_tunnel);
    pools(canvas, rng);
    match branching {
        false => place_stairs(canvas, rng, needs, |c, q| c.is_open_area(q)),
        true => place_stairs(canvas, rng, needs, dead_end),
    }
}

/// How many vaults a floor gets besides those it names.
pub(super) fn random_vaults(rng: &mut Rng, p: &CavesParams) -> usize {
    if rng.chance(p.vault_chance) {
        1 + usize::from(rng.chance(p.second_vault_chance))
    } else {
        0
    }
}

fn noise(canvas: &mut Canvas, rng: &mut Rng, rock: u32) {
    for p in canvas.cells() {
        if canvas.is_inner(p) && !rng.chance(rock) {
            canvas.set(p, canvas.pal.floor);
        }
    }
}

/// The branching cave: `p.seeds` seeds grown (`growth.rs`) until they cover `p.cover` percent
/// of the inner area, every piece then joined to the largest.
fn branch(canvas: &mut Canvas, rng: &mut Rng, p: &CavesParams) {
    let (w, h) = (canvas.width(), canvas.height());
    let mut open = Grid::new(w, h, false);
    let inner = |q: Pos| canvas.is_inner(q);
    // Rounded up, so the grown cave passes `keep_largest_cave`'s share.
    let cells = ((canvas.inner_area() * p.cover + 99) / 100) as usize;
    let seeded = growth::seed(&mut open, inner, p.seeds, |n| rng.below(n));
    let how = Branching { tip: p.tip_weight };
    growth::grow(&mut open, inner, cells - seeded.min(cells), how, |n| {
        rng.below(n)
    });
    for (q, o) in open.iter() {
        if *o {
            canvas.set(q, canvas.pal.floor);
        }
    }
    join_pieces(canvas);
}

/// Joins every piece of the cave to the largest, one at a time in row order, each by the cheapest
/// tunnel (straight, as `cheapest_path` prefers) from it to the largest through rock.
fn join_pieces(canvas: &mut Canvas) {
    loop {
        let pieces = pieces(canvas);
        let Some(main) = largest(&pieces) else { return };
        let Some((_, other)) = (pieces.iter().enumerate()).find(|(i, _)| *i != main) else {
            return;
        };
        let starts: Vec<(Pos, u32)> = (other.1.iter())
            .filter(|(_, o)| **o)
            .map(|(q, _)| (q, 0))
            .collect();
        let goal = &pieces[main].1;
        let cost = |q: Pos| canvas.is_inner(q).then_some(1);
        let (w, h) = (canvas.width(), canvas.height());
        let Some(path) = cheapest_path(w, h, &starts, cost, |q| goal[q], 1) else {
            return;
        };
        for q in path {
            if canvas.is_rock(q) {
                canvas.set(q, canvas.pal.floor);
            }
        }
    }
}

/// A free floor cell with one passable cell among its eight neighbours: a branch's end.
fn dead_end(canvas: &Canvas, p: Pos) -> bool {
    canvas.is_free_floor(p)
        && Dir::ALL
            .iter()
            .filter(|d| canvas.is_passable(p.step(**d)))
            .count()
            == 1
}

fn smooth(canvas: &mut Canvas) {
    let next: Vec<(Pos, bool)> = canvas
        .cells()
        .filter(|p| canvas.is_inner(*p))
        .map(|p| {
            let rock = Dir::ALL
                .iter()
                .filter(|d| canvas.is_rock(p.step(**d)))
                .count();
            (p, rock >= 5 || (canvas.is_rock(p) && rock >= 4))
        })
        .collect();
    for (p, rock) in next {
        let t = if rock {
            canvas.pal.void
        } else {
            canvas.pal.floor
        };
        canvas.set(p, t);
    }
}

/// Fills every cave but the largest; `None` if even that one covers less than `min` percent of
/// the inner area.
pub(super) fn keep_largest_cave(canvas: &mut Canvas, min: i32) -> Option<()> {
    let floor = canvas.pal.floor;
    let mut pieces = pieces(canvas);
    let (size, keep) = pieces.swap_remove(largest(&pieces)?);
    if (size as i32) * 100 < canvas.inner_area() * min {
        return None;
    }
    for p in canvas.cells() {
        if canvas.get(p) == floor && !keep[p] {
            canvas.set(p, canvas.pal.void);
        }
    }
    Some(())
}

/// The 4-connected pieces of plain floor, each with its size, in row order of their first cells.
fn pieces(canvas: &Canvas) -> Vec<(usize, Grid<bool>)> {
    let (w, h) = (canvas.width(), canvas.height());
    let floor = canvas.pal.floor;
    let mut claimed = Grid::new(w, h, false);
    let mut pieces = Vec::new();
    for p in canvas.cells() {
        if claimed[p] || canvas.get(p) != floor {
            continue;
        }
        let region = flood(w, h, p, |q| canvas.get(q) == floor);
        let size = region.cells().iter().filter(|r| **r).count();
        for (q, r) in region.iter() {
            if *r {
                claimed[q] = true;
            }
        }
        pieces.push((size, region));
    }
    pieces
}

/// The index of the largest piece, the first of those as large.
fn largest(pieces: &[(usize, Grid<bool>)]) -> Option<usize> {
    let most = pieces.iter().map(|(s, _)| *s).max()?;
    pieces.iter().position(|(s, _)| *s == most)
}

/// Makes room for a vault the level names when no rock is left big enough to hold it: fills
/// the spot that takes the least of the cave (a random one of those) with rock, the vault and its
/// ring, then keeps the largest cave again, as the fill may cut a corner of it off. Only a
/// spot whose ring lies inside the floor's outline is taken (`Canvas::is_inner`). `None` if every
/// spot touches a stamped cell, or the cave left covers less than `min` percent.
pub(super) fn make_room(canvas: &mut Canvas, rng: &mut Rng, v: &Vault, min: i32) -> Option<()> {
    let (w, h) = (v.width(), v.height());
    let ring = |at: Pos| {
        (at.y - 1..=at.y + h).flat_map(move |y| (at.x - 1..=at.x + w).map(move |x| Pos::new(x, y)))
    };
    let mut best = Vec::new();
    let mut least = usize::MAX;
    for y in 2..=canvas.height() - 2 - h {
        for x in 2..=canvas.width() - 2 - w {
            let at = Pos::new(x, y);
            // Outside the floor's outline is no room to make (`vault::fits` refuses it).
            if ring(at).any(|p| canvas.is_stamped(p) || !canvas.is_inner(p)) {
                continue;
            }
            let open = ring(at)
                .filter(|p| canvas.get(*p) != canvas.pal.void)
                .count();
            if open < least {
                (least, best) = (open, Vec::new());
            }
            if open == least {
                best.push(at);
            }
        }
    }
    let at = *rng.pick(&best)?;
    for p in ring(at).collect::<Vec<_>>() {
        canvas.set(p, canvas.pal.void);
    }
    keep_largest_cave(canvas, min)
}

/// Stamps up to `count` of `vaults`, in order, into solid rock, each joined to the cave by a
/// tunnel from every entrance; returns how many it stamped.
pub(super) fn place_vaults(
    canvas: &mut Canvas,
    rng: &mut Rng,
    vaults: &[&Vault],
    count: usize,
    max_tunnel: usize,
) -> usize {
    let mut placed = 0;
    for &v in vaults {
        if placed == count {
            break;
        }
        let v = vault::turned(v, rng);
        let spots = vault::spots(canvas, &v);
        for _ in 0..8 {
            let Some(&at) = rng.pick(&spots) else { break };
            let inside = |p: Pos| {
                p.x >= at.x && p.y >= at.y && p.x < at.x + v.width() && p.y < at.y + v.height()
            };
            let tunnels: Option<Vec<Vec<Pos>>> = v
                .entrances
                .iter()
                .map(|(door, out)| {
                    let start = Pos::new(at.x + door.x, at.y + door.y).step(*out);
                    tunnel(canvas, start, inside, max_tunnel)
                })
                .collect();
            let Some(tunnels) = tunnels else { continue };
            vault::stamp(canvas, &v, at);
            for p in tunnels.into_iter().flatten() {
                if canvas.is_rock(p) {
                    canvas.set(p, canvas.pal.floor);
                }
            }
            placed += 1;
            break;
        }
    }
    placed
}

/// The cells from `start` through rock to the nearest open cave cell (at most `max_tunnel` long),
/// never entering cells `avoid` accepts or stamped ones.
fn tunnel(
    canvas: &Canvas,
    start: Pos,
    avoid: impl Fn(Pos) -> bool,
    max_tunnel: usize,
) -> Option<Vec<Pos>> {
    let open = |p: Pos| canvas.is_walkable(p) && !canvas.is_stamped(p);
    let cost = |p: Pos| {
        if !canvas.is_inner(p) || canvas.is_stamped(p) || avoid(p) {
            None
        } else if canvas.is_rock(p) {
            Some(2)
        } else {
            open(p).then_some(1)
        }
    };
    let path = cheapest_path(
        canvas.width(),
        canvas.height(),
        &[(start, 0)],
        cost,
        open,
        1,
    )?;
    (path.len() <= max_tunnel).then_some(path)
}

/// One to three pools of shallow water grown from random floor cells, none beside stairs that stand
/// already: the arrival's lamp needs dry floor there ([`light`]).
pub(super) fn pools(canvas: &mut Canvas, rng: &mut Rng) {
    let (w, h) = (canvas.width(), canvas.height());
    let count = rng.range(1, 3) * ((w * h) / 7200).max(1);
    let stairs = [canvas.up, canvas.down];
    let dry = |canvas: &Canvas, p: Pos| {
        canvas.is_free_floor(p) && stairs.iter().flatten().all(|s| s.chebyshev(p) > 1)
    };
    for _ in 0..count {
        let seed = (0..30)
            .map(|_| Pos::new(rng.range(1, w - 2), rng.range(1, h - 2)))
            .find(|p| dry(canvas, *p));
        let Some(seed) = seed else { continue };
        let size = rng.range(5, 18);
        let mut frontier = vec![seed];
        let mut filled = 0;
        while filled < size && !frontier.is_empty() {
            let p = frontier.swap_remove(rng.index(frontier.len()));
            if !dry(canvas, p) {
                continue;
            }
            canvas.set(p, canvas.pal.water);
            filled += 1;
            frontier.extend(super::CARDINALS.map(|d| p.step(d)));
        }
    }
}

/// The up staircase in a random spot `spot` accepts (a roomy one: `Canvas::is_open_area`); the
/// down staircase (if needed) in such a spot among the farthest by walking distance. Returns the
/// up staircase.
pub(super) fn place_stairs(
    canvas: &mut Canvas,
    rng: &mut Rng,
    needs: Needs,
    spot: impl Fn(&Canvas, Pos) -> bool,
) -> Option<Pos> {
    let up = place_up(canvas, rng, &spot)?;
    if needs.down {
        place_down(canvas, rng, up, spot)?;
    }
    Some(up)
}

/// The up staircase in a random spot `spot` accepts.
pub(super) fn place_up(
    canvas: &mut Canvas,
    rng: &mut Rng,
    spot: impl Fn(&Canvas, Pos) -> bool,
) -> Option<Pos> {
    let roomy: Vec<Pos> = canvas.cells().filter(|p| spot(canvas, *p)).collect();
    let up = *rng.pick(&roomy)?;
    canvas.place_stairs(up, StairsDir::Up);
    Some(up)
}

/// The down staircase in a spot `spot` accepts among the farthest to walk from the `<` at `up`
/// (eight ways, [`walks`]: at least seven tenths of the farthest such spot's walk).
pub(super) fn place_down(
    canvas: &mut Canvas,
    rng: &mut Rng,
    up: Pos,
    spot: impl Fn(&Canvas, Pos) -> bool,
) -> Option<()> {
    let dist = walks(canvas.width(), canvas.height(), up, |p| {
        canvas.is_passable(p)
    });
    let roomy: Vec<(Pos, u32)> = canvas
        .cells()
        .filter(|p| spot(canvas, *p) && dist[*p] != u32::MAX)
        .map(|p| (p, dist[p]))
        .collect();
    let far = roomy.iter().map(|(_, d)| *d).max()?;
    let candidates: Vec<Pos> = roomy
        .into_iter()
        .filter(|(_, d)| u64::from(*d) * 10 >= u64::from(far) * 7)
        .map(|(p, _)| p)
        .collect();
    let down = *rng.pick(&candidates)?;
    canvas.place_stairs(down, StairsDir::Down);
    Some(())
}

pub(super) fn light(canvas: &mut Canvas, rng: &mut Rng, up: Pos, lamp_block: i32) {
    let lamp = canvas.pal.lamp;
    let mut beside: Vec<Pos> = Dir::ALL.iter().map(|d| up.step(*d)).collect();
    rng.shuffle(&mut beside);
    if let Some(p) = beside.into_iter().find(|p| canvas.is_free_floor(*p)) {
        canvas.lights.insert(p, lamp);
    }
    let (w, h) = (canvas.width(), canvas.height());
    for by in (0..h).step_by(lamp_block as usize) {
        for bx in (0..w).step_by(lamp_block as usize) {
            if !rng.chance(50) {
                continue;
            }
            for _ in 0..8 {
                let p = Pos::new(
                    (bx + rng.below(lamp_block as u32) as i32).min(w - 1),
                    (by + rng.below(lamp_block as u32) as i32).min(h - 1),
                );
                if canvas.is_free_floor(p) {
                    canvas.lights.insert(p, lamp);
                    break;
                }
            }
        }
    }
    let fungus = canvas.pal.fungus;
    for _ in 0..(w * h) / 600 {
        let p = Pos::new(rng.range(1, w - 2), rng.range(1, h - 2));
        if !canvas.is_free_floor(p) {
            continue;
        }
        canvas.set(p, fungus);
        for _ in 0..rng.below(4) {
            let q = p.step(Dir::ALL[rng.index(Dir::ALL.len())]);
            if canvas.is_free_floor(q) {
                canvas.set(q, fungus);
            }
        }
    }
}

/// Two to four creatures, away from the arrival point, walking out and back.
pub(super) fn patrols(canvas: &mut Canvas, rng: &mut Rng, up: Pos, needs: Needs) {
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

#[cfg(test)]
#[path = "caves_tests.rs"]
mod tests;
