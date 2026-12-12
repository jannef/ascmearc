//! The sun's and the moons' shade on the current level, stored (#3398): which cells each body in
//! the sky reaches, open to the sky and shaded by no taller cell ([`super::sun`]'s march), a bit
//! per body per cell. Derived from the level's terrain and the sky's shadows, never saved or
//! hashed, and kept by the places those change:
//!
//! - **The terrain**: every writer of a level's terrain (`world/turn/terrain.rs`) tells it of the
//!   cell it changed ([`Shade::changed`]: the cells that cell's shadow can reach are marched again,
//!   only when its height or roof changed) and of a chunk loaded or put away
//!   ([`Shade::loaded`], [`Shade::unloaded`]: the chunk, and the cells beside it whose march
//!   reads into it).
//! - **The sky**: as the player perceives, where the clock moves outside a long action, and as a
//!   level becomes the player's (`WorldState::reshade`), [`Shade::set`] takes each body's shadow and marches a body again
//!   over the whole of it only when its [`March`] changed: its rounded line of cells, not the
//!   shadow's exact length, which moves every minute. A body that gives no light under a clear
//!   sky (the sun down, a moon down, new, or drowned by daylight) is not marched.
//! - **Its bounds**: a dense level's shade covers the level; a world's covers its focus (the
//!   anchor and its eight neighbours), where every reader of light is, and follows the anchor.
//!
//! Only the current level has one; a level left drops it. A reader ([`super::Sunlight::of`])
//! takes the stored bits where they hold its area for the shadow of the moment, and marches
//! afresh otherwise (a level not under the sky, a clock a test moved); debug builds check every
//! read against a fresh march.

use super::Sky;
use super::area::Area;
use super::sun::March;
use crate::chunk::{CHUNK, CHUNK_CELLS, Chunk};
use crate::content::{Content, TerrainId};
use crate::geom::Pos;
use crate::grid::Grid;
use crate::level_grid::LevelGrid;

#[cfg(test)]
thread_local! {
    /// How many times a body's shade was marched over everything shaded (tests).
    pub(crate) static FILLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The bodies a cell's bits can hold: the sun (bit 0) and the first seven moons. A body past
/// them is marched afresh.
pub(crate) const BODIES: usize = 8;

/// A level's stored shade (module docs); none until [`Shade::set`].
#[derive(Clone, Default)]
pub(crate) struct Shade(Option<Box<Shaded>>);

#[derive(Clone)]
struct Shaded {
    /// By terrain id: its height, and whether it is open to the sky (not roofed).
    profile: Vec<(u8, bool)>,
    /// By body (the sun, then the moons): its shadow and march, `None` while it gives no light.
    bodies: Vec<Option<Body>>,
    /// The cells it covers on a world (its focus); `None` on a dense level: all of it.
    bound: Option<Area>,
    /// Per cell, bit `b`: body `b` reaches it. The level's shape: on a world, the chunks
    /// loaded within `bound`.
    bits: LevelGrid<u8>,
}

#[derive(Clone)]
struct Body {
    shadow: [i16; 2],
    march: March,
}

/// Derived from the terrain and the sky, which are compared and printed themselves.
impl PartialEq for Shade {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Shade {}

impl std::fmt::Debug for Shade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shade")
    }
}

/// The shadow of each body of the clear sky `sky` that gives light (the sun, then the moons):
/// what [`Shade::set`] takes. Clouds only dim the light, so a body dark under a clear sky is dark
/// under any.
pub(crate) fn shadows(sky: &Sky) -> Vec<Option<[i16; 2]>> {
    let sun = sky.sun.is_up().then_some(sky.sun.shadow);
    let moons = (sky.moons.iter()).map(|m| m.shines().then_some(m.shadow));
    std::iter::once(sun).chain(moons).take(BODIES).collect()
}

impl Shade {
    /// Keeps the shade of `grid` (a level's terrain under `content`) for the bodies casting
    /// `shadows` ([`shadows`]) within `bound` (a world's focus; `None`: the whole level). Marches
    /// only what changed: a body whose march changed, and the chunks new to the bound.
    pub(crate) fn set(
        &mut self,
        grid: &LevelGrid<TerrainId>,
        content: &Content,
        shadows: &[Option<[i16; 2]>],
        bound: Option<Area>,
    ) {
        // Most calls: no shadow moved (they move about once a game minute) and the bound stayed.
        let cast = |b: &Option<Body>| b.as_ref().map(|b| b.shadow);
        if (self.0.as_ref()).is_some_and(|s| {
            s.bound == bound && s.bodies.iter().map(cast).eq(shadows.iter().copied())
        }) {
            return;
        }
        let tallest = content.tallest_terrain();
        let bodies: Vec<Option<Body>> = (shadows.iter())
            .map(|s| {
                s.map(|shadow| Body {
                    shadow,
                    march: March::new(shadow, tallest),
                })
            })
            .collect();
        let Some(shaded) = &mut self.0 else {
            let bits = match grid.dense() {
                Some(_) => LevelGrid::from(Grid::new(grid.width(), grid.height(), 0)),
                None => LevelGrid::chunked(grid.width(), grid.height()),
            };
            let mut shaded = Shaded {
                profile: (content.terrain_defs().iter())
                    .map(|t| (t.height, !t.roofed))
                    .collect(),
                bodies,
                bound,
                bits,
            };
            for c in shaded.chunks_new(grid) {
                shaded.bits.load(c, vec![0; CHUNK_CELLS]);
            }
            for b in 0..shaded.bodies.len() {
                shaded.fill_all(grid, b);
            }
            self.0 = Some(Box::new(shaded));
            return;
        };
        fn marched(b: &Option<Body>) -> Option<&March> {
            b.as_ref().map(|b| &b.march)
        }
        let changed: Vec<usize> = (0..bodies.len())
            .filter(|&b| {
                let was = shaded.bodies.get(b).and_then(marched);
                bodies[b].is_some() && was != marched(&bodies[b])
            })
            .collect();
        shaded.bodies = bodies;
        if shaded.bound != bound {
            shaded.rebound(grid, bound);
        }
        for b in changed {
            shaded.fill_all(grid, b);
        }
    }

    /// Drops it: the level is no longer the player's.
    pub(crate) fn clear(&mut self) {
        self.0 = None;
    }

    /// Cell `p` of `grid` changed from `was` to `now`: if its height or roof did, the cells its
    /// shadow can reach are marched again.
    pub(crate) fn changed(
        &mut self,
        grid: &LevelGrid<TerrainId>,
        p: Pos,
        was: TerrainId,
        now: TerrainId,
    ) {
        let Some(shaded) = &mut self.0 else {
            return;
        };
        if shaded.profile_of(was) == shaded.profile_of(now) {
            return;
        }
        for b in 0..shaded.bodies.len() {
            let Some(body) = &shaded.bodies[b] else {
                continue;
            };
            let reach = Area::around([p, body.march.farthest(p)], 0, grid.width(), grid.height());
            if let Some(area) = reach.and_then(|a| shaded.clip(a)) {
                shaded.fill(grid, b, area);
            }
        }
    }

    /// Chunk `c` of `grid` was just loaded: shaded if within the bound, and the cells beside it
    /// whose march reads into it marched again.
    pub(crate) fn loaded(&mut self, grid: &LevelGrid<TerrainId>, c: Chunk) {
        let Some(shaded) = &mut self.0 else {
            return;
        };
        if shaded.within(c) && !shaded.bits.is_loaded(c) {
            shaded.bits.load(c, vec![0; CHUNK_CELLS]);
        }
        shaded.around_chunk(grid, c);
    }

    /// Chunk `c` of `grid` was just put away: its shade goes, and the cells beside it whose march
    /// read into it are marched again.
    pub(crate) fn unloaded(&mut self, grid: &LevelGrid<TerrainId>, c: Chunk) {
        let Some(shaded) = &mut self.0 else {
            return;
        };
        shaded.bits.unload(c);
        shaded.around_chunk(grid, c);
    }

    /// Whether it holds the shade of every cell of `area` for body `body` casting `shadow`.
    pub(crate) fn holds(&self, body: usize, shadow: [i16; 2], area: Area) -> bool {
        let Some(shaded) = &self.0 else {
            return false;
        };
        let cast = (shaded.bodies.get(body)).and_then(Option::as_ref);
        cast.is_some_and(|b| b.shadow == shadow)
            && (shaded.bound).is_none_or(|a| a.contains(area.min) && a.contains(area.max))
    }

    /// Whether body `body` reaches cell `p` (where [`Shade::holds`] says it is kept).
    #[inline]
    pub(crate) fn reaches(&self, body: usize, p: Pos) -> bool {
        (self.0.as_ref())
            .and_then(|s| s.bits.get(p))
            .is_some_and(|bits| bits & (1 << body) != 0)
    }
}

impl Shaded {
    fn profile_of(&self, t: TerrainId) -> (u8, bool) {
        self.profile[usize::from(t.0)]
    }

    /// Whether chunk `c` lies within the bound.
    fn within(&self, c: Chunk) -> bool {
        self.bound.is_none_or(|b| meet(square(c), b).is_some())
    }

    /// `area` within the bound.
    fn clip(&self, area: Area) -> Option<Area> {
        match self.bound {
            Some(b) => meet(area, b),
            None => Some(area),
        }
    }

    /// The chunks loaded in `grid` within the bound and not yet shaded (none on a dense level).
    fn chunks_new(&self, grid: &LevelGrid<TerrainId>) -> Vec<Chunk> {
        match grid.dense() {
            Some(_) => Vec::new(),
            None => (grid.loaded())
                .filter(|&c| self.within(c) && !self.bits.is_loaded(c))
                .collect(),
        }
    }

    /// Moves the bound to `bound`: the chunks outside it dropped, those new to it shaded.
    fn rebound(&mut self, grid: &LevelGrid<TerrainId>, bound: Option<Area>) {
        self.bound = bound;
        let gone: Vec<Chunk> = (self.bits.loaded()).filter(|&c| !self.within(c)).collect();
        for c in gone {
            self.bits.unload(c);
        }
        for c in self.chunks_new(grid) {
            self.bits.load(c, vec![0; CHUNK_CELLS]);
            for b in 0..self.bodies.len() {
                self.fill(grid, b, square(c));
            }
        }
    }

    /// Marches every body again around chunk `c`, out as far as any body's march reads.
    fn around_chunk(&mut self, grid: &LevelGrid<TerrainId>, c: Chunk) {
        let margin = (self.bodies.iter().flatten())
            .map(|b| b.march.margin())
            .max()
            .unwrap_or(0);
        let s = square(c);
        let around = Area::around([s.min, s.max], margin, grid.width(), grid.height());
        if let Some(area) = around.and_then(|a| self.clip(a)) {
            for b in 0..self.bodies.len() {
                self.fill(grid, b, area);
            }
        }
    }

    /// Marches body `b` over everything shaded.
    fn fill_all(&mut self, grid: &LevelGrid<TerrainId>, b: usize) {
        #[cfg(test)]
        FILLS.with(|n| n.set(n.get() + 1));
        let blocks: Vec<Area> = match grid.dense() {
            Some(_) => Area::around(
                [
                    Pos::new(0, 0),
                    Pos::new(grid.width() - 1, grid.height() - 1),
                ],
                0,
                grid.width(),
                grid.height(),
            )
            .into_iter()
            .collect(),
            None => self.bits.loaded().map(square).collect(),
        };
        for area in blocks {
            self.fill(grid, b, area);
        }
    }

    /// Marches body `b` (if it gives light) over the cells of `area` it keeps.
    fn fill(&mut self, grid: &LevelGrid<TerrainId>, b: usize, area: Area) {
        let Self {
            profile,
            bodies,
            bits,
            ..
        } = self;
        let Some(body) = &bodies[b] else {
            return;
        };
        let of = |q: Pos| grid.get(q).map(|t| profile[usize::from(t.0)]);
        let lit = (body.march).sunny(
            area,
            |q| of(q).map_or(0, |p| p.0),
            |q| of(q).is_some_and(|p| p.1),
        );
        let bit = 1u8 << b;
        for (p, lit) in area.cells().zip(lit) {
            if let Some(cell) = bits.get_mut(p) {
                match lit {
                    true => *cell |= bit,
                    false => *cell &= !bit,
                }
            }
        }
    }
}

/// The cells of chunk `c`.
fn square(c: Chunk) -> Area {
    let o = c.origin();
    Area {
        min: o,
        max: Pos::new(o.x + CHUNK - 1, o.y + CHUNK - 1),
    }
}

/// The cells two areas share, if any.
fn meet(a: Area, b: Area) -> Option<Area> {
    let min = Pos::new(a.min.x.max(b.min.x), a.min.y.max(b.min.y));
    let max = Pos::new(a.max.x.min(b.max.x), a.max.y.min(b.max.y));
    (min.x <= max.x && min.y <= max.y).then_some(Area { min, max })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::SHADOW_ONE;
    use crate::test_support::builtin;

    /// A low sun in the east: a cell casts a shadow 3 cells long per cell of height, west.
    const EAST_SUN: [i16; 2] = [-3 * SHADOW_ONE as i16, 0];

    /// The cells of `area` the body casting `shadow` reaches, marched afresh.
    fn fresh(grid: &LevelGrid<TerrainId>, shadow: [i16; 2], area: Area) -> Vec<bool> {
        let content = builtin();
        let def = |q: Pos| grid.get(q).map(|t| content.terrain(*t));
        March::new(shadow, content.tallest_terrain()).sunny(
            area,
            |q| def(q).map_or(0, |t| t.height),
            |q| def(q).is_some_and(|t| !t.roofed),
        )
    }

    fn stored(shade: &Shade, area: Area) -> Vec<bool> {
        area.cells().map(|p| shade.reaches(0, p)).collect()
    }

    #[test]
    fn a_chunk_loaded_beside_the_shaded_ones_casts_its_shade_across_the_line() {
        let content = builtin();
        let id = |name: &str| content.terrain_id(name).expect(name);
        // Three chunks in a row; the shade kept on the first only (its bound).
        let mut grid = LevelGrid::chunked(3 * CHUNK, CHUNK);
        grid.load(Chunk::new(0, 0), vec![id("grass"); CHUNK_CELLS]);
        let bound = square(Chunk::new(0, 0));
        let mut shade = Shade::default();
        shade.set(&grid, &content, &[Some(EAST_SUN)], Some(bound));
        let edge = Area {
            min: Pos::new(100, 50),
            max: Pos::new(119, 70),
        };
        assert!(shade.holds(0, EAST_SUN, edge));
        assert!(stored(&shade, edge).iter().all(|&lit| lit), "open grass");

        // A pine (3 tall) just over the line: its shadow, 9 cells west, falls on the first.
        let mut cells = vec![id("grass"); CHUNK_CELLS];
        cells[(60 * CHUNK + 1) as usize] = id("pine");
        grid.load(Chunk::new(1, 0), cells);
        shade.loaded(&grid, Chunk::new(1, 0));
        assert!(!shade.reaches(0, Pos::new(115, 60)), "in the pine's shade");
        assert_eq!(stored(&shade, edge), fresh(&grid, EAST_SUN, edge));

        // Put away again, its shade goes with it.
        grid.unload(Chunk::new(1, 0));
        shade.unloaded(&grid, Chunk::new(1, 0));
        assert!(shade.reaches(0, Pos::new(115, 60)));
        assert_eq!(stored(&shade, edge), fresh(&grid, EAST_SUN, edge));
    }

    #[test]
    fn a_cell_that_grows_shades_its_shadow_and_a_shadow_of_the_same_march_keeps_it() {
        let content = builtin();
        let id = |name: &str| content.terrain_id(name).expect(name);
        let mut grid = LevelGrid::from(Grid::new(40, 20, id("grass")));
        let mut shade = Shade::default();
        shade.set(&grid, &content, &[Some(EAST_SUN)], None);
        let all = Area {
            min: Pos::new(0, 0),
            max: Pos::new(39, 19),
        };
        let p = Pos::new(30, 10);
        grid.set(p, id("pine"));
        shade.changed(&grid, p, id("grass"), id("pine"));
        assert!(!shade.reaches(0, Pos::new(25, 10)));
        assert_eq!(stored(&shade, all), fresh(&grid, EAST_SUN, all));

        // A shadow a hair longer draws the same cells: kept for it without a march.
        let longer = [EAST_SUN[0] - 1, 0];
        assert_eq!(
            March::new(longer, content.tallest_terrain()),
            March::new(EAST_SUN, content.tallest_terrain())
        );
        shade.set(&grid, &content, &[Some(longer)], None);
        assert!(shade.holds(0, longer, all));
        assert!(
            !shade.holds(0, EAST_SUN, all),
            "kept for the shadow of the moment"
        );
        assert_eq!(stored(&shade, all), fresh(&grid, longer, all));
    }
}
