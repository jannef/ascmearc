//! The keys, fixed: one table, which the window lists and obeys.

use crate::marks::Kind;
use eframe::egui::{Event, Key, Modifiers};

/// What a key or a button does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Play,
    /// Plays from where it was last started.
    Again,
    /// Moves by so many seconds.
    Step(f64),
    Start,
    End,
    Loop,
    Slower,
    /// The next track, at the same moment.
    Other,
    Track(usize),
    Even,
    /// By this much closer.
    Zoom(f64),
    /// The stretch that is chosen, or the whole.
    Fit,
    /// The next mark, or the one before.
    NextMark(bool),
    Stronger(bool),
    Note,
    /// Writes what is said of the whole track that is heard.
    Judge,
    Remove,
    Restore,
    Unselect,
}

/// The key of a kind of mark.
pub fn key(kind: Kind) -> Key {
    match kind {
        Kind::Click => Key::C,
        Kind::Crackle => Key::K,
        Kind::Whistle => Key::W,
        Kind::Hiss => Key::H,
        Kind::TooStrong => Key::T,
        Kind::HarshStart => Key::B,
        Kind::VolumeJump => Key::V,
        Kind::Hurried => Key::U,
        Kind::Distant => Key::D,
        Kind::Good => Key::G,
        Kind::Other => Key::O,
    }
}

const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;

/// Each key, and what it does.
const KEYS: &[(Modifiers, Key, Act)] = &[
    (NONE, Key::Space, Act::Play),
    (SHIFT, Key::Space, Act::Again),
    (NONE, Key::Enter, Act::Again),
    (NONE, Key::ArrowLeft, Act::Step(-1.0)),
    (NONE, Key::ArrowRight, Act::Step(1.0)),
    (SHIFT, Key::ArrowLeft, Act::Step(-0.1)),
    (SHIFT, Key::ArrowRight, Act::Step(0.1)),
    (NONE, Key::Home, Act::Start),
    (NONE, Key::End, Act::End),
    (NONE, Key::L, Act::Loop),
    (NONE, Key::S, Act::Slower),
    (NONE, Key::Tab, Act::Other),
    (NONE, Key::E, Act::Even),
    (NONE, Key::ArrowUp, Act::Zoom(1.5)),
    (NONE, Key::ArrowDown, Act::Zoom(1.0 / 1.5)),
    (NONE, Key::F, Act::Fit),
    (NONE, Key::M, Act::NextMark(true)),
    (SHIFT, Key::M, Act::NextMark(false)),
    (NONE, Key::Plus, Act::Stronger(true)),
    (NONE, Key::Minus, Act::Stronger(false)),
    (NONE, Key::N, Act::Note),
    (SHIFT, Key::N, Act::Judge),
    (NONE, Key::Backspace, Act::Remove),
    (NONE, Key::Delete, Act::Remove),
    (NONE, Key::R, Act::Restore),
    (NONE, Key::Escape, Act::Unselect),
];

/// What the window says of them.
pub const HELP: &[(&str, &str)] = &[
    ("Space", "play, pause"),
    ("Enter", "again from the last start"),
    ("← →", "1 s back, on (Shift: 0.1 s)"),
    ("Home End", "to the start, the end"),
    ("Tab 1–9", "the other track, same moment"),
    ("L", "loop the stretch you dragged"),
    ("S", "slower: ¾, ½, ¼, and lower"),
    ("E", "tracks equally loud"),
    ("↑ ↓ F", "closer, wider, fit"),
    ("M", "next mark (Shift: before)"),
    ("+ −", "stronger, weaker"),
    ("N", "a note on the mark"),
    ("Shift+N", "a word on the track"),
    ("Backspace R", "remove, restore"),
    ("Mouse", "click: go; drag: a stretch"),
    ("Wheel", "closer; sideways: along"),
    ("Esc", "choose nothing"),
];

/// A key event: an action, or a kind of mark whose key went down or up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pressed {
    Act(Act),
    Mark(Kind, bool),
}

/// What `event` asks for.
pub fn read(event: &Event) -> Option<Pressed> {
    let &Event::Key {
        key: which,
        pressed,
        repeat,
        modifiers,
        ..
    } = event
    else {
        return None;
    };
    if modifiers.command || modifiers.ctrl || modifiers.alt {
        return None;
    }
    if let Some(kind) = Kind::ALL.into_iter().find(|&kind| key(kind) == which) {
        return (!repeat).then_some(Pressed::Mark(kind, pressed));
    }
    if !pressed {
        return None;
    }
    let digit = which
        .name()
        .parse::<usize>()
        .ok()
        .and_then(|n| n.checked_sub(1));
    if let Some(track) = digit {
        return Some(Pressed::Act(Act::Track(track)));
    }
    // The signs of a keyboard may need Shift.
    let sign = matches!(which, Key::Plus | Key::Minus);
    let found = KEYS
        .iter()
        .find(|(with, key, _)| *key == which && (sign || with.shift == modifiers.shift));
    found.map(|&(_, _, act)| Pressed::Act(act))
}
