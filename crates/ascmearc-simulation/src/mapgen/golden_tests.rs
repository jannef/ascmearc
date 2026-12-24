//! The golden chunk hashes (docs/design/continuous-world.md §3.3, §13 G2): the terrain the
//! generators make for a square, a rock chunk, and a floor, each for three seeds, hashed against
//! committed values. A stored chunk is kept as its differences from regenerated terrain, so a
//! change to a generator's output would corrupt it silently: when one of these fails, bump
//! [`MAPGEN_VERSION`] and put the new hashes here (docs/dev/mapgen.md "The generator's
//! version").

use super::*;
use crate::content::local_area_id;
use crate::test_support::CONTENT;
use crate::world::{fnv1a, fnv1a_fold};

/// The seeds each chunk is made for.
const SEEDS: [u64; 3] = [1, 2, 3];

/// The continuous world's square, 120 × 120.
const SQUARE: (i32, i32) = (120, 120);

/// FNV-1a over the terrain's size, its cells' terrain ids by name (row by row), and the ground
/// under its features and doors: what a stored chunk keeps its differences from.
fn hash(template: &LevelTemplate) -> u64 {
    let name = |t: TerrainId| CONTENT.terrain(t).id.as_bytes();
    let terrain = &template.terrain;
    let mut h = fnv1a(
        &[
            terrain.width().to_le_bytes(),
            terrain.height().to_le_bytes(),
        ]
        .concat(),
    );
    for y in 0..terrain.height() {
        for x in 0..terrain.width() {
            h = fnv1a_fold(fnv1a_fold(h, name(terrain[Pos::new(x, y)])), b";");
        }
    }
    for (p, t) in &template.ground {
        h = fnv1a_fold(h, &[p.x.to_le_bytes(), p.y.to_le_bytes()].concat());
        h = fnv1a_fold(fnv1a_fold(h, name(*t)), b";");
    }
    h
}

/// The hashes of `made` for each of [`SEEDS`] against `golden`, failing with what to do.
fn check(what: &str, golden: [u64; 3], made: impl Fn(u64) -> Result<Terrain, GenError>) {
    let hashes = SEEDS.map(|seed| hash(made(seed).expect("made").template()));
    assert_eq!(
        hashes, golden,
        "{what}: the generator's output changed. Bump `mapgen::MAPGEN_VERSION` and put the new \
         hashes in `golden_tests.rs` (docs/dev/mapgen.md \"The generator's version\")"
    );
}

/// A forest square of the Ascmearc at 120 × 120, its terrain alone (`local::make`, as
/// `local::generate_sized` makes it before its contents).
#[test]
fn a_square_s_terrain_is_unchanged() {
    let id = local_area_id(Pos::new(50, 22));
    assert!(
        CONTENT.local_area("ascmearc", &id).is_some(),
        "{id} is a square"
    );
    check(
        "the square",
        [
            1386792982276067120,
            225659514156684667,
            11404159962489162037,
        ],
        |seed| {
            let effort = &mut Effort::default();
            local::make(&CONTENT, ("ascmearc", seed), &id, effort, (&[], SQUARE))
        },
    );
}

/// Lytelscræf's bottom floor, generated whole as today with the kobolds' hand-made cache
/// stamped into it ([`terrain`] with [`Shape::default`]).
#[test]
fn a_floor_s_terrain_is_unchanged() {
    check(
        "the floor",
        [
            18232561123485244477,
            17503157988791587775,
            9889287007566161203,
        ],
        |seed| {
            terrain(
                &CONTENT,
                ("ascmearc", seed),
                "lytelscraef:3",
                None,
                Shape::default(),
            )
        },
    );
}

/// A voronoi floor, whose physics must settle alike on every system (`ascmearc_floors::regions`).
#[test]
fn a_voronoi_floor_s_terrain_is_unchanged() {
    check(
        "the voronoi floor",
        [
            1560470407954904095,
            6329705704367486338,
            3523450760481419252,
        ],
        |seed| {
            let at = ("showcase", seed);
            terrain(&CONTENT, at, "pushed_rooms:3", None, Shape::default())
        },
    );
}

/// A floor of caves grown from regions and worn into a style (`voronoi/caves.rs`).
#[test]
fn a_floor_of_worn_caves_is_unchanged() {
    check(
        "the worn caves",
        [
            11481771751917621825,
            7224086488476616544,
            14860616688074696302,
        ],
        |seed| {
            let at = ("ascmearc", seed);
            terrain(&CONTENT, at, "deopgang:9", None, Shape::default())
        },
    );
}

/// A rock chunk at surface level: the mountain square (4, 12) of the Ascmearc, with veins for
/// seed 2 (docs/design/continuous-world.md §9.2, §10.1; `fill.rs`).
#[test]
fn a_rock_chunk_s_terrain_is_unchanged() {
    check(
        "the rock chunk",
        [
            8530572715220496549,
            18312553933748691293,
            8530572715220496549,
        ],
        |seed| square("ascmearc", seed, "rock:4,12,0"),
    );
}

/// The rock a long stair passes: under Ūtgang's square of the Ascmearc.
#[test]
fn a_deep_rock_chunk_s_terrain_is_unchanged() {
    check(
        "the deep rock",
        [
            14298346189068324947,
            3622260883306815056,
            7932358602696177956,
        ],
        |seed| {
            let lay = super::Lay::of_run(&CONTENT, "ascmearc", seed).expect("an overworld");
            lay.terrain(&CONTENT, ("ascmearc", seed), "rock:98,21,10")
        },
    );
}

/// A bridge square: the Wildlands' bridge's west square (62, 21), the river with the road over
/// it (docs/design/continuous-world.md §9.2; `local/crossing.rs`).
#[test]
fn a_bridge_square_s_terrain_is_unchanged() {
    check(
        "the bridge",
        [
            2374981541076486821,
            14796513575607523268,
            9839284992066258066,
        ],
        |seed| square("showcase", seed, "local:62,21"),
    );
}

/// A ford square: the Ascmearc's ford's west square (85, 28).
#[test]
fn a_ford_square_s_terrain_is_unchanged() {
    check(
        "the ford",
        [
            11528058840197840820,
            7889406687509150384,
            12149209031145551576,
        ],
        |seed| square("ascmearc", seed, "local:85,28"),
    );
}

/// The pass, Beorggeat (12, 28): rock with a way cut through it (`fill.rs`).
#[test]
fn the_pass_s_terrain_is_unchanged() {
    check(
        "the pass",
        [
            4386095369813583601,
            13418711815952304889,
            13275020761531010981,
        ],
        |seed| square("ascmearc", seed, "local:12,28"),
    );
}

/// Square `id` of `campaign`'s surface made for `seed` ([`square_terrain`], with the run's fall).
fn square(campaign: &str, seed: u64, id: &str) -> Result<Terrain, GenError> {
    let fall = Fall::of_world(&CONTENT, campaign, seed).expect("an overworld");
    square_terrain(&CONTENT, (campaign, seed), id, SQUARE, (&fall, None, None))
}
