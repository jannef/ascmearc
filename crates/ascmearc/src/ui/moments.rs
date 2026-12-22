//! When a turn's happenings are seen, in seconds after the turn began: its missiles and spell
//! effects play one after another in the order they are told, on one clock ([`begins`]), and
//! what they cause falls when they strike (`blows.rs`).
//!
//! The sound asks its moments here too (docs/design/audio.md §5.3), so that sound and picture
//! cannot drift apart, with the `motion` effect on (without it everything falls on the turn's
//! start, and the director asks nothing).

use super::{blows, missiles, spells};
use crate::render::spells::Timeline;
use ascmearc_core::Event;
use ascmearc_core::content::Content;

/// When each of a turn's `events` has its turn on the map: once every missile told before it has
/// come down and every spell has struck.
pub(super) fn begins(
    content: &Content,
    events: &[Event],
    motion: bool,
) -> impl Iterator<Item = f32> {
    events.iter().scan(0.0, move |next, event| {
        let begins = *next;
        *next += missiles::takes(event, motion)
            .or_else(|| spells::takes(content, event, motion))
            .unwrap_or(0.0);
        Some(begins)
    })
}

/// When the blow `events[i]` lands: a melee blow at its lunge's contact, a shot or a throw when
/// its missile reaches the target, a spell's as it strikes, anything else at once (`blows.rs`).
pub(crate) fn blow(content: &Content, events: &[Event], i: usize) -> f32 {
    blows::lands(content, events, i)
}

/// When the death `events[i]` is struck: when the blow that caused it lands (`blows.rs`).
pub(crate) fn death(content: &Content, events: &[Event], i: usize) -> f32 {
    blows::death_lands(content, events, i)
}

/// When what `events[i]` broke (a door, a chest, a wall, the ice under someone) gives way: as the
/// spell that reached it strikes, anything else at once.
pub(crate) fn breaks(content: &Content, events: &[Event], i: usize) -> f32 {
    match events[i] {
        Event::DoorBroken { pos: at, .. }
        | Event::ChestBroken { pos: at }
        | Event::WallBroken { pos: at, .. }
        | Event::FellThroughIce { at, .. } => {
            spells::strikes(content, events, i, at).unwrap_or(0.0)
        }
        _ => 0.0,
    }
}

/// When each missile of the turn is loosed, by its event's index.
pub(crate) fn launches(content: &Content, events: &[Event]) -> Vec<(usize, f32)> {
    missiles::launches(content, events).collect()
}

/// Each spell effect of the turn by its event's index, with its effect's index, when it begins,
/// and its timeline (the starts of its phases).
pub(crate) fn spells(content: &Content, events: &[Event]) -> Vec<(usize, usize, f32, Timeline)> {
    spells::schedule(content, events, true).collect()
}
