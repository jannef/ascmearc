//! The keys, fixed: one table, which the window lists and obeys.

use crate::marks::Kind;
use eframe::egui::{Event, Key, Modifiers};

/// What a key or a button does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Play,
    /// Plays from where it was last started.
    Again,
    /// Moves on or back, or in small steps; with a stretch chosen, that one's beginning, or its end.
    Move {
        on: bool,
        small: bool,
        end: bool,
    },
    Start,
    End,
    Slower,
    /// The next track, or the one before, at the same moment.
    Other(bool),
    Track(usize),
    Even,
    /// Shows or hides what the moment was made of.
    Trace,
    /// Copies that, and keeps it with the mark.
    Copy,
    /// The next voice of a piece that sounds here.
    NextVoice,
    /// Mutes that voice, or all others, and back.
    Mute(bool),
    Unmute,
    /// Leaves a stage out for all voices, and back.
    Stage(usize),
    /// By this much closer.
    Zoom(f64),
    /// The stretch that is chosen, and the whole.
    Fit,
    /// The next mark, or the one before.
    NextMark(bool),
    Stronger(bool),
    /// The next section, or the one before.
    NextSection(bool),
    /// Writes the section's name.
    Name,
    /// Writes on what is chosen: the section on the track that is heard, a mark by itself, or else the whole track.
    Note,
    /// The same on a stretch; without one plays from where it was last started.
    Enter,
    /// Writes on the section or on the whole track, though a mark by itself is chosen.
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
    (NONE, Key::Enter, Act::Enter),
    (NONE, Key::Home, Act::Start),
    (NONE, Key::End, Act::End),
    (NONE, Key::S, Act::Slower),
    (NONE, Key::Tab, Act::Other(true)),
    (SHIFT, Key::Tab, Act::Other(false)),
    (NONE, Key::E, Act::Even),
    (NONE, Key::I, Act::Trace),
    (NONE, Key::Y, Act::Copy),
    (NONE, Key::P, Act::NextVoice),
    (NONE, Key::Q, Act::Mute(false)),
    (SHIFT, Key::Q, Act::Mute(true)),
    (NONE, Key::ArrowUp, Act::Zoom(1.5)),
    (NONE, Key::ArrowDown, Act::Zoom(1.0 / 1.5)),
    (NONE, Key::F, Act::Fit),
    (NONE, Key::M, Act::NextMark(true)),
    (SHIFT, Key::M, Act::NextMark(false)),
    (NONE, Key::Plus, Act::Stronger(true)),
    (NONE, Key::Minus, Act::Stronger(false)),
    (NONE, Key::Period, Act::NextSection(true)),
    (NONE, Key::PageDown, Act::NextSection(true)),
    (NONE, Key::Comma, Act::NextSection(false)),
    (NONE, Key::PageUp, Act::NextSection(false)),
    (NONE, Key::A, Act::Name),
    (NONE, Key::N, Act::Note),
    (SHIFT, Key::N, Act::Judge),
    (NONE, Key::Backspace, Act::Remove),
    (NONE, Key::Delete, Act::Remove),
    (NONE, Key::R, Act::Restore),
    (NONE, Key::Escape, Act::Unselect),
];

/// What the window says of them.
pub const HELP: &[(&str, &str)] = &[
    (
        "Space",
        "play, pause; a stretch: over\nand over from its beginning",
    ),
    ("Enter", "a section: write on it;\nelse from the last start"),
    (
        "← →",
        "1 s back, on (Shift: 0.1 s);\na stretch's start by 10 ms\n(Shift: 1 ms), Alt: its end",
    ),
    (", .", "the section before, the next"),
    ("A", "a name for your section"),
    ("Home End", "to the start, the end"),
    (
        "Tab 1–9",
        "the next track, same moment;\nits line to write on too",
    ),
    ("S", "slower: ¾, ½, ¼, and lower"),
    ("E", "tracks equally loud"),
    ("I", "of a piece: what it was made of"),
    ("Y", "copy that, and keep it\nwith the mark here"),
    (
        "P",
        "of a piece: the next voice\nthat sounds here, in focus",
    ),
    ("Q", "mute that voice, and back\n(Shift: all but that one)"),
    ("↑ ↓ F", "closer, wider; stretch or all"),
    ("M", "next mark (Shift: before)"),
    ("+ −", "stronger, weaker"),
    (
        "N",
        "write on the section or mark;\nwith none, on the whole file",
    ),
    (
        "Backspace R",
        "take the mark or section away,\nbring it back",
    ),
    (
        "Mouse",
        "click: go there; drag: a section,\nor any section's edge",
    ),
    ("Wheel", "closer; sideways: along"),
    (
        "Esc",
        "let the stretch, the mark go;\nonce more: back to it",
    ),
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
    if modifiers.command || modifiers.ctrl {
        return None;
    }
    if let Key::ArrowLeft | Key::ArrowRight = which {
        let (on, small, end) = (which == Key::ArrowRight, modifiers.shift, modifiers.alt);
        return pressed.then_some(Pressed::Act(Act::Move { on, small, end }));
    }
    if modifiers.alt {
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
