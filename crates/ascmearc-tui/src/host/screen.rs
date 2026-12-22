//! The terminal's screen (docs/design/tui-client.md §4): of the grid of cells composed
//! (`compose.rs`), only the cells that changed since the last are written.

use crossterm::style::{Color, Print, SetBackgroundColor, SetForegroundColor};
use crossterm::{QueueableCommand, cursor::MoveTo, terminal};
use std::io::{self, Write};

/// A terminal cell: its character and its colours, sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: [u8; 3],
    pub bg: [u8; 3],
}

/// What the terminal shows: the cells last written, and the colours last set.
#[derive(Debug, Default)]
pub struct Screen {
    shown: Vec<Cell>,
    colours: Option<([u8; 3], [u8; 3])>,
}

impl Screen {
    /// The terminal was cleared or resized: the next draw writes every cell.
    pub fn forget(&mut self) {
        self.shown.clear();
        self.colours = None;
    }

    /// Writes the cells of `grid` (`columns` wide) that differ from the last drawn, in one
    /// synchronized update: a cursor move for each run of changed cells, a colour only where it
    /// changes. Nothing at all when no cell changed.
    pub fn draw(&mut self, grid: &[Cell], columns: u16, out: &mut impl Write) -> io::Result<()> {
        let fresh = self.shown.len() != grid.len();
        if !fresh && self.shown == grid {
            return Ok(());
        }
        out.queue(terminal::BeginSynchronizedUpdate)?;
        let (columns, mut cursor) = (usize::from(columns), None);
        for (at, cell) in grid.iter().enumerate() {
            if !fresh && self.shown[at] == *cell {
                continue;
            }
            if cursor != Some(at) {
                out.queue(MoveTo((at % columns) as u16, (at / columns) as u16))?;
            }
            if self.colours != Some((cell.fg, cell.bg)) {
                let rgb = |[r, g, b]: [u8; 3]| Color::Rgb { r, g, b };
                out.queue(SetForegroundColor(rgb(cell.fg)))?;
                out.queue(SetBackgroundColor(rgb(cell.bg)))?;
                self.colours = Some((cell.fg, cell.bg));
            }
            out.queue(Print(cell.ch))?;
            // The cursor wraps at the end of a row, as the grid does.
            cursor = Some(at + 1);
        }
        out.queue(terminal::EndSynchronizedUpdate)?;
        self.shown = grid.to_vec();
        out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLANK: Cell = Cell {
        ch: ' ',
        fg: [0; 3],
        bg: [0; 3],
    };

    fn cell(ch: char) -> Cell {
        Cell { ch, ..BLANK }
    }

    fn drawn(screen: &mut Screen, grid: &[Cell]) -> String {
        let mut out = Vec::new();
        screen.draw(grid, 3, &mut out).expect("drawn");
        String::from_utf8(out).expect("text")
    }

    #[test]
    fn only_the_changed_cells_are_written() {
        let mut screen = Screen::default();
        let mut grid = vec![cell('a'); 6];
        let first = drawn(&mut screen, &grid);
        assert_eq!(first.matches('a').count(), 6);
        assert_eq!(drawn(&mut screen, &grid), "", "nothing changed");
        grid[4] = cell('b');
        let second = drawn(&mut screen, &grid);
        // Row 2, column 2 (1-based), the one character, and no colour: it is the last one set.
        assert!(second.contains("\x1b[2;2Hb"), "{second:?}");
        assert!(
            !second.contains('a') && !second.contains("38;2"),
            "{second:?}"
        );
        screen.forget();
        assert_eq!(drawn(&mut screen, &grid).matches('a').count(), 5);
    }

    /// A tiny font on a big screen: more cells than a `u16` counts.
    #[test]
    fn a_grid_of_more_cells_than_a_u16_is_drawn_in_its_place() {
        let (mut screen, mut grid) = (Screen::default(), vec![cell('a'); 400 * 200]);
        screen.draw(&grid, 400, &mut Vec::new()).expect("drawn");
        *grid.last_mut().expect("a cell") = cell('b');
        let mut out = Vec::new();
        screen.draw(&grid, 400, &mut out).expect("drawn");
        let text = String::from_utf8(out).expect("text");
        assert!(text.contains("\x1b[200;400Hb"), "{text:?}");
    }
}
