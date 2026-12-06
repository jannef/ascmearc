//! Terraces: the hills (docs/design/level-generators.md §6.3). **The lie of the land**, the
//! world field of long low waves open country reads too (`lie`, `open.rs`), is cut into four
//! **shelves** at the land's levels in `data/lands.toml` (`generator = { kind = "terraces", ...
//! }`, [`Terraces`]), closer together than open country's bands, so the hills rise in steps:
//!
//! - every cell of a shelf beside a lower one (of its eight) is a **crag**, a wall: the lines
//!   between the shelves;
//! - at a crag's foot on the low side lies **scree**, the land's rocky ground with a boulder
//!   where a world-cell hash is under `scree` per thousand; just beyond it, on the shelf's back,
//!   a pine where a hash is under `pines`; the rest of a shelf is grass in patches (fine world
//!   fields), and the woods grow there as in every land (the canopy against the land's level);
//! - the top shelf may hold a **standing stone** (`stones` per thousand of its cells, by hash);
//! - each crag line has a **break**, a ramp of rocky ground cut through it from one shelf to
//!   another where it is thinnest (the fewest crag cells crossed), at least one per
//!   [`BREAK_EVERY`] cells of its length inside the square; a break keeps two cells from the
//!   rim, so the crags on the rim are the world's and the same from both sides. `reach::join`
//!   then reaches every shelf.
//!
//! Near a side towards another land the terraces fade: a cell is terraced only where the land's
//! own share of the levels there is over [`FADE`] (`fields::own_share`), so a crag line ends
//! before the border instead of on it, and the rims facing another land have none. Every pass
//! reads world fields and hashes of world cells only, never the square's stream, and the lie is
//! read over the square and [`MARGIN`] cells beyond each side, so a rim cell is a crag in the one
//! square as its neighbour across the edge reads it. The breaks are the square's own, decided
//! from the crags as they stand inside it.

use super::Setting;
use super::cover::{Woods, plant_woods_where};
use super::fields::{Fields, own_share};
use super::land::{Claim, Land};
use super::noise::World;
use super::open::LIE;
use crate::content::Terraces;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;

/// The grass's octaves on the shelves: patches a few cells across.
const PATCHES: &[(i32, i32)] = &[(3, 2), (1, 1)];
/// Grass on a shelf where the `grass` field rises above this (about half of it), tall grass where
/// the `tall_grass` field rises above this (about a seventh).
const GRASS: i32 = 505;
const TALL_GRASS: i32 = 675;
/// How far beyond each side the lie is read: a crag's foot and its back, three cells, from a crag
/// across the edge.
const MARGIN: i32 = 4;
/// How far a break keeps from the rim.
const RIM: i32 = 2;
/// A crag line has at least one break per this many cells of its length inside the square.
pub(super) const BREAK_EVERY: usize = 30;
/// The longest ramp cut through crags.
const LONGEST_RAMP: usize = 4;
/// A cell is terraced where the land's own share of its levels is over this (permille).
const FADE: i32 = 600;
/// The woods of the hills: as the old hills grew them.
const WOODS: Woods = Woods {
    trees: 600,
    undergrowth: 10,
};

/// The shelves over a square and [`MARGIN`] cells beyond each side, and where they meet.
pub(super) struct Shelves {
    /// The shelf of each cell, 0 (lowest) to 3, over the square and the margin.
    shelf: Grid<i32>,
    /// Whether each cell is a crag, over the square and all but the outermost cell of the margin.
    crag: Grid<bool>,
    /// The land's own share of the levels at each cell of the square.
    share: Grid<i32>,
}

impl Shelves {
    /// The shelves of the land being grown at `setting` with `terraces`' levels.
    pub fn of(land: &Land, setting: &Setting, terraces: Terraces) -> Self {
        let (w, h) = (land.width(), land.height());
        let world = land.world;
        let wide = World {
            origin: Pos::new(world.origin.x - MARGIN, world.origin.y - MARGIN),
            ..world
        };
        let lie = wide.field("lie", w + 2 * MARGIN, h + 2 * MARGIN, LIE);
        let cuts = terraces.shelves;
        let shelf = (lie.cells().iter())
            .map(|v| cuts.iter().filter(|c| v >= c).count() as i32)
            .collect();
        let shelf = Grid::from_vec(lie.width(), lie.height(), shelf);
        let own = (land.content.lands().get(setting.landscape))
            .map_or_else(Default::default, |d| d.levels);
        let share = Grid::from_vec(
            w,
            h,
            (land.cells())
                .map(|p| own_share(setting, own, (w, h), p))
                .collect(),
        );
        let mut shelves = Self {
            crag: Grid::new(w + 2 * MARGIN, h + 2 * MARGIN, false),
            shelf,
            share,
        };
        for y in 1 - MARGIN..h + MARGIN - 1 {
            for x in 1 - MARGIN..w + MARGIN - 1 {
                let p = Pos::new(x, y);
                let s = shelves.shelf(p);
                let crag =
                    shelves.terraced(p) && Dir::ALL.iter().any(|d| shelves.shelf(p.step(*d)) < s);
                shelves.crag[Pos::new(x + MARGIN, y + MARGIN)] = crag;
            }
        }
        shelves
    }

    /// The shelf of the square's cell `p` (or one up to [`MARGIN`] beyond its sides), 0 to 3.
    pub fn shelf(&self, p: Pos) -> i32 {
        self.shelf[Pos::new(p.x + MARGIN, p.y + MARGIN)]
    }

    /// Whether `p` is terraced: the land's own share of the levels at it (at the nearest cell of
    /// the square, beyond its sides) is over [`FADE`].
    fn terraced(&self, p: Pos) -> bool {
        let (w, h) = (self.share.width(), self.share.height());
        let at = Pos::new(p.x.clamp(0, w - 1), p.y.clamp(0, h - 1));
        self.share[at] > FADE
    }

    /// Whether `p` (in the square, or up to [`MARGIN`] - 1 beyond its sides) is a crag: terraced,
    /// and beside a lower shelf.
    pub fn crag(&self, p: Pos) -> bool {
        (self.crag.get(Pos::new(p.x + MARGIN, p.y + MARGIN))).is_some_and(|c| *c)
    }

    /// How far `p` lies below a crag of a higher shelf (1: at its foot, the scree; 2 or 3: on the
    /// shelf's back), none if further or `p` is a crag itself.
    pub fn below_crag(&self, p: Pos) -> Option<i32> {
        if self.crag(p) {
            return None;
        }
        let s = self.shelf(p);
        (1..=3).find(|&d| {
            (-d..=d).any(|dy| {
                (-d..=d).any(|dx| {
                    let q = Pos::new(p.x + dx, p.y + dy);
                    (dx.abs() == d || dy.abs() == d) && self.crag(q) && self.shelf(q) > s
                })
            })
        })
    }
}

/// Whether a field pass may put an obstacle on `p`: free or the rim, walkable, and not water.
fn field_open(land: &Land, p: Pos) -> bool {
    land.field_may_block(p) && land.is_walkable(p) && !land.is_water(p)
}

/// Whether `p` keeps [`RIM`] cells from the rim.
fn inside(land: &Land, p: Pos) -> bool {
    (RIM..land.width() - RIM).contains(&p.x) && (RIM..land.height() - RIM).contains(&p.y)
}

/// Grows the hills as terraces with the levels of `terraces` (module docs).
pub(super) fn grow(land: &mut Land, fields: &Fields, setting: &Setting, terraces: Terraces) {
    let (w, h) = (land.width(), land.height());
    let (k, world) = (land.kit, land.world);
    let shelves = Shelves::of(land, setting, terraces);
    // The crags, the rim's too.
    for p in land.cells() {
        if shelves.crag(p) && field_open(land, p) {
            land.set_by_field(p, k.crag);
        }
    }
    // The breaks, kept clear with the cells they lead to.
    for ramp in breaks(land, &shelves) {
        for &p in &ramp {
            land.set(p, land.ground);
        }
        for p in ramp_and_ends(land, &ramp) {
            land.claim_at_least(p, Claim::Clear);
        }
    }
    let below: Vec<Option<i32>> = land.cells().map(|p| shelves.below_crag(p)).collect();
    let below = Grid::from_vec(w, h, below);
    // Grass on the shelves; the scree and the ramps stay rocky.
    let grass = world.field("grass", w, h, PATCHES);
    let tall = world.field("tall_grass", w, h, PATCHES);
    for p in land.cells() {
        let bare = shelves.crag(p) || below[p] == Some(1);
        if bare || !land.may_cover(p) || land.get(p) != Some(land.ground) {
            continue;
        }
        if tall[p] > TALL_GRASS {
            land.set_by_field(p, k.tall_grass);
        } else if grass[p] > GRASS {
            land.set_by_field(p, k.grass);
        }
    }
    // The woods, as every land has them, off the scree.
    let may = Grid::from_vec(
        w,
        h,
        (below.cells().iter()).map(|b| *b != Some(1)).collect(),
    );
    plant_woods_where(land, fields, &WOODS, &may);
    // Boulders in the scree, pines on the shelves' backs, a standing stone on the top shelf.
    for p in land.cells() {
        if !field_open(land, p) {
            continue;
        }
        let hash = |name| world.hash(name, p, 1000);
        let t = match below[p] {
            Some(1) if hash("scree") < terraces.scree => k.boulder,
            Some(2..=3) if hash("back_pine") < terraces.pines => k.pine,
            None if inside(land, p)
                && !shelves.crag(p)
                && shelves.shelf(p) == 3
                && hash("standing_stone") < terraces.stones =>
            {
                k.standing_stone
            }
            _ => continue,
        };
        land.set_by_field(p, t);
    }
}

/// A ramp's cells and the cells beside them along its length's two ends.
fn ramp_and_ends(land: &Land, ramp: &[Pos]) -> Vec<Pos> {
    let mut cells = ramp.to_vec();
    for &p in ramp {
        for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let q = p.step(d);
            if land.in_bounds(q) && !cells.contains(&q) && land.is_walkable(q) {
                cells.push(q);
            }
        }
    }
    cells
}

/// The breaks of the crag lines as they stand on `land` (module docs), each line whose part inside
/// the rim parts two shelves (not a knob, one shelf all round it): its cells inside
/// the rim, in the order a walk along the line from its first cell reaches them, cut into runs
/// of at most [`BREAK_EVERY`]; each run gets the thinnest ramp through it (ties by a hash of the
/// world cell), no two ramps within two cells of each other.
fn breaks(land: &Land, shelves: &Shelves) -> Vec<Vec<Pos>> {
    let (w, h) = (land.width(), land.height());
    let crag = |p: Pos| shelves.crag(p) && land.get(p) == Some(land.kit.crag);
    let mut seen = Grid::new(w, h, false);
    let mut ramps: Vec<Vec<Pos>> = Vec::new();
    for start in land.cells() {
        if seen[start] || !crag(start) {
            continue;
        }
        // The line, in the order a walk along it reaches its cells.
        seen[start] = true;
        let mut line = vec![start];
        let mut i = 0;
        while let Some(&c) = line.get(i) {
            i += 1;
            for d in Dir::ALL {
                let q = c.step(d);
                if seen.get(q) == Some(&false) && crag(q) {
                    seen[q] = true;
                    line.push(q);
                }
            }
        }
        // A knob, or a line whose part inside the rim has one shelf all round it, parts nothing
        // there.
        let inner: Vec<Pos> = line.into_iter().filter(|p| inside(land, *p)).collect();
        let mut sides = (inner.iter())
            .flat_map(|p| [Dir::N, Dir::E, Dir::S, Dir::W].map(|d| p.step(d)))
            .filter(|q| land.in_bounds(*q) && land.is_walkable(*q) && !shelves.crag(*q))
            .map(|q| shelves.shelf(q));
        let Some(first) = sides.next() else { continue };
        if sides.all(|s| s == first) {
            continue;
        }
        let runs = inner.len().div_ceil(BREAK_EVERY);
        for run in inner.chunks(inner.len().div_ceil(runs)) {
            let apart = |p: &Pos| {
                (ramps.iter().flatten()).all(|q| (q.x - p.x).abs() > 2 || (q.y - p.y).abs() > 2)
            };
            let may = |p: Pos| crag(p) && inside(land, p) && apart(&p);
            let best = crossing(land, shelves, run, &may);
            if let Some(ramp) = best {
                ramps.push(ramp);
            }
        }
    }
    ramps
}

/// The thinnest ramp through the crag line at `run`: the shortest way, by steps across the rows
/// and the columns, through crag cells `may` allows (at most [`LONGEST_RAMP`] of them), from a
/// cell of `run` beside a walkable cell of one shelf to a crag beside a walkable cell of another;
/// ties by a hash of the world cell it starts from.
fn crossing(
    land: &Land,
    shelves: &Shelves,
    run: &[Pos],
    may: &impl Fn(Pos) -> bool,
) -> Option<Vec<Pos>> {
    const SIDES: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];
    let open = |p: Pos| land.in_bounds(p) && land.is_walkable(p) && !shelves.crag(p);
    // The shelves of the walkable cells beside `p`.
    let beside = |p: Pos| {
        SIDES
            .iter()
            .map(move |d| p.step(*d))
            .filter(move |q| open(*q))
            .map(|q| shelves.shelf(q))
    };
    let mut best: Option<(usize, i32, Vec<Pos>)> = None;
    for from in 0..=3 {
        // Ways out of the run from the walkable cells of shelf `from`, breadth first.
        let starts = (run.iter().copied()).filter(|c| may(*c) && beside(*c).any(|s| s == from));
        let mut paths: Vec<Vec<Pos>> = starts.map(|c| vec![c]).collect();
        let mut seen: Vec<Pos> = paths.iter().map(|p| p[0]).collect();
        while !paths.is_empty() {
            let hash = |path: &Vec<Pos>| land.world.hash("break", path[0], 1 << 20);
            let done = (paths.iter())
                .filter(|path| beside(path[path.len() - 1]).any(|s| s != from))
                .min_by_key(|path| hash(path));
            if let Some(path) = done {
                let key = (path.len(), hash(path));
                if best.as_ref().is_none_or(|(n, h, _)| key < (*n, *h)) {
                    best = Some((key.0, key.1, path.clone()));
                }
                break;
            }
            if paths[0].len() >= LONGEST_RAMP {
                break;
            }
            let mut next = Vec::new();
            for path in &paths {
                for d in SIDES {
                    let q = path[path.len() - 1].step(d);
                    if may(q) && !seen.contains(&q) {
                        seen.push(q);
                        let mut longer = path.clone();
                        longer.push(q);
                        next.push(longer);
                    }
                }
            }
            paths = next;
        }
    }
    best.map(|(_, _, path)| path)
}
