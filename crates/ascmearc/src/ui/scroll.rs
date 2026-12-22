//! The scroll of a page longer than its console: the rows above its window, the presses that
//! move it, and the arrows that mark hidden rows. A page without a cursor scrolls by a row (↑↓);
//! one whose ↑↓ choose a row turns by a window (the list page keys) and calls [`Scroll::show`],
//! or has no keys of its own to scroll and follows its cursor ([`Scroll::showing`]).

use super::TEXT_DIM;
use super::menu::{HINTS, Nav};
use super::screens::ScreenAction;
use super::text::{paged_list, scroll as T, ui_with};
use crate::render::console::Console;
use ascmearc_core::color::Rgb;
use ascmearc_core::lang::Arg;
use std::ops::Range;
use std::sync::atomic::{AtomicI32, Ordering};

/// A line of a page of text, and its colour.
pub(super) type Line = (String, Rgb);

#[derive(Debug, Default)]
pub(super) struct Scroll {
    top: AtomicI32,
    /// The window's rows and the page's, as last drawn: drawing knows the console, presses do
    /// not.
    room: AtomicI32,
    len: AtomicI32,
}

impl Scroll {
    /// A page opened at the row `top`, or at its end if it ends before that.
    pub fn at(top: i32) -> Self {
        Self {
            top: AtomicI32::new(top),
            ..Self::default()
        }
    }

    /// A list of `len` rows in a window of `room` (at least one), scrolled from its top no
    /// further than it takes to show `row`.
    pub fn showing(row: usize, room: i32, len: usize) -> Self {
        let scroll = Self::at((row as i32 + 1 - room.max(1)).max(0));
        scroll.fit(room.max(1), len as i32);
        scroll
    }

    /// Fits a page of `len` rows in a window of `room`.
    pub fn fit(&self, room: i32, len: i32) {
        self.room.store(room.max(0), Ordering::Relaxed);
        self.len.store(len, Ordering::Relaxed);
    }

    /// The rows shown.
    pub fn rows(&self) -> Range<usize> {
        let end = (self.first() + self.room()).min(self.len());
        self.first() as usize..end as usize
    }

    fn room(&self) -> i32 {
        self.room.load(Ordering::Relaxed)
    }

    /// The page's rows, as last drawn.
    pub fn len(&self) -> i32 {
        self.len.load(Ordering::Relaxed)
    }

    fn most(&self) -> i32 {
        (self.len() - self.room()).max(0)
    }

    /// The first row shown.
    fn first(&self) -> i32 {
        self.top.load(Ordering::Relaxed).min(self.most())
    }

    /// Moves the window: ↑↓ by a row, the page keys by its height; a page not drawn yet stays
    /// where it opens. The screen stays open.
    pub fn press(&mut self, nav: Nav) -> ScreenAction {
        let by = match nav {
            Nav::Up => -1,
            Nav::Down => 1,
            Nav::PrevPage => -self.room(),
            Nav::NextPage => self.room(),
            _ => return ScreenAction::Stay,
        };
        if self.len() > 0 {
            self.move_to(self.first() + by);
        }
        ScreenAction::Stay
    }

    /// Moves the window no further than it takes to show `row`, and returns whether it was shown
    /// already: a key that acts on a row out of sight only brings it back.
    pub fn show(&self, row: i32) -> bool {
        let was = self.first();
        self.move_to(was.min(row).max(row + 1 - self.room()));
        self.first() == was
    }

    fn move_to(&self, top: i32) {
        self.top.store(top.clamp(0, self.most()), Ordering::Relaxed);
    }

    /// Fits a page of `len` rows in `room` of them, marks the rows hidden above and below with
    /// arrows in the column down from `at`, and returns the first row shown.
    pub fn window(&self, console: &mut Console, at: (i32, i32), room: i32, len: i32) -> i32 {
        self.fit(room, len);
        if room > 0 {
            self.arrows(console, at.0, at.1, at.1 + room - 1);
        }
        self.first()
    }

    /// Marks rows hidden above with an arrow at `(x, above)`, and below at `(x, below)`.
    pub fn arrows(&self, console: &mut Console, x: i32, above: i32, below: i32) {
        if self.first() > 0 {
            console.print(x, above, "↑", TEXT_DIM);
        }
        if self.first() < self.most() {
            console.print(x, below, "↓", TEXT_DIM);
        }
    }

    /// [`Self::arrows`] in the gaps over and under a window whose first row is `top`.
    pub fn arrows_around(&self, console: &mut Console, x: i32, top: i32) {
        self.arrows(console, x, top - 1, top + self.rows().len() as i32);
    }

    /// Fits a page of coloured lines in the `room` rows down from `(x, y)` and draws those shown.
    pub fn text(&self, console: &mut Console, (x, y): (i32, i32), room: i32, page: &[Line]) {
        self.fit(room, page.len() as i32);
        for ((line, color), y) in page[self.rows()].iter().zip(y..) {
            console.print(x, y, line, *color);
        }
    }

    /// `footer` after the keys that scroll, while rows are hidden: ↑↓, or the page keys on a
    /// page `with_cursor`.
    pub fn footer(&self, with_cursor: bool, footer: String) -> String {
        if self.most() == 0 {
            return footer;
        }
        let arg = |name, key: &str| (name, Arg::text(key));
        let page = [arg("next", HINTS.next_page), arg("prev", HINTS.prev_page)];
        let keys = match with_cursor {
            true => ui_with(paged_list::HINT, &page),
            false => ui_with(T::ROWS, &[arg("keys", &HINTS.up_down())]),
        };
        format!("{keys}   {footer}")
    }
}
