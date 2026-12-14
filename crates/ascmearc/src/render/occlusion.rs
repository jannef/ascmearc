//! Shadowed corners (#3418; docs/dev/rendering.md "Shadowed corners"): ambient occlusion on the
//! cell grid. An open cell beside solid terrain (walls, closed doors, trees, boulders) is drawn a
//! little darker, more in a corner than along a straight wall, so a room has depth without a
//! glyph changing. Presentation only: no rule reads it.
//!
//! It is made per cell from which of its eight neighbours are solid, as the player knows them
//! (seen or remembered; an unknown cell is open, so the shading never tells of a wall unseen),
//! the way a voxel game shades a face's corners: each of a cell's four corners is shut in by
//! the two sides and the diagonal that meet there (both sides solid shut it in fully, whatever
//! the diagonal), and the cell takes the mean of its corners. The mask is a plain field of the
//! map grid ([`super::grid::MapGrid::occlusion`]), made again whenever the map is drawn again
//! (`ui::draw_map`: when the view, the layout, or the effects changed), never per frame.

use ascmearc_core::color::Rgb;

/// How much of its colour an open cell shut in on every side loses (a dead end loses 10/12 of
/// it, a room's corner 7/12, a wall's side 4/12): small, so a corner reads as depth, never as
/// the dark or as a remembered cell.
const DEPTH: f32 = 0.3;

/// The shading of the map grid's cells: for each cell, the share of its colour it keeps.
#[derive(Debug, Default)]
pub struct Occlusion {
    cols: usize,
    /// Per console cell, row by row: the share of its colour the cell keeps (1 unshaded).
    keep: Vec<f32>,
    /// The scratch of [`Occlusion::update`]: which cells, with a margin of one all round, are
    /// solid.
    solid: Vec<bool>,
}

impl Occlusion {
    /// Makes the mask for a grid of `cols` × `rows` cells; `solid(x, y)` says whether the cell
    /// at console position (x, y) is solid as the player knows it, asked for the grid's cells
    /// and a one-cell margin around them. With `on` false (the switch, or no shading on this
    /// level) every cell keeps all of its colour.
    pub fn update(
        &mut self,
        cols: usize,
        rows: usize,
        on: bool,
        mut solid: impl FnMut(i32, i32) -> bool,
    ) {
        self.cols = cols;
        self.keep.clear();
        self.keep.resize(cols * rows, 1.0);
        if !on {
            return;
        }
        let (w, h) = (cols + 2, rows + 2);
        self.solid.clear();
        self.solid.extend(
            (0..h)
                .flat_map(|y| (0..w).map(move |x| (x as i32 - 1, y as i32 - 1)))
                .map(|(x, y)| solid(x, y)),
        );
        let at = |x: usize, y: usize| u8::from(self.solid[y * w + x]);
        for y in 0..rows {
            for x in 0..cols {
                // In the margined grid, the cell is at (x + 1, y + 1).
                let (mx, my) = (x + 1, y + 1);
                if at(mx, my) == 1 {
                    continue;
                }
                let corners = [(0, 0), (2, 0), (0, 2), (2, 2)].map(|(cx, cy)| {
                    let (side_x, side_y) = (at(mx + cx - 1, my), at(mx, my + cy - 1));
                    match side_x + side_y {
                        2 => 3,
                        sides => sides + at(mx + cx - 1, my + cy - 1),
                    }
                });
                let shut = f32::from(corners.iter().sum::<u8>()) / 12.0;
                self.keep[y * cols + x] = 1.0 - DEPTH * shut;
            }
        }
    }

    /// The share of its colour the cell at console position (x, y) keeps: 1 outside the mask.
    pub fn keep(&self, x: i32, y: i32) -> f32 {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return 1.0;
        };
        if x >= self.cols {
            return 1.0;
        }
        self.keep.get(y * self.cols + x).copied().unwrap_or(1.0)
    }
}

/// `c` keeping `keep` of itself.
pub fn shaded(c: Rgb, keep: f32) -> Rgb {
    if keep >= 1.0 {
        return c;
    }
    let f = |v: u8| (f32::from(v) * keep).round() as u8;
    Rgb::new(f(c.r), f(c.g), f(c.b))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mask of `map` (`#` solid, anything else open; outside it open).
    fn mask(map: &[&str]) -> Occlusion {
        let rows = map.len();
        let cols = map[0].len();
        let mut o = Occlusion::default();
        o.update(cols, rows, true, |x, y| {
            (usize::try_from(y).ok())
                .and_then(|y| map.get(y))
                .and_then(|row| row.as_bytes().get(usize::try_from(x).ok()?))
                == Some(&b'#')
        });
        o
    }

    #[test]
    fn a_corner_is_darker_than_a_wall_side_and_open_floor_is_untouched() {
        let o = mask(&["#####", "#...#", "#...#", "#...#", "#####"]);
        let (corner, side, middle) = (o.keep(1, 1), o.keep(2, 1), o.keep(2, 2));
        assert_eq!(middle, 1.0, "nothing solid around the room's middle");
        assert!(side < 1.0, "a cell along a wall is shaded");
        assert!(corner < side, "a corner more than a wall's side");
    }

    #[test]
    fn solid_cells_keep_their_colour() {
        let o = mask(&["###", "#.#", "###"]);
        assert_eq!(o.keep(0, 0), 1.0);
        assert_eq!(o.keep(1, 0), 1.0);
    }

    #[test]
    fn two_sides_shut_a_corner_whatever_its_diagonal() {
        // An inner corner with and without its diagonal cell solid shades alike.
        let with = mask(&["##.", "#..", "..."]);
        let without = mask(&[".#.", "#..", "..."]);
        assert_eq!(with.keep(1, 1), without.keep(1, 1));
    }

    #[test]
    fn the_margin_shades_the_grids_edge() {
        // A wall just outside the grid shades the cell at its edge as one inside it would.
        let rows = 3;
        let mut o = Occlusion::default();
        o.update(3, rows, true, |x, _| x == -1);
        assert!(o.keep(0, 1) < 1.0);
        assert_eq!(o.keep(2, 1), 1.0);
    }

    #[test]
    fn off_keeps_every_colour() {
        let mut o = Occlusion::default();
        o.update(3, 3, false, |_, _| true);
        assert!((0..3).all(|y| (0..3).all(|x| o.keep(x, y) == 1.0)));
    }

    #[test]
    fn shading_scales_each_channel() {
        assert_eq!(shaded(Rgb::new(200, 100, 0), 0.5), Rgb::new(100, 50, 0));
        assert_eq!(shaded(Rgb::new(200, 100, 0), 1.0), Rgb::new(200, 100, 0));
    }
}
