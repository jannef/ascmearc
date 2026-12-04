//! Branching growth (#2687; `growth.rs`) and the caves that grow by it (`growth = "branching"`,
//! `caves.rs`): a draw for every cell added, passages one wide, snapshots at a few seeds and
//! sizes, and every floor valid and the same when made twice.

use super::growth::{self, Branching};
use super::tests::describe_in;
use super::*;
use crate::content::ContentFiles;
use proptest::prelude::*;
use std::sync::LazyLock;

/// The built-in content plus a branching caves branch of three sizes, each with a floor below.
static FIXTURE: LazyLock<Content> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    let fixture = "\n\
         [[dungeon]]\nid = \"fixture_branching\"\ndepth = 4\n[dungeon.level]\n\
         generator = { kind = \"caves\", growth = \"branching\" }\nsize = [60, 30]\n\
         danger = 1\npopulation = [\"rat\"]\npopulation_count = 0\nspawn = { chance = 0 }\n\
         [[dungeon.levels]]\nfrom = 2\nsize = [100, 40]\n\
         [[dungeon.levels]]\nfrom = 3\nsize = [120, 60]\n";
    let mut once = Some(fixture);
    files.edit_table("dungeons", |text| {
        format!("{text}{}", once.take().unwrap_or_default())
    });
    Content::load(&files).expect("fixture content")
});

fn floor(id: &str, seed: u64) -> LevelTemplate {
    generate(&FIXTURE, ("showcase", seed), id, None).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// A grid of `w`×`h` grown from `seeds` seeds by `cells` cells, and the draws it took.
fn grown(w: i32, h: i32, seeds: usize, cells: usize, seed: u64) -> (Grid<bool>, usize) {
    let mut open = Grid::new(w, h, false);
    let inner = |p: Pos| p.x > 0 && p.y > 0 && p.x < w - 1 && p.y < h - 1;
    let mut rng = crate::rng::Rng::stream(seed, "growth_tests");
    let mut draws = 0;
    let mut draw = |n| {
        draws += 1;
        rng.below(n)
    };
    let seeded = growth::seed(&mut open, inner, seeds, &mut draw);
    let added = growth::grow(&mut open, inner, cells, Branching { tip: 6 }, &mut draw);
    assert_eq!((seeded, added), (seeds, cells), "room to grow");
    (open, draws)
}

#[test]
fn a_draw_for_every_cell_added() {
    for seed in 0..8 {
        let (open, draws) = grown(80, 40, 3, 700, seed);
        let cells = open.cells().iter().filter(|o| **o).count();
        assert_eq!(draws, cells, "seed {seed}");
        assert_eq!(cells, 703);
    }
}

#[test]
fn passages_stay_one_wide_and_inside() {
    let (open, _) = grown(80, 40, 4, 700, 3);
    for (p, o) in open.iter() {
        let edge = p.x == 0 || p.y == 0 || p.x == 79 || p.y == 39;
        assert!(!(*o && edge), "{p} on the edge");
        let square = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .all(|(dx, dy)| open.get(Pos::new(p.x + dx, p.y + dy)) == Some(&true));
        assert!(!square, "a 2×2 square at {p}");
    }
}

#[test]
fn a_cave_with_no_frontier_stops() {
    // A seed in a 3×3 pocket: at most 7 of its 9 cells hold no 2×2 square, and then it stops.
    let mut open = Grid::new(5, 5, false);
    open.set(Pos::new(2, 2), true);
    let pocket = |p: Pos| (1..=3).contains(&p.x) && (1..=3).contains(&p.y);
    let added = growth::grow(&mut open, pocket, 50, Branching { tip: 6 }, |n| n - 1);
    assert!(added <= 6, "{added}");
}

#[test]
fn branching_snapshots() {
    for (id, seed, name) in [
        ("fixture_branching:1", 1, "branching_60x30"),
        ("fixture_branching:2", 2, "branching_100x40"),
        ("fixture_branching:3", 3, "branching_120x60"),
    ] {
        insta::assert_snapshot!(name, describe_in(&FIXTURE, &floor(id, seed)));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// Every branching floor passes the validation, its stairs down included, and is the same
    /// when made twice.
    #[test]
    fn every_branching_floor_is_joined_and_deterministic(seed: u64, depth in 1u32..=3) {
        let id = format!("fixture_branching:{depth}");
        let level = floor(&id, seed);
        prop_assert!(connect::validate(&level, &FIXTURE).is_ok());
        prop_assert!(level.stairs.iter().any(|s| s.dir == StairsDir::Down));
        prop_assert_eq!(describe_in(&FIXTURE, &level), describe_in(&FIXTURE, &floor(&id, seed)));
    }
}

/// A branching cave's `cover` above five ninths is refused at load (#2749): no 3×3 square holds
/// more than five cells of the grown cave, so away from the edges the growth never covers more;
/// five ninths is not refused.
#[test]
fn a_branching_cover_the_growth_cannot_reach_is_refused() {
    let with = |cover: i32| {
        let mut files = ContentFiles::builtin();
        let fixture = format!(
            "\n[[dungeon]]\nid = \"fixture_cover\"\ndepth = 1\n[dungeon.level]\n\
             generator = {{ kind = \"caves\", growth = \"branching\", cover = {cover} }}\n\
             size = [60, 30]\ndanger = 1\npopulation = [\"rat\"]\npopulation_count = 0\n\
             spawn = {{ chance = 0 }}\n"
        );
        let mut once = Some(fixture);
        files.edit_table("dungeons", |text| {
            format!("{text}{}", once.take().unwrap_or_default())
        });
        Content::load(&files).map(|_| ())
    };
    assert!(with(55).is_ok(), "{:?}", with(55).err());
    let err = with(56).expect_err("a cover of 56 is refused").to_string();
    assert!(err.contains("cover"), "{err}");
}
