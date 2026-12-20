//! The `woods` kind (`woods.rs`, #2640), step by step on the
//! showcase's forest and dense forest squares: the trees keep their stand's gap, the trails join
//! every attractor on dry footing, a loop is laid only where it cuts a detour, and the rim is what
//! the field passes made of it.

use super::fields::Fields;
use super::woods;
use super::*;
use crate::content::{Woods, local_area_id};
use crate::grid::Grid;
use crate::test_support::CONTENT;

/// The showcase's forest and dense forest squares the tests grow.
const SQUARES: [(i32, i32); 2] = [(25, 20), (10, 20)];

/// A woods square of the showcase at `cell` for `seed` with its courses laid, its rim sealed, and
/// its glade kept, as `build` makes it before the land grows; its fields, its land's numbers, and
/// its ports.
fn laid(seed: u64, cell: (i32, i32)) -> (Land<'static>, Fields, Woods, Vec<Port>) {
    let id = local_area_id(Pos::new(cell.0, cell.1));
    let area = CONTENT.local_area("showcase", &id).expect("an area");
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let setting = Setting::read(&CONTENT, &area, seed, SIZE);
    let def = CONTENT.lands().get(setting.landscape).expect("a land");
    let LandKind::Woods(woods) = def.kind else {
        panic!("{id} is not woods: {:?}", def.kind);
    };
    let streams = fall::Fall::of(&CONTENT, area.overworld, seed).at(area.pos);
    let ports = ports::route(&CONTENT, &area, &setting, &streams);
    let mut land = Land::new(
        CONTENT.view("showcase"),
        kit,
        setting.world,
        setting.ground,
        setting.size,
    );
    let courses = &mut courses(seed, &id);
    water::sides(&mut land, &setting);
    water::streams(
        &mut land,
        courses,
        &ports,
        (streams.spring, streams.pond),
        (None, false),
    );
    road::lay(&mut land, &setting.roads, &ports);
    road::open_corners(&mut land, &setting.crossings);
    ports::lay(&mut land, &ports);
    land.seal_rim();
    glade(&mut land, &mut Rng::map(seed, &id, 0), def.kind, def.glade);
    let fields = Fields::new(&land, &setting);
    (land, fields, woods, ports)
}

/// The rim's cells, row by row.
fn rim(land: &Land) -> Vec<(Pos, TerrainId)> {
    (land.cells())
        .filter(|p| land.on_edge(*p))
        .map(|p| (p, land.get(p).expect("on the map")))
        .collect()
}

/// Inside the rim, no two trees stand nearer than the gap of the stand at either (rows counting
/// double): `cover::scatter`'s rule, the gap read from the age at each place.
#[test]
fn trees_inside_keep_their_stand_s_gap() {
    for seed in 1..=3 {
        for cell in SQUARES {
            let (mut land, fields, woods, ports) = laid(seed, cell);
            let rng = &mut Rng::map(seed, "trees", 0);
            woods::grow(&mut land, &fields, &woods, &ports, rng);
            let k = land.kit;
            let trees: Vec<Pos> = (land.cells())
                .filter(|p| !land.on_edge(*p))
                .filter(|p| (land.get(*p)).is_some_and(|t| [k.tree, k.pine, k.spruce].contains(&t)))
                .collect();
            assert!(trees.len() > 50, "{cell:?} seed {seed}: {}", trees.len());
            for (i, a) in trees.iter().enumerate() {
                for b in &trees[i + 1..] {
                    let g = woods::gap(&fields, *a).min(woods::gap(&fields, *b));
                    let (dx, dy) = (a.x - b.x, 2 * (a.y - b.y));
                    assert!(
                        dx * dx + dy * dy >= g * g,
                        "{cell:?} seed {seed}: {a} and {b} nearer than {g}"
                    );
                }
            }
        }
    }
}

/// After the trails, every attractor is joined to the glade over dry footing (or the water a
/// trail wades), whatever thickets lay between.
#[test]
fn trails_join_every_attractor_on_dry_footing() {
    for seed in 1..=3 {
        for cell in SQUARES {
            let (mut land, fields, woods, ports) = laid(seed, cell);
            let rng = &mut Rng::map(seed, "trails", 0);
            woods::cover(&mut land, &fields, &woods);
            woods::plant(&mut land, &fields, &woods, rng);
            let attractors = woods::attractors(&land, &fields, &woods, &ports);
            assert!(attractors.len() > 2, "{cell:?} seed {seed}: {attractors:?}");
            woods::trails(&mut land, &fields, &attractors, woods.loops);
            let (w, h) = (land.width(), land.height());
            let trodden =
                |p: Pos| land.is_dry_footing(p) || land.is_water(p) && land.is_walkable(p);
            let reached = super::super::connect::flood(w, h, attractors[0], trodden);
            for a in &attractors {
                assert!(reached[*a], "{cell:?} seed {seed}: {a} off the trails");
            }
        }
    }
}

/// Trails, trees, and boulders are the square's own draws: the rim stays what the field passes
/// and the courses made it, through the join too.
#[test]
fn the_rim_is_what_the_fields_and_courses_give() {
    for seed in 1..=3 {
        for cell in SQUARES {
            let (mut land, fields, woods, ports) = laid(seed, cell);
            woods::cover(&mut land, &fields, &woods);
            let before = rim(&land);
            let rng = &mut Rng::map(seed, "rim", 0);
            woods::grow(&mut land, &fields, &woods, &ports, rng);
            let start = reach::start(&land).expect("a start");
            reach::join(&mut land, start, false).expect("joined");
            assert_eq!(rim(&land), before, "{cell:?} seed {seed}");
        }
    }
}

/// The woods are conifers but where a leafy tree grows (#3543): the woods' edge, and by the
/// place's hash the land's `young` percent in a young stand and its `leafy` percent elsewhere;
/// a conifer is a spruce by the place's hash the land's `spruce` percent of the time.
#[test]
fn conifers_stand_deep_in_the_woods_and_leafy_trees_where_the_rule_puts_them() {
    for seed in 1..=3 {
        for cell in SQUARES {
            let (mut land, fields, woods, ports) = laid(seed, cell);
            let rng = &mut Rng::map(seed, "kinds", 0);
            woods::grow(&mut land, &fields, &woods, &ports, rng);
            let k = land.kit;
            for p in land.cells() {
                let Some(t) = (land.get(p)).filter(|t| [k.tree, k.pine, k.spruce].contains(t))
                else {
                    continue;
                };
                let share = if fields.young(p) {
                    woods.young
                } else {
                    woods.leafy
                };
                let hashed = land.world.hash("leafy_tree", p, 100) < share as i32;
                let leafy = fields.depth(p) < 15 || hashed;
                let spruce = land.world.hash("spruce", p, 100) < woods.spruce as i32;
                let want = match (leafy, spruce) {
                    (true, _) => k.tree,
                    (false, true) => k.spruce,
                    (false, false) => k.pine,
                };
                assert_eq!(t, want, "{cell:?} seed {seed}: {p}");
            }
        }
    }
}

/// The trails `cells` on a 30 × 20 map.
fn trail_map(cells: &[Pos]) -> Grid<bool> {
    let mut on = Grid::new(30, 20, false);
    for p in cells {
        on[*p] = true;
    }
    on
}

/// A loop goes between the two ends of a long U, which are near through the wood, and nowhere
/// along a straight trail, whose ends are as far apart through the wood as along it.
#[test]
fn a_loop_cuts_a_detour_and_only_a_detour() {
    let u: Vec<Pos> = (2..18)
        .map(|y| Pos::new(5, y))
        .chain((5..=9).map(|x| Pos::new(x, 17)))
        .chain((2..17).map(|y| Pos::new(9, y)))
        .collect();
    let (a, b, bottom) = (Pos::new(5, 2), Pos::new(9, 2), Pos::new(7, 17));
    assert_eq!(woods::detour(&[bottom, a, b], &trail_map(&u)), Some((a, b)));
    let straight: Vec<Pos> = (2..28).map(|x| Pos::new(x, 10)).collect();
    let ends = [Pos::new(2, 10), Pos::new(15, 10), Pos::new(27, 10)];
    assert_eq!(woods::detour(&ends, &trail_map(&straight)), None);
}
