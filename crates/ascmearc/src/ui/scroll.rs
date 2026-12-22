//! The scroll of a page longer than its console: the rows above its window, the presses that
//! move it, and the arrows that mark hidden rows. A page without a cursor scrolls by a row (↑↓);
//! one whose ↑↓ choose a row turns by a window (the list page keys) and calls [`Scroll::show`].

use super::TEXT_DIM;
use super::menu::{HINTS, Nav};
use super::screens::ScreenAction;
use super::text::{paged_list, scroll as T, ui_with};
use crate::render::console::Console;
use ascmearc_core::lang::Arg;
use std::sync::atomic::{AtomicI32, Ordering};

#[derive(Debug, Default)]
pub(super) struct Scroll {
    top: i32,
    /// The window's rows and the page's, as last drawn: drawing knows the console, presses do
    /// not.
    room: AtomicI32,
    len: AtomicI32,
}

impl Scroll {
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
        self.top.min(self.most())
    }

    /// Moves the window: ↑↓ by a row, the page keys by its height. The screen stays open.
    pub fn press(&mut self, nav: Nav) -> ScreenAction {
        let by = match nav {
            Nav::Up => -1,
            Nav::Down => 1,
            Nav::PrevPage => -self.room(),
            Nav::NextPage => self.room(),
            _ => 0,
        };
        self.top = (self.first() + by).clamp(0, self.most());
        ScreenAction::Stay
    }

    /// Moves the window no further than it takes to show `row`, and returns whether it was shown
    /// already: a key that acts on a row out of sight only brings it back.
    pub fn show(&mut self, row: i32) -> bool {
        let was = self.first();
        self.top = (was.min(row).max(row + 1 - self.room())).clamp(0, self.most());
        self.top == was
    }

    /// Fits a page of `len` rows in `room` of them, marks the rows hidden above and below with
    /// arrows in the column down from `at`, and returns the first row shown.
    pub fn window(&self, console: &mut Console, at: (i32, i32), room: i32, len: i32) -> i32 {
        let room = room.max(0);
        self.room.store(room, Ordering::Relaxed);
        self.len.store(len, Ordering::Relaxed);
        let (x, y) = at;
        if self.first() > 0 && room > 0 {
            console.print(x, y, "↑", TEXT_DIM);
        }
        if self.first() < self.most() && room > 0 {
            console.print(x, y + room - 1, "↓", TEXT_DIM);
        }
        self.first()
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
