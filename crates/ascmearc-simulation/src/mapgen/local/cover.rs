//! What grows and lies on the land of a local area, by landscape: ground cover in patches (green
//! hollows, tall grass, meadows of flowers), copses, undergrowth, lone trees, crags and boulders,
//! standing stones. Forest and dense forest grow by their own kind, `woods.rs`, on the same
//! pools and crags and shores; the hills by theirs, `terraces.rs`, on the same; the swamp by its
//! own, `fen.rs`, on the same crags.
//!
//! The land's shape is read from the world fields (`fields.rs`): woods where the canopy rises
//! above the land's level, pines where the stand is young, crags where the ground rises above its
//! rock level, pools where the wet lies above its water level, each level blending towards the
//! neighbors' near the sides, so a tree line or a crag line runs on into the next square. Ground
//! cover comes in patches of world noise sized as a share of the area, so a meadow has meadows
//! rather than speckle. These **field passes** decide each cell from the world fields and hashes
//! of its world coordinates only, so they alone may write the rim (`land.rs`, the rim rule); the
//! lone trees, bushes, and boulders scattered afterwards and the shores' reeds are the square's
//! own draws and stay off it.

use super::Setting;
use super::borders::Made;
use super::fields::Fields;
use super::land::{Claim, Land};
use super::ports::Port;
use crate::content::{LandKind, Landscape, TerrainId};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;
use ascmearc_floors::noise::Quantiles;

/// Open ground an obstacle may take: free, walkable, and not water.
fn open(land: &Land, p: Pos) -> bool {
    land.may_block(p) && land.is_walkable(p) && !land.is_water(p)
}

/// Open ground a field pass may put an obstacle on: as [`open`], and on the rim where no course
/// lies.
pub(super) fn field_open(land: &Land, p: Pos) -> bool {
    land.field_may_block(p) && land.is_walkable(p) && !land.is_water(p)
}

/// Per-cell jitter on the clumping of trees, so clumps have ragged edges.
const JITTER: i32 = 140;

/// How the woods of a landscape grow.
pub(super) struct Woods {
    /// Permille of the cells deep in the woods that hold a tree.
    pub trees: i32,
    /// Percent of the open cells in the woods that are bushes.
    pub undergrowth: i32,
    /// Percent of the trees that are leafy, by a hash of the place; the rest are conifers: pines
    /// where the stand is young, spruces elsewhere.
    pub leafy: i32,
}

/// Trees in the woods: clumped by a fine world noise with a jitter per cell, thinning out towards
/// the edge of the woods, mostly conifers (pines where the stand is young, spruces elsewhere)
/// with the woods' `leafy` share of leafy trees, with undergrowth between them and the
/// odd bush just outside, on the cells `may` allows.
pub(super) fn plant_woods_where(land: &mut Land, fields: &Fields, woods: &Woods, may: &Grid<bool>) {
    let (w, h) = (land.width(), land.height());
    let world = land.world;
    // Small clumps with ragged edges: fine noise plus a little jitter per cell.
    let field = world.field("clumps", w, h, &[(2, 1), (1, 1)]);
    let jitter = world.hashes("jitter", (w, h), 2 * JITTER as u32 + 1);
    let cells = (field.cells().iter().zip(&jitter)).map(|(f, j)| f + j - JITTER);
    let clumps = Grid::from_vec(w, h, cells.collect());
    let tree_cut = Quantiles::of(&clumps).cut(woods.trees);
    for p in land.cells() {
        if !may[p] || !field_open(land, p) {
            continue;
        }
        let d = fields.depth(p);
        if d <= 0 {
            if d > -20 && world.hash("edge_bush", p, 100) < 10 {
                land.set_by_field(p, land.kit.bush);
            }
            continue;
        }
        // The edge of the woods (the first 40 points of depth) is thinner.
        let thin = (40 - d).max(0) * 5;
        if clumps[p] - thin > tree_cut {
            let t = if world.hash("leafy_tree", p, 100) < woods.leafy {
                land.kit.tree
            } else if fields.young(p) {
                land.kit.pine
            } else {
                land.kit.spruce
            };
            land.set_by_field(p, t);
        } else if world.hash("undergrowth", p, 100) < woods.undergrowth {
            land.set_by_field(p, land.kit.bush);
        }
    }
}

/// Standing water where the wet lies above the land's level, laid for good, with reeds by
/// chance just short of it (a fen lays its own, `fen.rs`). Every land has the level; in most it
/// is seldom reached.
fn pools(land: &mut Land, fields: &Fields) {
    let k = land.kit;
    let world = land.world;
    for p in land.cells() {
        let wet = fields.wet(p);
        if wet > 0 && land.field_may_block(p) {
            land.set_by_field(p, k.water);
            land.set_claim(p, Claim::Fixed);
        } else if wet > -40
            && land.may_cover(p)
            && land.get(p) == Some(land.ground)
            && world.hash("reed_fringe", p, 100) < 25
        {
            land.set_by_field(p, k.reeds);
        }
    }
}

/// Crags where the ground rises above its rock level, with boulders fallen just short of them.
/// Every land has the level; in most it is seldom reached.
fn crags(land: &mut Land, fields: &Fields) {
    let k = land.kit;
    let world = land.world;
    for p in land.cells() {
        let rock = fields.rock(p);
        if rock > 0 && field_open(land, p) {
            land.set_by_field(p, k.crag);
        } else if rock > -30 && field_open(land, p) && world.hash("boulder_fringe", p, 100) < 18 {
            land.set_by_field(p, k.boulder);
        }
    }
}

/// Places `count` of `t` on open ground (per 80 × 40 cells, [`Land::per_cells`]), no two closer
/// than 10 columns (rows count double).
pub(super) fn scatter(land: &mut Land, rng: &mut Rng, count: i32, t: TerrainId) {
    let gap = 10;
    let (w, h) = (land.width(), land.height());
    let count = land.per_cells(count);
    let mut placed: Vec<Pos> = Vec::new();
    let mut tries = 0;
    while (placed.len() as i32) < count && tries < count * 40 {
        tries += 1;
        let p = Pos::new(rng.range(1, w - 2), rng.range(1, h - 2));
        let close = |q: &Pos| {
            let (dx, dy) = (q.x - p.x, 2 * (q.y - p.y));
            dx * dx + dy * dy < gap * gap
        };
        if !open(land, p) || placed.iter().any(close) {
            continue;
        }
        land.set(p, t);
        placed.push(p);
    }
}

/// Grows the land the way of its generator `kind`, and each other land a border brings into the
/// square (`borders.rs`) the way of its own on a copy of it, each cell taken from the growth of
/// its land; a mountain's rock where it reaches in, on open ground.
pub(super) fn grow(
    land: &mut Land,
    setting: &Setting,
    (kind, ports): (LandKind, &[Port]),
    rng: &mut Rng,
) {
    let size = (land.width(), land.height());
    let lands = super::borders::lands(
        land.content,
        &setting.around,
        land.world,
        setting.size,
        size,
    );
    let own = |m: &Made| matches!(m, Made::Land(l, _) if *l == setting.landscape);
    let mut others: Vec<Made> = lands
        .cells()
        .iter()
        .flatten()
        .filter(|m| !own(m))
        .copied()
        .collect();
    others.sort_unstable();
    others.dedup();
    // What the courses laid, the same in every land's growth.
    let laid = land.claim.clone();
    let open = |p: Pos| laid[p] != Claim::Fixed;
    // One reading of the world fields for every land that grows here: the levels are the place's.
    let fields = Fields::new(land, setting);
    let mut grown = Vec::new();
    for made in others {
        let mut copy = land.clone();
        let mine = |p: Pos| lands[p] == Some(made);
        match made {
            Made::Land(landscape, ground) => {
                let Some(def) = land.content.lands().get(landscape) else {
                    continue;
                };
                for p in land
                    .cells()
                    .filter(|p| mine(*p) && open(*p) && land.get(*p) == Some(land.ground))
                {
                    copy.terrain[p] = ground;
                }
                copy.ground = ground;
                grow_as(&mut copy, &fields, (landscape, def.kind, ports), rng);
            }
            Made::Rock => {
                for p in land.cells().filter(|p| mine(*p) && field_open(land, *p)) {
                    copy.set_by_field(p, land.kit.wall);
                }
            }
        }
        grown.push((made, copy));
    }
    grow_as(land, &fields, (setting.landscape, kind, ports), rng);
    for (made, copy) in grown {
        for p in land.cells().filter(|p| lands[*p] == Some(made) && open(*p)) {
            land.terrain[p] = copy.terrain[p];
            land.claim[p] = copy.claim[p];
            match copy.under.get(&p) {
                Some(&t) => land.under.insert(p, t),
                None => land.under.remove(&p),
            };
        }
    }
    // Deep water a land grew beside another's ground is still water there.
    let deep = land.kit.deep_water;
    let dry = |q: Pos| land.in_bounds(q) && !land.is_water(q);
    let shallow: Vec<Pos> = (land.cells())
        .filter(|p| open(*p) && land.get(*p) == Some(deep))
        .filter(|p| Dir::ALL.iter().any(|d| dry(p.step(*d))))
        .collect();
    for p in shallow {
        land.set_by_field(p, land.kit.water);
    }
    // Nor does a land's deep water cut off another's cells: its own growth never saw them.
    let left: Vec<Pos> = (land.cells())
        .filter(|p| open(*p) && land.get(*p) == Some(deep))
        .collect();
    super::fen::reach_islands(land, &left);
    // Farmland's gates, once every land's cells are in (`farm.rs`).
    let content = land.content;
    let kind_at = |p: Pos| match lands[p] {
        Some(Made::Land(l, _)) => content.lands().get(l).map(|d| d.kind),
        Some(Made::Rock) => None,
        None => Some(kind),
    };
    let farm = (land.cells()).find_map(|p| match kind_at(p) {
        Some(LandKind::Fields(f)) => Some(f),
        _ => None,
    });
    if let Some(farm) = farm {
        let farmland = |p: Pos| matches!(kind_at(p), Some(LandKind::Fields(_)));
        super::farm::gates_where(land, farm, farmland);
    }
}

/// Grows `landscape` the way of its generator `kind` (woods' trails and a fen's dry ways ending at
/// the way `ports`), and reeds along the shores of still water.
fn grow_as(
    land: &mut Land,
    fields: &Fields,
    (landscape, kind, ports): (Landscape, LandKind, &[Port]),
    rng: &mut Rng,
) {
    let fen = matches!(kind, LandKind::Fen(_));
    if !fen {
        pools(land, fields);
    }
    crags(land, fields);
    match kind {
        LandKind::Open(open) => super::open::grow(land, fields, landscape, open),
        LandKind::Woods(woods) => super::woods::grow(land, fields, &woods, ports, rng),
        LandKind::Terraces(terraces) => super::terraces::grow(land, fields, terraces),
        LandKind::Fen(levels) => super::fen::grow(land, fields, &levels, ports),
        LandKind::Fields(farm) => super::farm::grow(land, farm),
    }
    if !fen {
        shores(land);
    }
}

/// Beds of reeds here and there along the shores of ponds and lakes, in the shallows and on the
/// bank (not on the rim: a pond is the square's own).
fn shores(land: &mut Land) {
    let k = land.kit;
    let beds = (land.world).field("shore_beds", land.width(), land.height(), &[(2, 2), (1, 1)]);
    let cut = Quantiles::of(&beds).cut(300);
    let mut reeds = Vec::new();
    for p in land.cells() {
        if beds[p] <= cut {
            continue;
        }
        let t = land.get(p);
        let bank = t.is_some_and(|t| {
            let def = land.content.terrain(t);
            def.walkable && def.move_cost <= 100 && t != k.road && t != k.bridge
        }) && land.may_cover(p);
        // Within 2 columns and a row of still water.
        let near = (-1..=1)
            .any(|dy| (-2..=2).any(|dx| land.get(Pos::new(p.x + dx, p.y + dy)) == Some(k.water)));
        // A ruin's own water (a mill-pond) is laid for good, as its ground is.
        let shallows = t == Some(k.water)
            && land.may_cover(p)
            && Dir::ALL.iter().any(|d| {
                land.get(p.step(*d)).is_some_and(|q| {
                    q != k.water && q != k.reeds && land.content.terrain(q).walkable
                })
            });
        if (bank && near) || shallows {
            reeds.push(p);
        }
    }
    for p in reeds {
        land.set(p, k.reeds);
    }
}
