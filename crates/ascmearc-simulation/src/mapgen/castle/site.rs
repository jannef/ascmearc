//! The castle's site: what every floor of a
//! castle branch shares, so the castle is one place. Made by `site::draw` from the stream
//! `site/<branch id>/<n>`, a pure function of the run's seed and the branch's data, never saved,
//! and the same on every floor and attempt; nothing in it comes from a finished floor.
//!
//! 1. **The curtain**, set in [`CASTLE_INSET`] cells from the edge: a rectangle with up to two
//!    corners cut (45°, `cut` cells along each side) or one long side bowed out (`bow` cells, its
//!    middle stretch, 45° flanks). Every cell inside is ringed by its distance from the outside
//!    (eight ways): the outer wall, the **wall passage**, the inner wall, then the bailey.
//! 2. **The towers**, one draw for the castle round or square: one at each corner (on a cut
//!    corner, on the passage at the cut's middle) and one more per `tower_every` cells of a long
//!    side (on a bowed side, one on its crown and none on its flanks); each 7×7, its inner face
//!    flush with the inner wall where it can be, the passage running through it. **The
//!    gatehouse** (9 rows tall) in the middle of the west or east side, the one the road comes to
//!    for a castle on the land ([`gate_side`]). Each has a stair cell
//!    off the passage.
//! 3. **The plot** for the branch's named vaults: side by side, under the inner wall of one long
//!    side (not a bowed one), a room's length clear of the bailey's ends.
//! 4. **The stairs' walk** over the towers: floor 1's way in is the gatehouse; floor *n*'s way on
//!    and floor *n + 1*'s way back stand on the stair cell of the same tower *t(n)*, and each
//!    *t(n + 1)* is drawn among the towers at least a third of the passage's length (walked)
//!    from *t(n)*.
//!
//! The check ([`CastleSite::check`]): every tower inside the floor and apart from the others,
//! with a way in from the passage on two sides; the passage one piece through every tower; a
//! stair walk for every floor; the plot (when a floor names a vault) inside the bailey, clear of
//! the towers, with rows enough for the great spaces beside it.

use crate::content::{
    CASTLE_INSET, CastleParams, CastleSpec, Content, DungeonDef, Generator, Landscape,
};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::mapgen::CARDINALS;
use crate::mapgen::site::draw;
use crate::rng::Rng;
use ascmearc_floors::search::{distances, walks};

/// A cell's ring: outside the curtain.
pub(in crate::mapgen) const OUTSIDE: u8 = 0;
/// The curtain's outer wall.
pub(in crate::mapgen) const OUTER: u8 = 1;
/// The wall passage.
pub(in crate::mapgen) const PASSAGE: u8 = 2;
/// The curtain's inner wall.
pub(in crate::mapgen) const INNER: u8 = 3;
/// The bailey, inside the curtain.
pub(in crate::mapgen) const BAILEY: u8 = 4;

/// No tower holds the cell.
pub(in crate::mapgen) const NONE: usize = usize::MAX;

/// A tower, or the gatehouse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::mapgen) struct Tower {
    /// Its wall cells and its floor, in row order.
    pub walls: Vec<Pos>,
    pub interior: Vec<Pos>,
    /// Where a staircase stands in it: off the passage.
    pub stair: Pos,
    /// Its wall cells the passage runs in by, each with the way into the tower.
    pub openings: Vec<(Pos, Dir)>,
    /// Its wall cells facing the bailey, each with the way out into it.
    pub faces: Vec<(Pos, Dir)>,
}

/// The plot for the branch's named vaults: the box they are stamped in, under the inner wall of
/// one long side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::mapgen) struct Plot {
    pub north: bool,
    pub min: Pos,
    pub max: Pos,
}

/// A castle branch's site (module docs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::mapgen) struct CastleSite {
    pub size: (i32, i32),
    /// Every cell's ring ([`OUTSIDE`] to [`BAILEY`]).
    pub ring: Grid<u8>,
    /// The gatehouse first, then the towers.
    pub towers: Vec<Tower>,
    /// The tower holding each cell, wall or floor ([`NONE`]: none).
    pub tower_at: Grid<usize>,
    /// The bailey's straight box, corners inclusive (a bowed side's bulge lies beyond it).
    pub bailey: (Pos, Pos),
    pub plot: Option<Plot>,
    /// The stairs' walk: `walk[n - 1]` holds floor *n*'s way in, `walk[n]` its way on.
    pub walk: Vec<usize>,
    /// The wall passage's cells (its ring's, towers' walls left out).
    pub length: u32,
    /// Floors the walk must serve.
    floors: usize,
}

/// The castle site of `def` (every floor of it a castle floor of one size), drawn for `seed`;
/// `None` if no site passes, or `def` has a castle floor of another size.
pub(in crate::mapgen) fn castle_site(
    content: &Content,
    seed: u64,
    def: &DungeonDef,
) -> Option<CastleSite> {
    let mut floors = Vec::new();
    let mut params: Option<&CastleParams> = None;
    let mut size = None;
    for d in 1..=def.depth {
        let Some(plan) = def.plan(d) else { continue };
        let Generator::Castle(p) = &plan.generator else {
            continue;
        };
        params.get_or_insert(p);
        let here = (plan.width, plan.height);
        if size.is_some_and(|s| s != here) {
            return None;
        }
        size = Some(here);
        let names = (plan.vaults.iter()).chain(def.boss_at(d).map(|b| &b.vault));
        let vaults = names.filter_map(|n| content.vault(n));
        floors.push(vaults.map(|v| (v.width(), v.height())).collect());
    }
    let (p, size) = (params?, size?);
    let count = def.depth as usize;
    let gate = gate_side(content, def);
    draw(
        seed,
        &def.id,
        |rng| CastleSite::new(rng, &p.spec, &floors, (size, count), gate),
        |site| site.check(&p.spec, &floors),
    )
}

/// The side, west or east, the gate of a castle on the land stands on: where the map's road comes
/// to its square. `None` where no road does, or for a castle under the map.
pub(in crate::mapgen) fn gate_side(content: &Content, def: &DungeonDef) -> Option<Dir> {
    let campaign = def.campaign.as_deref()?;
    let place = content.world_of(campaign)?.place(&def.level_id(1))?;
    let at = (place.z == 0).then_some(place.chunk())?;
    let map = content.overworld_of(campaign)?;
    let road = |d: &Dir| {
        let t = map.terrain.get(Pos::new(at.x, at.y).step(*d));
        d.delta().0 != 0
            && t.is_some_and(|t| content.terrain(*t).landscape == Some(Landscape::Road))
    };
    let side = Dir::ALL.into_iter().find(road)?;
    Some(if side.delta().0 < 0 { Dir::W } else { Dir::E })
}

/// The plot that holds every floor's named vaults (their sizes, floor by floor) side by side, a
/// cell of rock between them.
fn plot_size(floors: &[Vec<(i32, i32)>]) -> Option<(i32, i32)> {
    (floors.iter())
        .filter(|vaults| !vaults.is_empty())
        .map(|vaults| {
            let wide: i32 = vaults.iter().map(|v| v.0).sum::<i32>() + vaults.len() as i32 - 1;
            (wide, vaults.iter().map(|v| v.1).max().unwrap_or(0))
        })
        .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
}

/// The curtain's shape before its rings.
struct Shape {
    /// The rectangle of the outer wall, corners inclusive.
    min: Pos,
    max: Pos,
    /// Cut corners: the corner and how far the cut reaches.
    cuts: Vec<(Pos, i32)>,
    /// A bowed side: north (else south), its stretch's ends, and how far it stands out.
    bow: Option<(bool, i32, i32, i32)>,
}

impl Shape {
    fn draw(rng: &mut Rng, s: &CastleSpec, (w, h): (i32, i32)) -> Self {
        let mut shape = Shape {
            min: Pos::new(CASTLE_INSET, CASTLE_INSET),
            max: Pos::new(w - 1 - CASTLE_INSET, h - 1 - CASTLE_INSET),
            cuts: Vec::new(),
            bow: None,
        };
        let roll = rng.below(100);
        if roll < s.cut_chance {
            let mut corners = [
                shape.min,
                Pos::new(shape.max.x, shape.min.y),
                shape.max,
                Pos::new(shape.min.x, shape.max.y),
            ];
            rng.shuffle(&mut corners);
            for &c in &corners[..rng.range(1, 2) as usize] {
                shape.cuts.push((c, rng.range(s.cut[0], s.cut[1])));
            }
            shape.cuts.sort_by_key(|(c, _)| (c.y, c.x));
        } else if rng.chance(s.bow_chance) {
            let north = rng.chance(50);
            let b = rng.range(s.bow[0], s.bow[1]);
            let len = shape.max.x - shape.min.x;
            let a = shape.min.x + len * rng.range(25, 35) / 100;
            let z = shape.max.x - len * rng.range(25, 35) / 100;
            if north {
                shape.min.y += b;
            } else {
                shape.max.y -= b;
            }
            shape.bow = Some((north, a, z, b));
        }
        shape
    }

    /// Whether `p` lies inside the curtain (its walls included).
    fn inside(&self, p: Pos) -> bool {
        let rect =
            (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y);
        let cut = (self.cuts.iter()).any(|(c, n)| (p.x - c.x).abs() + (p.y - c.y).abs() < *n);
        let bow = self.bow.is_some_and(|(north, a, z, b)| {
            let k = if north {
                self.min.y - p.y
            } else {
                p.y - self.max.y
            };
            (1..=b).contains(&k) && (a + k..=z - k).contains(&p.x)
        });
        (rect && !cut) || bow
    }

    /// Every cell's ring: its distance (eight ways) from the outside, at most [`BAILEY`].
    fn rings(&self, (w, h): (i32, i32)) -> Grid<u8> {
        let cells = (0..h).flat_map(|y| (0..w).map(move |x| Pos::new(x, y)));
        let steps = walks(w, h, cells.filter(|p| !self.inside(*p)), |_| true);
        let ring = |d: &u32| (*d).min(u32::from(BAILEY)) as u8;
        Grid::from_vec(w, h, steps.cells().iter().map(ring).collect())
    }
}

impl CastleSite {
    /// Draws a site for floors of `size`, its stairs' walk for `count` floors (module docs).
    fn new(
        rng: &mut Rng,
        s: &CastleSpec,
        floors: &[Vec<(i32, i32)>],
        (size, count): ((i32, i32), usize),
        gate: Option<Dir>,
    ) -> Self {
        let shape = Shape::draw(rng, s, size);
        let ring = shape.rings(size);
        let round = rng.chance(s.round_chance);
        let (min, max) = (shape.min, shape.max);
        let mut centres: Vec<(Pos, (i32, i32), bool)> = Vec::new();
        let drawn = rng.chance(50);
        let west = gate.map_or(drawn, |side| side == Dir::W);
        let mid = (min.y + max.y) / 2;
        let gate = Pos::new(if west { min.x - 1 } else { max.x + 1 }, mid);
        centres.push((gate, (3, 4), false));
        let corners = [
            (min, (1, 1)),
            (Pos::new(max.x, min.y), (-1, 1)),
            (max, (-1, -1)),
            (Pos::new(min.x, max.y), (1, -1)),
        ];
        for (c, (sx, sy)) in corners {
            let at = match shape.cuts.iter().find(|(k, _)| *k == c) {
                // On the passage at the cut's middle.
                Some(&(_, n)) => {
                    let m = Pos::new(c.x + sx * n / 2, c.y + sy * n / 2);
                    let near = (ring.iter())
                        .filter(|(_, r)| **r == PASSAGE)
                        .min_by_key(|(p, _)| (p.chebyshev(m), p.y, p.x));
                    match near {
                        Some((p, _)) => p,
                        None => continue,
                    }
                }
                None => Pos::new(c.x - sx, c.y - sy),
            };
            centres.push((at, (3, 3), round));
        }
        let n = (max.x - min.x) / s.tower_every;
        for north in [true, false] {
            let row = if north { min.y - 1 } else { max.y + 1 };
            let bow = shape.bow.filter(|b| b.0 == north);
            for k in 1..=n {
                let x = min.x + (max.x - min.x) * k / (n + 1);
                if bow.is_some_and(|(_, a, z, _)| (a - 4..=z + 4).contains(&x)) {
                    continue;
                }
                centres.push((Pos::new(x, row), (3, 3), round));
            }
            if let Some((_, a, z, b)) = bow
                && z - a - 2 * b >= 8
            {
                let row = if north { row - b } else { row + b };
                centres.push((Pos::new((a + z) / 2, row), (3, 3), round));
            }
        }
        let mut tower_at = Grid::new(size.0, size.1, NONE);
        let mut towers = Vec::new();
        for (c, half, round) in centres {
            let i = towers.len();
            towers.push(tower(&ring, &mut tower_at, (c, half, round), i));
        }
        let mut site = CastleSite {
            size,
            ring,
            towers,
            tower_at,
            bailey: (
                Pos::new(min.x + 3, min.y + 3),
                Pos::new(max.x - 3, max.y - 3),
            ),
            plot: None,
            walk: Vec::new(),
            length: 0,
            floors: count,
        };
        site.length = (site.ring.iter())
            .filter(|(p, r)| **r == PASSAGE && site.tower_at[*p] == NONE)
            .count() as u32;
        if let Some((pw, ph)) = plot_size(floors) {
            let north = match shape.bow {
                Some((bowed, ..)) => !bowed,
                None => rng.chance(50),
            };
            let (b0, b1) = site.bailey;
            let (lo, hi) = (b0.x + s.room_least + 1, b1.x - s.room_least - pw);
            let x = rng.range(lo, hi.max(lo));
            let y = if north { b0.y } else { b1.y - ph + 1 };
            site.plot = Some(Plot {
                north,
                min: Pos::new(x, y),
                max: Pos::new(x + pw - 1, y + ph - 1),
            });
        }
        site.walk = site.draw_walk(rng);
        site
    }

    /// Whether `p` lies outside the curtain and its towers.
    pub(in crate::mapgen) fn is_outside(&self, p: Pos) -> bool {
        self.ring.get(p).is_none_or(|r| *r == OUTSIDE)
            && self.tower_at.get(p).is_none_or(|t| *t == NONE)
    }

    /// Walking distances along the passage (through the towers) from tower `t`'s stair.
    fn walks_from(&self, t: usize) -> Grid<u32> {
        let (w, h) = self.size;
        let way = |p: Pos| {
            let i = self.tower_at.get(p).copied().unwrap_or(NONE);
            match i {
                NONE => self.ring.get(p) == Some(&PASSAGE),
                i => {
                    let tower = &self.towers[i];
                    tower
                        .interior
                        .binary_search_by_key(&(p.y, p.x), key)
                        .is_ok()
                        || tower.openings.iter().any(|(o, _)| *o == p)
                }
            }
        };
        distances(w, h, [self.towers[t].stair], way)
    }

    /// The stairs' walk (module docs): empty when some floor finds no tower far enough.
    fn draw_walk(&self, rng: &mut Rng) -> Vec<usize> {
        let mut walk = vec![0];
        for _ in 0..self.floors {
            let last = *walk.last().expect("the gatehouse");
            let dist = self.walks_from(last);
            let far: Vec<usize> = (1..self.towers.len())
                .filter(|&t| t != last)
                .filter(|&t| {
                    let d = dist[self.towers[t].stair];
                    d != u32::MAX && d * 3 >= self.length
                })
                .collect();
            let Some(&t) = rng.pick(&far) else {
                return Vec::new();
            };
            walk.push(t);
        }
        walk
    }

    /// The site's own check (module docs).
    fn check(&self, s: &CastleSpec, floors: &[Vec<(i32, i32)>]) -> bool {
        let (w, h) = self.size;
        let within = |p: &Pos| p.x >= 1 && p.y >= 1 && p.x <= w - 2 && p.y <= h - 2;
        let towers_fit = self
            .towers
            .iter()
            .all(|t| t.walls.iter().all(within) && t.openings.len() >= 2 && !t.interior.is_empty());
        // Apart: no wall of one within a cell of another's.
        let apart = self.towers.iter().enumerate().all(|(i, t)| {
            (t.walls.iter()).all(|p| {
                Dir::ALL.iter().all(|d| {
                    let j = self.tower_at.get(p.step(*d)).copied().unwrap_or(NONE);
                    j == NONE || j == i
                })
            })
        });
        if !towers_fit || !apart || self.walk.len() != self.floors + 1 {
            return false;
        }
        // The passage one piece through every tower.
        let dist = self.walks_from(0);
        let joined = (self.ring.iter())
            .filter(|(p, r)| **r == PASSAGE && self.tower_at[*p] == NONE)
            .all(|(p, _)| dist[p] != u32::MAX)
            && self.towers.iter().all(|t| dist[t.stair] != u32::MAX);
        let (b0, b1) = self.bailey;
        let rows = b1.y - b0.y + 1;
        let plot_fits = match (self.plot, plot_size(floors)) {
            (None, None) => rows >= 2 * s.range_depth[0] + s.great_least + 2,
            (Some(plot), Some((_, ph))) => {
                // The plot and its ring of rock in the bailey, clear of the towers; the ring's
                // cells outside the bailey are the inner wall's.
                let ring = (plot.min.y - 1..=plot.max.y + 1)
                    .flat_map(|y| (plot.min.x - 1..=plot.max.x + 1).map(move |x| Pos::new(x, y)));
                let fits = ring.clone().all(|p| match self.ring.get(p) {
                    Some(&BAILEY) => self.tower_at[p] == NONE,
                    Some(&INNER) => !(plot.min.y..=plot.max.y).contains(&p.y),
                    _ => false,
                });
                fits && plot.min.x - 1 - b0.x >= s.room_least
                    && b1.x - plot.max.x > s.room_least
                    && rows >= ph.max(s.range_depth[0]) + s.range_depth[0] + s.great_least + 2
            }
            _ => false,
        };
        joined && plot_fits
    }

    /// Floor `depth`'s way in (the gatehouse's stair on the first) and way on.
    pub(in crate::mapgen) fn stairs(&self, depth: u32) -> (Pos, Pos) {
        let d = depth as usize;
        (
            self.towers[self.walk[d - 1]].stair,
            self.towers[self.walk[d]].stair,
        )
    }
}

/// Row-order key of a cell.
fn key(p: &Pos) -> (i32, i32) {
    (p.y, p.x)
}

/// The tower centred on `c` with half-sizes `half` (round: its corners outside the curtain cut),
/// marked as `i` on `tower_at`.
fn tower(
    ring: &Grid<u8>,
    tower_at: &mut Grid<usize>,
    (c, (hx, hy), round): (Pos, (i32, i32), bool),
    i: usize,
) -> Tower {
    let mut cells = Vec::new();
    for y in c.y - hy..=c.y + hy {
        for x in c.x - hx..=c.x + hx {
            let p = Pos::new(x, y);
            let (dx, dy) = (x - c.x, y - c.y);
            let outside = ring.get(p).is_none_or(|r| *r == OUTSIDE);
            if round && outside && dx * dx + dy * dy > hx * hy + 3 {
                continue;
            }
            if tower_at.get(p) == Some(&NONE) {
                cells.push(p);
            }
        }
    }
    let has = |p: Pos| cells.binary_search_by_key(&(p.y, p.x), key).is_ok();
    let (interior, walls): (Vec<Pos>, Vec<Pos>) =
        (cells.iter().copied()).partition(|p| Dir::ALL.iter().all(|d| has(p.step(*d))));
    for &p in &cells {
        tower_at[p] = i;
    }
    let inner = |p: Pos| interior.binary_search_by_key(&(p.y, p.x), key).is_ok();
    let ring_at = |p: Pos| ring.get(p).copied().unwrap_or(OUTSIDE);
    let mut openings = Vec::new();
    let mut faces = Vec::new();
    for &p in &walls {
        for d in CARDINALS {
            let (into, from) = (p.step(d), p.step(d.opposite()));
            if !inner(into) || has(from) {
                continue;
            }
            match ring_at(from) {
                PASSAGE if ring_at(p) == PASSAGE => openings.push((p, d)),
                BAILEY => faces.push((p, d.opposite())),
                _ => {}
            }
        }
    }
    // Off the passage: the floor outside the curtain or on its outer wall nearest the middle.
    let stair = (interior.iter().copied())
        .filter(|p| ring_at(*p) <= OUTER)
        .min_by_key(|p| (p.chebyshev(c), p.y, p.x))
        .unwrap_or(c);
    Tower {
        walls,
        interior,
        stair,
        openings,
        faces,
    }
}

#[cfg(test)]
impl CastleSite {
    /// The tower whose stair is `p`.
    pub(in crate::mapgen) fn tower_of_stair(&self, p: Pos) -> Option<usize> {
        self.towers.iter().position(|t| t.stair == p)
    }

    /// The walk along the passage from tower `a`'s stair to tower `b`'s.
    pub(in crate::mapgen) fn walked(&self, a: usize, b: usize) -> u32 {
        self.walks_from(a)[self.towers[b].stair]
    }
}
