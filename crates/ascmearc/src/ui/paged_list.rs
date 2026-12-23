//! The one paged list of items: every lettered list of stacks
//! (the inventory, picking up, dropping, what to throw or eat, what goes in an equipment slot)
//! is a [`PagedList`]; never a list of its own. So is the abilities menu's list, grouped by where
//! each ability comes from instead of by item class ([`PagedList::grouped`]).
//!
//! Items are grouped by item class in class order (`data/item_classes.toml`), each class under a
//! header row with its name, and keep their own order within a class. A page holds as many rows
//! as fit the screen, headers included, and at most 26 items; letters run down a page's items
//! from `a`, restarting on every page, and never name a header. A class split across pages
//! repeats its header at the top of the next. A list may nest instead ([`PagedList::nested`]): an
//! item stands under a path of headings, and a page repeats those its first item is under. Pages
//! turn with the `Context::Menu` commands `NextListPage` and `PrevListPage` (`>` and PageDown, `<`
//! and PageUp); there is no scrolling.
//! The list keeps a cursor on one item, and the page shown is always the cursor's: moving the
//! cursor past a page's end turns the page, and turning it puts the cursor on its first item.
//!
//! The list reads its keys ([`PagedList::press`]), draws what every list shows
//! ([`PagedList::draw`]), and words its footer ([`PagedList::footer`]); a screen decides what
//! choosing does and draws its rows' own columns.
//!
//! Like every screen it is a plain state machine, testable without a window. How many rows a
//! page may take is known only when drawing (the console's size): screens pass it in with
//! [`PagedList::set_room`] before laying out, and key presses read the last one.

use super::cursor;
use super::menu::{HINTS, Nav, Panel, Press};
use super::text::{UiText, label, paged_list as Text, ui, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::render::console::Console;
use ascmearc_simulation::action::{LETTERS, letter};
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::{Content, ItemClassId};
use ascmearc_simulation::lang::Arg;
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One row of a page: a header and how deep it stands, or an item with its letter on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row<'a> {
    Header(usize, &'a str),
    Item { index: usize, letter: char },
}

/// What a press comes to on a list ([`PagedList::press`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// The way out: Esc, or Enter with nothing listed.
    Close,
    /// Item `index`, by its letter (the cursor stays where it was) or by Enter on the `>` row.
    Choose(usize),
    /// Anything else, the cursor moved if the key moves it.
    Other,
}

/// An item as its screen draws it ([`PagedList::draw`]).
pub struct Listed<'a, T> {
    pub item: &'a T,
    pub letter: char,
    pub selected: bool,
    pub y: i32,
}

impl<T> Listed<'_, T> {
    /// The row's color: the accent under the cursor.
    pub fn color(&self) -> Rgb {
        if self.selected { ACCENT } else { TEXT }
    }
}

/// Columns a nested row stands in from the one it is under.
pub const INDENT: usize = 2;

/// Which headings of `path` (all of it but its last, its own name) a list writes above it, where
/// the row before it on the page has the path `before`: those not there already, as a heading or
/// as that row itself.
pub fn headings(before: Option<&[String]>, path: &[String]) -> Range<usize> {
    let above = path.len().saturating_sub(1);
    let same = (before.unwrap_or_default().iter().zip(&path[..above]))
        .take_while(|(a, b)| a == b)
        .count();
    same..above
}

/// A paged list of `T`, grouped under headers.
#[derive(Debug)]
pub struct PagedList<T> {
    /// The items in list order, each with its path: the headings it stands under, then its own
    /// name (empty in a list that does not nest).
    items: Vec<(Vec<String>, T)>,
    /// The selected item (an index into `items`); the page shown is the one it is on.
    cursor: usize,
    /// Rows a page may take, headers included, as last drawn.
    room: AtomicUsize,
}

impl<T> PagedList<T> {
    /// The list of `items`, each with its class, grouped by class in class order (a stable sort:
    /// within a class they keep the order given), the cursor on the first.
    pub fn new(items: Vec<(ItemClassId, T)>, content: &Content) -> Self {
        Self::grouped(items, |class| label(content.item_class_phrase(class)))
    }

    /// The list of `items`, each with its group, grouped in group order (a stable sort: within a
    /// group they keep the order given), each group headed by `name(group)`, the cursor on the
    /// first.
    pub fn grouped<K: Copy + Ord>(mut items: Vec<(K, T)>, name: impl Fn(K) -> String) -> Self {
        items.sort_by_key(|(class, _)| *class);
        let path = |class| vec![name(class), String::new()];
        Self::nested(
            (items.into_iter())
                .map(|(class, item)| (path(class), item))
                .collect(),
        )
    }

    /// The list of `items` in the order given, each with its path: the headings it stands under,
    /// outermost first, then its own name. A heading that is no item itself is a dim line.
    pub fn nested(items: Vec<(Vec<String>, T)>) -> Self {
        Self {
            items,
            cursor: 0,
            room: AtomicUsize::new(usize::MAX),
        }
    }

    /// An empty list.
    pub fn empty() -> Self {
        Self::nested(Vec::new())
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Item `index`, in list order.
    pub fn get(&self, index: usize) -> Option<&T> {
        self.items.get(index).map(|(_, item)| item)
    }

    /// The selected item, to change.
    pub fn selected_mut(&mut self) -> Option<&mut T> {
        self.items.get_mut(self.cursor).map(|(_, item)| item)
    }

    /// Every item, in list order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter().map(|(_, item)| item)
    }

    /// The index of the selected item.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// The selected item, if any.
    pub fn selected(&self) -> Option<&T> {
        self.get(self.cursor)
    }

    /// Selects item `index` (its page is shown); an index past the end selects nothing new.
    pub fn select(&mut self, index: usize) {
        if index < self.items.len() {
            self.cursor = index;
        }
    }

    /// Applies a key press: a letter names an item of the page shown (even `j` and `k`, which
    /// move selections elsewhere), and Enter the cursor's; the list keys move the cursor and
    /// turn the page.
    pub fn press(&mut self, press: &Press) -> Pressed {
        if press.nav == Nav::Back || (self.is_empty() && press.nav == Nav::Enter) {
            return Pressed::Close;
        }
        if let Some(c) = press.text.filter(char::is_ascii_lowercase) {
            return self.at_letter(c).map_or(Pressed::Other, Pressed::Choose);
        }
        if press.nav == Nav::Enter {
            return Pressed::Choose(self.cursor);
        }
        self.navigate(press.nav);
        Pressed::Other
    }

    /// Moves the cursor (Up and Down, wrapping around the list) or turns the page (the list
    /// page keys) for `nav`; returns whether `nav` was one of those.
    pub fn navigate(&mut self, nav: Nav) -> bool {
        let n = self.items.len();
        match nav {
            Nav::Up => self.cursor = cursor::up(self.cursor, n),
            Nav::Down => self.cursor = cursor::down(self.cursor, n),
            Nav::NextPage => self.turn(true),
            Nav::PrevPage => self.turn(false),
            _ => return false,
        }
        true
    }

    /// Turns to the next page (`forward`) or the one before, the cursor on its first item;
    /// nothing past the first or the last page.
    pub fn turn(&mut self, forward: bool) {
        let pages = self.pages();
        let here = page_of(&pages, self.cursor);
        let to = if forward {
            (here + 1).min(pages.len() - 1)
        } else {
            here.saturating_sub(1)
        };
        self.cursor = pages[to].start;
    }

    /// Sets how many rows a page may take (headers included): drawing knows the console.
    pub fn set_room(&self, rows: usize) {
        self.room.store(rows.max(1), Ordering::Relaxed);
    }

    /// The pages, each the range of the items it shows: as many as fit the room with their
    /// headers (a class's header at the top of every page it is on), at most [`LETTERS`], and
    /// at least one each, so every item is on a page. One empty page for an empty list.
    fn pages(&self) -> Vec<Range<usize>> {
        let room = self.room.load(Ordering::Relaxed);
        let mut pages = Vec::new();
        let mut start = 0;
        while start < self.items.len() {
            let (mut end, mut rows) = (start, 0);
            while end < self.items.len() && end - start < LETTERS {
                let need = 1 + self.headings(start, end).len();
                if end > start && rows + need > room {
                    break;
                }
                rows += need;
                end += 1;
            }
            pages.push(start..end);
            start = end;
        }
        if pages.is_empty() {
            pages.push(0..0);
        }
        pages
    }

    /// How many pages there are (one for an empty list).
    pub fn page_count(&self) -> usize {
        self.pages().len()
    }

    /// The items on the page shown.
    pub fn page(&self) -> Range<usize> {
        let pages = self.pages();
        pages[page_of(&pages, self.cursor)].clone()
    }

    /// The rows of the page shown: a header where a class begins (and at the top), the items
    /// lettered from `a`.
    fn rows(&self) -> Vec<Row<'_>> {
        let page = self.page();
        let mut rows = Vec::new();
        for index in page.clone() {
            let path = &self.items[index].0;
            let above = self.headings(page.start, index);
            rows.extend(above.map(|depth| Row::Header(depth, &path[depth])));
            let letter = letter(index - page.start).unwrap_or('?');
            rows.push(Row::Item { index, letter });
        }
        rows
    }

    /// The most rows any page takes: how tall a screen draws the list, so turning the page does
    /// not move its frame.
    pub fn tallest(&self) -> usize {
        let pages = self.pages();
        let rows = |page: &Range<usize>| {
            let headers = page.clone().map(|i| self.headings(page.start, i).len());
            page.len() + headers.sum::<usize>()
        };
        pages.iter().map(rows).max().unwrap_or(0)
    }

    /// The item letter `c` names on the page shown, if any.
    pub fn at_letter(&self, c: char) -> Option<usize> {
        let page = self.page();
        let i = (c as usize).checked_sub('a' as usize)?;
        (c.is_ascii_lowercase() && i < page.len()).then_some(page.start + i)
    }

    /// The letters of the page shown: `a-c`, or `a` for one item.
    pub fn letters(&self) -> Option<String> {
        let last = letter(self.page().len().checked_sub(1)?)?;
        Some(match last {
            'a' => "a".to_string(),
            last => format!("a-{last}"),
        })
    }

    /// "Page 2/3" while there is more than one page.
    fn page_label(&self) -> Option<String> {
        let pages = self.pages();
        (pages.len() > 1).then(|| {
            let here = page_of(&pages, self.cursor) + 1;
            ui_with(
                Text::PAGE,
                &[
                    ("page", Arg::Number(here as i64)),
                    ("pages", Arg::Number(pages.len() as i64)),
                ],
            )
        })
    }

    /// The paging keys for a footer, `> < page`, while there is more than one page.
    pub fn hint(&self) -> Option<String> {
        (self.page_count() > 1).then(page_keys)
    }

    /// What choosing does, for a footer: `a-c or Enter wield`; `None` for an empty list.
    pub fn choose(&self, verb: UiText) -> Option<String> {
        let letters = ("letters", Arg::text(self.letters()?));
        let confirm = ("confirm", Arg::text(HINTS.confirm));
        let verb = ("verb", Arg::text(ui(verb)));
        Some(ui_with(Text::CHOOSE, &[letters, confirm, verb]))
    }

    /// The footer: what choosing does, the paging keys, and the way out, `close` (all there is
    /// to an empty list).
    pub fn footer(&self, verb: UiText, close: impl Into<Option<String>>) -> String {
        let parts = [self.choose(verb), self.hint(), close.into()];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        parts.join("   ")
    }

    /// Draws the list on `panel`: the page label on its frame, and in the rows `ys` the page
    /// shown, a header where a class begins and the `>` at the cursor; `row` draws an item's own
    /// columns. `none` is what an empty list says.
    pub fn draw(
        &self,
        console: &mut Console,
        panel: &Panel,
        ys: Range<i32>,
        none: &str,
        row: impl FnMut(&mut Console, Listed<'_, T>),
    ) {
        self.draw_with(console, panel, ys, none, true, row);
    }

    /// Like [`Self::draw`]; without the `>` unless `cursor`.
    pub fn draw_with(
        &self,
        console: &mut Console,
        panel: &Panel,
        ys: Range<i32>,
        none: &str,
        cursor: bool,
        mut row: impl FnMut(&mut Console, Listed<'_, T>),
    ) {
        if let Some(label) = self.page_label() {
            let label = format!(" {label} ");
            let x = panel.x + panel.w - 2 - label.chars().count() as i32;
            if x > panel.x + 1 {
                console.print(x, panel.y, &label, TEXT);
            }
        }
        let (pages, page) = (self.page_count(), self.page());
        console.hot.pages = !cursor && pages > 1;
        if cursor {
            console.hot.hidden = [page.start > 0, page.end < self.len()];
        }
        let x = panel.inner_x();
        if self.is_empty() && !ys.is_empty() {
            console.print_in(x + 2, ys.start, none, TEXT_DIM, panel.inner_w() - 2);
        }
        for (shown, y) in self.rows().into_iter().zip(ys) {
            match shown {
                Row::Header(0, name) => {
                    console.print(x, y, name, TEXT_DIM);
                }
                // In the column of the names it stands among: after the `>` and the letter.
                Row::Header(depth, name) => {
                    let x = x + 5 + (INDENT * (depth - 1)) as i32;
                    console.print(x, y, name, TEXT_DIM);
                }
                Row::Item { index, letter } => {
                    let selected = cursor && index == self.cursor;
                    panel.mark(console, (x, y), selected, Some(&letter.to_string()));
                    let listed = Listed {
                        item: &self.items[index].1,
                        letter,
                        selected,
                        y,
                    };
                    row(console, listed);
                }
            }
        }
    }

    /// Which item of its page the cursor is at.
    pub fn at_on_page(&self) -> usize {
        self.cursor - self.page().start
    }

    /// The headings written above item `index` on the page that starts at `start`.
    fn headings(&self, start: usize, index: usize) -> Range<usize> {
        let before = (index > start).then(|| self.items[index - 1].0.as_slice());
        headings(before, &self.items[index].0)
    }
}

/// The page `pages` puts item `index` on (the last page for an index past the end).
fn page_of(pages: &[Range<usize>], index: usize) -> usize {
    (pages.iter())
        .position(|p| p.contains(&index))
        .unwrap_or(pages.len() - 1)
}

/// What Enter alone does, for a footer: `Enter drop`.
pub fn choose_one(verb: UiText) -> String {
    let confirm = ("confirm", Arg::text(HINTS.confirm));
    ui_with(Text::CHOOSE_ONE, &[confirm, ("verb", Arg::text(ui(verb)))])
}

/// The keys that turn a page, for a footer: `> < page`.
pub fn page_keys() -> String {
    let (next, prev) = (Arg::text(HINTS.next_page), Arg::text(HINTS.prev_page));
    ui_with(Text::HINT, &[("next", next), ("prev", prev)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::CONTENT;

    fn class(c: &Content, id: &str) -> ItemClassId {
        c.item_class_id(id).expect(id)
    }

    /// `n` items of each class named, in the order given.
    fn list(c: &Content, classes: &[(&str, usize)]) -> PagedList<String> {
        let mut items = Vec::new();
        for &(id, n) in classes {
            for k in 0..n {
                items.push((class(c, id), format!("{id} {k}")));
            }
        }
        PagedList::new(items, c)
    }

    fn shown(list: &PagedList<String>) -> Vec<String> {
        (list.rows().into_iter())
            .map(|row| match row {
                Row::Header(depth, name) => format!("{}[{name}]", " ".repeat(depth)),
                Row::Item { index, letter } => format!("{letter} {}", list.get(index).unwrap()),
            })
            .collect()
    }

    #[test]
    fn items_group_by_class_in_class_order_and_keep_their_order() {
        let c = CONTENT.clone();
        let items = vec![
            (class(&c, "gems"), "ruby"),
            (class(&c, "melee_weapons"), "dagger"),
            (class(&c, "gems"), "opal"),
            (class(&c, "melee_weapons"), "club"),
        ];
        let list = PagedList::new(items, &c);
        assert_eq!(
            list.iter().copied().collect::<Vec<_>>(),
            ["dagger", "club", "ruby", "opal"]
        );
        let rows = list.rows();
        assert_eq!(rows[0], Row::Header(0, "Melee weapons"));
        assert_eq!(
            rows[1],
            Row::Item {
                index: 0,
                letter: 'a'
            }
        );
        assert_eq!(rows[3], Row::Header(0, "Gems"));
        assert_eq!(
            rows[4],
            Row::Item {
                index: 2,
                letter: 'c'
            }
        );
        assert_eq!(list.page_label(), None, "one page");
    }

    #[test]
    fn a_page_holds_what_fits_and_at_most_26_items_lettered_from_a() {
        let c = CONTENT.clone();
        // 40 weapons on a tall screen: 26 on the first page, 14 on the second.
        let mut list = list(&c, &[("melee_weapons", 40)]);
        list.set_room(100);
        assert_eq!(list.page(), 0..26);
        assert_eq!(list.tallest(), 27);
        assert_eq!(list.letters().as_deref(), Some("a-z"));
        assert_eq!(list.page_label().as_deref(), Some("Page 1/2"));
        list.turn(true);
        assert_eq!((list.page(), list.cursor()), (26..40, 26));
        // Letters restart on the new page, and its header repeats.
        let rows = shown(&list);
        assert_eq!(rows[0], "[Melee weapons]");
        assert_eq!(rows[1], "a melee_weapons 26");
        assert_eq!(list.at_letter('a'), Some(26));
        assert_eq!(list.at_letter('n'), Some(39));
        assert_eq!(list.at_letter('o'), None);
        assert_eq!(list.page_label().as_deref(), Some("Page 2/2"));
        // No page past the last; back to the first.
        list.turn(true);
        assert_eq!(list.page(), 26..40);
        list.turn(false);
        assert_eq!((list.page(), list.cursor()), (0..26, 0));
        list.turn(false);
        assert_eq!(list.page(), 0..26);
    }

    /// A nested list writes a heading once where it begins, item or not, and a page that begins
    /// inside one repeats every heading its first item is under; letters name the items alone.
    #[test]
    fn a_nested_list_repeats_the_headings_a_page_begins_under() {
        let items = [
            "Magic/Craft",
            "Magic/Craft/Fire/Bolt",
            "Magic/Craft/Fire/Ball",
            "Body/Run",
        ];
        let path = |s: &str| s.split('/').map(str::to_string).collect::<Vec<_>>();
        let items = (items.iter()).map(|s| (path(s), path(s).pop().expect("a name")));
        let mut list = PagedList::nested(items.collect());
        let first = ["[Magic]", "a Craft", "  [Fire]", "b Bolt"];
        assert_eq!(
            shown(&list),
            [&first[..], &["c Ball", "[Body]", "d Run"]].concat()
        );
        list.set_room(4);
        assert_eq!(shown(&list), first);
        assert_eq!(list.tallest(), 4);
        list.turn(true);
        assert_eq!(shown(&list), ["[Magic]", " [Craft]", "  [Fire]", "a Ball"]);
        assert_eq!(list.at_letter('a'), Some(2));
    }

    #[test]
    fn headers_take_rows_and_a_split_class_repeats_its_header() {
        let c = CONTENT.clone();
        let mut list = list(&c, &[("melee_weapons", 3), ("missiles", 4)]);
        // Ten rows: a header and three weapons, a header and four missiles: 9 rows, one page.
        list.set_room(10);
        assert_eq!(list.page_label(), None);
        assert_eq!(shown(&list).len(), 9);
        // Six rows: the weapons and two missiles (with the second header), then the rest.
        list.set_room(6);
        assert_eq!(
            shown(&list),
            [
                "[Melee weapons]",
                "a melee_weapons 0",
                "b melee_weapons 1",
                "c melee_weapons 2",
                "[Missiles]",
                "d missiles 0",
            ]
        );
        list.navigate(Nav::NextPage);
        assert_eq!(
            shown(&list),
            ["[Missiles]", "a missiles 1", "b missiles 2", "c missiles 3"]
        );
        assert_eq!(list.tallest(), 6);
        // Too small for a header and an item still shows one item a page.
        list.set_room(1);
        assert_eq!(list.page(), 4..5, "the cursor's page");
        assert_eq!(list.page_label().as_deref(), Some("Page 5/7"));
    }

    #[test]
    fn the_cursor_moves_across_pages_and_the_page_follows_it() {
        let c = CONTENT.clone();
        let mut list = list(&c, &[("food", 30)]);
        list.set_room(27);
        list.navigate(Nav::Up);
        assert_eq!(
            (list.cursor(), list.page()),
            (29, 26..30),
            "wraps to the end"
        );
        list.navigate(Nav::Down);
        assert_eq!((list.cursor(), list.page()), (0, 0..26));
        for _ in 0..26 {
            list.navigate(Nav::Down);
        }
        assert_eq!((list.cursor(), list.page()), (26, 26..30));
        assert!(!list.navigate(Nav::Enter));
        assert_eq!(list.hint().as_deref(), Some("> < page"));
    }

    #[test]
    fn an_empty_list_has_one_empty_page() {
        let mut list: PagedList<String> = PagedList::empty();
        assert!(list.rows().is_empty());
        assert_eq!(
            (list.page(), list.tallest(), list.page_label()),
            (0..0, 0, None)
        );
        list.navigate(Nav::NextPage);
        list.navigate(Nav::Down);
        assert_eq!(list.at_letter('a'), None);
        assert_eq!(list.letters(), None);
    }
}
