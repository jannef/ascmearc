//! Fields: farmland (docs/design/level-generators.md §6.5). **The block grid**: the field
//! boundaries are lines in world coordinates ([`Blocks`]), east–west lines a band of rows apart
//! and north–south lines a block's width apart within each band, each placed by a hash of the
//! line's number, so a block that lies across two squares is the same block in both and its
//! boundary meets itself at the edge. A block owns the line along its north and its west side.
//!
//! Each block's use, boundary, and strips are a hash of the block (`data/lands.toml`'s
//! `generator = { kind = "fields", ... }`, [`FieldBlocks`]): plough, stubble, or crop, in strips
//! of [`STRIP`] rows each taking one of the three; pasture (grass); fallow (tall grass with
//! flowers); or an orchard (trees in rows); bounded by a fence, a drystone wall, or a hedge of
//! bushes. On a side towards another land, the rim is a hedge, closing the blocks there. All of it
//! is read from the world, so it alone writes the rim (`land.rs`, the rim rule).
//!
//! **Gates** are the square's own, off the rim: from the lanes (`lanes.rs`) and the middle, every
//! part of a block the square holds gets one `gate_closed` in its boundary, opening on a lane or
//! on a block that already has its way out, its place among the cells that would do by a hash of
//! the block ([`gates`]). A gate is a closed door, which the join and the checks count as a way
//! (`reach.rs`).

use super::Setting;
use super::land::Land;
use crate::content::FieldBlocks;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::lattice;
use std::collections::BTreeMap;

/// Rows in a strip of a ploughed, stubbled, or cropped block.
pub(super) const STRIP: i32 = 3;

/// A block of the world's grid: its place in its band, and its band.
pub(super) type Block = (i32, i32);

/// The field blocks of the world for a run: where the lines lie.
#[derive(Clone, Copy, Debug)]
pub(super) struct Blocks {
    seed: u64,
    /// Columns between the north–south lines and rows between the east–west ones, before each
    /// line's shift.
    size: (i32, i32),
}

impl Blocks {
    pub fn new(seed: u64, size: (i32, i32)) -> Self {
        Self { seed, size }
    }

    /// How far line `at` of rule `name` lies past its place: up to a third of `span`.
    fn shift(self, name: &str, at: (i32, i32), span: i32) -> i32 {
        (lattice(self.seed, name, 0, at) % (span / 3).max(1) as u64) as i32
    }

    /// The world row of the east–west line along the north of band `j`.
    fn row(self, j: i32) -> i32 {
        j * self.size.1 + self.shift("field_row", (j, 0), self.size.1)
    }

    /// The world column of the north–south line along the west of block `i` of band `j`.
    fn col(self, i: i32, j: i32) -> i32 {
        i * self.size.0 + self.shift("field_col", (i, j), self.size.0)
    }

    /// The block of world cell `(x, y)`, and whether the cell lies on one of its lines.
    pub fn at(self, (x, y): (i32, i32)) -> (Block, bool) {
        let (sx, sy) = self.size;
        let j = y.div_euclid(sy);
        let j = if y < self.row(j) { j - 1 } else { j };
        let i = x.div_euclid(sx);
        let i = if x < self.col(i, j) { i - 1 } else { i };
        ((i, j), y == self.row(j) || x == self.col(i, j))
    }

    /// Whether world cell `(x, y)` lies on a line.
    pub fn on_line(self, cell: (i32, i32)) -> bool {
        self.at(cell).1
    }

    /// A hash of block `b` for the rule `name`.
    fn hash(self, name: &str, b: Block, layer: u32) -> u64 {
        lattice(self.seed, name, layer, b)
    }

    /// What grows on world cell `(x, y)` inside block `b`.
    fn ground(self, farm: &FieldBlocks, b: Block, (x, y): (i32, i32)) -> Ground {
        let u = &farm.uses;
        let arable = [u.plough, u.stubble, u.crop];
        let uses = [u.plough, u.stubble, u.crop, u.pasture, u.fallow, u.orchard];
        match pick(self.hash("field_use", b, 0), &uses) {
            0..=2 => {
                let strip = (y - self.row(b.1) - 1).div_euclid(STRIP);
                match pick(self.hash("field_strip", b, strip as u32 + 1), &arable) {
                    0 => Ground::Plough,
                    1 => Ground::Stubble,
                    _ => Ground::Crop,
                }
            }
            3 => Ground::Pasture,
            4 => Ground::Fallow,
            _ => {
                // Trees in rows, none beside a line.
                let (dx, dy) = (x - self.col(b.0, b.1), y - self.row(b.1));
                let clear = !self.on_line((x + 1, y)) && !self.on_line((x, y + 1));
                match dx % 3 == 2 && dy % 2 == 0 && clear {
                    true => Ground::Tree,
                    false => Ground::Pasture,
                }
            }
        }
    }

    /// The boundary block `b` puts on its lines.
    fn bound(self, farm: &FieldBlocks, b: Block) -> Bound {
        let f = &farm.bounds;
        match pick(self.hash("field_bound", b, 0), &[f.fence, f.wall, f.hedge]) {
            0 => Bound::Fence,
            1 => Bound::Wall,
            _ => Bound::Hedge,
        }
    }
}

/// What a block's cell holds.
enum Ground {
    Plough,
    Stubble,
    Crop,
    Pasture,
    Fallow,
    Tree,
}

/// What a block's lines are.
enum Bound {
    Fence,
    Wall,
    Hedge,
}

/// The index `h` falls on among `weights` (each as likely as its weight; their sum above 0, as
/// the loader checks).
fn pick(h: u64, weights: &[u32]) -> usize {
    let total: u64 = weights.iter().map(|w| u64::from(*w)).sum();
    let mut r = h % total.max(1);
    for (i, w) in weights.iter().enumerate() {
        let w = u64::from(*w);
        if r < w {
            return i;
        }
        r -= w;
    }
    weights.len() - 1
}

/// Grows farmland with the numbers of `farm` (module docs): the blocks, then their gates from the
/// lanes and the middle.
pub(super) fn grow(land: &mut Land, setting: &Setting, farm: FieldBlocks) {
    let (w, h) = (land.width(), land.height());
    let (k, world) = (land.kit, land.world);
    let blocks = Blocks::new(world.seed, farm.block);
    let own = (land.content.lands().get(setting.landscape)).map(|d| d.levels);
    // The sides towards another land (or none): their rim is a hedge.
    let closed: Vec<Dir> = [Dir::N, Dir::E, Dir::S, Dir::W]
        .into_iter()
        .filter(|d| !(setting.neighbors.iter()).any(|(n, l)| n == d && Some(*l) == own))
        .collect();
    let closing = |p: Pos| {
        (closed.iter()).any(|d| match d {
            Dir::N => p.y == 0,
            Dir::S => p.y == h - 1,
            Dir::W => p.x == 0,
            _ => p.x == w - 1,
        })
    };
    let mut line = Grid::new(w, h, false);
    for p in land.cells() {
        let cell = world.cell(p);
        let (b, on_line) = blocks.at(cell);
        let open = land.field_may_block(p) && land.is_walkable(p) && !land.is_water(p);
        if on_line || closing(p) {
            if open {
                let t = match blocks.bound(&farm, b) {
                    _ if closing(p) => k.bush,
                    Bound::Fence => k.fence,
                    Bound::Wall => k.drystone_wall,
                    Bound::Hedge => k.bush,
                };
                land.set_by_field(p, t);
                line[p] = true;
            }
            continue;
        }
        if !land.may_cover(p) || land.get(p) != Some(land.ground) {
            continue;
        }
        let t = match blocks.ground(&farm, b, cell) {
            Ground::Plough => k.plough,
            Ground::Stubble => k.stubble,
            Ground::Crop => k.crop,
            Ground::Pasture => k.grass,
            Ground::Fallow if world.hash("fallow", p, 6) == 0 => k.flowers,
            Ground::Fallow => k.tall_grass,
            Ground::Tree if open => k.tree,
            Ground::Tree => continue,
        };
        land.set_by_field(p, t);
    }
    gates(land, &blocks, &line);
}

/// Sets the gates (module docs): from the lanes and roads (else the start), while a part of a
/// block the square holds is not reached, each such block beside the reached ways (in the order of
/// their places in the world) gets a gate in one of its line cells between it and a reached cell,
/// chosen by a hash of the block, and the ways are followed on through it. Never on the rim.
fn gates(land: &mut Land, blocks: &Blocks, line: &Grid<bool>) {
    let (w, h) = (land.width(), land.height());
    let (k, world) = (land.kit, land.world);
    let way = |land: &Land, p: Pos| {
        land.in_bounds(p) && (land.get(p) == Some(k.gate) || land.is_walkable(p) && !line[p])
    };
    let mut reached = Grid::new(w, h, false);
    let mut roots: Vec<Pos> = (land.cells())
        .filter(|p| land.get(*p) == Some(k.road))
        .collect();
    if roots.is_empty() {
        roots.extend(super::reach::start(land));
    }
    follow(land, &way, &mut reached, roots);
    // The line cells a gate may take: off the rim, between two ways across the line.
    let lines: Vec<Pos> = (land.cells())
        .filter(|p| line[*p] && !land.on_edge(*p))
        .collect();
    // Where a gate at `p` leads from a reached way to one not reached yet, if it does.
    let beyond = |land: &Land, reached: &Grid<bool>, p: Pos| {
        [(Dir::N, Dir::S), (Dir::W, Dir::E)]
            .into_iter()
            .find_map(|(a, b)| {
                let (pa, pb) = (p.step(a), p.step(b));
                let opens = way(land, pa) && way(land, pb) && reached[pa] != reached[pb];
                opens.then_some(if reached[pa] { pb } else { pa })
            })
    };
    // In passes: each block (by its place in the world) whose part the reached ways border gets
    // its gate, while its part is still not reached.
    loop {
        let mut options: BTreeMap<Block, Vec<Pos>> = BTreeMap::new();
        for &p in &lines {
            if land.get(p) == Some(k.gate) {
                continue;
            }
            if let Some(q) = beyond(land, &reached, p) {
                options
                    .entry(blocks.at(world.cell(q)).0)
                    .or_default()
                    .push(p);
            }
        }
        if options.is_empty() {
            break;
        }
        for (block, cells) in options {
            let still: Vec<Pos> = (cells.into_iter())
                .filter(|p| beyond(land, &reached, *p).is_some())
                .collect();
            if still.is_empty() {
                continue;
            }
            let gate = still[(blocks.hash("field_gate", block, 0) % still.len() as u64) as usize];
            land.set(gate, k.gate);
            follow(land, &way, &mut reached, vec![gate]);
        }
    }
}

/// Marks in `reached` every cell `way` lets through from `from`, 4-connected.
fn follow(
    land: &Land,
    way: &impl Fn(&Land, Pos) -> bool,
    reached: &mut Grid<bool>,
    from: Vec<Pos>,
) {
    let mut queue: Vec<Pos> = from.into_iter().filter(|p| way(land, *p)).collect();
    for p in &queue {
        reached[*p] = true;
    }
    while let Some(c) = queue.pop() {
        for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let q = c.step(d);
            if way(land, q) && !reached[q] {
                reached[q] = true;
                queue.push(q);
            }
        }
    }
}
