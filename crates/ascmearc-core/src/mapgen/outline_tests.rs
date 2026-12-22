//! Level outlines (`outline.rs`): a round's floor
//! stays inside its shape, a box's floor is today's, the named vaults find room on every shape,
//! the masks, the loader's checks, the draw, and the campaign's caves floors all made. Every whole-floor fixture sets `hidden_caves.chance = 0`: hidden caves are dug later and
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

static BOXED: LazyLock<Content> = LazyLock::new(|| fixture(", outline = { box = 1, round = 0 }"));
static ROUND: LazyLock<Content> = LazyLock::new(|| fixture(", outline = { box = 0, round = 1 }"));

/// FNV-1a over the terrain's size and its cells' terrain ids by name, row by row.
fn terrain_hash(content: &Content, level: &LevelTemplate) -> u64 {
    let t = &level.terrain;
    let mut h = fnv1a(&[t.width().to_le_bytes(), t.height().to_le_bytes()].concat());
    for (_, id) in t.iter() {
        h = fnv1a_fold(fnv1a_fold(h, content.terrain(*id).id.as_bytes()), b";");
    }
    h
}

/// Seeds 1 to 20 of the fixture's floor pinned to `round`: every cell the player can stand on or
/// open lies inside the round's mask, and the floor validates.
#[test]
fn a_round_floor_stays_inside_its_round() {
    let mask = outline::mask(Shape::Round, (100, 40)).expect("a mask");
    for seed in 1..=20 {
        let level = generate(&ROUND, ("ascmearc", seed), FLOOR, None)
            .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        for (p, t) in level.terrain.iter() {
            let def = ROUND.terrain(*t);
            assert!(
                !(def.walkable || def.is_closed_door()) || mask[p],
                "seed {seed}: {} at {p} lies outside",
                def.id
            );
        }
        assert!(
            connect::validate(&level, &ROUND).is_ok(),
            "seed {seed}: invalid"
        );
    }
}

/// The fixture's floor pinned to `box`, seeds 1 to 20, hashed as made before outlines.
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
/// outlines from the same fixture without its `outline`; the seeds a special room changed are
/// the box's own, which drew the rooms anew.
const BEFORE_OUTLINES: [u64; 20] = [
    1252300241781988852,
    6257706736296494101,
    18429632326806384031,
    1640245991582528017,
    6028175381943732022,
    10622823277361842028,
    10698030048272357585,
    17109167813835743278,
    5793283740026486912,
    2517634122452161453,
    10573136139214935919,
    8581205405488080055,
    15420094014815373927,
    574734189964648775,
    12999164860169575965,
    13956367285329687712,
    11902252909986706431,
    11793322744441377166,
    5684641526657826973,
    15460951431923566512,
];

/// A round floor whose cave has filled all its rock: Ælfhām's named vault, the moss bower, still
/// finds a spot after `caves::make_room` (inside the round: outside it is no room to make).
#[test]
fn a_named_vault_finds_room_on_a_filled_round() {
    let aelfham = CONTENT.dungeon("aelfham").expect("aelfham");
    let plan = aelfham.plan(3).expect("a floor");
    let size = (plan.width, plan.height);
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let odds = aelfham.room_odds(3).expect("odds");
    let mut canvas = Canvas::new(&CONTENT, pal, (odds, None), Vec::new(), size);
    canvas.outline = outline::mask(Shape::Round, size);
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
        "outline = { box = 1, round = 0 }",
        "outline = { box = 0, round = 1 }",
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
fn a_round_holds_the_middle_and_no_corner() {
    let (w, h) = (100, 40);
    let middle = Pos::new(w / 2, h / 2);
    let corners = [(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)].map(|(x, y)| Pos::new(x, y));
    let round = outline::mask(Shape::Round, (w, h)).expect("a mask");
    assert!(round[middle]);
    assert!(corners.iter().all(|c| !round[*c]));
    assert!(outline::mask(Shape::Box, (w, h)).is_none());
}

#[test]
fn the_loader_refuses_weights_of_nothing() {
    let files = outline_files("outline = { box = 0, round = 0 }");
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
    for shape in [Shape::Box, Shape::Round] {
        assert!(drawn.contains(&shape), "{shape:?}");
    }
}

/// Every caves floor of the built-in content, the endless branches' to depth 30, seeds 1 to 3,
/// is made with the data's weights, by its own generator.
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
                let at = ("ascmearc", seed);
                let (level, effort) = generate_measured(&CONTENT, at, &id, Finder::NONE);
                assert!(level.is_ok(), "{id} seed {seed}: {level:?}");
                assert!(!effort.fell_back(), "{id} seed {seed}: a plain cave");
                made += 1;
            }
        }
    }
    assert!(made > 0);
}

/// A caves floor grows in a box or a round only (the owner removed ring outlines,
/// 2026-12-07): a table that still weighs a `ring` is refused.
#[test]
fn the_loader_refuses_a_ring_outline() {
    let files = outline_files("outline = { box = 70, round = 15, ring = 15 }");
    let err = Content::load(&files).expect_err("refused");
    assert!(err.to_string().contains("ring"), "{err}");
}
