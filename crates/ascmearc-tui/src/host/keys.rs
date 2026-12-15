//! The terminal's keys as the seam's (docs/design/tui-client.md §5, "Keys"). A terminal sends
//! a key with its modifiers and, but for the kitty protocol, no release; the client reads the
//! physical keys held at the end of a frame for its modifiers. So each frame takes one key:
//! the last frame's key and modifiers are let go, then this one's modifiers go down, then the
//! key.

use ascmearc_engine::frontend::{ButtonState, Key, KeyCode as Code, KeyInput};
use crossterm::event::{KeyCode as Term, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use std::collections::VecDeque;

/// The keys waiting for a frame, and the ones the last frame pressed.
#[derive(Debug, Default)]
pub struct Keys {
    waiting: VecDeque<Vec<KeyInput>>,
    held: Vec<KeyInput>,
}

impl Keys {
    /// A key from the terminal, for a frame to come.
    pub fn push(&mut self, event: &KeyEvent) {
        if let Some(presses) = presses(event) {
            self.waiting.push_back(presses);
        }
    }

    /// Whether a frame has keys to send.
    pub fn pending(&self) -> bool {
        !self.waiting.is_empty() || !self.held.is_empty()
    }

    /// The keys of the next frame: the last frame's let go, then the next key with its
    /// modifiers.
    pub fn frame(&mut self) -> Vec<KeyInput> {
        let mut keys: Vec<KeyInput> = (self.held.drain(..).rev())
            .map(|key| KeyInput {
                state: ButtonState::Released,
                text: None,
                repeat: false,
                ..key
            })
            .collect();
        if let Some(presses) = self.waiting.pop_front() {
            self.held.clone_from(&presses);
            keys.extend(presses);
        }
        keys
    }
}

/// A terminal key as the presses it stands for, its modifiers' first; `None` for a release
/// (the host makes its own) and for a key the client has no name for.
fn presses(event: &KeyEvent) -> Option<Vec<KeyInput>> {
    if event.kind == KeyEventKind::Release {
        return None;
    }
    let mods = event.modifiers;
    let shift = mods.contains(KeyModifiers::SHIFT) || event.code == Term::BackTab;
    let mut keys: Vec<KeyInput> = [
        (shift, Code::ShiftLeft, Key::Shift),
        (
            mods.contains(KeyModifiers::CONTROL),
            Code::ControlLeft,
            Key::Control,
        ),
        (mods.contains(KeyModifiers::ALT), Code::AltLeft, Key::Alt),
    ]
    .into_iter()
    .filter(|(held, ..)| *held)
    .map(|(_, key_code, logical_key)| press(key_code, logical_key, None))
    .collect();
    let plain = !mods.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
    let pad = event.state.contains(KeyEventState::KEYPAD);
    let mut key = match event.code {
        Term::Char(' ') => press(Code::Space, Key::Space, Some(" ")),
        Term::Char(c) => {
            let text = c.to_string();
            let code = if pad { keypad(c) } else { us_layout(c) };
            press(code, Key::Character(text.clone()), plain.then_some(&*text))
        }
        Term::Enter if pad => press(Code::NumpadEnter, Key::Enter, None),
        Term::Enter => press(Code::Enter, Key::Enter, None),
        Term::Esc => press(Code::Escape, Key::Escape, None),
        Term::Tab | Term::BackTab => press(Code::Tab, Key::Tab, None),
        Term::Backspace => press(Code::Backspace, Key::Backspace, None),
        // The numpad with Num Lock off, where the kitty protocol tells it apart, is the numpad's
        // key with the named key's meaning, as a window has it.
        Term::Delete => nav(pad, Code::NumpadDecimal, Code::Delete, Key::Delete),
        Term::Insert => nav(pad, Code::Numpad0, Code::Insert, Key::Insert),
        Term::Home => nav(pad, Code::Numpad7, Code::Home, Key::Home),
        Term::End => nav(pad, Code::Numpad1, Code::End, Key::End),
        Term::PageUp => nav(pad, Code::Numpad9, Code::PageUp, Key::PageUp),
        Term::PageDown => nav(pad, Code::Numpad3, Code::PageDown, Key::PageDown),
        Term::Up => nav(pad, Code::Numpad8, Code::ArrowUp, Key::ArrowUp),
        Term::Down => nav(pad, Code::Numpad2, Code::ArrowDown, Key::ArrowDown),
        Term::Left => nav(pad, Code::Numpad4, Code::ArrowLeft, Key::ArrowLeft),
        Term::Right => nav(pad, Code::Numpad6, Code::ArrowRight, Key::ArrowRight),
        Term::KeypadBegin => press(Code::Numpad5, Key::Clear, None),
        Term::F(n) => press(function(n)?, Key::Unidentified, None),
        _ => return None,
    };
    key.repeat = event.kind == KeyEventKind::Repeat;
    keys.push(key);
    Some(keys)
}

/// A named key, or with `pad` the numpad's key that stands for it.
fn nav(pad: bool, numpad: Code, key_code: Code, logical_key: Key) -> KeyInput {
    press(if pad { numpad } else { key_code }, logical_key, None)
}

fn press(key_code: Code, logical_key: Key, text: Option<&str>) -> KeyInput {
    KeyInput {
        key_code,
        logical_key,
        state: ButtonState::Pressed,
        text: text.map(str::to_owned),
        repeat: false,
    }
}

/// The key that types `c` on a US layout, shifted or not; `Unidentified` for another character.
fn us_layout(c: char) -> Code {
    const KEYS: [Code; 21] = [
        Code::Backquote,
        Code::Digit1,
        Code::Digit2,
        Code::Digit3,
        Code::Digit4,
        Code::Digit5,
        Code::Digit6,
        Code::Digit7,
        Code::Digit8,
        Code::Digit9,
        Code::Digit0,
        Code::Minus,
        Code::Equal,
        Code::BracketLeft,
        Code::BracketRight,
        Code::Backslash,
        Code::Semicolon,
        Code::Quote,
        Code::Comma,
        Code::Period,
        Code::Slash,
    ];
    const LETTERS: [Code; 26] = [
        Code::KeyA,
        Code::KeyB,
        Code::KeyC,
        Code::KeyD,
        Code::KeyE,
        Code::KeyF,
        Code::KeyG,
        Code::KeyH,
        Code::KeyI,
        Code::KeyJ,
        Code::KeyK,
        Code::KeyL,
        Code::KeyM,
        Code::KeyN,
        Code::KeyO,
        Code::KeyP,
        Code::KeyQ,
        Code::KeyR,
        Code::KeyS,
        Code::KeyT,
        Code::KeyU,
        Code::KeyV,
        Code::KeyW,
        Code::KeyX,
        Code::KeyY,
        Code::KeyZ,
    ];
    if c.is_ascii_alphabetic() {
        return LETTERS[usize::from(c.to_ascii_lowercase() as u8 - b'a')];
    }
    ["`1234567890-=[]\\;',./", "~!@#$%^&*()_+{}|:\"<>?"]
        .iter()
        .find_map(|row| row.chars().position(|key| key == c))
        .map_or(Code::Unidentified, |at| KEYS[at])
}

/// The numpad's key that types `c` (the kitty protocol tells the numpad apart).
fn keypad(c: char) -> Code {
    const DIGITS: [Code; 10] = [
        Code::Numpad0,
        Code::Numpad1,
        Code::Numpad2,
        Code::Numpad3,
        Code::Numpad4,
        Code::Numpad5,
        Code::Numpad6,
        Code::Numpad7,
        Code::Numpad8,
        Code::Numpad9,
    ];
    match c {
        '0'..='9' => DIGITS[usize::from(c as u8 - b'0')],
        '.' | ',' => Code::NumpadDecimal,
        '+' => Code::NumpadAdd,
        '-' => Code::NumpadSubtract,
        '*' => Code::NumpadMultiply,
        '/' => Code::NumpadDivide,
        _ => us_layout(c),
    }
}

fn function(n: u8) -> Option<Code> {
    const KEYS: [Code; 12] = [
        Code::F1,
        Code::F2,
        Code::F3,
        Code::F4,
        Code::F5,
        Code::F6,
        Code::F7,
        Code::F8,
        Code::F9,
        Code::F10,
        Code::F11,
        Code::F12,
    ];
    KEYS.get(usize::from(n).checked_sub(1)?).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(code: Term, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    /// The (key, state, text) of each key a frame sends.
    fn frame(keys: &mut Keys) -> Vec<(Code, ButtonState, Option<String>)> {
        (keys.frame().into_iter())
            .map(|key| (key.key_code, key.state, key.text))
            .collect()
    }

    use ButtonState::{Pressed, Released};

    #[test]
    fn a_character_is_its_us_key_and_types_itself() {
        let mut keys = Keys::default();
        keys.push(&event(Term::Char('k'), KeyModifiers::NONE));
        keys.push(&event(Term::Char('>'), KeyModifiers::SHIFT));
        assert_eq!(frame(&mut keys), [(Code::KeyK, Pressed, Some("k".into()))]);
        assert_eq!(
            frame(&mut keys),
            [
                (Code::KeyK, Released, None),
                (Code::ShiftLeft, Pressed, None),
                (Code::Period, Pressed, Some(">".into())),
            ]
        );
        assert_eq!(
            frame(&mut keys),
            [
                (Code::Period, Released, None),
                (Code::ShiftLeft, Released, None)
            ]
        );
        assert!(!keys.pending());
    }

    #[test]
    fn a_modifier_is_held_with_its_key_for_one_frame() {
        let mut keys = Keys::default();
        keys.push(&event(Term::Up, KeyModifiers::ALT));
        assert_eq!(
            frame(&mut keys),
            [
                (Code::AltLeft, Pressed, None),
                (Code::ArrowUp, Pressed, None)
            ]
        );
        assert!(keys.pending());
        assert_eq!(
            frame(&mut keys),
            [
                (Code::ArrowUp, Released, None),
                (Code::AltLeft, Released, None)
            ]
        );
    }

    #[test]
    fn the_numpad_is_told_apart_where_the_terminal_does() {
        let mut keys = Keys::default();
        let mut numpad = event(Term::Char('7'), KeyModifiers::NONE);
        numpad.state = KeyEventState::KEYPAD;
        keys.push(&numpad);
        keys.push(&event(Term::Char('7'), KeyModifiers::NONE));
        assert_eq!(frame(&mut keys)[0].0, Code::Numpad7);
        assert_eq!(frame(&mut keys)[1].0, Code::Digit7);
    }

    /// The kitty protocol's numpad (Ghostty sends it only when every key is reported as an
    /// escape code): `ESC [ 57407 ; 129 u` is KP_8 with Num Lock on, `ESC [ 57419 u` KP_Up and
    /// `ESC [ 57427 u` KP_Begin with it off; crossterm reads them as these events.
    #[test]
    fn the_kitty_numpad_is_the_numpad_with_num_lock_on_or_off() {
        let mut keys = Keys::default();
        for (code, state) in [
            (
                Term::Char('8'),
                KeyEventState::KEYPAD | KeyEventState::NUM_LOCK,
            ),
            (Term::Up, KeyEventState::KEYPAD),
            (Term::Home, KeyEventState::KEYPAD),
            (Term::KeypadBegin, KeyEventState::KEYPAD),
            (Term::Home, KeyEventState::NONE),
        ] {
            let mut key = event(code, KeyModifiers::NONE);
            key.state = state;
            keys.push(&key);
        }
        let pressed: Vec<Code> = (0..5).map(|_| frame(&mut keys).last().unwrap().0).collect();
        assert_eq!(
            pressed,
            [
                Code::Numpad8,
                Code::Numpad8,
                Code::Numpad7,
                Code::Numpad5,
                Code::Home
            ]
        );
    }

    #[test]
    fn back_tab_is_shift_and_tab_and_a_release_is_dropped() {
        let mut keys = Keys::default();
        keys.push(&event(Term::BackTab, KeyModifiers::SHIFT));
        let mut release = event(Term::Char('a'), KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        keys.push(&release);
        assert_eq!(
            frame(&mut keys),
            [(Code::ShiftLeft, Pressed, None), (Code::Tab, Pressed, None)]
        );
        assert_eq!(frame(&mut keys).len(), 2);
        assert!(!keys.pending());
    }
}
