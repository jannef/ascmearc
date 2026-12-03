//! `ui_rects.rs`: the UI console's rectangles hold exactly its cells drawn into, and their
//! pixels exactly the pixels the shader gives those cells (by the pixel's centre), each once.

use super::ui_rects::{CellRect, cell_rects, pixel_rects};
use crate::frontend::{Cells, ConsoleParams};

/// Cells of `size` drawn where `drawn` says: some with a background, some with ink alone
/// (glass), the rest transparent.
fn cells(size: [u32; 2], drawn: impl Fn(u32, u32) -> bool) -> Cells {
    let (mut fg, mut bg) = (Vec::new(), Vec::new());
    for y in 0..size[1] {
        for x in 0..size[0] {
            let (f, b) = match (drawn(x, y), (x + y) % 2 == 0) {
                (false, _) => (0, 0),
                (true, true) => (255, 255),
                (true, false) => (254, 0),
            };
            fg.extend_from_slice(&[9, 9, 9, f]);
            bg.extend_from_slice(&[9, 9, 9, b]);
        }
    }
    let count = (size[0] * size[1]) as usize;
    Cells {
        size,
        glyphs: vec![0; count * 4],
        fg,
        bg,
        anims: vec![0; count * 4],
    }
}

/// How many of the rectangles hold the cell.
fn holding(rects: &[CellRect], x: u32, y: u32) -> usize {
    (rects.iter())
        .filter(|r| (r[0]..r[2]).contains(&x) && (r[1]..r[3]).contains(&y))
        .count()
}

/// A small generator of the same numbers every run.
fn next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state >> 33
}

#[test]
fn a_console_with_nothing_drawn_has_no_rectangle() {
    assert!(cell_rects(&cells([5, 3], |_, _| false)).is_empty());
    assert!(cell_rects(&Cells::default()).is_empty());
}

#[test]
fn rows_of_the_same_run_are_one_rectangle() {
    // A message line on top, a panel down the right, a status line at the bottom.
    let rects = cell_rects(&cells([10, 6], |x, y| y == 0 || y == 5 || x >= 7));
    assert_eq!(
        rects,
        vec![[0, 0, 10, 1], [7, 1, 10, 5], [0, 5, 10, 6]],
        "{rects:?}"
    );
}

#[test]
fn every_cell_drawn_into_is_in_one_rectangle_and_no_other_cell_is() {
    let mut state = 7;
    for _ in 0..200 {
        let size = [
            1 + next(&mut state) as u32 % 12,
            1 + next(&mut state) as u32 % 9,
        ];
        let density = next(&mut state) % 4;
        let drawn: Vec<bool> = (0..size[0] * size[1])
            .map(|_| next(&mut state) % 4 < density)
            .collect();
        let at = |x: u32, y: u32| drawn[(y * size[0] + x) as usize];
        let rects = cell_rects(&cells(size, at));
        for y in 0..size[1] {
            for x in 0..size[0] {
                assert_eq!(
                    holding(&rects, x, y),
                    usize::from(at(x, y)),
                    "{size:?} ({x}, {y})"
                );
            }
        }
    }
}

fn params(origin: [f32; 2], cell: [f32; 2], clip: ([f32; 2], [f32; 2])) -> ConsoleParams {
    ConsoleParams {
        origin,
        cell_size: cell,
        clip_min: clip.0,
        clip_max: clip.1,
        ..ConsoleParams::default()
    }
}

/// The cell the shader gives pixel `p` on one axis, by its centre (`console.wgsl`).
fn cell_of(p: i32, origin: f32, cell: f32) -> i32 {
    ((p as f32 + 0.5 - origin) / cell).floor() as i32
}

#[test]
fn the_pixels_are_the_ones_the_shader_gives_the_cells() {
    // Whole and fractional origins, clips inside the grid and past it.
    let cases = [
        ([0.0, 0.0], [8.0, 16.0], ([0.0, 0.0], [200.0, 200.0])),
        ([3.0, 5.0], [7.0, 11.0], ([0.0, 0.0], [40.0, 50.0])),
        ([2.25, 1.75], [6.5, 9.0], ([4.6, 3.2], [33.4, 41.5])),
        ([-4.0, -9.5], [5.0, 8.0], ([0.0, 0.0], [31.0, 29.0])),
    ];
    let mut state = 11;
    for (origin, cell, clip) in cases {
        let size = [7, 6];
        let drawn: Vec<bool> = (0..42).map(|_| !next(&mut state).is_multiple_of(3)).collect();
        let at = |x: i32, y: i32| {
            (0..size[0] as i32).contains(&x)
                && (0..size[1] as i32).contains(&y)
                && drawn[(y * size[0] as i32 + x) as usize]
        };
        let rects = pixel_rects(&cell_rects(&cells(size, |x, y| at(x as i32, y as i32))), &{
            params(origin, cell, clip)
        });
        for py in -20..80 {
            for px in -20..80 {
                let centre = [px as f32 + 0.5, py as f32 + 0.5];
                let clipped = (0..2).all(|a| centre[a] >= clip.0[a] && centre[a] < clip.1[a]);
                let wanted = clipped
                    && at(
                        cell_of(px, origin[0], cell[0]),
                        cell_of(py, origin[1], cell[1]),
                    );
                let count = (rects.iter())
                    .filter(|r| {
                        (r[0]..r[2]).contains(&(px as f32)) && (r[1]..r[3]).contains(&(py as f32))
                    })
                    .count();
                assert_eq!(
                    count,
                    usize::from(wanted),
                    "{origin:?} {cell:?} ({px}, {py})"
                );
            }
        }
        for r in &rects {
            assert!(
                r.iter().all(|v| v.fract() == 0.0),
                "{r:?} off the pixel grid"
            );
        }
    }
}

#[test]
fn a_rectangle_the_clip_cuts_to_nothing_is_left_out() {
    let rects = cell_rects(&cells([4, 4], |_, y| y == 3));
    let clip = ([0.0, 0.0], [32.0, 20.0]);
    assert!(pixel_rects(&rects, &params([0.0, 0.0], [8.0, 8.0], clip)).is_empty());
}
