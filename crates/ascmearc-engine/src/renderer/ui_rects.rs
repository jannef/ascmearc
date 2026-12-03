//! Where the UI console is drawn (#2597): the rectangles of its cells that something was drawn
//! into, so that its pass runs the console shader there and nowhere else. A transparent cell
//! (both its colours' alphas 0: [`Cells`]) and a pixel off the grid or outside the clip draw
//! nothing, so leaving them out changes no pixel.
//!
//! The cells' rectangles are found when the cells change; their pixels every frame, from the
//! parameters (the grid's place, its cell size, the clip), which may change alone.

use crate::frontend::{Cells, ConsoleParams};

/// A rectangle of cells: the first column and row, and the column and row past the last.
pub(super) type CellRect = [u32; 4];

/// The rectangles of `cells` that hold every cell drawn into and no other: each row's runs of
/// such cells, and a run the row below repeats in the same columns grown down over it.
pub(super) fn cell_rects(cells: &Cells) -> Vec<CellRect> {
    let [columns, rows] = cells.size;
    let drawn = |column: u32, row: u32| {
        let alpha = ((row * columns + column) * 4 + 3) as usize;
        cells.fg.get(alpha).is_some_and(|&a| a > 0) || cells.bg.get(alpha).is_some_and(|&a| a > 0)
    };
    let mut rects: Vec<CellRect> = Vec::new();
    // The rectangles that reach down to the row above, which a run of this row may grow.
    let mut open: Vec<usize> = Vec::new();
    for row in 0..rows {
        let mut reaching = Vec::new();
        let mut column = 0;
        while column < columns {
            if !drawn(column, row) {
                column += 1;
                continue;
            }
            let first = column;
            while column < columns && drawn(column, row) {
                column += 1;
            }
            let above =
                (open.iter().copied()).find(|&i| rects[i][0] == first && rects[i][2] == column);
            if let Some(i) = above {
                rects[i][3] = row + 1;
                reaching.push(i);
            } else {
                reaching.push(rects.len());
                rects.push([first, row, column, row + 1]);
            }
        }
        open = reaching;
    }
    rects
}

/// The pixel a cell or clip edge at `x` starts: the first whose centre is at or past it, as the
/// shader assigns a pixel to a cell by its centre.
fn edge(x: f32) -> f32 {
    (x - 0.5).ceil()
}

/// The rectangles in framebuffer pixels (left, top, right, bottom; whole pixels), cut to the
/// clip; one cut to nothing is left out. Every pixel the console draws is in one of them,
/// exactly once.
pub(super) fn pixel_rects(rects: &[CellRect], params: &ConsoleParams) -> Vec<[f32; 4]> {
    let (origin, cell) = (params.origin, params.cell_size);
    let clip = [
        edge(params.clip_min[0]),
        edge(params.clip_min[1]),
        edge(params.clip_max[0]),
        edge(params.clip_max[1]),
    ];
    let mut out = Vec::with_capacity(rects.len());
    for &[x0, y0, x1, y1] in rects {
        let at = |c: u32, axis: usize| edge(origin[axis] + c as f32 * cell[axis]);
        let left = at(x0, 0).max(clip[0]);
        let top = at(y0, 1).max(clip[1]);
        let right = at(x1, 0).min(clip[2]);
        let bottom = at(y1, 1).min(clip[3]);
        if left < right && top < bottom {
            out.push([left, top, right, bottom]);
        }
    }
    out
}
