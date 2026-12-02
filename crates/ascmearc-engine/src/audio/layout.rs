//! The device's channels (docs/design/audio.md §6.7): the one place that knows speakers.
//!
//! Inside, the mixer has five channels: left, right, the LFE feed, and the **rear plane**, a
//! left and a right that only a stream with a hall writes (music's hall, #2452; no effect
//! does). A layout writes them to the device's channels, however many it has, in two steps
//! around the limiter:
//!
//! 1. [`Layout::fold`]: the five as the layout plays them: the feed folded into the ears where
//!    it has no channel of its own, the rear plane folded into the ears where there are no
//!    surrounds, the ears into one for mono. The limiter runs on these, every one by the same
//!    gain, so its state does not grow with the device's count.
//! 2. [`Layout::write`]: those into the device's slots, and **exact zeros into every slot the
//!    layout does not name**: a centre, the heights, an interface's other outputs.
//!
//! | Kind | Slots written (the standard WAVE/SMPTE order) | The feed | The rear plane |
//! |---|---|---|---|
//! | mono | `(L + R) / 2` in slot 0, and in slot 1 if the device has one | added | its mean × √½, added |
//! | stereo | `L`, `R` in slots 0 and 1 | added to each ear | × √½, added to its side's ear |
//! | 2.1 | `L`, `R`, `F` in slots 0, 1, 2 | its own channel | × √½, added to its side's ear |
//! | quad | `L`, `R` in slots 0 and 1; the surrounds 2 and 3 | added to each ear | the surrounds |
//! | 5.0 | `L`, `R` in slots 0 and 1; the centre (2) silent; the surrounds 3 and 4 | added to each ear | the surrounds |
//! | 5.1 | `L`, `R` in slots 0 and 1, `F` in slot 3; the centre (2) silent; the surrounds 4 and 5 | its own channel | the surrounds |
//! | 7.0 | as 5.0, a second pair of surrounds in 5 and 6 | added to each ear | both pairs, × √½ each |
//! | 7.1 | as 5.1, a second pair of surrounds in 6 and 7 | its own channel | both pairs, × √½ each |
//!
//! **The fold.** Where there are no surrounds the rear plane goes into the ear of its side
//! × √½ (−3 dB, ITU-R BS.775's coefficient for a surround channel in a stereo downmix); on
//! 7.x each pair takes it × √½, the power of one pair. A rear sample of exactly zero adds
//! nothing, not even a `+0` (which would turn an ear's `−0` into `+0`): with nothing on the
//! rear plane, every layout's ears are the bits they were before it.
//!
//! **Which layout a device has** is what the system says its channels are, where it says
//! ([`Layout::from_positions`]: the slots are then where the system puts the speakers, in
//! whatever order), and otherwise the count's guess ([`Layout::guess`]). Heights (7.1.4, 5.1.2)
//! are their base layout with the heights silent. A device whose channels have no positions (a
//! studio interface's outputs) and any layout not in the table are plain stereo on the first
//! two channels and silence in the rest. The Speakers setting overrides the device's layout
//! with a kind of the table in its standard order, where the device has the channels for it
//! ([`Layout::choose`]).

use std::f32::consts::FRAC_1_SQRT_2;

use crate::frontend::Speakers;

/// The mixer's channels inside: left, right, the feed, and the rear plane's left and right.
pub const INNER: usize = 5;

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
    /// A surround speaker on the left, at the side or behind: a rear of quad, 5.1, and 7.1.
    SurroundLeft,
    /// A surround speaker on the right, at the side or behind.
    SurroundRight,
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

    /// Its pairs of surrounds: 0 (the rear plane is folded into the ears), 1, or 2.
    pub fn surround_pairs(self) -> usize {
        match self {
            Kind::Mono | Kind::Stereo | Kind::TwoOne => 0,
            Kind::Quad | Kind::FiveZero | Kind::FiveOne => 1,
            Kind::SevenZero | Kind::SevenOne => 2,
        }
    }
}

/// `x` with `y` added; `x` itself, to the bit, when `y` is zero.
fn add(x: f32, y: f32) -> f32 {
    if y == 0.0 { x } else { x + y }
}

/// How the mixer's channels are written to a device: the kind, and the slots its ears, its
/// subwoofer, and its surrounds are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub kind: Kind,
    /// The slot of the left ear (of the one channel, for mono).
    pub left: usize,
    /// The slot of the right ear (for mono, the same as `left` on a device of one channel).
    pub right: usize,
    /// The slot of the subwoofer, for a kind that has one.
    pub lfe: Option<usize>,
    /// The slots of its pairs of surrounds, left and right: the first for quad, 5.x, and 7.x,
    /// the second for 7.x.
    pub surrounds: [Option<[usize; 2]>; 2],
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
        let surrounds = match kind {
            Kind::Mono | Kind::Stereo | Kind::TwoOne => [None, None],
            Kind::Quad => [Some([2, 3]), None],
            Kind::FiveZero => [Some([3, 4]), None],
            Kind::FiveOne => [Some([4, 5]), None],
            Kind::SevenZero => [Some([3, 4]), Some([5, 6])],
            Kind::SevenOne => [Some([4, 5]), Some([6, 7])],
        };
        Some(Layout {
            kind,
            left: 0,
            right: usize::from(channels > 1),
            lfe,
            surrounds,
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
            surrounds: [None, None],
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
    /// Heights are silent: 7.1.4 is 7.1. The n-th left surround pairs with the n-th right one.
    pub fn from_positions(positions: &[Speaker]) -> Layout {
        let channels = positions.len();
        let plain = Layout::plain(channels);
        if channels <= 1 {
            return plain;
        }
        let count = |speaker: Speaker| positions.iter().filter(|&&s| s == speaker).count();
        let slot = |speaker: Speaker| positions.iter().position(|&s| s == speaker);
        let pairs = count(Speaker::SurroundLeft);
        if count(Speaker::Unknown) > 0
            || count(Speaker::Other) > 0
            || count(Speaker::Left) != 1
            || count(Speaker::Right) != 1
            || count(Speaker::SurroundRight) != pairs
        {
            return plain;
        }
        let kind = match (count(Speaker::Centre), count(Speaker::Lfe), pairs) {
            (0, 0, 0) => Kind::Stereo,
            (0, 1, 0) => Kind::TwoOne,
            (0, 0, 1) => Kind::Quad,
            (1, 0, 1) => Kind::FiveZero,
            (1, 1, 1) => Kind::FiveOne,
            (1, 0, 2) => Kind::SevenZero,
            (1, 1, 2) => Kind::SevenOne,
            _ => return plain,
        };
        let (Some(left), Some(right)) = (slot(Speaker::Left), slot(Speaker::Right)) else {
            return plain;
        };
        let nth = |speaker: Speaker, n: usize| {
            (positions.iter().enumerate())
                .filter(|&(_, &s)| s == speaker)
                .nth(n)
                .map(|(slot, _)| slot)
        };
        let pair = |n: usize| {
            Some([
                nth(Speaker::SurroundLeft, n)?,
                nth(Speaker::SurroundRight, n)?,
            ])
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
            surrounds: [pair(0), pair(1)],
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
        self.left < channels
            && self.right < channels
            && self.lfe.is_none_or(|lfe| lfe < channels)
            && (self.surrounds.iter().flatten().flatten()).all(|&slot| slot < channels)
    }

    /// The mixer's channels (left, right, the feed, the rear plane's left and right) as the
    /// layout plays them: the channels the limiter sees. A channel the layout has no use for
    /// is zero.
    pub fn fold(self, [left, right, feed, rear_left, rear_right]: [f32; INNER]) -> [f32; INNER] {
        let fold = |rear: f32| rear * FRAC_1_SQRT_2;
        let surrounds = self.kind.surround_pairs() > 0;
        match self.kind {
            Kind::Mono => {
                let rears = fold((rear_left + rear_right) * 0.5);
                [add((left + right) * 0.5 + feed, rears), 0.0, 0.0, 0.0, 0.0]
            }
            kind if kind.has_lfe() && surrounds => [left, right, feed, rear_left, rear_right],
            kind if kind.has_lfe() => [
                add(left, fold(rear_left)),
                add(right, fold(rear_right)),
                feed,
                0.0,
                0.0,
            ],
            _ if surrounds => [left + feed, right + feed, 0.0, rear_left, rear_right],
            _ => [
                add(left + feed, fold(rear_left)),
                add(right + feed, fold(rear_right)),
                0.0,
                0.0,
                0.0,
            ],
        }
    }

    /// Writes a folded frame into one frame of the device, `out` (all its channels); every
    /// slot the layout does not name is zero.
    pub fn write(
        self,
        [first, second, third, rear_left, rear_right]: [f32; INNER],
        out: &mut [f32],
    ) {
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
        // Two pairs share the plane at the power of one.
        let share = if self.surrounds[1].is_some() {
            FRAC_1_SQRT_2
        } else {
            1.0
        };
        for [left, right] in self.surrounds.into_iter().flatten() {
            put(left, rear_left * share);
            put(right, rear_right * share);
        }
    }
}
