//! A castle floor's doors (#2694; `mod.rs` step 4): the passage through the towers, each tower's
//! door into the bailey, the ranges' enfilade along the curtain, one to three doors from each run
//! of a range onto its great space, the hall's and the ward's, a few from the wall passage, the
//! vaults' entrances cut through, and a door for any room still unjoined.

use super::site::{BAILEY, INNER, NONE};
use super::{Floor, Kind, door};
use crate::content::CastleSpec;
use crate::content::TerrainId;
use crate::geom::{Dir, Pos};
use crate::mapgen::{CARDINALS, Canvas};
use crate::rng::Rng;

/// The doors (step 4); `None` when a room cannot be joined.
pub(super) fn join(
    canvas: &mut Canvas,
    rng: &mut Rng,
    floor: &mut Floor,
    s: &CastleSpec,
) -> Option<()> {
    let site = floor.site;
    let pal = canvas.pal;
    let gap = pal.floor;
    for t in &site.towers {
        for &(at, into) in &t.openings {
            floor.open(canvas, at, into, gap);
        }
        let faces: Vec<(Pos, Dir)> = (t.faces.iter().copied())
            .filter(|&(at, out)| floor.across(at, out).is_some() && !canvas.is_stamped(at))
            .collect();
        if let Some(&(at, out)) = rng.pick(&faces) {
            let terrain = door(pal, rng, s);
            floor.open(canvas, at, out, terrain);
        }
    }
    let wall = |canvas: &Canvas, p: Pos| canvas.get(p) == canvas.pal.void && !canvas.is_stamped(p);
    let (g0, g1) = floor.great;
    for north in [true, false] {
        // The rooms of a range open into each other along the curtain.
        let range = |floor: &Floor, r: usize| floor.rooms[r].kind == Kind::Range(north);
        let rows: Vec<i32> = match north {
            true => (0..g0).collect(),
            false => (g1 + 1..canvas.height()).rev().collect(),
        };
        let (b0, b1) = site.bailey;
        for x in b0.x..=b1.x {
            let spot = (rows.iter().map(|&y| Pos::new(x, y))).find(|&p| {
                wall(canvas, p)
                    && (floor.across(p, Dir::E))
                        .is_some_and(|(a, b)| range(floor, a) && range(floor, b))
            });
            if let Some(p) = spot {
                let terrain = door(pal, rng, s);
                floor.open(canvas, p, Dir::E, terrain);
            }
        }
        // Each run of them one to three doors onto its great space.
        let (y, into) = if north { (g0, Dir::S) } else { (g1, Dir::N) };
        for run in runs(floor, Kind::Range(north)) {
            let mut spots: Vec<Pos> = (run.iter())
                .flat_map(|&r| (floor.rooms[r].min.x..=floor.rooms[r].max.x).map(move |x| (r, x)))
                .map(|(_, x)| Pos::new(x, y))
                .filter(|&p| wall(canvas, p))
                .filter(|&p| {
                    floor.across(p, into).is_some_and(|(a, b)| {
                        run.contains(&a) && matches!(floor.rooms[b].kind, Kind::Hall | Kind::Ward)
                    })
                })
                .collect();
            spots.dedup();
            let want = rng.range(s.great_doors[0], s.great_doors[1]).max(1);
            spaced(canvas, rng, floor, (&mut spots, 3, want), |rng, _| {
                (into, door(pal, rng, s))
            });
        }
    }
    // The hall and the ward: one door or two between them.
    let mut spots: Vec<Pos> = (g0 + 1..g1)
        .map(|y| Pos::new(floor.split, y))
        .filter(|&p| wall(canvas, p) && floor.across(p, Dir::E).is_some())
        .collect();
    let want = 1 + i32::from(rng.chance(50));
    spaced(canvas, rng, floor, (&mut spots, 3, want), |rng, _| {
        (Dir::E, door(pal, rng, s))
    });
    // A few from the wall passage into the rooms behind it.
    let mut ways: Vec<(Pos, Dir)> = Vec::new();
    for p in canvas.cells() {
        if site.ring[p] != INNER || site.tower_at[p] != NONE || !wall(canvas, p) {
            continue;
        }
        for d in CARDINALS {
            let into = floor.across(p, d);
            if into.is_some_and(|(a, b)| {
                floor.rooms[a].kind == Kind::Passage
                    && matches!(
                        floor.rooms[b].kind,
                        Kind::Range(_) | Kind::Hall | Kind::Ward
                    )
            }) {
                ways.push((p, d));
            }
        }
    }
    let mut spots: Vec<Pos> = ways.iter().map(|w| w.0).collect();
    let want = rng.range(s.wall_doors[0], s.wall_doors[1]);
    spaced(canvas, rng, floor, (&mut spots, 8, want), |rng, p| {
        let d = ways.iter().find(|w| w.0 == p).map_or(Dir::S, |w| w.1);
        (d, door(pal, rng, s))
    });
    join_vaults(canvas, floor)?;
    join_rest(canvas, rng, floor, s)
}

/// The runs of rooms of `kind`: those joined to each other by their own links, each in room
/// order.
fn runs(floor: &Floor, kind: Kind) -> Vec<Vec<usize>> {
    let mine: Vec<usize> = (0..floor.rooms.len())
        .filter(|&i| floor.rooms[i].kind == kind)
        .collect();
    let mut seen = vec![false; floor.rooms.len()];
    let mut runs = Vec::new();
    for &start in &mine {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut run = vec![start];
        let mut i = 0;
        while i < run.len() {
            let r = run[i];
            i += 1;
            for l in &floor.links {
                let other = match (l.room == r, l.corridor == r) {
                    (true, _) => l.corridor,
                    (_, true) => l.room,
                    _ => continue,
                };
                if floor.rooms[other].kind == kind && !seen[other] {
                    seen[other] = true;
                    run.push(other);
                }
            }
        }
        run.sort_unstable();
        runs.push(run);
    }
    runs
}

/// Opens up to `want` of `spots`, drawn one by one, each at least `apart` cells from the last
/// ones opened; `what` gives each its way across and its terrain.
fn spaced(
    canvas: &mut Canvas,
    rng: &mut Rng,
    floor: &mut Floor,
    (spots, apart, want): (&mut Vec<Pos>, i32, i32),
    mut what: impl FnMut(&mut Rng, Pos) -> (Dir, TerrainId),
) {
    let mut made: Vec<Pos> = Vec::new();
    for _ in 0..want {
        spots.retain(|p| made.iter().all(|m| m.chebyshev(*p) >= apart));
        if spots.is_empty() {
            return;
        }
        let p = spots.swap_remove(rng.index(spots.len()));
        let (d, terrain) = what(rng, p);
        if floor.open(canvas, p, d, terrain) {
            made.push(p);
        }
    }
}

/// Cuts each vault entrance through to the room beyond it (a few cells of masonry at most, or
/// up to a doorway already opened).
fn join_vaults(canvas: &mut Canvas, floor: &mut Floor) -> Option<()> {
    for (e, out) in floor.vault_doors.clone() {
        let inside = floor.room_at(e)?;
        let mut path = Vec::new();
        let mut q = e.step(out);
        let beyond = loop {
            // A doorway already opened (a tower's onto the passage) leads into its room.
            let opened = (floor.links.iter()).find(|l| l.at == q).map(|l| l.room);
            match floor.room_at(q).or(opened) {
                Some(r) if r != inside && !canvas.is_stamped(q) => break r,
                _ if path.len() >= 5 || canvas.is_stamped(q) || !canvas.is_inner(q) => {
                    return None;
                }
                _ => path.push(q),
            }
            q = q.step(out);
        };
        for &c in &path {
            canvas.set(c, canvas.pal.floor);
        }
        let at = path.first().copied().unwrap_or(e);
        floor.link(canvas, (inside, beyond), at, out);
    }
    Some(())
}

/// Gives every room nothing joins to the gatehouse a door to a joined neighbour, one at a time
/// (the first such wall in row order); `None` when one has none.
fn join_rest(canvas: &mut Canvas, rng: &mut Rng, floor: &mut Floor, s: &CastleSpec) -> Option<()> {
    let root = floor.rooms.iter().position(|r| r.kind == Kind::Gate)?;
    loop {
        let joined = reached(floor, root);
        if joined.iter().all(|j| *j) {
            return Some(());
        }
        let site = floor.site;
        let spot = canvas.cells().find_map(|p| {
            let wall = canvas.get(p) == canvas.pal.void
                && !canvas.is_stamped(p)
                && matches!(site.ring[p], INNER | BAILEY);
            if !wall {
                return None;
            }
            [Dir::E, Dir::S].into_iter().find_map(|d| {
                let (a, b) = floor.across(p, d)?;
                (joined[a] != joined[b]).then_some((p, d))
            })
        });
        let (p, d) = spot?;
        let terrain = door(canvas.pal, rng, s);
        floor.open(canvas, p, d, terrain);
    }
}

/// The rooms joined to `root` by links.
fn reached(floor: &Floor, root: usize) -> Vec<bool> {
    let mut seen = vec![false; floor.rooms.len()];
    seen[root] = true;
    let mut stack = vec![root];
    while let Some(r) = stack.pop() {
        for l in &floor.links {
            let other = match (l.room == r, l.corridor == r) {
                (true, _) => l.corridor,
                (_, true) => l.room,
                _ => continue,
            };
            if !seen[other] {
                seen[other] = true;
                stack.push(other);
            }
        }
    }
    seen
}
