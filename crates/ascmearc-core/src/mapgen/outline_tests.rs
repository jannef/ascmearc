//! Level outlines (`outline.rs`, #3237; docs/design/generator-recipes.md §4): a ring's and a
//! round's floors stay inside their shapes, a box's floor is today's, the named vaults find room
//! on every shape, the masks, the loader's checks, the draw, and the campaign's caves floors all
//! made. Every whole-floor fixture sets `hidden_caves.chance = 0`: hidden caves are dug later and
//! never ask the outline.

use super::outline::{self, Shape};
use super::*;
use crate::content::{ContentFiles, Generator};
use crate::test_support::CONTENT;
use crate::world::{fnv1a, fnv1a_fold};
use std::sync::LazyLock;

/// The fixture's floor: 100 × 40, a floor below it.
const FLOOR: &str = "fixture_outline:1";

/// The built-in files with `data/generators.toml`'s caves `outline` line given as `line`.
fn outline_files(line: &str) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    let mut found = false;
    files.edit_table("generators", |text| {
        let lines: Vec<&str> = (text.lines())
            .map(|l| match l.starts_with("outline = ") {
                true => {
                    found = true;
                    line
                }
                false => l,
            })
            .collect();
        lines.join("\n") + "\n"
    });
    assert!(found, "`data/generators.toml` gives the caves' `outline`");
    files
}

/// The built-in content plus a 100 × 40 caves branch with no hidden caves, its `outline` given
/// as `outline` (empty: the data's).
fn fixture(outline: &str) -> Content {
    let mut files = ContentFiles::builtin();
    let fixture = format!(
        "\n[[dungeon]]\nid = \"fixture_outline\"\ndepth = 2\n[dungeon.level]\n\
         generator = {{ kind = \"caves\", hidden_caves = {{ chance = 0, count = [1, 2], \
         size = [12, 60], system = 0, tip_weight = 3 }}{outline} }}\nsize = [100, 40]\n\
         danger = 1\npopulation = [\"rat\"]\npopulation_count = 0\nspawn = {{ chance = 0 }}\n"
    );
    let mut once = Some(fixture);
    files.edit_table("dungeons", |text| {
        format!("{text}{}", once.take().unwrap_or_default())
    });
    Content::load(&files).expect("fixture content")
}

static BOXED: LazyLock<Content> =
    LazyLock::new(|| fixture(", outline = { box = 1, round = 0, ring = 0, hole = 40 }"));
static ROUND: LazyLock<Content> =
    LazyLock::new(|| fixture(", outline = { box = 0, round = 1, ring = 0, hole = 40 }"));
static RING: LazyLock<Content> =
    LazyLock::new(|| fixture(", outline = { box = 0, round = 0, ring = 1, hole = 40 }"));

/// FNV-1a over the terrain's size and its cells' terrain ids by name, row by row.
fn terrain_hash(content: &Content, level: &LevelTemplate) -> u64 {
    let t = &level.terrain;
    let mut h = fnv1a(&[t.width().to_le_bytes(), t.height().to_le_bytes()].concat());
    for (_, id) in t.iter() {
        h = fnv1a_fold(fnv1a_fold(h, content.terrain(*id).id.as_bytes()), b";");
    }
    h
}

/// Seeds 1 to 20 of the fixture's floor pinned to `shape`: every cell the player can stand on
/// or open lies inside the shape's mask, and the floor validates. Returns the attempts each
/// took.
fn stays_inside(content: &Content, shape: Shape) -> Vec<u32> {
    let mask = outline::mask(shape, 40, (100, 40)).expect("a mask");
    (1..=20)
        .map(|seed| {
            let (made, effort) =
                generate_measured(content, ("ascmearc", seed), FLOOR, Finder::NONE);
            let level = made.unwrap_or_else(|e| panic!("seed {seed}: {e}"));
            for (p, t) in level.terrain.iter() {
                let def = content.terrain(*t);
                assert!(
                    !(def.walkable || def.is_closed_door()) || mask[p],
                    "{shape:?} seed {seed}: {} at {p} lies outside",
                    def.id
                );
            }
            assert!(
                connect::validate(&level, content).is_ok(),
                "{shape:?} seed {seed}: invalid"
            );
            effort.attempts
        })
        .collect()
}

#[test]
fn a_ring_floor_stays_inside_its_ring() {
    let attempts = stays_inside(&RING, Shape::Ring);
    // A floor made on a later attempt kept the shape drawn before the first.
    assert!(attempts.iter().any(|a| *a > 1), "{attempts:?}");
}

#[test]
fn a_round_floor_stays_inside_its_round() {
    stays_inside(&ROUND, Shape::Round);
}

/// The fixture's floor pinned to `box`, seeds 1 to 20, hashed as made before outlines (#3237).
#[test]
fn a_box_floor_is_the_floor_made_before_outlines() {
    let hashes: Vec<u64> = (1..=20)
        .map(|seed| {
            let level = generate(&BOXED, ("ascmearc", seed), FLOOR, None).expect("made");
            terrain_hash(&BOXED, &level)
        })
        .collect();
    assert_eq!(hashes, BEFORE_OUTLINES);
}

/// [`a_box_floor_is_the_floor_made_before_outlines`]'s hashes, made by the generator before
/// outlines from the same fixture without its `outline`.
const BEFORE_OUTLINES: [u64; 20] = [
    1252300241781988852,
    6257706736296494101,
    14788201772912403155,
    5814695631512475373,
    2883328021745553197,
    11662260395620547420,
    2874394307843231144,
    14627587574213160906,
    1189161309343286179,
    7462079614528489811,
    17185593526965921123,
    9624585312289008237,
    2277554821593047623,
    16071382873760643801,
    8828665596966018159,
    16466975357994160361,
    1707009128090064204,
    430423534075965341,
    838083098349123306,
    12262060070623947919,
];

/// A ring floor whose cave has filled all its rock: Ælfhām's named vault, the moss bower, still
/// finds a spot after `caves::make_room` (inside the ring: outside it is no room to make).
#[test]
fn a_named_vault_finds_room_on_a_filled_ring() {
    let aelfham = CONTENT.dungeon("aelfham").expect("aelfham");
    let plan = aelfham.plan(3).expect("a floor");
    let size = (plan.width, plan.height);
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let odds = aelfham.room_odds(3).expect("odds");
    let mut canvas = Canvas::new(&CONTENT, pal, (odds, None), Vec::new(), size);
    canvas.outline = outline::mask(Shape::Ring, 40, size);
    for p in canvas.cells().collect::<Vec<_>>() {
        if canvas.is_inner(p) {
            canvas.set(p, pal.floor);
        }
    }
    let bower = vault::named(&canvas, &["moss_bower".to_string()]);
    let bower = bower.first().expect("the moss bower");
    assert!(vault::spots(&canvas, bower).is_empty(), "no rock left");
    let mut rng = Rng::stream(1, "outline_tests");
    caves::make_room(&mut canvas, &mut rng, bower, 0).expect("room made");
    assert!(!vault::spots(&canvas, bower).is_empty());
}

/// The named vaults of Wyrtholm's, Wulfeshol's, and Ælfhām's last floors are stamped on every
/// shape, seeds 1 to 3: a floor that cannot fit its named vault fails the attempt
/// (`Needs::vaults`), so a floor made is a vault placed.
#[test]
fn the_named_vaults_place_on_every_outline() {
    let pinned = [
        "outline = { box = 1, round = 0, ring = 0, hole = 40 }",
        "outline = { box = 0, round = 1, ring = 0, hole = 40 }",
        "outline = { box = 0, round = 0, ring = 1, hole = 40 }",
    ];
    for line in pinned {
        let content = Content::load(&outline_files(line)).expect("content");
        for (id, vault) in [
            ("wyrtholm:4", "still_room"),
            ("wulfeshol:4", "robbers_hoard"),
            ("aelfham:3", "moss_bower"),
        ] {
            let (def, depth) = content.branch_level(id).expect("a floor");
            assert!(def.vaults(depth).iter().any(|v| v == vault), "{id}");
            for seed in 1..=3 {
                if let Err(e) = generate(&content, ("ascmearc", seed), id, None) {
                    panic!("{line}: {id} seed {seed}: {e}");
                }
            }
        }
    }
}

#[test]
fn a_round_holds_the_middle_and_no_corner_a_ring_neither() {
    let (w, h) = (100, 40);
    let middle = Pos::new(w / 2, h / 2);
    let corners = [(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)].map(|(x, y)| Pos::new(x, y));
    let round = outline::mask(Shape::Round, 40, (w, h)).expect("a mask");
    assert!(round[middle]);
    assert!(corners.iter().all(|c| !round[*c]));
    let ring = outline::mask(Shape::Ring, 40, (w, h)).expect("a mask");
    assert!(!ring[middle]);
    assert!(corners.iter().all(|c| !ring[*c]));
    assert!(outline::mask(Shape::Box, 40, (w, h)).is_none());
}

#[test]
fn the_loader_refuses_a_hole_of_70() {
    let files = outline_files("outline = { box = 70, round = 15, ring = 15, hole = 70 }");
    let err = Content::load(&files).expect_err("refused");
    assert!(err.to_string().contains("hole"), "{err}");
}

#[test]
fn the_loader_refuses_weights_of_nothing() {
    let files = outline_files("outline = { box = 0, round = 0, ring = 0, hole = 40 }");
    let err = Content::load(&files).expect_err("refused");
    assert!(err.to_string().contains("outline"), "{err}");
}

/// The data's weights draw every shape for some floor among seeds 1 to 50.
#[test]
fn the_data_s_weights_draw_every_shape() {
    let Generator::Caves(p) = &CONTENT
        .dungeon("wyrtholm")
        .expect("wyrtholm")
        .plan(1)
        .expect("a floor")
        .generator
    else {
        panic!("Wyrtholm is caves");
    };
    let drawn: Vec<Shape> = (1..=50)
        .map(|seed| outline::draw(&p.outline, seed, "wyrtholm:1"))
        .collect();
    for shape in [Shape::Box, Shape::Round, Shape::Ring] {
        assert!(drawn.contains(&shape), "{shape:?}");
    }
}

/// Every caves floor of the built-in content, the endless branches' to depth 30, seeds 1 to 3,
/// is made with the data's weights.
#[test]
fn every_caves_floor_is_made() {
    let mut made = 0;
    for def in CONTENT.dungeons() {
        let depths = if def.endless.is_some() { 30 } else { def.depth };
        for depth in 1..=depths {
            let id = format!("{}:{depth}", def.id);
            for seed in 1..=3 {
                let Some((_, _, plan)) = floor_plan(&CONTENT, seed, &id) else {
                    continue;
                };
                if plan.generator.kind() != GeneratorKind::Caves {
                    continue;
                }
                if let Err(e) = generate(&CONTENT, ("ascmearc", seed), &id, None) {
                    panic!("{id} seed {seed}: {e}");
                }
                made += 1;
            }
        }
    }
    assert!(made > 0);
}
