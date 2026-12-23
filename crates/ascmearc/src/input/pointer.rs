//! The mouse on the screens: **a click is a key's press**, read by [`super::route_keys`] as any
//! other, so no screen has rules of its own for the mouse.
//!
//! What is drawn notes in the console's [`Hot`] which cells stand for which key: the shared
//! drawing code does (`ui::menu::Panel::mark` a row, `Panel::footer` the keys a hint line
//! names, `ui::info_tabs` the tabs). [`Pointer::presses`] turns the frame's mouse into presses
//! against what the last frame drew, which is what the player saw:
//!
//! - moving onto a row walks the selection there by ↑ or ↓, a press a row;
//! - a click presses the row's key, or the one under it on a hint line or a tab;
//! - the wheel is ↑ and ↓, stopping at a list's ends, or the page keys of a list with no cursor;
//! - the right button is Esc, but in plain play, where the pause menu would come up by mistake.
//!
//! On the map, with no screen open, it moves the mode's cursor ([`hover`]), and a click is for
//! `Gameplay::click`.
//!
//! The pointer acts only when it comes to another cell or a button goes down, so lying still it
//! never fights the keys.

use super::{Held, InputMode, KeyBinding};
use crate::client::watch::Tracked;
use crate::frontend::{ButtonState, InputEvent, Key, KeyCode, KeyInput, PointerButton, WheelDelta};
use crate::render::ConsoleLayout;
use crate::settings::fixed;
use crate::settings::mods::Mods;
use crate::ui::Aim;
use ascmearc_simulation::Pos;
use glam::{IVec2, Vec2};
use std::ops::Range;

/// The press of the key a hint line or `--keys` names `name`: a named key, or the key that types
/// the character. `None` for a name of neither.
pub fn key_named(name: &str) -> Option<KeyInput> {
    let (key_code, logical_key) = match name {
        fixed::CONFIRM => (KeyCode::Enter, Key::Enter),
        "Esc" => (KeyCode::Escape, Key::Escape),
        fixed::TEXT_RANDOM => (KeyCode::Tab, Key::Tab),
        fixed::ERASE => (KeyCode::Delete, Key::Delete),
        fixed::TEXT_ERASE => (KeyCode::Backspace, Key::Backspace),
        fixed::MARK => (KeyCode::Space, Key::Space),
        "Up" | fixed::UP => (KeyCode::ArrowUp, Key::ArrowUp),
        "Down" | fixed::DOWN => (KeyCode::ArrowDown, Key::ArrowDown),
        "Left" | fixed::LEFT => (KeyCode::ArrowLeft, Key::ArrowLeft),
        "Right" | fixed::RIGHT => (KeyCode::ArrowRight, Key::ArrowRight),
        ch if ch.chars().count() == 1 => (KeyCode::Unidentified, Key::Character(ch.into())),
        _ => return None,
    };
    Some(press(key_code, logical_key))
}

/// A key going down; a character key types itself, as a keyboard's would (text fields read it).
fn press(key_code: KeyCode, logical_key: Key) -> KeyInput {
    let text = match &logical_key {
        Key::Character(ch) => Some(ch.clone()),
        _ => None,
    };
    KeyInput {
        key_code,
        logical_key,
        state: ButtonState::Pressed,
        text,
        repeat: false,
    }
}

/// The press of the key `binding` names; none of one held with others.
pub fn key_bound(binding: &KeyBinding) -> Option<KeyInput> {
    match binding {
        KeyBinding::Char(typed) => key_named(typed),
        KeyBinding::Code(key_code) => Some(press(*key_code, Key::Unidentified)),
        KeyBinding::Chord(..) => None,
    }
}

/// The keys the hint line `text` names, each with the characters that stand for it. Hints are
/// two spaces or more apart. An arrow or a page key (`↑↓`, `> <`), and a character beside another
/// (`+/-`), stands for itself; any other
/// key (`Enter choose`, `C or Esc close`, `D drop`) has its whole hint, the first named key
/// before a letter, since a letter may be one of a list's (`a or Enter`).
fn hints(text: &str) -> Vec<(Range<i32>, KeyInput)> {
    const NAMED: [&str; 6] = [
        fixed::CONFIRM,
        "Esc",
        fixed::TEXT_RANDOM,
        fixed::ERASE,
        fixed::TEXT_ERASE,
        fixed::MARK,
    ];
    const ITSELF: [&str; 6] = [
        fixed::UP,
        fixed::DOWN,
        fixed::LEFT,
        fixed::RIGHT,
        fixed::NEXT_LIST_PAGE,
        fixed::PREV_LIST_PAGE,
    ];
    let len = |s: &str| s.chars().count() as i32;
    let mut found = Vec::new();
    let mut at = 0;
    for hint in text.split("  ") {
        let mut word_at = at;
        for word in hint.split(' ') {
            // `↑↓` and `↑/↓`, but not the arrows of `Shift+↑↓`.
            let parts: Vec<String> = word.chars().map(String::from).collect();
            let pair = matches!(&parts[..], [_, by, _] if by == "/");
            if pair || (parts.iter()).all(|c| c == "/" || ITSELF.contains(&c.as_str())) {
                let keys = parts.iter().zip(word_at..);
                let keys = keys.filter(|(c, _)| *c != "/");
                found.extend(keys.filter_map(|(c, x)| Some((x..x + 1, key_named(c)?))));
            }
            word_at += len(word) + 1;
        }
        let mut words = hint.split([' ', '/']).filter(|word| !word.is_empty());
        let first = hint.trim_start().split(' ').next();
        let letter = first.filter(|word| len(word) == 1);
        let key = (words.find(|word| NAMED.contains(word))).or(letter);
        if let Some(key) = key.filter(|key| !ITSELF.contains(key)).and_then(key_named) {
            let blank = len(hint) - len(hint.trim_start());
            found.push((at + blank..at + len(hint), key));
        }
        at += len(hint) + 2;
    }
    found
}

/// A row that can be selected or chosen, as drawn.
#[derive(Clone, Debug)]
pub struct HotRow {
    pub x: Range<i32>,
    pub y: Range<i32>,
    /// The key that chooses it, once selected; none on a page whose rows are only looked at.
    key: Option<KeyInput>,
    pub selected: bool,
}

/// Of the rows drawn, those of a list beside the one with the cursor.
#[derive(Debug)]
struct Beside {
    rows: Range<usize>,
    /// The key that goes over to it.
    key: KeyInput,
    /// Which of them the cursor comes to there.
    at: usize,
}

/// What of the console answers to the mouse, noted as it is drawn and gone when it is cleared.
#[derive(Debug, Default)]
pub struct Hot {
    /// The rows of the list drawn, in the order ↑ and ↓ go through them, and those of one
    /// beside it, before or after.
    pub rows: Vec<HotRow>,
    beside: Option<Beside>,
    /// The cells `x` of row `y` that stand for a key.
    pub keys: Vec<(i32, Range<i32>, KeyInput)>,
    /// The list goes on above, and below, what is drawn.
    pub hidden: [bool; 2],
    /// The list has pages and no cursor: the wheel turns them.
    pub pages: bool,
    /// The next key is awaited as itself (Controls): only the right button presses one.
    pub deaf: bool,
}

impl Hot {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Notes the row at `y`, chosen by the key named `key`.
    pub fn row(&mut self, x: Range<i32>, y: i32, key: Option<&str>, selected: bool) {
        self.rows.push(HotRow {
            x,
            y: y..y + 1,
            key: key.and_then(key_named),
            selected,
        });
    }

    /// The row noted last is `h` lines tall.
    pub fn tall(&mut self, h: i32) {
        if let Some(row) = self.rows.last_mut() {
            row.y.end = row.y.start + h;
        }
    }

    /// The row noted last cannot be selected now.
    pub fn not_a_row(&mut self) {
        self.rows.pop();
    }

    /// The rows noted from `from` on are a list without the cursor beside the one with it: the key
    /// named `key` goes over to it, onto its row `at`.
    pub fn beside(&mut self, from: usize, key: &str, at: usize) {
        let rows = from..self.rows.len();
        self.beside = key_named(key).map(|key| Beside { rows, key, at });
        self.pages = false;
    }

    /// Notes that the cells `x` of row `y` stand for the key named `key`.
    pub fn key(&mut self, x: Range<i32>, y: i32, key: &str) {
        self.keys.extend(key_named(key).map(|key| (y, x, key)));
    }

    /// Notes the keys the hint line `text`, drawn at `(x, y)`, names.
    pub fn hints(&mut self, x: i32, y: i32, text: &str) {
        let keys = hints(text).into_iter();
        self.keys
            .extend(keys.map(|(cells, key)| (y, x + cells.start..x + cells.end, key)));
    }

    fn row_at(&self, at: IVec2) -> Option<usize> {
        (self.rows.iter()).position(|row| row.x.contains(&at.x) && row.y.contains(&at.y))
    }

    fn key_at(&self, at: IVec2) -> Option<&KeyInput> {
        (self.keys.iter())
            .find(|(y, x, _)| *y == at.y && x.contains(&at.x))
            .map(|(.., key)| key)
    }

    /// The presses that take the selection to row `to`; none where nothing is selected.
    fn steps(&self, to: usize) -> Vec<KeyInput> {
        let beside = self.beside.as_ref().filter(|list| list.rows.contains(&to));
        let from = match beside {
            Some(list) => Some(list.rows.start + list.at),
            None => self.rows.iter().position(|row| row.selected),
        };
        let Some(from) = from else {
            return Vec::new();
        };
        let name = if to > from { fixed::DOWN } else { fixed::UP };
        let steps = key_named(name).into_iter().cycle().take(to.abs_diff(from));
        (beside.map(|list| list.key.clone()).into_iter())
            .chain(steps)
            .collect()
    }

    /// The presses of `lines` turns of the wheel, up when positive.
    fn turned(&self, lines: i32) -> Vec<KeyInput> {
        let (up, mut n) = (lines > 0, lines.unsigned_abs() as usize);
        if self.pages {
            // Whatever the wheel's step, one page a frame.
            let name = match up {
                true => fixed::PREV_LIST_PAGE,
                false => fixed::NEXT_LIST_PAGE,
            };
            return key_named(name).into_iter().collect();
        }
        if let Some(from) = self.rows.iter().position(|row| row.selected) {
            // ↑ and ↓ wrap at a list's ends; the wheel stops there.
            let mut own = 0..self.rows.len();
            match &self.beside {
                Some(list) if list.rows.start > from => own.end = list.rows.start,
                Some(list) => own.start = list.rows.end,
                None => {}
            }
            let left = if up {
                from - own.start
            } else {
                own.end - 1 - from
            };
            n = n.min(left + usize::from(self.hidden[usize::from(!up)]));
        }
        let name = if up { fixed::UP } else { fixed::DOWN };
        key_named(name).into_iter().cycle().take(n).collect()
    }
}

/// The mouse as the host last told it, and what it did this frame.
#[derive(Debug, Default)]
pub struct Pointer {
    /// Where it is, in framebuffer pixels: nowhere until it has moved.
    at: Option<Vec2>,
    /// The cell it was last seen to come to.
    cell: Option<IVec2>,
    moved: bool,
    /// The first button that went down this frame, and where.
    pressed: Option<(PointerButton, Vec2)>,
    /// Lines the wheel turned that have made no press yet, up positive.
    wheel: f32,
}

impl Pointer {
    /// Takes an event of the frame, in order. `cell` is a cell's height in pixels.
    pub fn read(&mut self, event: &InputEvent, cell: u32) {
        match *event {
            InputEvent::PointerMoved(at) => {
                self.at = Some(at.into());
                self.moved = true;
            }
            InputEvent::PointerLeft => {
                self.at = None;
                self.moved = true;
            }
            InputEvent::PointerPressed(button) => {
                self.pressed = self.pressed.or(self.at.map(|at| (button, at)));
            }
            InputEvent::Wheel(WheelDelta::Lines(lines)) => self.wheel += lines,
            InputEvent::Wheel(WheelDelta::Pixels(px)) => self.wheel += px / cell.max(1) as f32,
            _ => {}
        }
    }

    /// The presses the frame's mouse comes to on what is drawn (`hot`), laid out by `layout`. In
    /// a `mode` of play, with no screen open, there is no list to move in: only a click on a
    /// key, and Esc; `on_map` is told the pixel the pointer came to (none: it left), and
    /// whether it was clicked there. A modifier held would make other keys of them: the mouse
    /// does nothing then.
    pub fn presses(
        &mut self,
        layout: &ConsoleLayout,
        hot: &Hot,
        held: &Held,
        mode: Option<InputMode>,
        on_map: impl FnOnce(Option<Vec2>, bool),
    ) -> Vec<KeyInput> {
        let moved = std::mem::take(&mut self.moved);
        let pressed = self.pressed.take();
        let lines = self.wheel.trunc();
        self.wheel -= lines;
        let at = pressed.map(|(_, at)| at).or(self.at);
        let Some(at) = at else {
            if moved {
                on_map(None, false);
            }
            return Vec::new();
        };
        let cell = layout.cell_at(at);
        let was = self.cell.replace(cell);
        let moved = moved && was.is_some_and(|was| was != cell);
        if Mods::held(held) != Mods::NONE {
            return Vec::new();
        }
        if matches!(pressed, Some((PointerButton::Secondary, _))) {
            let plain = matches!(mode, Some(InputMode::Normal | InputMode::Point(_)));
            return key_named("Esc").into_iter().filter(|_| !plain).collect();
        }
        if hot.deaf {
            return Vec::new();
        }
        if pressed.is_some()
            && let Some(key) = hot.key_at(cell)
        {
            return vec![key.clone()];
        }
        if mode.is_some() {
            if moved || pressed.is_some() {
                on_map(Some(at), pressed.is_some());
            }
            return Vec::new();
        }
        // A wheel turned by a hand that also stirs the pointer still turns.
        let hovers = moved && lines == 0.0;
        if let Some(row) = (hot.row_at(cell)).filter(|_| hovers || pressed.is_some()) {
            let key = hot.rows[row].key.clone().filter(|_| pressed.is_some());
            return hot.steps(row).into_iter().chain(key).collect();
        }
        match lines as i32 {
            0 => Vec::new(),
            lines => hot.turned(lines),
        }
    }
}

/// The pointer came to the level position `at`, or off the map: an aim and the look cursor
/// follow it, and in plain play it points ([`InputMode::Point`]).
pub fn hover(mode: &mut Tracked<InputMode>, at: Option<Pos>) {
    let next = match (**mode, at) {
        (InputMode::Aim(aim), Some(at)) => InputMode::Aim(Aim { at, ..aim }),
        (InputMode::Look(_), Some(at)) => InputMode::Look(at),
        (InputMode::Normal | InputMode::Point(_), Some(at)) => InputMode::Point(at),
        (InputMode::Point(_), None) => InputMode::Normal,
        (mode, _) => mode,
    };
    if **mode != next {
        **mode = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys hint lines name, with the words a click on each may land on.
    #[test]
    fn a_hint_line_names_its_keys() {
        for (line, keys) in [
            (
                "↑↓ choose   Enter next   Esc back",
                "↑:↑ ↓:↓ Enter:Enter_next Escape:Esc_back",
            ),
            // The named key, not the letter before it: that is a row's, or the screen's own.
            (
                "a or Enter use   > < page   C or Esc close",
                "Enter:a_or_Enter_use >:> <:< Escape:C_or_Esc_close",
            ),
            (
                "a-c mark   , all   D drop   - none",
                ",:,_all D:D_drop -:-_none",
            ),
            ("↑/↓ choose  Enter select", "↑:↑ ↓:↓ Enter:Enter_select"),
            ("+/- how many   Esc leave", "+:+ -:- Escape:Esc_leave"),
            // Held with Shift, or no key at all: nothing to click.
            (
                "Enter/Space on/off   Shift+↑↓ order   1–5 page   Level 3 next",
                "Enter:Enter/Space_on/off",
            ),
        ] {
            let chars: Vec<char> = line.chars().collect();
            let mut found = hints(line);
            found.sort_by_key(|(cells, _)| cells.start);
            let shown: Vec<String> = (found.into_iter())
                .map(|(cells, key)| {
                    let words: String = chars[cells.start as usize..cells.end as usize]
                        .iter()
                        .collect();
                    let key = match key.logical_key {
                        Key::Character(ch) => ch,
                        Key::ArrowUp => "↑".into(),
                        Key::ArrowDown => "↓".into(),
                        key => format!("{key:?}"),
                    };
                    format!("{key}:{}", words.replace(' ', "_"))
                })
                .collect();
            assert_eq!(shown.join(" "), keys);
        }
    }
}
