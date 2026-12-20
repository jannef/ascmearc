//! The CPU-side console: a grid of glyph cells that UI and map drawing write into. The frame
//! carries it to the host, packed for its textures, when it changes (`Rendering::compose`).
//!
//! A console is a layer: cells nothing was drawn into are transparent, so the layers below show
//! through. Each cell can also carry in-cell animation data and effects (glow, heat haze, the
//! depth blur) for the grid shader.

use ascmearc_core::color::Rgb;

/// One console cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: Rgb,
    pub bg: Rgb,
}

impl Cell {
    pub const BLANK: Cell = Cell {
        ch: ' ',
        fg: Rgb::BLACK,
        bg: Rgb::BLACK,
    };
}

/// In-cell animation of one console cell, as stored in the per-cell animation texture (and, for
/// `flow`, the spare byte of the glyph texture).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellAnim {
    /// Entry in the grid animation table plus one; 0 is still.
    pub entry: u8,
    /// Phase in 1/256 cycles.
    pub phase: u8,
    /// Running water's flow on this cell ([`super::anim::flow_byte`]); 0 is none.
    pub flow: u8,
}

impl CellAnim {
    pub const STILL: CellAnim = CellAnim {
        entry: 0,
        phase: 0,
        flow: 0,
    };
}

/// Visual effects of one console cell, stored next to its animation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellFx {
    /// How much the glyph glows (HDR, picked up by bloom), in 1/255.
    pub glow: u8,
    /// Heat haze strength: the shader distorts this part of the screen, in 1/255.
    pub haze: u8,
}

impl CellFx {
    pub const NONE: CellFx = CellFx { glow: 0, haze: 0 };
}

/// The strongest depth blur a cell takes ([`Console::set_blur`] clamps to it): past it the pull
/// toward the background (`BLUR_PULL` in `console.wgsl`) would wash the glyph out.
pub const BLUR_MAX: u8 = 8;

/// Text that did not fit where it was placed: what the screen snapshots check in every language
/// (`docs/dev/localization.md` "UI text"). The layout owns the widths, so the console and the
/// containers on it note what they cut or what ran past them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overflow {
    pub x: i32,
    pub y: i32,
    /// The whole text, as it was given.
    pub text: String,
    pub kind: OverflowKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverflowKind {
    /// Ran past the console's right edge or into its panel's frame ([`Console::print`]).
    Past,
    /// Cut to its container's room with `…` ([`Console::print_in`]), or more lines than it has.
    Cut,
}

/// A grid of cells; `None` cells are transparent.
#[derive(Debug, Default)]
pub struct Console {
    cols: u32,
    rows: u32,
    cells: Vec<Option<Cell>>,
    anims: Vec<CellAnim>,
    fx: Vec<CellFx>,
    blur: Vec<u8>,
    /// Per cell, whether its glyph is an object that shape light lights ([`Console::tilt`]).
    tilted: Vec<bool>,
    /// Per cell, how shiny what is drawn there is, 0 to 255, and its facets
    /// ([`Console::set_shine`]).
    shine: Vec<[u8; 2]>,
    /// Per cell, the snow on it ([`Console::set_snow`]).
    snow: Vec<[u8; 2]>,
    /// The panels drawn since the last clear, `(x, y, w, h)` with their frame, in order: a line
    /// printed inside the last one that holds it must stop before its right frame.
    panels: Vec<(i32, i32, i32, i32)>,
    /// The panels made glass since the last clear ([`Console::glaze`]): each one's index in
    /// `panels` and its background.
    glass: Vec<(usize, Rgb)>,
    /// What did not fit since the last clear.
    overflows: Vec<Overflow>,
    /// Per row, whether its cells changed since the frame took them (`Rendering::compose`).
    changed: Vec<bool>,
    /// Per row, whether anything was written in it since the last clear, which then changes it.
    inked: Vec<bool>,
}

impl Console {
    pub fn cols(&self) -> u32 {
        self.cols
    }

    pub fn rows(&self) -> u32 {
        self.rows
    }

    /// Cells in row-major order; `None` is transparent.
    pub fn cells(&self) -> &[Option<Cell>] {
        &self.cells
    }

    /// Per-cell animation, parallel to [`Console::cells`].
    pub fn anims(&self) -> &[CellAnim] {
        &self.anims
    }

    /// Per-cell effects, parallel to [`Console::cells`].
    pub fn fx(&self) -> &[CellFx] {
        &self.fx
    }

    /// Per-cell depth blur ([`Console::set_blur`]), parallel to [`Console::cells`].
    pub fn blur(&self) -> &[u8] {
        &self.blur
    }

    /// Per cell, whether shape light lights its glyph ([`Console::tilt`]), parallel to
    /// [`Console::cells`].
    pub fn tilted(&self) -> &[bool] {
        &self.tilted
    }

    /// Per cell, its shine and its facets ([`Console::set_shine`]), parallel to
    /// [`Console::cells`].
    pub fn shine(&self) -> &[[u8; 2]] {
        &self.shine
    }

    /// Per cell, the snow on it ([`Console::set_snow`]), parallel to [`Console::cells`].
    pub fn snow(&self) -> &[[u8; 2]] {
        &self.snow
    }

    /// Marks every cell changed, for a repack of the whole console (a new palette).
    pub fn mark_all(&mut self) {
        self.changed.fill(true);
    }

    /// The runs of rows changed since the last call, each `[first, end)`, in order.
    pub fn take_changed(&mut self) -> Vec<[u32; 2]> {
        let mut runs: Vec<[u32; 2]> = Vec::new();
        for (y, changed) in (0..).zip(&mut self.changed) {
            if std::mem::take(changed) {
                match runs.last_mut() {
                    Some(run) if run[1] == y => run[1] += 1,
                    _ => runs.push([y, y + 1]),
                }
            }
        }
        runs
    }

    /// Notes that cell `i` changed.
    fn touch(&mut self, i: usize) {
        let y = i / self.cols as usize;
        (self.changed[y], self.inked[y]) = (true, true);
    }

    pub fn resize(&mut self, cols: u32, rows: u32) {
        if (cols, rows) != (self.cols, self.rows) {
            self.cols = cols;
            self.rows = rows;
            self.cells = vec![None; (cols * rows) as usize];
            self.anims = vec![CellAnim::STILL; (cols * rows) as usize];
            self.fx = vec![CellFx::NONE; (cols * rows) as usize];
            self.blur = vec![0; (cols * rows) as usize];
            self.tilted = vec![false; (cols * rows) as usize];
            self.shine = vec![[0; 2]; (cols * rows) as usize];
            self.snow = vec![[0; 2]; (cols * rows) as usize];
            self.changed = vec![true; rows as usize];
            self.inked = vec![false; rows as usize];
        }
    }

    /// Makes every cell transparent and still, without effects.
    pub fn clear(&mut self) {
        self.cells.fill(None);
        self.anims.fill(CellAnim::STILL);
        self.fx.fill(CellFx::NONE);
        self.blur.fill(0);
        self.tilted.fill(false);
        self.shine.fill([0; 2]);
        self.snow.fill([0; 2]);
        self.panels.clear();
        self.glass.clear();
        self.overflows.clear();
        for (changed, inked) in self.changed.iter_mut().zip(&mut self.inked) {
            *changed |= std::mem::take(inked);
        }
    }

    /// The text that did not fit since the last clear, in the order it was drawn.
    #[cfg(test)]
    pub fn overflows(&self) -> &[Overflow] {
        &self.overflows
    }

    /// Notes that `text` at `(x, y)` did not fit (a container that cuts it on its own: a
    /// paragraph with more lines than its room).
    pub fn note_overflow(&mut self, x: i32, y: i32, text: &str, kind: OverflowKind) {
        self.overflows.push(Overflow {
            x,
            y,
            text: text.to_string(),
            kind,
        });
    }

    /// The right edge (exclusive) a line starting at `(x, y)` has: the frame of the last panel
    /// drawn that holds it inside its frame, else the console's.
    fn right_edge(&self, x: i32, y: i32) -> i32 {
        let inside = |&&(px, py, pw, ph): &&(i32, i32, i32, i32)| {
            x > px && x < px + pw - 1 && y > py && y < py + ph - 1
        };
        (self.panels.iter().rev().find(inside)).map_or(self.cols as i32, |&(px, _, pw, _)| {
            (px + pw - 1).min(self.cols as i32)
        })
    }

    /// Makes the last panel drawn glass, its background `bg` (what [`Console::frame`] was
    /// given): where it is the top panel, its cells of that background may be packed clear,
    /// so that what is under the UI shows through them (the title's frosted menu,
    /// `Rendering::compose`).
    pub fn glaze(&mut self, bg: Rgb) {
        if let Some(last) = self.panels.len().checked_sub(1) {
            self.glass.push((last, bg));
            let (_, y, _, h) = self.panels[last];
            let rows = y.max(0) as usize..((y + h).max(0) as usize).min(self.changed.len());
            self.changed[rows].fill(true);
        }
    }

    /// The glass panels' rectangles `(x, y, w, h)` with their frame, in the order drawn.
    pub fn glass(&self) -> impl Iterator<Item = (i32, i32, i32, i32)> + '_ {
        self.glass.iter().map(|&(i, _)| self.panels[i])
    }

    /// Whether `cell`, at `(x, y)`, is glass: the top panel there (its frame included) is
    /// glass, and the cell has that panel's background.
    pub fn is_glass(&self, x: i32, y: i32, cell: &Cell) -> bool {
        if self.glass.is_empty() {
            return false;
        }
        let holds = |&(_, &(px, py, pw, ph)): &(usize, &(i32, i32, i32, i32))| {
            x >= px && x < px + pw && y >= py && y < py + ph
        };
        let Some((top, _)) = self.panels.iter().enumerate().rev().find(holds) else {
            return false;
        };
        (self.glass.iter()).any(|&(panel, bg)| panel == top && bg == cell.bg)
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && (x as u32) < self.cols && (y as u32) < self.rows)
            .then(|| (y as u32 * self.cols + x as u32) as usize)
    }

    /// The cell at `(x, y)`; `None` if it is out of range or transparent.
    pub fn get(&self, x: i32, y: i32) -> Option<Cell> {
        self.index(x, y).and_then(|i| self.cells[i])
    }

    /// Recolours the glyph of the cell at `(x, y)`, keeping everything else of it; nothing for
    /// a transparent cell or one out of range.
    pub fn set_fg(&mut self, x: i32, y: i32, fg: Rgb) {
        if let Some(i) = self.index(x, y)
            && let Some(cell) = self.cells[i].as_mut()
            && cell.fg != fg
        {
            cell.fg = fg;
            self.touch(i);
        }
    }

    /// Writes a still cell without effects; out-of-range positions are ignored.
    pub fn put(&mut self, x: i32, y: i32, cell: Cell) {
        if let Some(i) = self.index(x, y) {
            let was = (
                self.cells[i],
                self.anims[i],
                self.fx[i],
                self.blur[i],
                self.tilted[i],
            );
            let new = (Some(cell), CellAnim::STILL, CellFx::NONE, 0, false);
            if was != new || self.shine[i] != [0; 2] || self.snow[i] != [0; 2] {
                (
                    self.cells[i],
                    self.anims[i],
                    self.fx[i],
                    self.blur[i],
                    self.tilted[i],
                ) = new;
                (self.shine[i], self.snow[i]) = ([0; 2], [0; 2]);
                self.touch(i);
            }
        }
    }

    /// Animates the cell at `(x, y)` in the grid shader.
    pub fn animate(&mut self, x: i32, y: i32, anim: CellAnim) {
        if let Some(i) = self.index(x, y)
            && self.anims[i] != anim
        {
            self.anims[i] = anim;
            self.touch(i);
        }
    }

    /// Sets the effects of the cell at `(x, y)`.
    pub fn set_fx(&mut self, x: i32, y: i32, fx: CellFx) {
        if let Some(i) = self.index(x, y)
            && self.fx[i] != fx
        {
            self.fx[i] = fx;
            self.touch(i);
        }
    }

    /// Blurs the glyph at `(x, y)` as seen from `storey` storeys up (a tower's window view of
    /// the ground below; 0 is sharp, clamped to [`BLUR_MAX`]). The grid shader softens the glyph
    /// and pulls it toward the background, more per storey; the background and light stay put.
    pub fn set_blur(&mut self, x: i32, y: i32, storey: u8) {
        let blur = storey.min(BLUR_MAX);
        if let Some(i) = self.index(x, y)
            && self.blur[i] != blur
        {
            self.blur[i] = blur;
            self.touch(i);
        }
    }

    /// Marks the glyph at `(x, y)` an object, one thing in its cell (an item, a feature): shape
    /// light lights it from its sides (`frontend::TILTED_ALPHA`). A surface's glyphs (walls,
    /// floors, water) are never marked, or each tile would be lit apart, seams and all. A new
    /// cell ([`Console::put`]) is unmarked.
    pub fn tilt(&mut self, x: i32, y: i32) {
        if let Some(i) = self.index(x, y)
            && !self.tilted[i]
        {
            self.tilted[i] = true;
            self.touch(i);
        }
    }

    /// How shiny the thing in the cell at `(x, y)` is, `shine` 0 (matte, as a new cell is) to 1,
    /// and how many `facets` of it catch the light: the host paints highlights on its
    /// glyph (docs/dev/rendering.md "Painted highlights").
    pub fn set_shine(&mut self, x: i32, y: i32, (shine, facets): (f32, u8)) {
        let bytes = [(shine.clamp(0.0, 1.0) * 255.0).round() as u8, facets];
        if let Some(i) = self.index(x, y)
            && self.shine[i] != bytes
        {
            self.shine[i] = bytes;
            self.touch(i);
        }
    }

    /// The snow on the cell at `(x, y)` as the host draws it over the ground (`ui/snow.rs`,
    /// `frontend::Cells::snow`); a new cell has none.
    pub fn set_snow(&mut self, x: i32, y: i32, snow: [u8; 2]) {
        if let Some(i) = self.index(x, y)
            && self.snow[i] != snow
        {
            self.snow[i] = snow;
            self.touch(i);
        }
    }

    /// Removes the glyph at `(x, y)` but keeps the background, e.g. where a glyph on the
    /// free-glyph layer stands in for it.
    pub fn clear_glyph(&mut self, x: i32, y: i32) {
        if let Some(i) = self.index(x, y)
            && let Some(cell) = &mut self.cells[i]
            && (cell.ch, self.anims[i], self.shine[i]) != (' ', CellAnim::STILL, [0; 2])
        {
            cell.ch = ' ';
            self.anims[i] = CellAnim::STILL;
            self.shine[i] = [0; 2];
            self.touch(i);
        }
    }

    /// Writes `text` starting at `(x, y)` keeping each cell's background (black where the cell
    /// was transparent). Returns the number of cells written (clipped at the right edge). Text
    /// on the console that runs past its right edge, or into the frame of the panel it is in,
    /// is noted ([`OverflowKind::Past`]): trailing blanks count nothing.
    pub fn print(&mut self, x: i32, y: i32, text: &str, fg: Rgb) -> i32 {
        let len = text.trim_end().chars().count() as i32;
        if len > 0 && y >= 0 && (y as u32) < self.rows && x + len > self.right_edge(x, y) {
            self.note_overflow(x, y, text, OverflowKind::Past);
        }
        let mut written = 0;
        for (i, ch) in text.chars().enumerate() {
            let cx = x + i as i32;
            if let Some(idx) = self.index(cx, y) {
                let was = self.cells[idx];
                let cell = self.cells[idx].get_or_insert(Cell::BLANK);
                (cell.ch, cell.fg) = (ch, fg);
                if self.cells[idx] != was {
                    self.touch(idx);
                }
                written += 1;
            }
        }
        written
    }

    /// Writes `text` as [`Console::print`] does, cut at the console's right edge by design and so
    /// not noted: a row of the message line that keeps one message a row (the full text is in
    /// the message log), or what look mode describes.
    pub fn print_clipped(&mut self, x: i32, y: i32, text: &str, fg: Rgb) -> i32 {
        let room = (self.cols as i32 - x).max(0) as usize;
        let shown: String = text.chars().take(room).collect();
        self.print(x, y, &shown, fg)
    }

    /// Writes `text` at `(x, y)` in a container with `room` columns: cut to `room - 1` and `…`
    /// when it is wider, a last resort the overflow check reports ([`OverflowKind::Cut`]).
    /// Returns the number of cells written.
    pub fn print_in(&mut self, x: i32, y: i32, text: &str, fg: Rgb, room: i32) -> i32 {
        let room = room.max(0) as usize;
        if text.trim_end().chars().count() <= room {
            let shown: String = text.chars().take(room).collect();
            return self.print(x, y, &shown, fg);
        }
        self.note_overflow(x, y, text, OverflowKind::Cut);
        let shown: String = match room {
            0 => String::new(),
            _ => text.chars().take(room - 1).chain(['…']).collect(),
        };
        self.print(x, y, &shown, fg)
    }

    /// Fills a rectangle with `cell`.
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, cell: Cell) {
        for cy in y..y + h {
            for cx in x..x + w {
                self.put(cx, cy, cell);
            }
        }
    }

    /// Draws a single-line box border with `bg` interior: a panel, which the lines printed
    /// inside it must fit ([`Console::print`]).
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, fg: Rgb, bg: Rgb) {
        if w < 2 || h < 2 {
            return;
        }
        self.panels.push((x, y, w, h));
        self.fill(x, y, w, h, Cell { ch: ' ', fg, bg });
        let mut edge = |cx, cy, ch| self.put(cx, cy, Cell { ch, fg, bg });
        for cx in x + 1..x + w - 1 {
            edge(cx, y, '─');
            edge(cx, y + h - 1, '─');
        }
        for cy in y + 1..y + h - 1 {
            edge(x, cy, '│');
            edge(x + w - 1, cy, '│');
        }
        edge(x, y, '┌');
        edge(x + w - 1, y, '┐');
        edge(x, y + h - 1, '└');
        edge(x + w - 1, y + h - 1, '┘');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_clips_at_edges() {
        let mut c = Console::default();
        c.resize(5, 2);
        assert_eq!(c.print(3, 0, "hello", Rgb::WHITE), 2);
        assert_eq!(c.get(4, 0).map(|cell| cell.ch), Some('e'));
        assert_eq!(c.print(0, 5, "x", Rgb::WHITE), 0);
    }

    #[test]
    fn what_does_not_fit_is_noted() {
        let mut c = Console::default();
        c.resize(20, 6);
        c.print(15, 0, "fits ", Rgb::WHITE);
        c.print_clipped(15, 1, "clipped by design", Rgb::WHITE);
        assert_eq!(c.overflows(), []);
        c.print(15, 2, "past the edge", Rgb::WHITE);
        // In a frame, a line must stop before its right edge.
        c.frame(0, 3, 10, 3, Rgb::WHITE, Rgb::BLACK);
        c.print(1, 4, "12345678", Rgb::WHITE);
        assert_eq!(c.print_in(1, 4, "123456789", Rgb::WHITE, 8), 8);
        assert_eq!(c.get(8, 4).map(|cell| cell.ch), Some('…'));
        let kinds: Vec<_> = c
            .overflows()
            .iter()
            .map(|o| (o.kind, o.text.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [
                (OverflowKind::Past, "past the edge"),
                (OverflowKind::Cut, "123456789")
            ]
        );
        c.print(1, 4, "123456789", Rgb::WHITE);
        assert_eq!(c.overflows().len(), 3);
        c.clear();
        assert_eq!(c.overflows(), []);
    }

    #[test]
    fn unwritten_cells_are_transparent() {
        let mut c = Console::default();
        c.resize(3, 1);
        assert_eq!(c.get(0, 0), None);
        c.print(0, 0, "a", Rgb::WHITE);
        assert_eq!(c.get(0, 0).map(|cell| cell.bg), Some(Rgb::BLACK));
        c.clear();
        assert!(c.cells().iter().all(Option::is_none));
    }

    #[test]
    fn animation_follows_the_cell() {
        let mut c = Console::default();
        c.resize(2, 1);
        let wave = CellAnim {
            entry: 1,
            phase: 9,
            flow: 0,
        };
        c.put(0, 0, Cell::BLANK);
        c.animate(0, 0, wave);
        assert_eq!(c.anims()[0], wave);
        // A new cell is still unless animated again; a cleared glyph stops animating.
        c.put(0, 0, Cell::BLANK);
        assert_eq!(c.anims()[0], CellAnim::STILL);
        c.animate(0, 0, wave);
        c.clear_glyph(0, 0);
        assert_eq!(c.anims()[0], CellAnim::STILL);
        assert_eq!(c.get(0, 0).map(|cell| cell.ch), Some(' '));
        // Clearing a transparent cell's glyph leaves it transparent.
        c.clear_glyph(1, 0);
        assert_eq!(c.get(1, 0), None);
    }

    #[test]
    fn effects_follow_the_cell() {
        let mut c = Console::default();
        c.resize(2, 1);
        let hot = CellFx {
            glow: 200,
            haze: 90,
        };
        c.put(0, 0, Cell::BLANK);
        c.set_fx(0, 0, hot);
        c.set_fx(5, 0, hot);
        assert_eq!(c.fx(), &[hot, CellFx::NONE]);
        c.put(0, 0, Cell::BLANK);
        assert_eq!(c.fx()[0], CellFx::NONE, "a new cell has no effects");
        c.set_fx(1, 0, hot);
        c.clear();
        assert!(c.fx().iter().all(|fx| *fx == CellFx::NONE));
    }

    #[test]
    fn blur_follows_the_cell() {
        let mut c = Console::default();
        c.resize(3, 1);
        c.put(0, 0, Cell::BLANK);
        c.set_blur(0, 0, 3);
        c.set_blur(1, 0, 200);
        c.set_blur(9, 0, 3);
        assert_eq!(c.blur(), &[3, BLUR_MAX, 0], "clamped, out of range ignored");
        c.put(0, 0, Cell::BLANK);
        assert_eq!(c.blur()[0], 0, "a new cell is sharp");
        c.set_fx(1, 0, CellFx { glow: 9, haze: 9 });
        assert_eq!(c.blur()[1], BLUR_MAX, "effects leave the blur alone");
        c.clear();
        assert!(c.blur().iter().all(|b| *b == 0));
    }

    /// An object's mark for shape light belongs to the cell: a new cell is a surface's again.
    #[test]
    fn the_tilt_mark_follows_the_cell() {
        let mut c = Console::default();
        c.resize(2, 1);
        c.put(0, 0, Cell::BLANK);
        c.take_changed();
        c.tilt(0, 0);
        c.tilt(5, 0);
        assert_eq!(c.tilted(), &[true, false], "out of range ignored");
        assert_eq!(c.take_changed(), [[0, 1]], "a mark is sent");
        c.put(0, 0, Cell::BLANK);
        assert_eq!(c.tilted(), &[false, false], "a new cell is unmarked");
        c.tilt(1, 0);
        c.clear();
        assert!(c.tilted().iter().all(|t| !t));
    }

    /// The shader clamps the blur byte as `set_blur` does, and at the clamp the glyph still
    /// shows: the pull toward the background stays well short of the background itself. Its
    /// snow is the terminal's (`ascmearc_shade::snowed`).
    #[test]
    fn shader_constants_match() {
        let src = crate::render::shader_source!("console");
        for (name, value) in [
            ("SNOW_WHOLE", ascmearc_shade::SNOW_WHOLE),
            ("SNOW_TRACE", ascmearc_shade::SNOW_TRACE),
            ("SNOW_CONTRAST", ascmearc_shade::SNOW_CONTRAST),
            ("SNOW_INK", ascmearc_shade::SNOW_INK),
        ] {
            assert_eq!(crate::render::shader_const(src, name), value, "{name}");
        }
        let max = crate::render::shader_const(src, "BLUR_MAX");
        assert_eq!(max, f32::from(BLUR_MAX), "BLUR_MAX");
        let pull = crate::render::shader_const(src, "BLUR_PULL");
        assert!(pull * max <= 0.7, "BLUR_PULL × BLUR_MAX = {}", pull * max);
    }

    /// Only the rows whose cells changed are sent again: what a cell already holds, written
    /// again, changes nothing; a settling cell changes its row; a clear, the rows that held
    /// anything.
    #[test]
    fn only_changed_rows_are_sent() {
        let mut c = Console::default();
        c.resize(4, 4);
        assert_eq!(c.take_changed(), [[0, 4]], "a new console is sent whole");
        let draw = |c: &mut Console| {
            c.print(0, 0, "ab", Rgb::WHITE);
            c.put(1, 2, Cell::BLANK);
            c.animate(1, 2, CellAnim::STILL);
        };
        draw(&mut c);
        assert_eq!(c.take_changed(), [[0, 1], [2, 3]]);
        draw(&mut c);
        assert!(
            c.take_changed().is_empty(),
            "the same again changes nothing"
        );
        c.set_fg(1, 0, Rgb::BLACK);
        assert_eq!(c.take_changed(), [[0, 1]], "a settling cell, its row");
        c.clear();
        assert_eq!(
            c.take_changed(),
            [[0, 1], [2, 3]],
            "the rows that held anything"
        );
        c.mark_all();
        assert_eq!(c.take_changed(), [[0, 4]]);
    }

    #[test]
    fn frame_draws_corners() {
        let mut c = Console::default();
        c.resize(4, 3);
        c.frame(0, 0, 4, 3, Rgb::WHITE, Rgb::BLACK);
        assert_eq!(c.get(0, 0).map(|cell| cell.ch), Some('┌'));
        assert_eq!(c.get(3, 2).map(|cell| cell.ch), Some('┘'));
        assert_eq!(c.get(1, 1).map(|cell| cell.ch), Some(' '));
    }

    /// A glass panel's cells of its background are glass where it is the top panel; a cell
    /// drawn with another background, and a later panel over it, are not.
    #[test]
    fn glass_is_the_top_panels_own_background() {
        let bg = Rgb::new(1, 2, 3);
        let mut c = Console::default();
        c.resize(10, 6);
        c.glaze(bg);
        assert_eq!(c.glass().count(), 0, "no panel to glaze");
        c.frame(0, 0, 8, 5, Rgb::WHITE, bg);
        c.glaze(bg);
        c.print(2, 2, "ab", Rgb::WHITE);
        c.put(
            3,
            3,
            Cell {
                ch: 'x',
                fg: Rgb::WHITE,
                bg: Rgb::BLACK,
            },
        );
        c.frame(4, 2, 4, 3, Rgb::WHITE, bg);
        let glass = |c: &Console, x, y| c.get(x, y).is_some_and(|cell| c.is_glass(x, y, &cell));
        assert_eq!(c.glass().collect::<Vec<_>>(), [(0, 0, 8, 5)]);
        assert!(glass(&c, 0, 0) && glass(&c, 2, 2) && glass(&c, 1, 4));
        assert!(!glass(&c, 3, 3), "a background of its own");
        assert!(!glass(&c, 5, 3) && !glass(&c, 4, 2), "the later panel");
        c.clear();
        assert_eq!(c.glass().count(), 0);
    }
}
