//! What grows and lies on the land of a local area, by landscape: ground cover in patches (green
//! hollows, tall grass, meadows of flowers), woods from copses to thick forest, undergrowth, lone
//! trees, crags and boulders, standing stones, and the pools and reeds of a swamp.
//!
//! The land's shape is read from the world fields (`fields.rs`): woods where the canopy rises
//! above the land's level, pines where the stand is young, crags where the ground rises above its
//! rock level, pools where the wet lies above its water level, each level blending towards the
//! neighbors' near the sides, so a tree line or a crag line runs on into the next square. Ground
//! cover comes in patches of world noise sized as a share of the area, so a meadow has meadows
//! rather than speckle. These **field passes** decide each cell from the world fields and hashes
//! of its world coordinates only, so they alone may write the rim (`land.rs`, the rim rule); the
//! lone trees, bushes, and boulders scattered afterwards, the trails, and the shores' reeds are
//! the square's own draws and stay off it.

use super::Setting;
use super::fields::Fields;
use super::land::{Claim, Land};
use super::noise::Quantiles;
use super::reach;
use crate::content::{LandKind, TerrainId};
use crate::geom::{Dir, Pos};
use crate::rng::Rng;

/// Open ground an obstacle may take: free, walkable, and not water.
fn open(land: &Land, p: Pos) -> bool {
    land.may_block(p) && land.is_walkable(p) && !land.is_water(p)
}

/// Open ground a field pass may put an obstacle on: as [`open`], and on the rim where no course
/// lies.
fn field_open(land: &Land, p: Pos) -> bool {
    land.field_may_block(p) && land.is_walkable(p) && !land.is_water(p)
}

/// Covers a `share` (permille) of the map, in blobs of the world field `name` with `octaves`,
/// with `t` wherever the terrain is one of `on` and ground cover may go.
fn patches(
    land: &mut Land,
    name: &str,
    (octaves, share): (&[(i32, i32)], i32),
    t: TerrainId,
    on: &[TerrainId],
) {
    let field = land.world.field(name, land.width(), land.height(), octaves);
    let cut = Quantiles::of(&field).cut(share);
    for p in land.cells() {
        if field[p] > cut && land.may_cover(p) && land.get(p).is_some_and(|g| on.contains(&g)) {
            land.set_by_field(p, t);
        }
    }
}

/// Per-cell jitter on the clumping of trees, so clumps have ragged edges.
const JITTER: i32 = 140;

/// How the woods of a landscape grow.
struct Woods {
    /// Permille of the cells deep in the woods that hold a tree.
    trees: i32,
    /// Percent of the open cells in the woods that are bushes.
    undergrowth: i32,
}

/// Grass in the clearings: wherever the woods are at least `margin` away.
fn clearings(land: &mut Land, fields: &Fields, margin: i32) {
    for p in land.cells() {
        if fields.depth(p) < -margin && land.may_cover(p) && land.get(p) == Some(land.ground) {
            land.set_by_field(p, land.kit.grass);
        }
    }
}

/// Trees in the woods: clumped by a fine world noise with a jitter per cell, thinning out towards
/// the edge of the woods, pines where the stand is young, with undergrowth between them and the
/// odd bush just outside.
fn plant_woods(land: &mut Land, fields: &Fields, woods: &Woods) {
    let (w, h) = (land.width(), land.height());
    let world = land.world;
    // Small clumps with ragged edges: fine noise plus a little jitter per cell.
    let mut clumps = world.field("clumps", w, h, &[(2, 1), (1, 1)]);
    for p in land.cells() {
        clumps[p] += world.hash("jitter", p, 2 * JITTER as u32 + 1) - JITTER;
    }
    let tree_cut = Quantiles::of(&clumps).cut(woods.trees);
    for p in land.cells() {
        if !field_open(land, p) {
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
            let t = if fields.young(p) {
                land.kit.pine
            } else {
                land.kit.tree
            };
            land.set_by_field(p, t);
        } else if world.hash("undergrowth", p, 100) < woods.undergrowth {
            land.set_by_field(p, land.kit.bush);
        }
    }
}

/// Standing water where the wet lies above the land's level, laid for good, with reeds by
/// chance just short of it; crags where the ground rises above its rock level, with boulders
/// fallen just short of them. Every land has both levels; in most they are seldom reached.
fn pools_and_crags(land: &mut Land, fields: &Fields) {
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
/// than `gap` columns (rows count double).
fn scatter(land: &mut Land, rng: &mut Rng, count: i32, gap: i32, t: TerrainId) {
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

/// Grows the land the way of its generator `kind`, and reeds along the shores of still water.
pub(super) fn grow(land: &mut Land, setting: &Setting, kind: LandKind, rng: &mut Rng) {
    let fields = Fields::new(land, setting);
    pools_and_crags(land, &fields);
    match kind {
        LandKind::Plains => plains(land, &fields, rng),
        LandKind::Grassland => grassland(land, &fields, rng),
        LandKind::Forest => forest(land, &fields, rng),
        LandKind::DenseForest => dense_forest(land, &fields, rng),
        LandKind::Hills => hills(land, &fields, rng),
        LandKind::Swamp => swamp(land, &fields, rng),
    }
    if kind != LandKind::Swamp {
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

/// Dry grass with greener hollows, tall grass, a copse or a lone tree, bushes, a few boulders.
fn plains(land: &mut Land, fields: &Fields, rng: &mut Rng) {
    let k = land.kit;
    let ground = land.ground;
    patches(land, "grass", (&[(6, 2), (3, 1)], 280), k.grass, &[ground]);
    let tall = (&[(3, 2), (1, 1)][..], 110);
    patches(land, "tall_grass", tall, k.tall_grass, &[ground, k.grass]);
    patches(
        land,
        "buttercups",
        (&[(2, 1)], 25),
        k.buttercups,
        &[k.grass],
    );
    let woods = Woods {
        trees: 650,
        undergrowth: 15,
    };
    plant_woods(land, fields, &woods);
    let n = rng.range(1, 4);
    scatter(land, rng, n, 10, k.tree);
    let n = rng.range(6, 14);
    scatter(land, rng, n, 4, k.bush);
    let n = rng.range(1, 5);
    scatter(land, rng, n, 8, k.boulder);
}

/// Green meadows: tall grass, wildflowers and buttercups, copses with bushes at their edges, lone
/// trees.
fn grassland(land: &mut Land, fields: &Fields, rng: &mut Rng) {
    let k = land.kit;
    let ground = land.ground;
    patches(
        land,
        "tall_grass",
        (&[(5, 2), (2, 1)], 220),
        k.tall_grass,
        &[ground],
    );
    let fine = &[(3, 2), (1, 1)][..];
    patches(
        land,
        "flowers",
        (fine, 45),
        k.flowers,
        &[ground, k.tall_grass],
    );
    patches(
        land,
        "buttercups",
        (fine, 35),
        k.buttercups,
        &[ground, k.tall_grass],
    );
    let woods = Woods {
        trees: 700,
        undergrowth: 20,
    };
    plant_woods(land, fields, &woods);
    let n = rng.range(3, 7);
    scatter(land, rng, n, 8, k.tree);
    let n = rng.range(4, 10);
    scatter(land, rng, n, 5, k.bush);
    let n = rng.range(0, 2);
    scatter(land, rng, n, 10, k.boulder);
}

/// Woods of leafy trees and stands of pines, with undergrowth and bluebells; grassy clearings.
fn forest(land: &mut Land, fields: &Fields, rng: &mut Rng) {
    let k = land.kit;
    let ground = land.ground;
    clearings(land, fields, 40);
    let fine = &[(3, 2), (1, 1)][..];
    patches(land, "flowers", (fine, 60), k.flowers, &[k.grass]);
    patches(land, "bluebells", (fine, 40), k.bluebells, &[ground]);
    let woods = Woods {
        trees: 600,
        undergrowth: 16,
    };
    plant_woods(land, fields, &woods);
    let n = rng.range(1, 4);
    scatter(land, rng, n, 10, k.boulder);
}

/// Thick woods, mostly pines, crossed by game trails from the middle out towards every side.
fn dense_forest(land: &mut Land, fields: &Fields, rng: &mut Rng) {
    let k = land.kit;
    let ground = land.ground;
    clearings(land, fields, 30);
    patches(
        land,
        "bluebells",
        (&[(3, 2), (1, 1)], 25),
        k.bluebells,
        &[ground],
    );
    let woods = Woods {
        trees: 760,
        undergrowth: 24,
    };
    plant_woods(land, fields, &woods);
    let n = rng.range(1, 3);
    scatter(land, rng, n, 10, k.boulder);
    let from = land.center();
    for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
        reach::trail(land, rng, from, side);
    }
}

/// Rocky slopes with grassy patches, crags with boulders fallen around them (the height field,
/// [`pools_and_crags`]), a few pines, and now and then a standing stone.
fn hills(land: &mut Land, fields: &Fields, rng: &mut Rng) {
    let k = land.kit;
    let ground = land.ground;
    patches(land, "grass", (&[(6, 2), (3, 1)], 380), k.grass, &[ground]);
    patches(
        land,
        "tall_grass",
        (&[(3, 2), (1, 1)], 60),
        k.tall_grass,
        &[k.grass],
    );
    let woods = Woods {
        trees: 600,
        undergrowth: 10,
    };
    plant_woods(land, fields, &woods);
    let n = rng.range(5, 10);
    scatter(land, rng, n, 6, k.boulder);
    let n = rng.range(3, 7);
    scatter(land, rng, n, 6, k.bush);
    if rng.chance(35) {
        let n = rng.range(1, 2);
        scatter(land, rng, n, 16, k.standing_stone);
    }
}

/// Marsh with pools of still water fringed with reeds (the wetness field, [`pools_and_crags`]),
/// grassy hummocks, willows, dead trees.
fn swamp(land: &mut Land, fields: &Fields, rng: &mut Rng) {
    let k = land.kit;
    let ground = land.ground;
    patches(land, "reeds", (&[(3, 2), (1, 1)], 50), k.reeds, &[ground]);
    patches(land, "grass", (&[(4, 2), (2, 1)], 120), k.grass, &[ground]);
    let woods = Woods {
        trees: 520,
        undergrowth: 12,
    };
    plant_woods(land, fields, &woods);
    let n = rng.range(5, 12);
    scatter(land, rng, n, 5, k.dead_tree);
    let n = rng.range(2, 5);
    scatter(land, rng, n, 6, k.bush);
}
