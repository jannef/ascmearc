//! A ruin laid over a built plan of boxed rooms (the minster's, #1837 and #2690; the castle's
//! will be too, `docs/design/level-generators.md` §3.1): pillars fallen to rubble, walls fallen
//! into the next room, heaps of rubble, and the fen pushing through, marsh and reeds in open
//! courts and where an outer wall broke. `ruin` runs from 0 (whole) to 100 (fallen).
//!
//! The plan is given as plain data ([`Site`]); what fell is returned, so the caller can count a
//! room with a fallen wall as open (never locked). Everything draws from `rng` in this order:
//! pillars, walls, heaps, courts, breaches. Rubble, marsh, and reeds are walked over, so nothing
//! here blocks a way; a fallen wall only opens one.

use super::{CARDINALS, Canvas};
use crate::content::TerrainId;
use crate::geom::{Dir, Pos};
use crate::rng::Rng;

/// The terrain a ruin is made of.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stones {
    pub rubble: TerrainId,
    pub marsh: TerrainId,
    pub reeds: TerrainId,
}

/// A plan as the ruin sees it.
pub(super) struct Site<'a> {
    /// The rooms' interiors, corners inclusive; their walls are the ring around them.
    pub rooms: &'a [(Pos, Pos)],
    /// Per room, whether the fen may break through its outer wall (not the plan's core).
    pub outer: &'a [bool],
    /// Pillars: single cells of wall standing in a room.
    pub pillars: &'a [Pos],
    /// Open courts (a cloister's garth), corners inclusive: the fen grows in them.
    pub courts: &'a [(Pos, Pos)],
}

impl Site<'_> {
    fn room_at(&self, p: Pos) -> Option<usize> {
        (self.rooms.iter()).position(|&(min, max)| inside((min, max), p))
    }
}

fn inside((min, max): (Pos, Pos), p: Pos) -> bool {
    (min.x..=max.x).contains(&p.x) && (min.y..=max.y).contains(&p.y)
}

fn cells((min, max): (Pos, Pos)) -> impl Iterator<Item = Pos> {
    (min.y..=max.y).flat_map(move |y| (min.x..=max.x).map(move |x| Pos::new(x, y)))
}

/// Lays the ruin over `site` (module docs); returns, per room, whether a wall of it fell or the
/// fen broke in, so it is open some other way than its doors.
pub(super) fn lay(
    canvas: &mut Canvas,
    rng: &mut Rng,
    site: &Site,
    stones: Stones,
    ruin: i32,
) -> Vec<bool> {
    let mut breached = vec![false; site.rooms.len()];
    let floor = canvas.pal.floor;
    for p in site.pillars {
        if rng.chance((ruin / 2) as u32) {
            canvas.set(*p, stones.rubble);
        }
    }
    // Walls fallen into the next room.
    let wall = |canvas: &Canvas, p: Pos| {
        canvas.is_inner(p)
            && canvas.get(p) == canvas.pal.void
            && !canvas.is_stamped(p)
            && site.room_at(p).is_none()
    };
    let mut falls: Vec<(Pos, usize, usize)> = Vec::new();
    for p in canvas.cells() {
        if !wall(canvas, p) {
            continue;
        }
        for d in [Dir::E, Dir::S] {
            let (a, b) = (p.step(d.opposite()), p.step(d));
            let dry = |q: Pos| canvas.get(q) == floor && !canvas.is_stamped(q);
            if let (true, true, Some(i), Some(j)) =
                (dry(a), dry(b), site.room_at(a), site.room_at(b))
                && i != j
            {
                falls.push((p, i, j));
            }
        }
    }
    let count = ruin / 20 + i32::from(rng.chance(((ruin % 20) * 5) as u32));
    for _ in 0..count {
        if falls.is_empty() {
            break;
        }
        let (p, i, j) = falls.swap_remove(rng.index(falls.len()));
        canvas.set(p, stones.rubble);
        breached[i] = true;
        breached[j] = true;
        falls.retain(|(q, _, _)| q.chebyshev(p) > 2);
    }
    // Heaps where the vaults came down.
    for _ in 0..ruin / 8 {
        let i = rng.index(site.rooms.len());
        let free: Vec<Pos> = cells(site.rooms[i])
            .filter(|p| canvas.is_free_floor(*p))
            .collect();
        let Some(&start) = rng.pick(&free) else {
            continue;
        };
        let size = rng.range(2, 3 + ruin / 6) as usize;
        let free = |c: &Canvas, p: Pos| c.is_free_floor(p);
        blob(canvas, rng, (start, size), free, stones.rubble);
    }
    // The fen in the courts.
    for &court in site.courts {
        for p in cells(court) {
            if canvas.get(p) == floor && rng.chance(ruin as u32) {
                let reeds = rng.chance((ruin - 30).max(0) as u32);
                canvas.set(p, if reeds { stones.reeds } else { stones.marsh });
            }
        }
    }
    // The fen through an outer wall.
    if ruin >= 35 {
        let count = 1 + (ruin - 35) / 30;
        for i in fen_breaches(canvas, rng, site, stones, count) {
            breached[i] = true;
        }
    }
    breached
}

/// Grows a blob of up to `size` cells from `start` over cells `may` allows, 4-connected, and
/// lays `terrain` on it.
fn blob(
    canvas: &mut Canvas,
    rng: &mut Rng,
    (start, size): (Pos, usize),
    may: impl Fn(&Canvas, Pos) -> bool,
    terrain: TerrainId,
) {
    let mut frontier = vec![start];
    let mut laid = 0;
    while laid < size && !frontier.is_empty() {
        let p = frontier.swap_remove(rng.index(frontier.len()));
        if !may(canvas, p) {
            continue;
        }
        canvas.set(p, terrain);
        laid += 1;
        frontier.extend(CARDINALS.map(|d| p.step(d)));
    }
}

/// `count` outer walls the fen broke through, each of a different room: the wall marsh, a
/// pocket of reeds and marsh beyond it in the rock, and marsh spilling into the room. Returns
/// the rooms broken into.
fn fen_breaches(
    canvas: &mut Canvas,
    rng: &mut Rng,
    site: &Site,
    stones: Stones,
    count: i32,
) -> Vec<usize> {
    let (w, h) = (canvas.width(), canvas.height());
    let deep_rock = |canvas: &Canvas, p: Pos| {
        (2..w - 2).contains(&p.x)
            && (2..h - 2).contains(&p.y)
            && Dir::ALL.iter().all(|d| {
                let q = p.step(*d);
                canvas.get(q) == canvas.pal.void && !canvas.is_stamped(q)
            })
            && canvas.get(p) == canvas.pal.void
            && !canvas.is_stamped(p)
    };
    let mut spots: Vec<(Pos, Dir, usize)> = Vec::new();
    for (i, &(min, max)) in site.rooms.iter().enumerate() {
        if !site.outer[i] {
            continue;
        }
        let rims = (min.x..=max.x)
            .flat_map(|x| {
                [
                    (Pos::new(x, min.y - 1), Dir::N),
                    (Pos::new(x, max.y + 1), Dir::S),
                ]
            })
            .chain((min.y..=max.y).flat_map(|y| {
                [
                    (Pos::new(min.x - 1, y), Dir::W),
                    (Pos::new(max.x + 1, y), Dir::E),
                ]
            }));
        for (p, out) in rims {
            let inside = p.step(out.opposite());
            if canvas.get(p) == canvas.pal.void
                && canvas.get(inside) == canvas.pal.floor
                && deep_rock(canvas, p.step(out))
                && deep_rock(canvas, p.step(out).step(out))
            {
                spots.push((p, out, i));
            }
        }
    }
    let mut broken = Vec::new();
    for _ in 0..count {
        if spots.is_empty() {
            break;
        }
        let (p, out, i) = spots.swap_remove(rng.index(spots.len()));
        spots.retain(|(_, _, j)| *j != i);
        canvas.set(p, stones.marsh);
        let mut q = p;
        for _ in 0..rng.range(1, 2) {
            q = q.step(out);
            let reeds = rng.chance(60);
            canvas.set(q, if reeds { stones.reeds } else { stones.marsh });
        }
        broken.push(i);
        let start = p.step(out.opposite());
        let size = rng.range(3, 8) as usize;
        let free = |c: &Canvas, p: Pos| c.is_free_floor(p);
        blob(canvas, rng, (start, size), free, stones.marsh);
    }
    broken
}
