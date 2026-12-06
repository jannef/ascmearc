use super::grade;
use crate::content::local_area_id;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::test_support::CONTENT;

/// A row of terrain, one id per cell, graded.
fn graded(row: &[&str]) -> Vec<String> {
    let id = |s: &str| CONTENT.terrain_id(s).expect(s);
    let width = i32::try_from(row.len()).expect("a short row");
    let mut grid = Grid::from_vec(width, 1, row.iter().map(|s| id(s)).collect());
    grade(&mut grid, &CONTENT);
    (0..width)
        .map(|x| CONTENT.terrain(grid[Pos::new(x, 0)]).id.clone())
        .collect()
}

#[test]
fn shallows_beside_deep_water_are_the_deepest() {
    let row = graded(&["shallow_water", "shallow_water", "deep_water"]);
    assert_eq!(row[1], "thigh_deep_water");
}

#[test]
fn shallows_beside_dry_land_are_the_lightest() {
    let row = graded(&["grass", "shallow_water", "water"]);
    assert_eq!(row[1], "shallow_water");
}

#[test]
fn shallows_with_only_water_around_are_the_middle_depth() {
    let row = graded(&["water", "shallow_water", "running_water"]);
    assert_eq!(row[1], "knee_deep_water");
}

/// A square of the showcase's swamp as the game makes it: its shallows are graded, so none of
/// the lightest lies beside deep water, and the deepest are there.
#[test]
fn a_generated_fen_grades_its_shallows() {
    let id = |s: &str| CONTENT.terrain_id(s).expect(s);
    let area = local_area_id(Pos::new(60, 44));
    let made = crate::mapgen::generate(&CONTENT, ("showcase", 1), &area, None).expect("made");
    let (light, dark, deep) = (
        id("shallow_water"),
        id("thigh_deep_water"),
        id("deep_water"),
    );
    let beside_deep =
        |p: Pos| (Dir::ALL.iter()).any(|d| made.terrain.get(p.step(*d)) == Some(&deep));
    let t = &made.terrain;
    assert!(!t.iter().any(|(p, t)| *t == light && beside_deep(p)));
    assert!(t.iter().any(|(_, t)| *t == dark));
}
