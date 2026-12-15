//! The terminal's picture (docs/design/tui-client.md §4): a grid of cells composed from the
//! frame's consoles, of which only the cells that changed since the last are written.

use ascmearc_engine::frontend::Cells;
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

const BLANK: Cell = Cell {
    ch: ' ',
    fg: [0; 3],
    bg: [0; 3],
};

/// The UI console as `size` terminal cells (columns, rows), each slot's character from
/// `chars`: a cell's colours over black by their alpha, a transparent glyph a space. A cell
/// outside the console is blank.
pub fn compose(ui: &Cells, chars: &[char], size: [u16; 2]) -> Vec<Cell> {
    let [cols, rows] = size.map(usize::from);
    let mut grid = vec![BLANK; cols * rows];
    let [w, h] = ui.size.map(|side| side as usize);
    for row in 0..rows.min(h) {
        for col in 0..cols.min(w) {
            let i = (row * w + col) * 4;
            let over_black = |rgba: &[u8]| {
                [0, 1, 2].map(|c| (u16::from(rgba[c]) * u16::from(rgba[3]) / 255) as u8)
            };
            let slot = usize::from(u16::from_le_bytes([ui.glyphs[i], ui.glyphs[i + 1]]));
            let fg = &ui.fg[i..i + 4];
            grid[row * cols + col] = Cell {
                ch: match fg[3] {
                    0 => ' ',
                    _ => chars.get(slot).copied().unwrap_or(' '),
                },
                fg: over_black(fg),
                bg: over_black(&ui.bg[i..i + 4]),
            };
        }
    }
    grid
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
        let mut cursor = None;
        for (i, cell) in grid.iter().enumerate() {
            if !fresh && self.shown[i] == *cell {
                continue;
            }
            let at = i as u16;
            if cursor != Some(at) {
                out.queue(MoveTo(at % columns, at / columns))?;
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

    #[test]
    fn a_ui_cell_shows_its_slots_character_over_black() {
        let ui = Cells {
            size: [2, 1],
            glyphs: vec![1, 0, 0, 0, 1, 0, 0, 0],
            fg: vec![200, 100, 50, 255, 200, 100, 50, 0],
            bg: vec![0, 0, 0, 0, 255, 255, 255, 255],
            ..Cells::default()
        };
        let grid = compose(&ui, &['x', 'A'], [3, 1]);
        let a = Cell {
            ch: 'A',
            fg: [200, 100, 50],
            bg: [0; 3],
        };
        let hidden = Cell {
            ch: ' ',
            fg: [0; 3],
            bg: [255; 3],
        };
        assert_eq!(grid, [a, hidden, BLANK]);
    }
}
