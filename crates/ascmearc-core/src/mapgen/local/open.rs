//! Open country: the plains and the grassland (docs/design/level-generators.md §6.2). Everything
//! is placed by **the lie of the land**, a world field of long low waves (`lie`), against the
//! land's levels in `data/lands.toml` (`generator = { kind = "open", ... }`, [`Open`]):
//!
//! - the lowest hollows, below `water`, hold still water, kept two cells from the rim;
//! - the hollows, below `hollow`, green grass, with flowers where a fine world field (`blooms`)
//!   rises above `flowers` and buttercups at a bed's fringe; the woods grow in a hollow only
//!   (the copses: the canopy field against the land's level, as every land reads it, so a copse
//!   stands where a hollow also lies under a rise of the canopy), and near a side whose neighbour
//!   is woodier, where the canopy level is drawn below the land's own, so a forest's edge carries
//!   on into the open;
//! - the slopes, between, patches of tall grass (a fine world field, `sward`);
//! - the crests, above `crest`, dry grass, a boulder now and then (`boulders` per thousand crest
//!   cells, by a hash of the world cell), and a lone tree on each **top**: a crest cell higher
//!   than every other cell in sight ([`SIGHT`], ties by a hash of the world cell).
//!
//! Every step reads world fields and hashes of world cells only, never the square's stream, and
//! the lie is read over the square and the cells in sight around it, so a top is a top in every
//! square that sees it. The rim takes the ground cover and the common woods (the rim rule,
//! `land.rs`: the rim's class is read as every land reads it); the water, the boulders, and the
//! lone trees are the square's own and keep off it. Streams already run in the hollows' way:
//! the fall sends them downhill (`fall.rs`).

use super::Setting;
use super::cover::{Woods, plant_woods_where};
use super::fields::Fields;
use super::land::{Claim, Land};
use super::noise::World;
use crate::content::Open;
use crate::geom::Pos;
use crate::grid::Grid;

/// The lie of the land's octaves: long, low waves (lattice steps in rows, weights).
pub(super) const LIE: &[(i32, i32)] = &[(12, 3), (5, 1)];
/// The flower beds' and the tall grass's octaves: patches a few cells across.
const PATCHES: &[(i32, i32)] = &[(3, 2), (1, 1)];
/// Tall grass on a slope where the `sward` field rises above this (about half the slopes).
const SWARD: i32 = 505;
/// How far a top is seen from: half-widths in columns and rows. A top is higher than every cell
/// within this ellipse around it.
pub(super) const SIGHT: (i32, i32) = (16, 8);
/// How far the square's own water and lone trees keep from the rim.
const MARGIN: i32 = 2;
/// The copses' woods: as thick as a forest's in the hollows.
const COPSES: Woods = Woods {
    trees: 700,
    undergrowth: 20,
    leafy: 30,
};

/// Where a cell lies on the lie of the land, lowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Band {
    Water,
    Hollow,
    Slope,
    Crest,
}

/// The lie of the land over a square and the cells in sight around it.
pub(super) struct Lie {
    world: World,
    values: Grid<i32>,
}

impl Lie {
    /// The lie over the `w`×`h` square at `world`, and [`SIGHT`] beyond each side.
    pub fn of(world: World, (w, h): (i32, i32)) -> Self {
        let (sx, sy) = SIGHT;
        let wide = World {
            origin: Pos::new(world.origin.x - sx, world.origin.y - sy),
            ..world
        };
        Self {
            world,
            values: wide.field("lie", w + 2 * sx, h + 2 * sy, LIE),
        }
    }

    /// The lie at the square's cell `p` (or one in sight beyond its sides), 0 to 1000.
    pub fn at(&self, p: Pos) -> i32 {
        self.values[Pos::new(p.x + SIGHT.0, p.y + SIGHT.1)]
    }

    /// Where `p` lies for the levels of `open`.
    pub fn band(&self, open: &Open, p: Pos) -> Band {
        let lie = self.at(p);
        if lie < open.water {
            Band::Water
        } else if lie < open.hollow {
            Band::Hollow
        } else if lie <= open.crest {
            Band::Slope
        } else {
            Band::Crest
        }
    }

    /// `p`'s height with its tie-break, a hash of the world cell: no two cells are level.
    fn rank(&self, p: Pos) -> (i32, i32) {
        (self.at(p), self.world.hash("top", p, 1 << 20))
    }

    /// Whether `p` is a top: higher than every other cell within [`SIGHT`].
    pub fn top(&self, p: Pos) -> bool {
        let (sx, sy) = SIGHT;
        let here = self.rank(p);
        // Most cells fail against a neighbour: try those first.
        let mut near = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
        let higher = |(dx, dy): (i32, i32)| {
            let q = Pos::new(p.x + dx, p.y + dy);
            (dx, dy) != (0, 0) && self.rank(q) > here
        };
        if near.any(higher) {
            return false;
        }
        let mut in_sight = (-sy..=sy)
            .flat_map(|dy| (-sx..=sx).map(move |dx| (dx, dy)))
            .filter(|(dx, dy)| (dx * sy).pow(2) + (dy * sx).pow(2) <= (sx * sy).pow(2));
        !in_sight.any(higher)
    }
}

/// Grows open country with the levels of `open` (module docs).
pub(super) fn grow(land: &mut Land, fields: &Fields, setting: &Setting, open: Open) {
    let (w, h) = (land.width(), land.height());
    let (k, world) = (land.kit, land.world);
    let lie = Lie::of(world, (w, h));
    let band = Grid::from_vec(w, h, land.cells().map(|p| lie.band(&open, p)).collect());
    let inside =
        |p: Pos| (MARGIN..w - MARGIN).contains(&p.x) && (MARGIN..h - MARGIN).contains(&p.y);
    // The ground cover, on the rim too: wherever the land's own ground still lies.
    let blooms = world.field("blooms", w, h, PATCHES);
    let sward = world.field("sward", w, h, PATCHES);
    for p in land.cells() {
        if !land.may_cover(p) || land.get(p) != Some(land.ground) {
            continue;
        }
        let t = match band[p] {
            Band::Water | Band::Hollow if blooms[p] > open.flowers => k.flowers,
            Band::Water | Band::Hollow if blooms[p] > open.flowers - 40 => k.buttercups,
            Band::Water | Band::Hollow => k.grass,
            Band::Slope if sward[p] > SWARD => k.tall_grass,
            Band::Slope => continue,
            Band::Crest => k.dry_grass,
        };
        land.set_by_field(p, t);
    }
    // Still water in the lowest hollows, laid for good.
    let free = |land: &Land, p: Pos| land.may_block(p) && land.is_walkable(p) && !land.is_water(p);
    for p in land.cells() {
        if band[p] == Band::Water && inside(p) && free(land, p) {
            land.set(p, k.water);
            land.set_claim(p, Claim::Fixed);
        }
    }
    // The copses: the woods in the hollows, and wherever a woodier neighbour draws the canopy
    // level below the land's own; on the rim as every land has them.
    let own = (land.content.lands().get(setting.landscape)).map_or(i32::MAX, |d| d.levels.canopy);
    let may = Grid::from_vec(
        w,
        h,
        (land.cells())
            .map(|p| land.on_edge(p) || band[p] <= Band::Hollow || fields.canopy_level(p) < own)
            .collect(),
    );
    plant_woods_where(land, fields, &COPSES, &may);
    // A lone tree on every top, and a boulder now and then on the crests.
    for p in land.cells() {
        if band[p] != Band::Crest || !inside(p) || !free(land, p) {
            continue;
        }
        if lie.top(p) {
            land.set(p, k.tree);
        } else if world.hash("crest_boulder", p, 1000) < open.boulders {
            land.set(p, k.boulder);
        }
    }
}
