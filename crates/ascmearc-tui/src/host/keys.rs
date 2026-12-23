//! The terminal's keys as the seam's. A terminal sends
//! a key with its modifiers and, but for the kitty protocol, no release; the client reads the
//! physical keys held at the end of a frame for its modifiers. So each frame takes one key:
//! the last frame's key and modifiers are let go, then this one's modifiers go down, then the
//! key.

use ascmearc_engine::{ButtonState, Key, KeyCode as Code, KeyInput};
use crossterm::event::{KeyCode as Term, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use std::collections::VecDeque;

/// The keys waiting for a frame, and the ones the last frame pressed.
#[derive(Debug, Default)]
pub struct Keys {
    waiting: VecDeque<Vec<KeyInput>>,
    held: Vec<KeyInput>,
}

impl Keys {
    /// A key from the terminal ([`presses`]), for a frame to come.
    pub fn push(&mut self, presses: Vec<KeyInput>) {
        self.waiting.push_back(presses);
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
pub fn presses(event: &KeyEvent) -> Option<Vec<KeyInput>> {
    if event.kind == KeyEventKind::Release {
        return None;
    }
    let mods = match cfg!(windows) {
        true => without_altgr(event),
        false => event.modifiers,
    };
    let shift = mods.contains(KeyModifiers::SHIFT) || event.code == Term::BackTab;
    let mut keys: Vec<KeyInput> = [
        (shift, Code::ShiftLeft, Key::Shift),
        (
            mods.contains(KeyModifiers::CONTROL),
            Code::ControlLeft,
            Key::Control,
        ),
        (mods.contains(KeyModifiers::ALT), Code::AltLeft, Key::Alt),
        (
            mods.contains(KeyModifiers::SUPER),
            Code::SuperLeft,
            Key::Super,
        ),
    ]
    .into_iter()
    .filter(|(held, ..)| *held)
    .map(|(_, key_code, logical_key)| press(key_code, logical_key, None))
    .collect();
    let plain = !mods.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER);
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

/// A key's modifiers on Windows, which says AltGr as Control and Alt: a character that is no
/// letter or digit is the one AltGr typed. Elsewhere Ctrl+Alt+/ is what it says.
fn without_altgr(event: &KeyEvent) -> KeyModifiers {
    let altgr = KeyModifiers::CONTROL | KeyModifiers::ALT;
    match event.code {
        Term::Char(c) if event.modifiers.contains(altgr) && !c.is_ascii_alphanumeric() => {
            event.modifiers - altgr
        }
        _ => event.modifiers,
    }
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

/// The key at the start of `bytes` in the kitty protocol, read by the host itself: every key an
/// escape code, with the alternate keys and the associated text, which crossterm 0.29 does not
/// read. A key whose text differs from it is the character typed, with no Alt (Option+2 for `@`
/// on a Finnish Mac); otherwise it is the key with its modifiers (Alt+h). Returns the key's
/// [`presses`] (`None` for bytes that are no key) and how many bytes it took; `None` while it is
/// not whole.
pub fn kitty(bytes: &[u8]) -> Option<(Option<Vec<KeyInput>>, usize)> {
    // With every key an escape code a lone escape is the start of a key cut off by a read.
    if bytes == b"\x1b" {
        return None;
    }
    let Some(rest) = bytes.strip_prefix(b"\x1b[") else {
        // Text sent as text (a paste, an input method).
        let valid = match std::str::from_utf8(bytes) {
            Ok(text) => text,
            Err(err) if err.valid_up_to() > 0 => {
                std::str::from_utf8(&bytes[..err.valid_up_to()]).ok()?
            }
            Err(err) => return err.error_len().map(|len| (None, len)),
        };
        let c = valid.chars().next()?;
        let key = (!c.is_control()).then(|| KeyEvent::new(Term::Char(c), KeyModifiers::NONE));
        return Some((key.as_ref().and_then(presses), c.len_utf8()));
    };
    let end = rest.iter().position(|byte| (0x40..=0x7e).contains(byte))?;
    let (params, last) = (&rest[..end], rest[end]);
    let taken = end + 3;
    // A reply to a question (`CSI ? ...`) is no key.
    if !params
        .iter()
        .all(|&byte| byte.is_ascii_digit() || byte == b';' || byte == b':')
    {
        return Some((None, taken));
    }
    let fields: Vec<Vec<u32>> = (params.split(|&byte| byte == b';'))
        .map(|field| {
            (field.split(|&byte| byte == b':'))
                .map(|n| {
                    std::str::from_utf8(n)
                        .ok()
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(0)
                })
                .collect()
        })
        .collect();
    let field = |at: usize, part: usize| fields.get(at).and_then(|f| f.get(part)).copied();
    let (number, mask) = (
        field(0, 0).unwrap_or(0),
        field(1, 0).unwrap_or(1).saturating_sub(1),
    );
    let mut mods = KeyModifiers::NONE;
    for (bit, modifier) in [
        (1, KeyModifiers::SHIFT),
        (2, KeyModifiers::ALT),
        (4, KeyModifiers::CONTROL),
        (8, KeyModifiers::SUPER),
    ] {
        mods.set(modifier, mask & bit != 0);
    }
    let kind = match field(1, 1) {
        Some(2) => KeyEventKind::Repeat,
        Some(3) => KeyEventKind::Release,
        _ => KeyEventKind::Press,
    };
    const PAD: &str = "0123456789./*-+\r=,";
    const PAD_NAMED: [Term; 10] = [
        Term::Left,
        Term::Right,
        Term::Up,
        Term::Down,
        Term::PageUp,
        Term::PageDown,
        Term::Home,
        Term::End,
        Term::Insert,
        Term::Delete,
    ];
    let pad = (57399..=57427).contains(&number);
    let code = match (last, number) {
        (b'u', 57414) => Term::Enter,
        (b'u', 57399..=57416) => Term::Char(PAD.as_bytes()[(number - 57399) as usize].into()),
        (b'u', 57417..=57426) => PAD_NAMED[(number - 57417) as usize],
        (b'u' | b'~', 57427) | (b'E', _) => Term::KeypadBegin,
        (b'u', 27) => Term::Esc,
        (b'u', 13) => Term::Enter,
        (b'u', 9) => Term::Tab,
        (b'u', 127) => Term::Backspace,
        (b'u', _) => {
            let text: Vec<char> = (fields.get(2).into_iter().flatten())
                .filter_map(|&c| char::from_u32(c))
                .collect();
            let base = char::from_u32(number).filter(|_| number < 57344);
            let shifted = field(0, 1).filter(|&c| c != 0 && mods.contains(KeyModifiers::SHIFT));
            match text[..] {
                [typed] if Some(typed) != shifted.and_then(char::from_u32).or(base) => {
                    mods.remove(KeyModifiers::ALT);
                    Term::Char(typed)
                }
                // The protocol's own keys past these (a modifier alone, media keys) are no key.
                _ => match shifted.and_then(char::from_u32).or(base) {
                    Some(c) => Term::Char(c),
                    None => return Some((None, taken)),
                },
            }
        }
        (b'~', 2) => Term::Insert,
        (b'~', 3) => Term::Delete,
        (b'~', 5) => Term::PageUp,
        (b'~', 6) => Term::PageDown,
        (b'~', 7) | (b'H', _) => Term::Home,
        (b'~', 8) | (b'F', _) => Term::End,
        (b'~', 11..=15) => Term::F(number as u8 - 10),
        (b'~', 17..=21) => Term::F(number as u8 - 11),
        (b'~', 23..=24) => Term::F(number as u8 - 12),
        (b'A', _) => Term::Up,
        (b'B', _) => Term::Down,
        (b'C', _) => Term::Right,
        (b'D', _) => Term::Left,
        (b'P', _) => Term::F(1),
        (b'Q', _) => Term::F(2),
        (b'S', _) => Term::F(4),
        _ => return Some((None, taken)),
    };
    let state = if pad {
        KeyEventState::KEYPAD
    } else {
        KeyEventState::NONE
    };
    let mut presses = presses(&KeyEvent::new_with_kind_and_state(code, mods, kind, state));
    // On another layout than the US one, the key in its place on that one: its physical key.
    let base_key = field(0, 2).and_then(char::from_u32).map(us_layout);
    if let (Term::Char(_), Some(base)) = (code, base_key)
        && base != Code::Unidentified
        && let Some(key) = presses.as_mut().and_then(|keys| keys.last_mut())
    {
        key.key_code = base;
    }
    Some((presses, taken))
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
        keys.push(presses(&event(Term::Char('k'), KeyModifiers::NONE)).unwrap());
        keys.push(presses(&event(Term::Char('>'), KeyModifiers::SHIFT)).unwrap());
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
        keys.push(presses(&event(Term::Up, KeyModifiers::ALT)).unwrap());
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
        keys.push(presses(&numpad).unwrap());
        keys.push(presses(&event(Term::Char('7'), KeyModifiers::NONE)).unwrap());
        assert_eq!(frame(&mut keys)[0].0, Code::Numpad7);
        assert_eq!(frame(&mut keys)[1].0, Code::Digit7);
    }

    /// AltGr+2 on a Finnish keyboard on Windows is `@`, with nothing held; Ctrl+Alt+h is a key
    /// held with both.
    #[test]
    fn altgr_is_the_character_it_types() {
        let both = KeyModifiers::CONTROL | KeyModifiers::ALT;
        let held = |c, mods| without_altgr(&event(Term::Char(c), mods));
        assert_eq!(held('@', both), KeyModifiers::NONE);
        assert_eq!(held('h', both), both);
        assert_eq!(held('/', KeyModifiers::CONTROL), KeyModifiers::CONTROL);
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
            keys.push(presses(&key).unwrap());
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
        keys.push(presses(&event(Term::BackTab, KeyModifiers::SHIFT)).unwrap());
        let mut release = event(Term::Char('a'), KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        assert_eq!(presses(&release), None);
        assert_eq!(
            frame(&mut keys),
            [(Code::ShiftLeft, Pressed, None), (Code::Tab, Pressed, None)]
        );
        assert_eq!(frame(&mut keys).len(), 2);
        assert!(!keys.pending());
    }
    /// The seam's keys a frame sends for the kitty protocol's bytes, every key read.
    fn kitty_frames(mut bytes: &[u8]) -> Vec<Vec<(Code, ButtonState, Option<String>)>> {
        let mut keys = Keys::default();
        while let Some((key, taken)) = kitty(bytes) {
            keys.push(key.expect("a key"));
            bytes = &bytes[taken..];
        }
        assert!(bytes.is_empty(), "{bytes:?} left");
        (0..2)
            .map(|_| frame(&mut keys))
            .filter(|keys| !keys.is_empty())
            .collect()
    }

    /// Option+2 on a Finnish Mac in Ghostty: the key `2` with Alt, and `@` as its associated
    /// text. It is the character it types, `@`, with no Alt.
    #[test]
    fn a_kitty_key_whose_text_differs_from_it_is_its_text() {
        let pressed = kitty_frames(b"\x1b[50;3;64u");
        assert_eq!(pressed[0], [(Code::Digit2, Pressed, Some("@".into()))]);
    }

    /// Alt+h (run) carries no text, or its own: the key with its modifier.
    #[test]
    fn a_kitty_key_with_no_other_text_is_the_key_with_its_modifiers() {
        for bytes in [&b"\x1b[104;3u"[..], b"\x1b[104;3;104u"] {
            assert_eq!(
                kitty_frames(bytes)[0],
                [(Code::AltLeft, Pressed, None), (Code::KeyH, Pressed, None)]
            );
        }
    }

    /// Super is held with its key, which then types nothing.
    #[test]
    fn a_kitty_key_with_super_holds_super() {
        assert_eq!(
            kitty_frames(b"\x1b[113;9u")[0],
            [
                (Code::SuperLeft, Pressed, None),
                (Code::KeyQ, Pressed, None)
            ]
        );
    }

    /// The Cyrillic `ф` is on the US layout's `a`: that physical key, held with Alt or typing
    /// itself.
    #[test]
    fn a_kitty_key_of_another_layout_is_its_physical_key() {
        assert_eq!(
            kitty_frames(b"\x1b[1092::97;3u")[0],
            [(Code::AltLeft, Pressed, None), (Code::KeyA, Pressed, None)]
        );
        assert_eq!(
            kitty_frames(b"\x1b[1092::97;;1092u")[0],
            [(Code::KeyA, Pressed, Some("ф".into()))]
        );
    }

    /// KP_8 with Num Lock on, with its text, and KP_Up and KP_Begin with it off, in a kitty
    /// protocol read of our own: the numpad's keys, never the text.
    #[test]
    fn the_numpad_read_from_the_kitty_protocol_is_the_numpad() {
        for (bytes, code) in [
            (&b"\x1b[57407;129;56u"[..], Code::Numpad8),
            (b"\x1b[57419u", Code::Numpad8),
            (b"\x1b[57427u", Code::Numpad5),
            (b"\x1b[57427~", Code::Numpad5),
            // The numpad's comma, on a layout whose US key is the numpad's point.
            (b"\x1b[57416::57409;;44u", Code::NumpadDecimal),
        ] {
            assert_eq!(kitty_frames(bytes)[0].last().unwrap().0, code);
        }
    }

    /// The other keys of the protocol with every key an escape code: a shifted letter by its
    /// alternate key, Enter, an arrow, and PageDown.
    #[test]
    fn the_kitty_protocols_other_keys_are_read() {
        let pressed = [&b"\x1b[109:77;2u"[..], b"\x1b[13u", b"\x1b[A", b"\x1b[6~"]
            .map(|bytes| kitty_frames(bytes)[0].last().unwrap().clone());
        assert_eq!(
            pressed,
            [
                (Code::KeyM, Pressed, Some("M".into())),
                (Code::Enter, Pressed, None),
                (Code::ArrowUp, Pressed, None),
                (Code::PageDown, Pressed, None),
            ]
        );
    }

    /// A key cut off between two reads waits for the rest; a reply that is no key is skipped.
    #[test]
    fn a_kitty_key_not_yet_whole_waits_and_a_reply_is_skipped() {
        assert_eq!(kitty(b"\x1b[50;3;6"), None);
        assert_eq!(kitty(b"\x1b[?13u"), Some((None, 6)));
    }

    /// An escape cut off from the rest of its key between two reads waits for it: with every
    /// key an escape code, a lone escape is no key, and its rest must not be typed as text.
    #[test]
    fn a_kitty_escape_alone_waits_for_its_key() {
        assert_eq!(kitty(b"\x1b"), None);
    }

    /// Alt with a shifted letter carrying its own text keeps its Alt.
    #[test]
    fn a_kitty_shifted_key_with_its_own_text_keeps_its_alt() {
        let pressed = kitty_frames(b"\x1b[104:72;4;72u");
        assert!(pressed[0].contains(&(Code::AltLeft, Pressed, None)));
    }

    /// Random bytes never panic the reader, and every key read takes at least a byte.
    #[test]
    fn kitty_never_panics_on_random_bytes() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        const PIECES: [&[u8]; 8] = [b"\x1b[", b";", b":", b"u", b"~", b"5739", b"\xc3", b"?"];
        for _ in 0..20_000 {
            let len = (next() % 24) as usize;
            let mut bytes: Vec<u8> = Vec::new();
            for _ in 0..len {
                match next() % 3 {
                    0 => bytes.push(next() as u8),
                    1 => bytes.extend_from_slice(PIECES[(next() % 8) as usize]),
                    _ => bytes.extend_from_slice((next() % 100_000).to_string().as_bytes()),
                }
            }
            let mut rest = &bytes[..];
            while let Some((_, taken)) = kitty(rest) {
                assert!(taken > 0 && taken <= rest.len(), "{bytes:?}");
                rest = &rest[taken..];
            }
        }
    }
}
