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
//!    layout does not name**: a centre, the rears, the heights, an interface's other outputs.
//!
//! | Kind | Slots written (the standard WAVE/SMPTE order) | The feed |
//! |---|---|---|
//! | mono | `(L + R) / 2` in slot 0, and in slot 1 if the device has one | added |
//! | stereo | `L`, `R` in slots 0 and 1 | added to each |
//! | 2.1 | `L`, `R`, `F` in slots 0, 1, 2 | its own channel |
//! | quad | `L`, `R` in slots 0 and 1; the rears (2, 3) silent | added to each ear |
//! | 5.0 | `L`, `R` in slots 0 and 1; the centre and the rears silent | added to each ear |
//! | 5.1 | `L`, `R` in slots 0 and 1, `F` in slot 3; the centre (2) and the rears silent | its own channel |
//! | 7.0 | as 5.0, two more rears silent | added to each ear |
//! | 7.1 | as 5.1, two more rears silent | its own channel |
//!
//! **Which layout a device has** is what the system says its channels are, where it says
//! ([`Layout::from_positions`]: the slots are then where the system puts the speakers, in
//! whatever order), and otherwise the count's guess ([`Layout::guess`]). Heights (7.1.4, 5.1.2)
//! are their base layout with the heights silent. A device whose channels have no positions (a
//! studio interface's outputs) and any layout not in the table are plain stereo on the first
//! two channels and silence in the rest. The Speakers setting overrides the device's layout
//! with a kind of the table in its standard order, where the device has the channels for it
//! ([`Layout::choose`]).

use crate::frontend::Speakers;

/// What a system says one of a device's channels is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speaker {
    /// The front left.
    Left,
    /// The front right.
    Right,
    /// The front centre.
    Centre,
    /// The subwoofer.
    Lfe,
    /// A surround speaker at the side or behind: the rears of quad, 5.1, and 7.1.
    Surround,
    /// A height speaker, above (the `.4` of 7.1.4).
    Top,
    /// A position none of the above is (front left of centre, wide, back centre): a layout
    /// with one is none the table knows.
    Other,
    /// No position: a numbered output of an interface.
    Unknown,
}

/// The speaker layouts the mixer writes, each explicitly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mono,
    Stereo,
    TwoOne,
    Quad,
    FiveZero,
    FiveOne,
    SevenZero,
    SevenOne,
}

impl Kind {
    /// The channels of the kind in the standard order.
    pub fn channels(self) -> usize {
        match self {
            Kind::Mono => 1,
            Kind::Stereo => 2,
            Kind::TwoOne => 3,
            Kind::Quad => 4,
            Kind::FiveZero => 5,
            Kind::FiveOne => 6,
            Kind::SevenZero => 7,
            Kind::SevenOne => 8,
        }
    }

    /// Whether the feed has a channel of its own (a subwoofer); else it is added to the ears.
    pub fn has_lfe(self) -> bool {
        matches!(self, Kind::TwoOne | Kind::FiveOne | Kind::SevenOne)
    }
}

/// How the mixer's three channels are written to a device: the kind, and the slots its ears
/// and its subwoofer are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub kind: Kind,
    /// The slot of the left ear (of the one channel, for mono).
    pub left: usize,
    /// The slot of the right ear (for mono, the same as `left` on a device of one channel).
    pub right: usize,
    /// The slot of the subwoofer, for a kind that has one.
    pub lfe: Option<usize>,
}

impl Layout {
    /// The kind in its standard order, on a device of `channels` channels: `None` when it has
    /// too few. Mono is written to the first two slots where there are two.
    pub fn standard(kind: Kind, channels: usize) -> Option<Layout> {
        if channels < kind.channels() {
            return None;
        }
        let lfe = match kind {
            Kind::TwoOne => Some(2),
            Kind::FiveOne | Kind::SevenOne => Some(3),
            _ => None,
        };
        Some(Layout {
            kind,
            left: 0,
            right: usize::from(channels > 1),
            lfe,
        })
    }

    /// Plain stereo on the first two slots (mono on a device of one): what a device whose
    /// layout is not known is given.
    pub fn plain(channels: usize) -> Layout {
        let kind = if channels > 1 {
            Kind::Stereo
        } else {
            Kind::Mono
        };
        Layout {
            kind,
            left: 0,
            right: usize::from(channels > 1),
            lfe: None,
        }
    }

    /// What a count of channels most likely is, in the standard order, when the system says
    /// nothing more: 1 mono, 2 stereo, 3 2.1, 4 quad, 5 5.0, 6 5.1, 8 7.1; any other count is
    /// not a layout of the table (seven is 6.1; more than eight is an interface as often as
    /// heights), and is plain stereo.
    pub fn guess(channels: usize) -> Layout {
        let kind = match channels {
            0 | 1 => Kind::Mono,
            2 => Kind::Stereo,
            3 => Kind::TwoOne,
            4 => Kind::Quad,
            5 => Kind::FiveZero,
            6 => Kind::FiveOne,
            8 => Kind::SevenOne,
            _ => return Layout::plain(channels),
        };
        Layout::standard(kind, channels).unwrap_or_else(|| Layout::plain(channels))
    }

    /// The layout of a device whose system says where each channel is, in its order: the
    /// slots are where the speakers are. A device of one channel is mono; one whose channels
    /// have no positions, or any layout not in the table, is plain stereo on the first two.
    /// Heights are silent: 7.1.4 is 7.1.
    pub fn from_positions(positions: &[Speaker]) -> Layout {
        let channels = positions.len();
        let plain = Layout::plain(channels);
        if channels <= 1 {
            return plain;
        }
        let count = |speaker: Speaker| positions.iter().filter(|&&s| s == speaker).count();
        let slot = |speaker: Speaker| positions.iter().position(|&s| s == speaker);
        if count(Speaker::Unknown) > 0
            || count(Speaker::Other) > 0
            || count(Speaker::Left) != 1
            || count(Speaker::Right) != 1
        {
            return plain;
        }
        let kind = match (
            count(Speaker::Centre),
            count(Speaker::Lfe),
            count(Speaker::Surround),
        ) {
            (0, 0, 0) => Kind::Stereo,
            (0, 1, 0) => Kind::TwoOne,
            (0, 0, 2) => Kind::Quad,
            (1, 0, 2) => Kind::FiveZero,
            (1, 1, 2) => Kind::FiveOne,
            (1, 0, 4) => Kind::SevenZero,
            (1, 1, 4) => Kind::SevenOne,
            _ => return plain,
        };
        let (Some(left), Some(right)) = (slot(Speaker::Left), slot(Speaker::Right)) else {
            return plain;
        };
        Layout {
            kind,
            left,
            right,
            lfe: if kind.has_lfe() {
                slot(Speaker::Lfe)
            } else {
                None
            },
        }
    }

    /// The layout for the Speakers setting on a device of `channels` channels whose own
    /// layout is `device`: the device's for `Auto`, else the kind asked for in its standard
    /// order, or the device's when it has too few channels for it.
    pub fn choose(speakers: Speakers, channels: usize, device: Layout) -> Layout {
        let kind = match speakers {
            Speakers::Auto => return device,
            Speakers::Mono => Kind::Mono,
            Speakers::Stereo => Kind::Stereo,
            Speakers::TwoOne => Kind::TwoOne,
            Speakers::Quad => Kind::Quad,
            Speakers::FiveOne => Kind::FiveOne,
            Speakers::SevenOne => Kind::SevenOne,
        };
        Layout::standard(kind, channels).unwrap_or(device)
    }

    /// Whether every slot it names is one of a device of `channels` channels.
    pub fn fits(self, channels: usize) -> bool {
        self.left < channels && self.right < channels && self.lfe.is_none_or(|lfe| lfe < channels)
    }

    /// Left, right, and the feed as the layout plays them: the channels the limiter sees. A
    /// channel the layout has no use for is zero.
    pub fn fold(self, [left, right, feed]: [f32; 3]) -> [f32; 3] {
        match self.kind {
            Kind::Mono => [(left + right) * 0.5 + feed, 0.0, 0.0],
            kind if kind.has_lfe() => [left, right, feed],
            _ => [left + feed, right + feed, 0.0],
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
        if self.kind == Kind::Mono {
            put(self.left, first);
            put(self.right, first);
            return;
        }
        put(self.left, first);
        put(self.right, second);
        if let Some(lfe) = self.lfe {
            put(lfe, third);
        }
    }
}
