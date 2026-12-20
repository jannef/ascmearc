//! Terraces (`terraces.rs`, docs/design/level-generators.md §6.3): what they put where, read
//! against the shelves the test reads itself, on bare squares of hills with no neighbours (so
//! every cell is terraced) and nothing laid before them.

use super::fields::Fields;
use super::kit::Kit;
use super::land::Land;
use super::noise::World;
use super::terraces::{self, BREAK_EVERY, Shelves};
use super::{SIZE, Setting};
use crate::content::{LandKind, Landscape, Terraces};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::test_support::CONTENT;

/// Squares at a few places in the world, by seed and overworld cell.
const SQUARES: [(u64, (i32, i32)); 6] = [
    (1, (20, 40)),
    (1, (21, 40)),
    (2, (24, 3)),
    (2, (5, 3)),
    (3, (40, 4)),
    (3, (70, 12)),
];

/// The hills' setting at `world` with no neighbours.
fn setting(world: World) -> Setting {
    Setting {
        landscape: Landscape::Hills,
        ground: CONTENT.terrain_id("rocky_ground").expect("rocky ground"),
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
    }
}

/// The hills' terraces.
fn levels() -> Terraces {
    let def = CONTENT.lands().get(Landscape::Hills).expect("hills");
    let LandKind::Terraces(t) = def.kind else {
        panic!("the hills are terraces");
    };
    t
}

/// A bare square of hills (no courses, no glade, no neighbours) at overworld cell `(cx, cy)`
/// grown as terraces, the shelves under it, and its world fields.
fn grown(seed: u64, (cx, cy): (i32, i32)) -> (Land<'static>, Shelves, Fields) {
    let kit = Kit::resolve(&CONTENT).expect("kit");
    let world = World {
        seed,
        origin: Pos::new(cx * SIZE.0, cy * SIZE.1),
    };
    let setting = setting(world);
    let mut land = Land::new(&CONTENT, kit, world, setting.ground, SIZE);
    let fields = Fields::new(&land, &setting);
    terraces::grow(&mut land, &fields, levels());
    let shelves = Shelves::of(&land, levels());
    (land, shelves, fields)
}

/// Whether `p` keeps two cells from the rim, as a break does.
fn inside(p: Pos) -> bool {
    (2..SIZE.0 - 2).contains(&p.x) && (2..SIZE.1 - 2).contains(&p.y)
}

/// The terrain id of `name`.
fn id(name: &str) -> crate::content::TerrainId {
    CONTENT.terrain_id(name).expect(name)
}

/// Crags stand where two shelves meet (or a break was cut through one, inside the rim), scree
/// lies at their foot on the low side with its boulders, pines stand on the shelves' backs or in
/// the woods, and a standing stone only on the top shelf.
#[test]
fn crags_and_scree_follow_the_shelves() {
    let mut crags = 0;
    for (seed, cell) in SQUARES {
        let (land, shelves, fields) = grown(seed, cell);
        let at = |p: Pos| format!("seed {seed} {cell:?}: {p}");
        for p in land.cells() {
            let t = land.get(p).expect("on the land");
            let below = shelves.below_crag(p);
            if shelves.crag(p) {
                crags += 1;
                assert!(
                    t == id("crag") || (inside(p) && t == land.ground),
                    "{}: {} on a crag",
                    at(p),
                    CONTENT.terrain(t).id
                );
                continue;
            }
            assert_ne!(t, id("crag"), "{}: a crag off the shelves' edges", at(p));
            if t == id("boulder") {
                assert_eq!(below, Some(1), "{}: a boulder off the scree", at(p));
            }
            if [id("grass"), id("tall_grass")].contains(&t) {
                assert_ne!(below, Some(1), "{}: grass on the scree", at(p));
            }
            if t == id("pine") {
                let back = matches!(below, Some(2..=3));
                assert!(back || fields.depth(p) > 0, "{}: a pine", at(p));
            }
            if t == id("tree") || t == id("spruce") {
                assert!(fields.depth(p) > 0, "{}: a tree out of the woods", at(p));
            }
            if t == id("standing_stone") {
                assert!(inside(p) && shelves.shelf(p) == 3, "{}: a stone", at(p));
            }
        }
    }
    assert!(crags > 0, "the squares have crags");
}

/// The crag cells 8-connected to each other, line by line in the order of their first cell.
fn lines(shelves: &Shelves) -> Vec<Vec<Pos>> {
    let (w, h) = SIZE;
    let mut seen = Grid::new(w, h, false);
    let mut lines = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let p = Pos::new(x, y);
            if seen[p] || !shelves.crag(p) {
                continue;
            }
            seen[p] = true;
            let mut line = vec![p];
            let mut i = 0;
            while let Some(&c) = line.get(i) {
                i += 1;
                for d in Dir::ALL {
                    let q = c.step(d);
                    if seen.get(q) == Some(&false) && shelves.crag(q) {
                        seen[q] = true;
                        line.push(q);
                    }
                }
            }
            lines.push(line);
        }
    }
    lines
}

/// Every crag line parting two shelves inside the rim has a break, a ramp cut through it from one shelf to
/// another, at least one per
/// [`BREAK_EVERY`] cells of its length inside the square, and every break keeps two cells from
/// the rim.
#[test]
fn breaks_cross_every_line_off_the_rim() {
    let mut broken = 0;
    for (seed, cell) in SQUARES {
        let (land, shelves, _) = grown(seed, cell);
        let (w, h) = SIZE;
        // The cells cut, and which break each belongs to (4-connected runs).
        let cut = |p: Pos| shelves.crag(p) && land.get(p) != Some(id("crag"));
        let mut ramp = Grid::new(w, h, usize::MAX);
        let mut ramps = 0;
        for p in land.cells() {
            if !cut(p) || ramp[p] != usize::MAX {
                continue;
            }
            let mut run = vec![p];
            ramp[p] = ramps;
            let mut i = 0;
            while let Some(&c) = run.get(i) {
                i += 1;
                for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                    let q = c.step(d);
                    if land.in_bounds(q) && cut(q) && ramp[q] == usize::MAX {
                        ramp[q] = ramps;
                        run.push(q);
                    }
                }
            }
            let at = format!("seed {seed} {cell:?}: the break at {p}");
            assert!(run.iter().all(|q| inside(*q)), "{at} reaches the rim");
            // It leads from one shelf to another.
            let ends: Vec<i32> = (run.iter())
                .flat_map(|q| [Dir::N, Dir::E, Dir::S, Dir::W].map(|d| q.step(d)))
                .filter(|q| land.is_walkable(*q) && !shelves.crag(*q))
                .map(|q| shelves.shelf(q))
                .collect();
            let (lo, hi) = (ends.iter().min(), ends.iter().max());
            assert!(lo.is_some() && lo < hi, "{at} leads nowhere: {ends:?}");
            ramps += 1;
        }
        for line in lines(&shelves) {
            // A knob, or a line whose part inside the rim has one shelf all round it, parts
            // nothing there and needs no break.
            let sides: std::collections::BTreeSet<i32> = (line.iter())
                .filter(|q| inside(**q))
                .flat_map(|q| [Dir::N, Dir::E, Dir::S, Dir::W].map(|d| q.step(d)))
                .filter(|q| land.is_walkable(*q) && !shelves.crag(*q))
                .map(|q| shelves.shelf(q))
                .collect();
            if sides.len() < 2 {
                continue;
            }
            let length = line.iter().filter(|p| inside(**p)).count();
            let breaks = (line.iter())
                .filter(|p| ramp[**p] != usize::MAX)
                .map(|p| ramp[*p])
                .collect::<std::collections::BTreeSet<_>>()
                .len();
            assert!(
                breaks >= length.div_ceil(BREAK_EVERY),
                "seed {seed} {cell:?}: the line at {} is {length} long with {breaks} breaks\n{}",
                line[0],
                around(&land, &shelves, line[0])
            );
            broken += breaks;
        }
    }
    assert!(broken > 0, "the squares have breaks");
}

/// Two squares side by side read the shelves alike across their edge: each puts a crag on its
/// rim where the shelves meet there, so a crag line runs on from one into the next.
#[test]
fn crags_meet_across_the_edge() {
    let (w, h) = SIZE;
    for (seed, (cx, cy)) in SQUARES {
        for side in [Dir::E, Dir::S] {
            let (dx, dy) = side.delta();
            let (a, sa, _) = grown(seed, (cx, cy));
            let (b, sb, _) = grown(seed, (cx + dx, cy + dy));
            // The facing rims: a's last column or row and b's first.
            let facing: Vec<(Pos, Pos)> = match side {
                Dir::E => (0..h)
                    .map(|y| (Pos::new(w - 1, y), Pos::new(0, y)))
                    .collect(),
                _ => (0..w)
                    .map(|x| (Pos::new(x, h - 1), Pos::new(x, 0)))
                    .collect(),
            };
            for (p, q) in facing {
                let at = format!("seed {seed} ({cx}, {cy}) {side:?}: {p} and {q}");
                // Each reads the other's rim cell, beyond its own, as the other does.
                let beyond = |r: Pos| Pos::new(r.x + dx * w, r.y + dy * h);
                assert_eq!(sa.shelf(beyond(q)), sb.shelf(q), "{at}");
                assert_eq!(sa.crag(beyond(q)), sb.crag(q), "{at}");
                let crag = |l: &Land, r: Pos| l.get(r) == Some(id("crag"));
                assert_eq!(crag(&a, p), sa.crag(p), "{at}");
                assert_eq!(crag(&b, q), sb.crag(q), "{at}");
            }
        }
    }
}

/// The cells around `at`, for a failure: each its shelf, or `A` for a crag, `=` for a crag cut.
fn around(land: &Land, shelves: &Shelves, at: Pos) -> String {
    let mut out = String::new();
    for y in at.y - 4..=at.y + 4 {
        for x in at.x - 8..=at.x + 8 {
            let p = Pos::new(x, y);
            let c = match land.get(p) {
                None => ' ',
                Some(t) if t == id("crag") => 'A',
                Some(_) if shelves.crag(p) => '=',
                Some(_) => char::from(b'0' + shelves.shelf(p) as u8),
            };
            out.push(c);
        }
        out.push('\n');
    }
    out
}
