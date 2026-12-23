use super::grade;
use crate::content::local_area_id;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::test_support::CONTENT;

/// Terrain from rows of ids, one id per cell, graded; the ids of the cells after.
fn graded_rows(rows: &[&[&str]]) -> Vec<Vec<String>> {
    let id = |s: &str| CONTENT.terrain_id(s).expect(s);
    let width = i32::try_from(rows[0].len()).expect("a short row");
    let height = i32::try_from(rows.len()).expect("few rows");
    let cells = rows.iter().flat_map(|r| r.iter().map(|s| id(s))).collect();
    let mut grid = Grid::from_vec(width, height, cells);
    grade(&mut grid, &CONTENT);
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| CONTENT.terrain(grid[Pos::new(x, y)]).id.clone())
                .collect()
        })
        .collect()
}

/// A row of terrain graded inside a level (the row repeated above and below it, so its middle
/// cells are off the rim): the row's ids after.
fn graded(row: &[&str]) -> Vec<String> {
    graded_rows(&[row, row, row]).swap_remove(1)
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

/// The rim is made by the world fields alone, the same whatever a square holds inside, and the
/// grade cannot see the square across the edge: a rim cell keeps the depth it was laid with, so
/// its look never depends on its own square's interior.
#[test]
fn a_rim_cell_keeps_its_depth_whatever_lies_inside() {
    let beside_deep = graded_rows(&[
        &["shallow_water", "shallow_water", "shallow_water"],
        &["shallow_water", "deep_water", "shallow_water"],
        &["shallow_water", "shallow_water", "shallow_water"],
    ]);
    let beside_water = graded_rows(&[
        &["shallow_water", "shallow_water", "shallow_water"],
        &["shallow_water", "water", "shallow_water"],
        &["shallow_water", "shallow_water", "shallow_water"],
    ]);
    assert_eq!(beside_deep[0][1], "shallow_water");
    assert_eq!(beside_water[0][1], "shallow_water");
}

/// A square of the showcase's swamp as the game makes it: its shallows are graded, so none of
/// the lightest lies beside deep water off the rim (the rim keeps what it was laid with, above),
/// and the deepest are there.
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
    let inside = |p: Pos| p.x > 0 && p.y > 0 && p.x < t.width() - 1 && p.y < t.height() - 1;
    assert!(
        !t.iter()
            .any(|(p, t)| *t == light && inside(p) && beside_deep(p))
    );
    assert!(t.iter().any(|(_, t)| *t == dark));
}
