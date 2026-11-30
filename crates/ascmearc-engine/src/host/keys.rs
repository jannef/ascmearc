//! winit's keyboard events as the seam's: pure functions of winit's key types, so the desktop
//! host and a web one (winit names the browser's keys the same way) translate alike, and the
//! tests need no window.
//!
//! The Bevy host's keys came through `bevy_winit`, which copies winit's event field by field
//! (the physical key, the logical key, the state, the text, the repeat) and drops the
//! synthetic presses winit makes up when a window gains the keyboard; this does the same, so a
//! key reaches the client as it did.

use crate::frontend::{ButtonState, Key, KeyCode, KeyInput};
use crate::key_codes;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key as WinitKey, KeyCode as WinitKeyCode, NamedKey, PhysicalKey};

/// A key event of winit's as the client's.
pub fn key_event(event: &KeyEvent) -> KeyInput {
    key_input(
        event.physical_key,
        &event.logical_key,
        event.state,
        event.text.as_deref(),
        event.repeat,
    )
}

/// [`key_event`] by the fields it reads (a test cannot make a winit `KeyEvent`).
pub fn key_input(
    physical: PhysicalKey,
    logical: &WinitKey,
    state: ElementState,
    text: Option<&str>,
    repeat: bool,
) -> KeyInput {
    KeyInput {
        key_code: key_code(physical),
        logical_key: logical_key(logical),
        state: match state {
            ElementState::Pressed => ButtonState::Pressed,
            ElementState::Released => ButtonState::Released,
        },
        text: text.map(str::to_owned),
        repeat,
    }
}

/// winit's physical key as the client's: the same names, one to one ([`key_codes!`]). A key
/// the list does not have (winit's enum may grow) is `Unidentified`, as a key winit has no
/// name for is.
pub fn key_code(key: PhysicalKey) -> KeyCode {
    macro_rules! table {
        ($($name:ident),* $(,)?) => {
            match key {
                $(PhysicalKey::Code(WinitKeyCode::$name) => KeyCode::$name,)*
                _ => KeyCode::Unidentified,
            }
        };
    }
    key_codes!(table)
}

/// winit's logical key as the client's: the character, a dead key, or one of the named keys
/// the client tells apart; every other named key is `Unidentified`.
pub fn logical_key(key: &WinitKey) -> Key {
    let WinitKey::Named(named) = key else {
        return match key {
            WinitKey::Character(text) => Key::Character(text.to_string()),
            WinitKey::Dead(ch) => Key::Dead(*ch),
            _ => Key::Unidentified,
        };
    };
    match named {
        NamedKey::Alt => Key::Alt,
        NamedKey::ArrowDown => Key::ArrowDown,
        NamedKey::ArrowLeft => Key::ArrowLeft,
        NamedKey::ArrowRight => Key::ArrowRight,
        NamedKey::ArrowUp => Key::ArrowUp,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Clear => Key::Clear,
        NamedKey::Control => Key::Control,
        NamedKey::Delete => Key::Delete,
        NamedKey::End => Key::End,
        NamedKey::Enter => Key::Enter,
        NamedKey::Escape => Key::Escape,
        NamedKey::Home => Key::Home,
        NamedKey::Insert => Key::Insert,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::Shift => Key::Shift,
        NamedKey::Space => Key::Space,
        NamedKey::Super => Key::Super,
        NamedKey::Tab => Key::Tab,
        _ => Key::Unidentified,
    }
}

/// Every key of the seam's list as winit names it, with what [`key_code`] makes of it: for
/// the test that holds this table against the Bevy host's (the client crate's `host.rs`).
pub fn key_code_table() -> Vec<(WinitKeyCode, KeyCode)> {
    macro_rules! table {
        ($($name:ident),* $(,)?) => {
            vec![$((WinitKeyCode::$name, key_code(PhysicalKey::Code(WinitKeyCode::$name)))),*]
        };
    }
    key_codes!(table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::{NativeKey, NativeKeyCode, SmolStr};

    // The names are the settings file's (`KeyBinding::to_text` writes the `Debug` name), so
    // each key of winit's must come out as the key of the same name.
    #[test]
    fn every_key_keeps_its_name() {
        let table = key_code_table();
        macro_rules! count {
            ($($name:ident),* $(,)?) => { [$(stringify!($name)),*].len() };
        }
        assert_eq!(table.len(), key_codes!(count), "the whole list");
        for (theirs, ours) in table {
            assert_ne!(ours, KeyCode::Unidentified, "{theirs:?}");
            assert_eq!(format!("{theirs:?}"), format!("{ours:?}"));
        }
    }

    #[test]
    fn a_key_with_no_name_is_unidentified() {
        for native in [
            NativeKeyCode::Unidentified,
            NativeKeyCode::MacOS(300),
            NativeKeyCode::Xkb(7),
        ] {
            let key = PhysicalKey::Unidentified(native);
            assert_eq!(key_code(key), KeyCode::Unidentified);
        }
    }

    #[test]
    fn logical_keys_are_characters_or_the_named_keys_the_client_reads() {
        let character = |text: &str| WinitKey::Character(SmolStr::new(text));
        assert_eq!(logical_key(&character("k")), Key::Character("k".into()));
        assert_eq!(logical_key(&character("?")), Key::Character("?".into()));
        assert_eq!(logical_key(&character("ä")), Key::Character("ä".into()));
        assert_eq!(
            logical_key(&WinitKey::Dead(Some('´'))),
            Key::Dead(Some('´'))
        );
        assert_eq!(logical_key(&WinitKey::Dead(None)), Key::Dead(None));
        for (theirs, ours) in [
            (NamedKey::Alt, Key::Alt),
            (NamedKey::ArrowDown, Key::ArrowDown),
            (NamedKey::ArrowLeft, Key::ArrowLeft),
            (NamedKey::ArrowRight, Key::ArrowRight),
            (NamedKey::ArrowUp, Key::ArrowUp),
            (NamedKey::Backspace, Key::Backspace),
            (NamedKey::Clear, Key::Clear),
            (NamedKey::Control, Key::Control),
            (NamedKey::Delete, Key::Delete),
            (NamedKey::End, Key::End),
            (NamedKey::Enter, Key::Enter),
            (NamedKey::Escape, Key::Escape),
            (NamedKey::Home, Key::Home),
            (NamedKey::Insert, Key::Insert),
            (NamedKey::PageDown, Key::PageDown),
            (NamedKey::PageUp, Key::PageUp),
            (NamedKey::Shift, Key::Shift),
            (NamedKey::Space, Key::Space),
            (NamedKey::Super, Key::Super),
            (NamedKey::Tab, Key::Tab),
        ] {
            assert_eq!(logical_key(&WinitKey::Named(theirs)), ours);
            assert_eq!(format!("{theirs:?}"), format!("{ours:?}"));
        }
        // The named keys the client does not read, and a key with no meaning.
        for other in [NamedKey::F1, NamedKey::CapsLock, NamedKey::AltGraph] {
            assert_eq!(logical_key(&WinitKey::Named(other)), Key::Unidentified);
        }
        let unknown = WinitKey::Unidentified(NativeKey::Unidentified);
        assert_eq!(logical_key(&unknown), Key::Unidentified);
    }

    #[test]
    fn a_press_crosses_with_its_text_state_and_repeat() {
        let shift_k = key_input(
            PhysicalKey::Code(WinitKeyCode::KeyK),
            &WinitKey::Character(SmolStr::new("K")),
            ElementState::Pressed,
            Some("K"),
            true,
        );
        let expected = KeyInput {
            key_code: KeyCode::KeyK,
            logical_key: Key::Character("K".into()),
            state: ButtonState::Pressed,
            text: Some("K".into()),
            repeat: true,
        };
        assert_eq!(shift_k, expected);
        // A release, and a key that types nothing.
        let up = key_input(
            PhysicalKey::Code(WinitKeyCode::ArrowUp),
            &WinitKey::Named(NamedKey::ArrowUp),
            ElementState::Released,
            None,
            false,
        );
        assert_eq!(up.key_code, KeyCode::ArrowUp);
        assert_eq!(up.logical_key, Key::ArrowUp);
        assert_eq!(up.state, ButtonState::Released);
        assert_eq!((up.text, up.repeat), (None, false));
    }
}
