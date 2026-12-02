//! When a turn's happenings are seen, for the sound (docs/design/audio.md §5.3): the director
//! computes no time of its own, and asks each moment of the module that animates the happening,
//! so that sound and picture cannot drift apart. Seconds after the turn began, with the `motion`
//! effect on (without it everything falls on the turn's start, and the director asks nothing).

use super::{blows, missiles, spells};
use crate::render::spells::Timeline;
use ascmearc_core::Event;
use ascmearc_core::content::Content;

/// When the blow `events[i]` lands: a melee blow at its lunge's contact, a shot or a throw when
/// its missile reaches the target, anything else at once (`blows.rs`).
pub(crate) fn blow(events: &[Event], i: usize) -> f32 {
    blows::lands(events, i)
}

/// When the death `events[i]` is struck: when the blow that caused it lands (`blows.rs`).
pub(crate) fn death(events: &[Event], i: usize) -> f32 {
    blows::death_lands(events, i)
}

/// When each missile of the turn is loosed, by its event's index: one after another
/// (`missiles.rs`).
pub(crate) fn launches(events: &[Event]) -> Vec<(usize, f32)> {
    missiles::launches(events).collect()
}

/// Each spell effect of the turn by its event's index, with its effect's index, when it begins,
/// and its timeline (the starts of its phases): one after another (`spells.rs`).
pub(crate) fn spells(content: &Content, events: &[Event]) -> Vec<(usize, usize, f32, Timeline)> {
    spells::schedule(content, events, true).collect()
}
