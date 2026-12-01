//! The sound a frame carries (docs/design/audio.md §2.4): the levels, the mixer's numbers, the
//! **sound set** once (every sound, as bytes the host does not read), and **plays** ("that
//! buffer, now, this loud, this far left, this wide"). **No sample crosses**, in either
//! direction: the host's set-up thread renders the set's buffers with a [`BufferMaker`] the
//! game gave it, and its audio thread mixes them (`audio::Mixer` behind the engine's `audio`
//! feature). The engine knows no sound definition, no rule, no event of the game, no decibel,
//! and no setting but [`Speakers`].
//!
//! Linear gains and plain numbers cross. A host trusts none of them: a play that names no
//! buffer it holds, or carries a number that is not finite, plays nothing.
//!
//! A [`Frame`](super::Frame) carries one ([`Frame::audio`](super::Frame::audio)); the window
//! host reads it when the client gave it a maker and the engine has the `audio-device` feature,
//! and every other host ignores it.

use std::sync::Arc;

/// How many buses a mixer has. A bus is a category of sound with a level of its own; the
/// mixer treats them all alike and knows them by number only.
pub const BUSES: usize = 7;

/// The interface's own sounds: a refused key, a menu row.
pub const BUS_INTERFACE: u8 = 0;
/// Steps, doors, the world's noises.
pub const BUS_WORLD: u8 = 1;
/// Blows and shots.
pub const BUS_COMBAT: u8 = 2;
/// Spells.
pub const BUS_MAGIC: u8 = 3;
/// What the player must not miss.
pub const BUS_ALERTS: u8 = 4;
/// Music: a stream (docs/design/music.md §11), never a buffer.
pub const BUS_MUSIC: u8 = 5;
/// Ambience: streams, and sparse one-shot buffers over them.
pub const BUS_AMBIENCE: u8 = 6;

/// A frame's sound, client to host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Audio {
    /// The levels and the speakers, every frame.
    pub params: AudioParams,
    /// The mixer's numbers, when they changed. A host plays nothing until it has them.
    pub mix: Option<MixParams>,
    /// Every sound, once, when the content is loaded (and again if it changes). It goes to
    /// the host's set-up thread, which renders its buffers; the game's thread keeps a
    /// reference and nothing else.
    pub sounds: Option<SoundSet>,
    /// The sounds that start within this frame.
    pub plays: Vec<Play>,
    /// Fade every play out now (the run was left).
    pub stop: bool,
}

/// The levels: linear gains, each smoothed by the host over [`MixParams::smooth`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AudioParams {
    /// The gain of the whole mix.
    pub master: f32,
    /// Each bus's gain. The client makes them from the settings' rows (several buses to a row).
    pub buses: [f32; BUSES],
    /// Whether the host fades the mix out while its window is not the focused one. Focus is
    /// the host's to know.
    pub mute_unfocused: bool,
    /// What is plugged in: the one setting the host reads as a setting, since only the host
    /// knows the device it describes (docs/design/audio.md §6.7).
    pub speakers: Speakers,
}

/// The Speakers setting: which layout the device's channels are written in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Speakers {
    /// Guessed from the device's channel count.
    #[default]
    Auto,
    /// One speaker: the mean of the two ears, the feed added.
    Mono,
    /// Two: the ears, the feed added to each.
    Stereo,
    /// Two and a subwoofer: the ears, and the feed in a channel of its own.
    TwoOne,
    /// Four, with no subwoofer: the ears in the front pair, the feed added, the rears silent.
    Quad,
    /// The 5.1 order: the ears in the front pair, the feed in the fourth channel, the centre
    /// and the rears silent.
    FiveOne,
    /// The 7.1 order: as 5.1, with two more rears silent.
    SevenOne,
}

/// The mixer's numbers (the content's mix file, in seconds and linear gains). A host holds each
/// within its own range, so no number here can ask for unbounded work or memory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MixParams {
    /// The most plays that sound at once.
    pub voices: u32,
    /// Seconds a voice that gives way takes to fade out. It is never cut.
    pub steal_fade: f32,
    /// Seconds a changed level (the master, a bus, the focus fade, a change of speakers)
    /// takes to arrive.
    pub smooth: f32,
    /// Seconds the other buses take to go down to a play's [`Play::duck`], from its start.
    pub duck_attack: f32,
    /// Seconds they take to come back, after that.
    pub duck_release: f32,
    /// The buses a duck never holds down (the mix file's `[duck].spares`). A play never ducks
    /// its own bus either.
    pub spares: [bool; BUSES],
    /// The limiter's ceiling: the largest sample that leaves the mixer, linear, at most 1.
    pub limiter_ceiling: f32,
    /// Seconds the limiter looks ahead, which is also how late the whole mix comes out.
    pub limiter_lookahead: f32,
    /// Seconds the limiter takes to let go of a full reduction.
    pub limiter_release: f32,
    /// Seconds between two wakes of the host's set-up thread (the mix file's `[setup].wake`):
    /// how soon it sees a changed default device, and the longest the host waits for it at
    /// exit. The mixer does not read it.
    pub wake: f32,
    /// Megabytes of rendered buffers the host keeps (the limits' `cache_mb`), counted at
    /// 48 000 Hz and scaled with the device's rate. The mixer does not read it.
    pub cache_mb: f32,
}

/// Every sound, as bytes the host does not read. Immutable; handed over once.
#[derive(Clone, Debug, PartialEq)]
pub struct SoundSet {
    /// The bytes' format, for the maker to check.
    pub kind: u16,
    pub bytes: Arc<[u8]>,
}

/// One sound starting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    /// Which buffer of the set: its number in the set's order.
    pub buffer: u32,
    /// Seconds after this frame at which it starts: under one frame long.
    pub delay: f32,
    /// Linear gain.
    pub gain: f32,
    /// −1 is left, 1 is right, 0 the middle (and what the Mono setting sends).
    pub pan: f32,
    /// 0 to 1: how much of a stereo buffer's two ears are kept apart (0 is what the Mono
    /// setting sends). A mono buffer has nothing to widen.
    pub width: f32,
    /// The bus it sounds on: under [`BUSES`].
    pub bus: u8,
    /// Which play gives way when there are too many: the lowest goes first.
    pub priority: u8,
    /// The sound it is a rendering of: what [`Play::instances`] counts.
    pub group: u32,
    /// The most plays of this group that sound at once.
    pub instances: u8,
    /// The linear gain the other buses are held at while it starts; 1 ducks nothing.
    pub duck: f32,
}

/// Renders buffers. Given to the host by the game when the host starts; lives on the host's
/// set-up thread (on the web: its code is in the worker's module) and is called nowhere else.
pub trait BufferMaker: Send {
    /// Takes a sound set's bytes; says how many buffers it has.
    fn load(&mut self, bytes: &[u8]) -> Result<u32, String>;
    /// Begins buffer `buffer` of the set at `rate` Hz. `false`: the set has no such buffer.
    fn begin(&mut self, buffer: u32, rate: u32) -> bool;
    /// The next step of the buffer begun: a bounded piece of work (at most 4096 frames of
    /// rendering, or of the measuring and scaling that follow it). `Done` is the whole buffer.
    fn step(&mut self) -> Step<Buffer>;
}

/// What one step of a maker's work says.
#[derive(Clone, Debug, PartialEq)]
pub enum Step<T> {
    More,
    Done(T),
    Failed(String),
}

/// One rendering, planar: each channel's frames in turn, then the LFE feed's. Its channels are
/// the sound's (docs/design/audio.md §4.9), never the device's: the mixer places them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Buffer {
    /// 1 or 2.
    pub channels: u8,
    /// Whether a last plane holds the feed for a subwoofer.
    pub lfe: bool,
    /// `(channels + lfe) × frames` samples.
    pub samples: Vec<f32>,
}
