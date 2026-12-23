//! Menu building blocks and the main and pause menus, drawn in glyphs on the UI
//! console.
//!
//! [`Press`] is a key press as screens see it, and [`Panel`] a centered frame with row helpers.
//! [`MainMenu`] is the main menu (Continue, as the character played last that this version can
//! continue, Characters when any character is saved, and Graveyard once anyone has died; New run, Settings, Controls, Credits, Mods and Quit on the desktop) or, over a run, the pause menu (Resume, Settings, Controls, Save and quit to menu, Quit on the desktop). Like
//! every screen it is a plain state machine: it takes presses and answers with a
//! [`ScreenAction`], so it is testable without a window. Selection is always shown by text (a `>`
//! marker), never by color alone.

use super::almanac::Almanac;
use super::cursor;
use super::dialog_screen::Dialog;
use super::screens::{MenuChoice, ScreenAction, ScreenName};
use super::scroll::Scroll;
pub use super::text::menu::{ESC_BACK, ESC_CLOSE};
use super::text::{fit_joined, menu as T, ui, ui_with};
use super::{ACCENT, PANEL_BG, TEXT, TEXT_DIM};
use crate::frontend::{Key, KeyCode, KeyInput};
use crate::input::{Bindings, Context, KeyBinding, KeyCommand};
use crate::render::console::{Cell, Console};
use crate::settings::mods::Mods;
use crate::settings::{TemperatureUnit, fixed};
use ascmearc_simulation::lang::Arg;
use std::ops::Range;

/// A key press reduced to what menus care about: its fixed menu key (`settings::fixed::menu`),
/// `KeyCommand::Back`'s keys, or Esc, which always backs out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    /// Choose the selected row (Enter).
    Enter,
    /// Back out: Esc, always, and `KeyCommand::Back`'s keys.
    Back,
    /// Erase a character typed, or reset a command's keys (Delete, Backspace).
    Erase,
    /// Mark the selected stack on a pick-up or drop list (Space).
    Mark,
    /// Mark everything on a pick-up or drop list (`,`).
    MarkAll,
    /// The next page of an item list (`>`, PageDown).
    NextPage,
    /// The previous page of an item list (`<`, PageUp).
    PrevPage,
    Other,
}

/// The numpad keys, by physical key whatever Num Lock says: with it on they report the digit
/// (`Key::Character("8")`, and macOS has no Num Lock: always so), with it off the arrow, Home,
/// and the like (`Key::ArrowUp`, winit 0.30 on Windows and X11/Wayland).
const NUMPAD: [KeyCode; 11] = [
    KeyCode::Numpad0,
    KeyCode::Numpad1,
    KeyCode::Numpad2,
    KeyCode::Numpad3,
    KeyCode::Numpad4,
    KeyCode::Numpad5,
    KeyCode::Numpad6,
    KeyCode::Numpad7,
    KeyCode::Numpad8,
    KeyCode::Numpad9,
    KeyCode::NumpadEnter,
];

/// The numpad's fixed menu meaning, for a key nothing else claims: 8, 2, 4, and 6 are the
/// arrows (NumEnter is a fixed Enter, `settings::fixed::menu`).
fn numpad_nav(code: KeyCode) -> Nav {
    match code {
        KeyCode::Numpad8 => Nav::Up,
        KeyCode::Numpad2 => Nav::Down,
        KeyCode::Numpad4 => Nav::Left,
        KeyCode::Numpad6 => Nav::Right,
        _ => Nav::Other,
    }
}

/// A key press reduced to what a text field cares about besides the text typed: its fixed text
/// key (`settings::fixed::text`), `KeyCommand::TextBack`'s keys, or Esc, which always backs
/// out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Accept the text (Enter).
    Confirm,
    /// Back out: Esc, always, and `KeyCommand::TextBack`'s keys.
    Back,
    /// Erase the last character (Backspace, Delete).
    Erase,
    /// A random value (Tab).
    Random,
}

/// One key press: its menu meaning, and the binding it would make (for the rebinding screen).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    pub nav: Nav,
    /// Its meaning in a text field, if it has one there (else it types its text).
    pub edit: Option<Edit>,
    pub binding: Option<KeyBinding>,
    /// A held key repeating.
    pub repeat: bool,
    /// The character the key typed, if any (for text fields such as the seed and the name): the
    /// key event's text, literal, else the character its key stands for.
    pub text: Option<char>,
    /// Shift was held (set by the input router, which sees the keyboard state).
    pub shift: bool,
}

impl Press {
    /// The press as screens see it: its menu and text field meanings are the fixed keys
    /// (`settings::fixed`) and the back-style commands' bindings, and Esc always backs out,
    /// whatever is bound (it cannot be bound: no lockout).
    /// `mods` are the modifiers held: Ctrl, Alt, and Super make the press another binding (no
    /// fixed key is one), and Shift is [`Press::shift`].
    pub fn from_input(input: &KeyInput, mods: Mods, bindings: &Bindings) -> Self {
        let nav = if input.key_code == KeyCode::Escape {
            Nav::Back
        } else {
            let back = |k: &KeyBinding| bindings.owner_in(Context::Menu, k).map(|_| Nav::Back);
            fixed::read(input, mods, back, fixed::menu)
                .unwrap_or_else(|| numpad_nav(input.key_code))
        };
        let edit = if input.key_code == KeyCode::Escape {
            Some(Edit::Back)
        } else {
            let back = |k: &KeyBinding| bindings.owner_in(Context::Text, k).map(|_| Edit::Back);
            fixed::read(input, mods, back, fixed::text)
        };
        // One printable character: the event's text (what the layout and dead keys made of the
        // press), else the character the key stands for.
        let single = |text: &str| {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(ch), None) if !ch.is_control() => Some(ch),
                _ => None,
            }
        };
        let text = match (&input.text, &input.logical_key) {
            (Some(text), _) => single(text),
            (None, Key::Character(c)) => single(c),
            _ => None,
        };
        Self {
            nav,
            edit,
            binding: KeyBinding::from_input(input, mods),
            repeat: input.repeat,
            text,
            shift: mods.shift,
        }
    }

    /// The press as a screen gets it: a held key's repeat only moves (the arrows, the page
    /// keys) and, on a screen that `types`, types and erases; `None` for the repeats of any
    /// other key, which choose and toggle nothing. A repeated `j` is only a move, never the
    /// row it names on a lettered list.
    pub fn heeded(&self, types: bool) -> Option<Self> {
        let typed = self.edit == Some(Edit::Erase) || self.edit.is_none() && self.text.is_some();
        if !self.repeat || types && typed {
            return Some(self.clone());
        }
        let moves = matches!(
            self.nav,
            Nav::Up | Nav::Down | Nav::Left | Nav::Right | Nav::NextPage | Nav::PrevPage
        );
        moves.then(|| Self {
            text: None,
            ..self.clone()
        })
    }

    /// Whether the press is one of `command`'s keys: a screen's own key closes it.
    pub fn is(&self, bindings: &Bindings, command: KeyCommand) -> bool {
        (self.binding.as_ref()).is_some_and(|key| bindings.owner(key) == Some(command))
    }

    /// Whether the press came from the numpad. Its digits are navigation on screens, so
    /// a screen that reads a typed digit as a choice (a dialogue's topic) leaves these alone;
    /// text fields still type them.
    pub fn is_numpad(&self) -> bool {
        matches!(&self.binding, Some(KeyBinding::Code(code)) if NUMPAD.contains(code))
    }

    /// A press of a navigation key.
    #[cfg(test)]
    pub fn nav(nav: Nav) -> Self {
        Self {
            nav,
            edit: None,
            binding: None,
            repeat: false,
            text: None,
            shift: false,
        }
    }

    /// A press that types `ch`.
    #[cfg(test)]
    pub fn typed(ch: char) -> Self {
        Self {
            nav: Nav::Other,
            edit: None,
            binding: None,
            repeat: false,
            text: Some(ch),
            shift: false,
        }
    }

    /// A press of a text field's key `edit`.
    #[cfg(test)]
    pub fn edit(edit: Edit) -> Self {
        Self {
            edit: Some(edit),
            ..Self::nav(Nav::Other)
        }
    }
}

/// The menu keys as footers name them: fixed (`settings::fixed`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hints {
    pub up: &'static str,
    pub down: &'static str,
    pub left: &'static str,
    pub right: &'static str,
    pub confirm: &'static str,
    pub erase: &'static str,
    pub mark: &'static str,
    pub mark_all: &'static str,
    pub next_page: &'static str,
    pub prev_page: &'static str,
}

/// The menu keys.
pub const HINTS: Hints = Hints {
    up: fixed::UP,
    down: fixed::DOWN,
    left: fixed::LEFT,
    right: fixed::RIGHT,
    confirm: fixed::CONFIRM,
    erase: fixed::ERASE,
    mark: fixed::MARK,
    mark_all: fixed::MARK_ALL,
    next_page: fixed::NEXT_LIST_PAGE,
    prev_page: fixed::PREV_LIST_PAGE,
};

impl Hints {
    /// The up and down keys together: `↑↓`.
    pub fn up_down(&self) -> String {
        pair(self.up, self.down)
    }

    /// The left and right keys together: `←→`.
    pub fn left_right(&self) -> String {
        pair(self.left, self.right)
    }
}

/// Two keys side by side: arrows touch (`↑↓`), anything else is split by a slash (`w/s`).
fn pair(a: &str, b: &str) -> String {
    let arrow = |s: &str| matches!(s, "↑" | "↓" | "←" | "→");
    if arrow(a) && arrow(b) {
        format!("{a}{b}")
    } else {
        format!("{a}/{b}")
    }
}

/// A footer's way out of a screen that `command`, which opened it, closes too: `C or Esc close`,
/// the key as bound.
pub fn close_hint(bindings: &Bindings, command: KeyCommand) -> String {
    match bindings.key_name(command) {
        Some(key) => ui_with(T::ESC_CLOSE_OWN, &[("own", Arg::text(key))]),
        None => ui(ESC_CLOSE),
    }
}

/// The dialog every way to quit asks: over a run (`saving`) the run is saved first; on
/// the web, quitting reloads the page (`MenuChoice::Quit` does either).
pub fn quit_dialog(saving: bool) -> Dialog {
    let (text, yes) = if saving {
        (T::QUIT_TEXT_SAVING, T::QUIT_YES_SAVING)
    } else {
        (T::QUIT_TEXT, T::QUIT_YES)
    };
    let (title, stay) = (ui(T::QUIT_TITLE), ui(T::STAY));
    Dialog::yes_no(title, ui(text), ui(yes), MenuChoice::Quit, stay)
}

/// The dialog the pause menu's Save and quit to menu asks.
pub fn save_to_menu_dialog() -> Dialog {
    Dialog::yes_no(
        ui(T::MAIN_TITLE),
        ui(T::MAIN_TEXT),
        ui(T::MAIN_YES),
        MenuChoice::SaveToMenu,
        ui(T::STAY),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MainItem {
    Resume,
    SaveToMenu,
    Continue,
    Characters,
    Graveyard,
    NewRun,
    Settings,
    Controls,
    Credits,
    Mods,
    Quit,
}

impl MainItem {
    fn label(self) -> String {
        ui(match self {
            MainItem::Resume => T::ITEM_RESUME,
            MainItem::SaveToMenu => T::ITEM_SAVE_TO_MENU,
            MainItem::Continue => T::ITEM_CONTINUE,
            MainItem::Characters => T::ITEM_CHARACTERS,
            MainItem::Graveyard => T::ITEM_GRAVEYARD,
            MainItem::NewRun => T::ITEM_NEW_RUN,
            MainItem::Settings => T::ITEM_SETTINGS,
            MainItem::Controls => T::ITEM_CONTROLS,
            MainItem::Credits => T::ITEM_CREDITS,
            MainItem::Mods => T::ITEM_MODS,
            MainItem::Quit => T::ITEM_QUIT,
        })
    }
}

/// The main menu, or the pause menu over a run.
#[derive(Debug)]
pub struct MainMenu {
    /// The selected row.
    selected: usize,
    /// The pause menu rather than the main menu.
    pause: bool,
    /// The name of the character played last that this version can continue, if any: the main
    /// menu offers to Continue as them.
    last: Option<String>,
    /// Any character is saved (of this version or another): the main menu offers the list.
    saved: bool,
    /// Anyone has died (the graveyard, `graveyard.rs`): the main menu offers the Graveyard.
    dead: bool,
    /// What the pause menu tells of the world under its title (the date, the moon, the weather,
    /// the temperature); `None` on the main menu, or a pause menu with no run beneath.
    almanac: Option<Almanac>,
}

impl MainMenu {
    /// The main menu; `last` names the character Continue resumes, if any, and `saved` says
    /// whether any character is saved.
    pub fn main(last: Option<String>, saved: bool) -> Self {
        Self {
            selected: 0,
            pause: false,
            saved: saved || last.is_some(),
            last,
            dead: false,
            almanac: None,
        }
    }

    /// The menu, offering the Graveyard when `dead` (anyone has died).
    pub fn graveyard(self, dead: bool) -> Self {
        Self { dead, ..self }
    }

    /// The pause menu, telling `almanac` of the world beneath it.
    pub fn pause(almanac: Option<Almanac>) -> Self {
        Self {
            selected: 0,
            pause: true,
            last: None,
            saved: false,
            dead: false,
            almanac,
        }
    }

    pub fn is_pause(&self) -> bool {
        self.pause
    }

    fn items(&self) -> Vec<MainItem> {
        self.items_for(cfg!(target_arch = "wasm32"))
    }

    /// The rows, on the web when `web`. The web has no mods, and a web page cannot
    /// quit: closing the tab is the browser's job, and Save and quit to menu already leaves the
    /// run.
    fn items_for(&self, web: bool) -> Vec<MainItem> {
        if self.pause {
            let mut items = vec![
                MainItem::Resume,
                MainItem::Settings,
                MainItem::Controls,
                MainItem::SaveToMenu,
            ];
            if !web {
                items.push(MainItem::Quit);
            }
            return items;
        }
        let mut items = Vec::new();
        if self.last.is_some() {
            items.push(MainItem::Continue);
        }
        if self.saved {
            items.push(MainItem::Characters);
        }
        if self.dead {
            items.push(MainItem::Graveyard);
        }
        items.extend([
            MainItem::NewRun,
            MainItem::Settings,
            MainItem::Controls,
            MainItem::Credits,
        ]);
        if !web {
            items.extend([MainItem::Mods, MainItem::Quit]);
        }
        items
    }

    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        let items = self.items();
        self.selected = self.selected.min(items.len() - 1);
        match press.nav {
            Nav::Up => self.selected = cursor::up(self.selected, items.len()),
            Nav::Down => self.selected = cursor::down(self.selected, items.len()),
            Nav::Back if self.pause => return ScreenAction::Close,
            Nav::Enter => {
                return match items[self.selected] {
                    MainItem::Resume => ScreenAction::Close,
                    MainItem::Continue => ScreenAction::Choose(MenuChoice::Continue),
                    MainItem::Characters => ScreenAction::Open(ScreenName::Characters),
                    MainItem::Graveyard => ScreenAction::Open(ScreenName::Graveyard),
                    MainItem::SaveToMenu => save_to_menu_dialog().into(),
                    MainItem::NewRun => ScreenAction::Open(ScreenName::NewRun),
                    MainItem::Settings => ScreenAction::Open(ScreenName::Settings),
                    MainItem::Controls => ScreenAction::Open(ScreenName::Controls),
                    MainItem::Credits => ScreenAction::Open(ScreenName::Credits),
                    MainItem::Mods => ScreenAction::Open(ScreenName::Mods),
                    MainItem::Quit => quit_dialog(self.pause).into(),
                };
            }
            _ => {}
        }
        ScreenAction::Stay
    }

    /// Draws the menu, with `notice` (something the player should know) under the rows, and
    /// the pause menu's temperature in `unit`.
    pub fn draw(&self, console: &mut Console, notice: Option<&str>, unit: TemperatureUnit) {
        let items = self.items();
        let notice_lines = notice.map_or(Vec::new(), |n| wrap(n, 44));
        // The pause menu is wider, for its line on the world.
        let w = if self.pause { 58 } else { 52 };
        // Under the line on the world, the sky as the almanac tells it, after a blank row.
        let heavens = (self.almanac.as_ref()).map_or(Vec::new(), |a| a.heavens(w - 4));
        let below = if heavens.is_empty() {
            0
        } else {
            heavens.len() as i32 + 1
        };
        let h = 12 + items.len() as i32 + notice_lines.len() as i32 + below;
        let panel = Panel::new(console, "", w, h);
        panel.glaze(console);
        let cx = |text: &str| panel.x + (panel.w - text.chars().count() as i32) / 2;
        let title = if self.pause {
            ui(T::PAUSE_TITLE)
        } else {
            "A S C M E A R C".to_string()
        };
        console.print(cx(&title), panel.y + 2, &title, ACCENT);
        let rule = "═".repeat(title.chars().count());
        console.print(cx(&rule), panel.y + 3, &rule, TEXT_DIM);
        // The pause menu's line on the world, in at most two centred lines (three in a very
        // narrow window): `The 11th of Darkening, 1444, the air at 10 °C, the world waits.`
        let tagline = match (&self.almanac, self.pause) {
            (Some(almanac), _) => almanac.lines(unit, panel.inner_w()),
            (None, true) => vec![ui(T::PAUSE_TAGLINE)],
            (None, false) => vec![ui(T::TAGLINE)],
        };
        for (i, line) in tagline.iter().take(3).enumerate() {
            console.print(cx(line), panel.y + 4 + i as i32, line, TEXT_DIM);
        }
        for (i, line) in heavens.iter().enumerate() {
            console.print(cx(line), panel.y + 7 + i as i32, line, TEXT_DIM);
        }
        for (i, item) in items.iter().enumerate() {
            let y = panel.y + 7 + below + i as i32;
            // Continue names who it resumes.
            let value = match item {
                MainItem::Continue => self.last.as_deref().unwrap_or(""),
                _ => "",
            };
            panel.row(console, y, i == self.selected, &item.label(), value, 8);
        }
        let notice_y = panel.y + 8 + below + items.len() as i32;
        for (i, line) in notice_lines.iter().enumerate() {
            console.print(
                panel.inner_x(),
                notice_y + i as i32,
                &format!("! {line}"),
                ACCENT,
            );
        }
        let keys = HINTS;
        let footer = if self.pause {
            T::FOOTER_PAUSE
        } else {
            T::FOOTER
        };
        let args = [
            ("up_down", Arg::text(keys.up_down())),
            ("confirm", Arg::text(keys.confirm)),
        ];
        let hint = ui_with(footer, &args);
        panel.footer(console, &hint);
        if !self.pause {
            let cols = console.cols() as usize;
            if let Some(notice) = legal_notice(cols.saturating_sub(2)) {
                let x = (cols - notice.chars().count()) as i32 / 2;
                let y = console.rows() as i32 - 1;
                // On a plate of its own, so it stands clear of the title scene behind it.
                let plate = Cell {
                    bg: PANEL_BG,
                    ..Cell::BLANK
                };
                console.fill(x - 1, y, notice.chars().count() as i32 + 2, 1, plate);
                console.print(x, y, &notice, TEXT_DIM);
            }
        }
    }
}

/// The copyright and license notice the main menu shows on its bottom row (GPL-3.0 "Appropriate
/// Legal Notices": copyright, no warranty, where the license is), as long as fits in `width`
/// columns; `None` if not even the short form fits.
fn legal_notice(width: usize) -> Option<String> {
    let version = [("version", Arg::text(env!("CARGO_PKG_VERSION")))];
    [T::LEGAL_LONG, T::LEGAL_MEDIUM, T::LEGAL_SHORT]
        .into_iter()
        .map(|text| ui_with(text, &version))
        .find(|n| n.chars().count() <= width)
}

/// A centered, framed panel on the console, with helpers to lay out rows inside it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Panel {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// The height asked for: more than `h` on a console too short for it.
    pub full: i32,
}

impl Panel {
    /// Draws a frame of up to `w` by `h` cells, centered, `title` (if any) on it, and returns it.
    pub fn new(console: &mut Console, title: &str, w: i32, h: i32) -> Self {
        let (cols, rows) = (console.cols() as i32, console.rows() as i32);
        let (w, full, h) = (w.min(cols), h, h.min(rows));
        let panel = Self {
            x: (cols - w) / 2,
            y: (rows - h) / 2,
            w,
            h,
            full,
        };
        console.frame(panel.x, panel.y, w, h, TEXT_DIM, PANEL_BG);
        // On the top frame, clear of its corners and a stroke of it.
        if !title.is_empty() {
            console.print_in(panel.x + 2, panel.y, &format!(" {title} "), ACCENT, w - 4);
        }
        panel
    }

    /// Makes the panel glass: over the title scene, frosted glass ([`super::frosted`]).
    pub fn glaze(&self, console: &mut Console) {
        console.glaze(PANEL_BG);
    }

    pub fn inner_x(&self) -> i32 {
        self.x + 2
    }

    pub fn inner_w(&self) -> i32 {
        (self.w - 4).max(1)
    }

    /// Whether a body row may be drawn at `y`: between the margin under the title and the gap
    /// over the footer, which a page cut short by a small console still keeps.
    pub fn fits(&self, y: i32) -> bool {
        self.body().contains(&y)
    }

    /// The rows that [`Self::fits`] allows.
    pub fn body(&self) -> Range<i32> {
        self.y + 2..self.y + self.h - 3
    }

    /// Where the body's first row goes, `scroll`ed when the console is too short for the page
    /// (above the panel's own rows then: draw those that [`Panel::fits`]), and its arrows.
    pub fn body_top(&self, console: &mut Console, scroll: &Scroll) -> i32 {
        let (x, y) = (self.x + self.w - 1, self.y + 2);
        y - scroll.window(console, (x, y), self.h - 5, self.full - 5)
    }

    /// Rows available between the top margin and the footer.
    pub fn body_rows(&self) -> i32 {
        (self.h - 4).max(0)
    }

    /// The start of a row that can be selected: its `>` marker when it is, at column `x`, and the
    /// whole of it noted for the mouse (`input::pointer`), `key` naming the key that chooses it
    /// (none on a page whose rows are only looked at). Every such row starts here.
    pub fn mark(
        &self,
        console: &mut Console,
        (x, y): (i32, i32),
        selected: bool,
        key: Option<&str>,
    ) {
        console.print(x, y, if selected { ">" } else { " " }, ACCENT);
        let cells = self.inner_x()..self.inner_x() + self.inner_w();
        console.hot.row(cells, y, key, selected);
    }

    /// One menu row, which Enter chooses: a `>` marker when selected, the label, and a value column at `label_w`.
    /// An adjustable selected value is wrapped in `<` `>`, so that reads without color too.
    pub fn row(
        &self,
        console: &mut Console,
        y: i32,
        selected: bool,
        label: &str,
        value: &str,
        label_w: i32,
    ) {
        self.row_with(console, y, selected, label, value, label_w, false);
    }

    /// Like [`Panel::row`]; `adjustable` values get `<` `>` when selected.
    pub fn row_with(
        &self,
        console: &mut Console,
        y: i32,
        selected: bool,
        label: &str,
        value: &str,
        label_w: i32,
        adjustable: bool,
    ) {
        let x = self.inner_x();
        let color = if selected { ACCENT } else { TEXT };
        self.mark(console, (x, y), selected, Some(HINTS.confirm));
        console.print(x + 2, y, label, color);
        if !value.is_empty() {
            let at = x + 2 + label_w + 2;
            let shown = if selected && adjustable {
                let end = at + value.chars().count() as i32 + 4;
                console.hot.key(at..at + 2, y, HINTS.left);
                console.hot.key(end - 2..end, y, HINTS.right);
                format!("< {value} >")
            } else {
                format!("  {value}  ")
            };
            console.print(at, y, &shown, color);
        }
    }

    /// A row that cannot be chosen now, greyed out (the UI's disabled color, [`TEXT_DIM`]):
    /// never selected, so no cursor and no `<` `>`.
    pub fn row_dimmed(
        &self,
        console: &mut Console,
        y: i32,
        label: &str,
        value: &str,
        label_w: i32,
    ) {
        let x = self.inner_x();
        console.print(x + 2, y, label, TEXT_DIM);
        if !value.is_empty() {
            console.print(x + 2 + label_w + 2, y, &format!("  {value}  "), TEXT_DIM);
        }
    }

    /// The hint line at the bottom, in the panel's inner width; the keys it names can be clicked.
    pub fn footer(&self, console: &mut Console, text: &str) {
        let y = self.y + self.h - 2;
        console.print_in(self.inner_x(), y, text, TEXT_DIM, self.inner_w());
        console.hot.hints(self.inner_x(), y, text);
    }
}

/// `text` in lines of at most `width` cells, broken between words.
pub(super) fn wrap(text: &str, width: i32) -> Vec<String> {
    fit_joined(text.split_whitespace(), " ", width)
}

/// `text` wrapped to `width` cells ([`wrap`]); a word longer than that (a path) is broken.
pub(super) fn wrap_hard(text: &str, width: i32) -> Vec<String> {
    let width = width.max(1) as usize;
    let mut lines = Vec::new();
    for line in wrap(text, width as i32) {
        let chars: Vec<char> = line.chars().collect();
        lines.extend(chars.chunks(width).map(|c| c.iter().collect::<String>()));
    }
    lines
}

/// `text` cut to `width` cells, its end given up for a `…` when it is longer.
pub(super) fn truncated(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    match width {
        0 => String::new(),
        _ => text.chars().take(width - 1).chain(['…']).collect(),
    }
}

/// `text` cut to `width` cells, its start given up for a `…` when it is longer (a path, whose
/// end matters most).
pub(super) fn truncated_head(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len <= width {
        return text.to_string();
    }
    match width {
        0 => String::new(),
        _ => ['…']
            .into_iter()
            .chain(text.chars().skip(len - (width - 1)))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::KeyCommand;

    fn press(menu: &mut MainMenu, nav: Nav) -> ScreenAction {
        menu.handle(&Press::nav(nav))
    }

    fn key(code: KeyCode, logical: Key) -> KeyInput {
        KeyInput {
            key_code: code,
            logical_key: logical,
            state: crate::frontend::ButtonState::Pressed,
            text: None,
            repeat: false,
        }
    }

    #[test]
    fn menu_keys_are_fixed_and_esc_always_backs_out() {
        let mut b = Bindings::default();
        let nav = |b: &Bindings, input: &KeyInput| Press::from_input(input, Mods::NONE, b).nav;
        let down = key(KeyCode::ArrowDown, Key::ArrowDown);
        let s = key(KeyCode::KeyS, Key::Character("s".into()));
        let esc = key(KeyCode::Escape, Key::Escape);
        let enter = key(KeyCode::Enter, Key::Enter);
        let space = key(KeyCode::Space, Key::Space);
        let j = key(KeyCode::KeyJ, Key::Character("j".into()));
        assert_eq!(nav(&b, &down), Nav::Down);
        assert_eq!(nav(&b, &j), Nav::Down);
        assert_eq!(nav(&b, &enter), Nav::Enter);
        assert_eq!(nav(&b, &space), Nav::Mark);
        assert_eq!(nav(&b, &s), Nav::Other);
        assert_eq!(nav(&b, &esc), Nav::Back);
        // Back may take a free key, never a fixed one: Esc still backs out.
        let s_key = KeyBinding::Char("s".into());
        assert!(s_key.refused_for(KeyCommand::Back).is_none());
        b.bind_primary(KeyCommand::Back, s_key).unwrap();
        assert_eq!(nav(&b, &s), Nav::Back);
        assert_eq!(nav(&b, &esc), Nav::Back);
        let refused = KeyBinding::Code(KeyCode::Space).refused_for(KeyCommand::Back);
        assert_eq!(
            refused.as_deref(),
            Some("Space is fixed in menus and screens")
        );
        assert_eq!(nav(&b, &space), Nav::Mark);
        // The footers name the fixed keys.
        assert_eq!((HINTS.up_down(), HINTS.confirm), ("↑↓".into(), "Enter"));
    }

    #[test]
    fn the_numpad_is_the_arrows_with_num_lock_on_or_off() {
        let b = Bindings::default();
        // Num Lock on (and macOS, which has none): the digit; off: the arrow, Home, and so on.
        let on = |code, digit: &str| key(code, Key::Character(digit.into()));
        for (code, digit, off, nav) in [
            (KeyCode::Numpad8, "8", Key::ArrowUp, Nav::Up),
            (KeyCode::Numpad2, "2", Key::ArrowDown, Nav::Down),
            (KeyCode::Numpad4, "4", Key::ArrowLeft, Nav::Left),
            (KeyCode::Numpad6, "6", Key::ArrowRight, Nav::Right),
            (KeyCode::Numpad7, "7", Key::Home, Nav::Other),
            (KeyCode::Numpad5, "5", Key::Clear, Nav::Other),
        ] {
            for input in [on(code, digit), key(code, off)] {
                let press = Press::from_input(&input, Mods::NONE, &b);
                assert_eq!(press.nav, nav, "{code:?}");
                assert!(press.is_numpad());
                assert_eq!(press.binding, Some(KeyBinding::Code(code)));
            }
            // With Num Lock on it still types its digit, for a text field.
            assert_eq!(
                Press::from_input(&on(code, digit), Mods::NONE, &b).text,
                digit.chars().next()
            );
        }
        let enter = Press::from_input(&key(KeyCode::NumpadEnter, Key::Enter), Mods::NONE, &b);
        assert_eq!(enter.nav, Nav::Enter);
        assert_eq!(enter.edit, Some(Edit::Confirm));
        // The top row's digits are no navigation, and no numpad.
        let top = Press::from_input(
            &key(KeyCode::Digit8, Key::Character("8".into())),
            Mods::NONE,
            &b,
        );
        assert_eq!(top.nav, Nav::Other);
        assert!(!top.is_numpad());
    }

    #[test]
    fn legal_notice_shortens_to_fit_and_always_names_the_license() {
        let long = legal_notice(200).expect("fits");
        assert!(long.contains("see LICENSE"));
        for width in [60, 70, 90, 120] {
            if let Some(n) = legal_notice(width) {
                assert!(n.chars().count() <= width);
                assert!(n.contains("© 2026 Janne Lê Forsell") && n.contains("GPL-3.0"));
                assert!(n.contains("warranty"));
            }
        }
        assert_eq!(legal_notice(10), None);
    }

    #[test]
    fn continue_and_characters_are_offered_only_with_a_save() {
        assert_eq!(MainMenu::main(None, false).items()[0], MainItem::NewRun);
        // Only saves of another version: the list, but nothing to continue.
        assert_eq!(
            MainMenu::main(None, true).items()[..2],
            [MainItem::Characters, MainItem::NewRun]
        );
        let mut with_save = MainMenu::main(Some("Brakka".into()), true);
        assert_eq!(
            with_save.items()[..3],
            [MainItem::Continue, MainItem::Characters, MainItem::NewRun]
        );
        assert_eq!(
            press(&mut with_save, Nav::Enter),
            ScreenAction::Choose(MenuChoice::Continue)
        );
        press(&mut with_save, Nav::Down);
        assert_eq!(
            press(&mut with_save, Nav::Enter),
            ScreenAction::Open(ScreenName::Characters)
        );
    }

    #[test]
    fn the_graveyard_is_offered_once_anyone_has_died() {
        assert!(
            !MainMenu::main(None, true)
                .items()
                .contains(&MainItem::Graveyard)
        );
        let mut m = MainMenu::main(None, true).graveyard(true);
        assert_eq!(
            m.items()[..3],
            [MainItem::Characters, MainItem::Graveyard, MainItem::NewRun]
        );
        press(&mut m, Nav::Down);
        assert_eq!(
            press(&mut m, Nav::Enter),
            ScreenAction::Open(ScreenName::Graveyard)
        );
    }

    #[test]
    fn main_menu_opens_sub_screens_and_ignores_esc() {
        let mut m = MainMenu::main(None, false);
        assert_eq!(
            press(&mut m, Nav::Enter),
            ScreenAction::Open(ScreenName::NewRun)
        );
        assert_eq!(press(&mut m, Nav::Back), ScreenAction::Stay);
        press(&mut m, Nav::Down);
        assert_eq!(
            press(&mut m, Nav::Enter),
            ScreenAction::Open(ScreenName::Settings)
        );
        press(&mut m, Nav::Down);
        assert_eq!(
            press(&mut m, Nav::Enter),
            ScreenAction::Open(ScreenName::Controls)
        );
        press(&mut m, Nav::Down);
        assert_eq!(
            press(&mut m, Nav::Enter),
            ScreenAction::Open(ScreenName::Credits)
        );
    }

    #[test]
    fn pause_menu_rows_and_choices() {
        let mut m = MainMenu::pause(None);
        let rows: Vec<_> = m.items().iter().map(|i| i.label()).collect();
        assert_eq!(
            rows,
            [
                "Resume",
                "Settings",
                "Controls",
                "Save and quit to menu",
                "Quit"
            ]
        );
        assert_eq!(press(&mut m, Nav::Back), ScreenAction::Close);
        assert_eq!(press(&mut m, Nav::Enter), ScreenAction::Close);
        press(&mut m, Nav::Down);
        assert_eq!(
            press(&mut m, Nav::Enter),
            ScreenAction::Open(ScreenName::Settings)
        );
        press(&mut m, Nav::Down);
        press(&mut m, Nav::Down);
        assert_eq!(
            press(&mut m, Nav::Enter),
            ScreenAction::from(save_to_menu_dialog())
        );
        press(&mut m, Nav::Down);
        assert_eq!(
            press(&mut m, Nav::Enter),
            ScreenAction::from(quit_dialog(true))
        );
    }

    #[test]
    fn the_web_offers_no_quit() {
        let labels =
            |m: &MainMenu| -> Vec<_> { m.items_for(true).iter().map(|i| i.label()).collect() };
        assert_eq!(
            labels(&MainMenu::pause(None)),
            ["Resume", "Settings", "Controls", "Save and quit to menu"]
        );
        assert_eq!(
            labels(&MainMenu::main(None, false)),
            ["New run", "Settings", "Controls", "Credits"]
        );
    }

    #[test]
    fn quit_is_the_last_row_and_selection_wraps() {
        let mut m = MainMenu::main(None, false);
        press(&mut m, Nav::Up);
        assert_eq!(
            press(&mut m, Nav::Enter),
            ScreenAction::from(quit_dialog(false))
        );
    }

    #[test]
    fn wrap_breaks_at_word_boundaries() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert!(wrap("", 10).is_empty());
    }
}
