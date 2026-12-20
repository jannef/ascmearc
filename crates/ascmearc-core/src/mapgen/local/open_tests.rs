//! Open country (`open.rs`, docs/design/level-generators.md §6.2): what it puts where, read
//! against the lie of the land the test reads itself, on bare squares of plains and grassland
//! with no neighbours (so every level is the land's own).

use super::fields::Fields;
use super::kit::Kit;
use super::land::Land;
use super::noise::World;
use super::open::{self, Band, Lie};
use super::{SIZE, Setting};
use crate::content::{LandKind, Landscape, Open};
use crate::geom::Pos;
use crate::test_support::CONTENT;

/// Squares of plains and grassland at a few places in the world.
const SQUARES: [(Landscape, u64, (i32, i32)); 6] = [
    (Landscape::Plains, 1, (42, 19)),
    (Landscape::Plains, 2, (43, 20)),
    (Landscape::Plains, 3, (10, 50)),
    (Landscape::Grassland, 1, (40, 10)),
    (Landscape::Grassland, 2, (41, 11)),
    (Landscape::Grassland, 3, (70, 30)),
];

/// A bare square of `landscape` (no courses, no glade, no neighbours) grown as open country, its
/// levels, the lie under it, and its world fields.
fn grown(
    landscape: Landscape,
    seed: u64,
    (cx, cy): (i32, i32),
) -> (Land<'static>, Open, Lie, Fields) {
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let def = CONTENT.lands().get(landscape).expect("a land");
    let LandKind::Open(levels) = def.kind else {
        panic!("{landscape:?} is open country");
    };
    let ground = match landscape {
        Landscape::Plains => CONTENT.terrain_id("dry_grass").expect("dry grass"),
        _ => kit.grass,
    };
    let world = World {
        seed,
        origin: Pos::new(cx * SIZE.0, cy * SIZE.1),
    };
    let setting = Setting {
        landscape,
        ground,
        roads: Vec::new(),
        course: Vec::new(),
        river: false,
        rivers: *CONTENT.lands().rivers(),
        lakes: Vec::new(),
        around: Default::default(),
        neighbors: Vec::new(),
        crossings: Vec::new(),
        world,
        size: SIZE,
        crossing: None,
    };
    let mut land = Land::new(&CONTENT, kit, world, ground, SIZE);
    let fields = Fields::new(&land, &setting);
    open::grow(&mut land, &fields, &setting, levels);
    (land, levels, Lie::of(world, SIZE), fields)
}

/// Whether `p` keeps [`open`]'s margin from the rim.
fn inside(land: &Land, p: Pos) -> bool {
    (2..land.width() - 2).contains(&p.x) && (2..land.height() - 2).contains(&p.y)
}

/// The ground cover follows the bands: still water in the lowest hollows (and only there, off
/// the rim), green grass or flowers in the hollows, the land's ground or tall grass on the
/// slopes, dry grass on the crests. Trees, bushes, and boulders stand where their own rules say.
#[test]
fn the_ground_follows_the_lie_of_the_land() {
    let id = |name: &str| CONTENT.terrain_id(name).expect(name);
    let standing = [
        id("tree"),
        id("pine"),
        id("spruce"),
        id("bush"),
        id("boulder"),
    ];
    for (landscape, seed, cell) in SQUARES {
        let (land, levels, lie, _) = grown(landscape, seed, cell);
        for p in land.cells() {
            let t = land.get(p).expect("on the land");
            if standing.contains(&t) {
                continue;
            }
            let band = lie.band(&levels, p);
            let ok = match band {
                Band::Water if inside(&land, p) => t == id("water"),
                Band::Water | Band::Hollow => {
                    [id("grass"), id("flowers"), id("buttercups")].contains(&t)
                }
                Band::Slope => t == land.ground || t == id("tall_grass"),
                Band::Crest => t == id("dry_grass"),
            };
            let name = &CONTENT.terrain(t).id;
            assert!(
                ok,
                "{landscape:?} seed {seed} {cell:?}: {name} at {p} on {band:?}"
            );
        }
    }
}

/// A tree in open country off the rim (where the woods grow as in every land) stands in a copse,
/// in a hollow under a rise of the canopy, or alone on a top; and every top has its tree.
#[test]
fn trees_stand_in_the_hollows_and_alone_on_the_tops() {
    let id = |name: &str| CONTENT.terrain_id(name).expect(name);
    let mut tops = 0;
    for (landscape, seed, cell) in SQUARES {
        let (land, levels, lie, fields) = grown(landscape, seed, cell);
        for p in land.cells() {
            let t = land.get(p).expect("on the land");
            let top = inside(&land, p) && lie.band(&levels, p) == Band::Crest && lie.top(p);
            tops += i32::from(top);
            let tree = [id("tree"), id("pine"), id("spruce")].contains(&t);
            let copse = lie.band(&levels, p) <= Band::Hollow && fields.depth(p) > 0;
            assert!(
                !tree || copse || top || land.on_edge(p),
                "{landscape:?} seed {seed} {cell:?}: a tree at {p}"
            );
            assert!(
                !top || tree,
                "{landscape:?} seed {seed} {cell:?}: a bare top {p}"
            );
        }
    }
    assert!(tops > 0, "the squares have tops");
}
