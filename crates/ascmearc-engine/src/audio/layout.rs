//! The device's channels (docs/design/audio.md §6.7): the one place that knows speakers.
//!
//! Inside, the mixer has three channels: left, right, and the LFE feed. A layout writes them to
//! the device's channels, however many it has, in two steps around the limiter:
//!
//! 1. [`Layout::fold`]: the three as the layout plays them, as up to three channels: the feed
//!    folded into the ears where it has no channel of its own, the ears into one for mono. The
//!    limiter runs on these, every one by the same gain, so its state does not grow with the
//!    device's count.
//! 2. [`Layout::write`]: those into the device's slots, and **exact zeros into every slot the
//!    layout does not name**.
//!
//! | Layout | Slots written | The feed |
//! |---|---|---|
//! | mono | `(L + R) / 2` in slot 0, and in slot 1 if the device has one | added |
//! | stereo | `L`, `R` in slots 0 and 1 | added to each |
//! | 2.1 | `L`, `R`, `F` in slots 0, 1, 2 | its own channel |
//! | 5.1 | `L`, `R` in slots 0 and 1, `F` in slot 3 | its own channel |

use crate::frontend::Speakers;

/// How the mixer's three channels are written to a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Mono,
    Stereo,
    TwoOne,
    FiveOne,
}

impl Layout {
    /// The layout for the Speakers setting on a device of `channels` channels (at least one):
    /// what was asked, or the count's guess when the device has too few channels for it.
    pub fn choose(speakers: Speakers, channels: usize) -> Layout {
        let asked = match speakers {
            Speakers::Auto => return Layout::guess(channels),
            Speakers::Mono => Layout::Mono,
            Speakers::Stereo => Layout::Stereo,
            Speakers::TwoOne => Layout::TwoOne,
            Speakers::FiveOne => Layout::FiveOne,
        };
        if asked.needs() <= channels {
            asked
        } else {
            Layout::guess(channels)
        }
    }

    /// What a count of channels most likely is. Four and five have no LFE slot (quad, 5.0),
    /// so they are the front pair with the feed folded in.
    pub fn guess(channels: usize) -> Layout {
        match channels {
            0 | 1 => Layout::Mono,
            2 | 4 | 5 => Layout::Stereo,
            3 => Layout::TwoOne,
            _ => Layout::FiveOne,
        }
    }

    /// The fewest device channels it is written to.
    pub fn needs(self) -> usize {
        match self {
            Layout::Mono => 1,
            Layout::Stereo => 2,
            Layout::TwoOne => 3,
            Layout::FiveOne => 6,
        }
    }

    /// Left, right, and the feed as the layout plays them: the channels the limiter sees. A
    /// channel the layout has no use for is zero.
    pub fn fold(self, [left, right, feed]: [f32; 3]) -> [f32; 3] {
        match self {
            Layout::Mono => [(left + right) * 0.5 + feed, 0.0, 0.0],
            Layout::Stereo => [left + feed, right + feed, 0.0],
            Layout::TwoOne | Layout::FiveOne => [left, right, feed],
        }
    }

    /// Writes a folded frame into one frame of the device, `out` (all its channels); every
    /// slot the layout does not name is zero.
    pub fn write(self, [first, second, third]: [f32; 3], out: &mut [f32]) {
        out.fill(0.0);
        let mut put = |slot: usize, sample: f32| {
            if let Some(place) = out.get_mut(slot) {
                *place = sample;
            }
        };
        match self {
            Layout::Mono => {
                put(0, first);
                put(1, first);
            }
            Layout::Stereo => {
                put(0, first);
                put(1, second);
            }
            Layout::TwoOne => {
                put(0, first);
                put(1, second);
                put(2, third);
            }
            Layout::FiveOne => {
                put(0, first);
                put(1, second);
                put(3, third);
            }
        }
    }
}
