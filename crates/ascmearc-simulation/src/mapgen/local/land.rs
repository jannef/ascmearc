//! A local area under construction: terrain, the flow of running water, what is placed on it, and
//! which cells later passes may still change.
//!
//! **The rim rule**: the outermost row and column are made
//! only from world fields and courses. Courses (a river's or lake's band, a stream, the road) are
//! laid first; then [`Land::seal_rim`] claims every other rim cell [`Claim::Rim`], and from then
//! on [`Land::set`] leaves every rim cell as it is: only the field passes write a `Rim` cell
//! ([`Land::set_by_field`]), each from world fields and hashes of the cell's world coordinates,
//! never from a draw of the square's stream. So a retry (another attempt's stream) changes the
//! inside and never the edge, and the join, trails, and ruins never reach it.

use super::kit::Kit;
use super::noise::World;
use crate::content::{Content, CreatureSpawn, Flow, LightId, TerrainId, View};
use crate::door::Lock;
use crate::geom::Pos;
use crate::grid::Grid;
use crate::magic::LootCell;
use crate::object::Stack;
use crate::rng::Rng;
use ascmearc_floors::noise;
use std::collections::BTreeMap;

/// The cells a square's counts are written for: 80 × 40, the size local areas had before the walk.
pub(super) const COUNTED_PER: i64 = 80 * 40;

/// How much of a cell later passes may change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Claim {
    /// Anything may grow here.
    Free,
    /// Ground cover only (grass, flowers), never an obstacle: around the arrival, around ruins,
    /// along banks.
    Clear,
    /// Laid for good: water, roads, ruins.
    Fixed,
    /// A placed level's cells and the rock round it (`placed.rs`): laid for good, and no way is
    /// ever cut through it.
    Rock,
    /// On the rim, not laid by a course: only the field passes write it.
    Rim,
}

impl Claim {
    /// Laid for good: no pass that lays or grows anything changes it.
    pub fn is_for_good(self) -> bool {
        matches!(self, Claim::Fixed | Claim::Rock)
    }
}

#[derive(Clone, Debug)]
pub(super) struct Land<'a> {
    pub content: &'a Content,
    /// The campaign the run is of, whose vaults the land may stamp ([`Content::view`]).
    pub campaign: &'a str,
    pub kit: Kit,
    /// Where the square lies in the world, for world fields and hashes.
    pub world: World,
    /// What the land is laid round (its glade, its ways, its start): the square's middle, or a
    /// location's entrance (`placed.rs`).
    pub center: Pos,
    /// Whether the rim is sealed ([`Land::seal_rim`]).
    sealed: bool,
    /// The area's own ground.
    pub ground: TerrainId,
    pub terrain: Grid<TerrainId>,
    /// The ground under features and doors laid on other ground than the area's own
    /// (`crate::ground`; [`Land::set`] keeps it).
    pub under: BTreeMap<Pos, TerrainId>,
    pub claim: Grid<Claim>,
    /// Flow of every running water cell.
    pub flow: BTreeMap<Pos, Flow>,
    pub lights: BTreeMap<Pos, LightId>,
    /// Objects stamped from ruins.
    pub objects: BTreeMap<Pos, Vec<Stack>>,
    /// Where ruins stamped loot to roll, and what it may be.
    pub loot: Vec<(Pos, LootCell)>,
    /// Locks on doors stamped from ruins.
    pub locks: BTreeMap<Pos, Lock>,
    pub creatures: Vec<CreatureSpawn>,
}

impl<'a> Land<'a> {
    pub fn new(
        view: View<'a, 'a>,
        kit: Kit,
        world: World,
        ground: TerrainId,
        (width, height): (i32, i32),
    ) -> Self {
        Self {
            content: view.content(),
            campaign: view.campaign(),
            kit,
            world,
            center: Pos::new(width / 2, height / 2),
            sealed: false,
            ground,
            terrain: Grid::new(width, height, ground),
            under: BTreeMap::new(),
            claim: Grid::new(width, height, Claim::Free),
            flow: BTreeMap::new(),
            lights: BTreeMap::new(),
            objects: BTreeMap::new(),
            loot: Vec::new(),
            locks: BTreeMap::new(),
            creatures: Vec::new(),
        }
    }

    pub fn width(&self) -> i32 {
        self.terrain.width()
    }

    pub fn height(&self) -> i32 {
        self.terrain.height()
    }

    /// `n` of something counted per square (`lands.toml`'s ponds, ruins, and herds; the lone
    /// trees, bushes, and boulders; the joins), scaled to this square's cells: the counts are
    /// written for [`COUNTED_PER`] cells, so a square of 120 × 120 has 4.5 × as many and one of
    /// 80 × 40 just `n` (docs/design/continuous-world.md §3.1).
    pub fn per_cells(&self, n: i32) -> i32 {
        let cells = i64::from(self.width()) * i64::from(self.height());
        (i64::from(n) * cells / COUNTED_PER) as i32
    }

    /// How many of something this square has that a square of [`COUNTED_PER`] cells has with
    /// `percent` chance: the whole ones of `percent` scaled to its cells ([`Land::per_cells`]),
    /// and one more with the chance left over (one draw, as `rng.chance(percent)` at 80 × 40).
    pub fn per_cells_chance(&self, rng: &mut Rng, percent: u32) -> i32 {
        let scaled = self.per_cells(percent as i32).max(0) as u32;
        (scaled / 100) as i32 + i32::from(rng.chance(scaled % 100))
    }

    pub fn in_bounds(&self, p: Pos) -> bool {
        self.terrain.in_bounds(p)
    }

    /// On the outermost ring of cells, where walking on leaves the area.
    pub fn on_edge(&self, p: Pos) -> bool {
        p.x == 0 || p.y == 0 || p.x == self.width() - 1 || p.y == self.height() - 1
    }

    pub fn get(&self, p: Pos) -> Option<TerrainId> {
        self.terrain.get(p).copied()
    }

    pub fn claim(&self, p: Pos) -> Claim {
        self.claim.get(p).copied().unwrap_or(Claim::Fixed)
    }

    /// Whether `p` is a rim cell no step but the field passes may change any more.
    fn kept(&self, p: Pos) -> bool {
        self.sealed && self.on_edge(p)
    }

    /// Claims every rim cell no course has laid [`Claim::Rim`]; from now on only
    /// [`Land::set_by_field`] changes a rim cell, and only a `Rim` one.
    pub fn seal_rim(&mut self) {
        for p in self
            .cells()
            .filter(|p| self.on_edge(*p))
            .collect::<Vec<_>>()
        {
            if !self.claim(p).is_for_good() {
                self.claim.set(p, Claim::Rim);
            }
        }
        self.sealed = true;
    }

    /// Sets the terrain of `p` (dropping a flow it no longer has); a feature or a door laid on
    /// plain ground keeps it under it (`crate::ground::keep`). Once the rim is sealed, a rim cell
    /// is left as it is.
    pub fn set(&mut self, p: Pos, t: TerrainId) {
        if self.kept(p) {
            return;
        }
        self.put(p, t);
    }

    /// Sets the terrain of `p` from the world fields: as [`Land::set`], and also on a [`Claim::Rim`]
    /// cell. Only what a pure function of the world fields, the land's levels, and hashes of the
    /// cell's world coordinates decides goes through here.
    pub fn set_by_field(&mut self, p: Pos, t: TerrainId) {
        if self.kept(p) && self.claim(p) != Claim::Rim {
            return;
        }
        self.put(p, t);
    }

    fn put(&mut self, p: Pos, t: TerrainId) {
        if let Some(&old) = self.terrain.get(p) {
            let ground = (&mut self.under, || Some(self.ground));
            crate::ground::keep(self.content, ground, p, (old, t));
        }
        if self.terrain.set(p, t) && t != self.kit.running_water {
            self.flow.remove(&p);
        }
    }

    /// Sets the terrain of `p` even on the sealed rim: only for a lone corner that nothing can join,
    /// a band's water (`reach::close_corners`) or the last attempt's (`reach::join`).
    pub fn overgrow(&mut self, p: Pos, t: TerrainId) {
        self.put(p, t);
    }

    /// Lays running water flowing `flow` on `p` (not on a sealed rim).
    pub fn set_running(&mut self, p: Pos, flow: Flow) {
        if self.kept(p) {
            return;
        }
        if self.terrain.set(p, self.kit.running_water) {
            self.flow.insert(p, flow);
        }
    }

    /// Sets the claim on `p` (not on a sealed rim).
    pub fn set_claim(&mut self, p: Pos, claim: Claim) {
        if !self.kept(p) {
            self.claim.set(p, claim);
        }
    }

    /// Raises the claim on `p` to [`Claim::Clear`] if it is free.
    pub fn keep_clear(&mut self, p: Pos) {
        if !self.kept(p) && matches!(self.claim(p), Claim::Free) {
            self.claim.set(p, Claim::Clear);
        }
    }

    pub fn is_walkable(&self, p: Pos) -> bool {
        self.get(p)
            .is_some_and(|t| self.content.terrain(t).walkable)
    }

    pub fn is_water(&self, p: Pos) -> bool {
        self.get(p).is_some_and(|t| {
            let k = &self.kit;
            [k.water, k.deep_water, k.running_water, k.shallow_water].contains(&t)
        })
    }

    /// Walkable and quick to cross: no water, thicket, or reeds.
    pub fn is_dry_footing(&self, p: Pos) -> bool {
        self.get(p).is_some_and(|t| {
            let def = self.content.terrain(t);
            def.walkable && def.move_cost <= 100
        })
    }

    /// Whether an obstacle (tree, rock) may go on `p`.
    pub fn may_block(&self, p: Pos) -> bool {
        self.claim(p) == Claim::Free
    }

    /// Whether ground cover (grass, flowers) may go on `p`; on the rim, only from a field.
    pub fn may_cover(&self, p: Pos) -> bool {
        !self.claim(p).is_for_good()
    }

    /// Whether a field may put an obstacle on `p`: a free cell, or a rim cell no course laid.
    pub fn field_may_block(&self, p: Pos) -> bool {
        matches!(self.claim(p), Claim::Free | Claim::Rim)
    }

    /// Laid for good, by a course or the fields: no later step clears it.
    pub fn is_laid(&self, p: Pos) -> bool {
        self.claim(p).is_for_good() || self.claim(p) == Claim::Rim
    }

    /// Every cell, row by row.
    pub fn cells(&self) -> impl Iterator<Item = Pos> + use<> {
        let (w, h) = (self.width(), self.height());
        (0..h).flat_map(move |y| (0..w).map(move |x| Pos::new(x, y)))
    }

    /// Cells within an ellipse of half-widths `rx` (columns) and `ry` (rows) around `c` whose
    /// rim is pushed in and out by up to `wobble` permille of the radius (from `rng`).
    pub fn blob(&self, rng: &mut Rng, c: Pos, rx: i32, ry: i32, wobble: i32) -> Vec<Pos> {
        let (rx, ry) = (rx.max(1), ry.max(1));
        let bumps = noise::field(|n| rng.below(n), (2 * rx + 3, 2 * ry + 3), &[(1, 1)]);
        let mut cells = Vec::new();
        for dy in -ry - 1..=ry + 1 {
            for dx in -rx - 1..=rx + 1 {
                let p = Pos::new(c.x + dx, c.y + dy);
                if !self.in_bounds(p) {
                    continue;
                }
                let (u, v) = (
                    i64::from(dx) * 1000 / i64::from(rx),
                    i64::from(dy) * 1000 / i64::from(ry),
                );
                let bump = bumps[Pos::new(dx + rx + 1, dy + ry + 1)] - noise::MAX / 2;
                let rim = i64::from(1000 + bump * wobble / 500);
                if u * u + v * v <= rim * rim {
                    cells.push(p);
                }
            }
        }
        cells
    }
}
