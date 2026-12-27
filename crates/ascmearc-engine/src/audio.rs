//! The sound a frame carries (docs/design/audio.md §2.4): the levels, the mixer's numbers, the
//! **sound set** once (every sound, as bytes the host does not read), and **plays** ("that
//! buffer, now, this loud, this far left, this wide"). **No sample crosses**, in either
//! direction: the host's set-up thread renders the set's buffers with a [`BufferMaker`] the
//! game gave it, and its audio thread mixes them (`audio::Mixer` behind the engine's `audio`
//! feature). The engine knows no sound definition, no rule, no event of the game, no decibel,
//! and no setting but [`Speakers`].
//!
//! **Streams** (music; docs/design/music.md §11.1) are the same in kind: a piece's bytes once,
//! and [`StreamCommand`]s naming slots. A [`StreamMaker`] the game gave the host builds each
//! [`Stream`] on the set-up thread, and the mixer holds it in a slot; no stream rides in a
//! frame. The window host's set-up thread (`audio::streaming`) keeps each slot's order and
//! shadow, and resumes the music after a device change.
//!
//! Linear gains and plain numbers cross. A host trusts none of them: a play that names no
//! buffer it holds, or carries a number that is not finite, plays nothing.
//!
//! A [`Frame`](super::Frame) carries one ([`Frame::audio`](super::Frame::audio)); a host with
//! sound (the window, the terminal, the page) reads it when the client gave it a maker.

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
    /// What the streams do (docs/design/audio.md, docs/design/music.md §11.1): pieces loaded,
    /// played in slots, faded, stopped, forgotten. Plain values; the host passes them to its
    /// set-up thread in order, which asks a [`StreamMaker`] for the streams themselves.
    pub streams: Vec<StreamCommand>,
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
    /// Seconds a stream resumed after a device change fades in over (the mix file's
    /// `[music].resume_fade`; docs/design/music.md §11.6). The mixer does not read it.
    pub resume_fade: f32,
    /// KiB of the timed scores of every piece loaded at once (the music limits' `music_kib`;
    /// docs/design/music.md §11.4): what the web's worklet makes room for when it starts, its
    /// memory being fixed from then on. The mixer does not read it.
    pub music_kib: u32,
    /// How the desktop renders its streams ahead of the audio thread (the mix file's
    /// `[music.ahead]`). The mixer does not read it, nor the web.
    pub ahead: RenderAhead,
}

/// The streams rendered ahead of the audio clock on threads of their own (docs/dev/client.md
/// "Rendered ahead"): the mix file's `[music.ahead]`, read by the desktop's set-up thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderAhead {
    /// Seconds a stream is rendered ahead of what is heard; 0 renders it on the audio thread.
    pub lead: f32,
    /// Cores left to the rest of the game: a stream's voices are rendered on the others, on at
    /// least one thread.
    pub spare_cores: u32,
    /// And on at most this many.
    pub most_threads: u32,
}

impl RenderAhead {
    /// Nothing rendered ahead: every stream on the audio thread, as on the web.
    pub const OFF: RenderAhead = RenderAhead {
        lead: 0.0,
        spare_cores: 0,
        most_threads: 1,
    };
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

/// A thing that sounds for as long as it likes: music now, ambience later (docs/design/music.md
/// §11.1). Made by a [`StreamMaker`] on the host's set-up thread and moved, whole, to where the
/// audio is made; it never rides in a frame. The mixer holds it in a slot, under a gain of the
/// slot's own, on a bus.
pub trait Stream: Send {
    /// Whether its frames carry a rear pair (music's hall): four samples a frame, the
    /// front's left and right and then the rear's, for the mixer's rear plane (the surrounds,
    /// or folded into the ears: `audio/layout.rs`). Else two, the front's. The same for the
    /// stream's whole life; none by default.
    fn rears(&self) -> bool {
        false
    }
    /// Asked before its first frames of a stream that is rendered ahead, until it says yes: one short
    /// piece of the work that its next `frames` need, and whether they can now be had without a long
    /// wait. In a `hurry` it begins without what is not done yet, and says yes.
    fn ready(&mut self, _frames: usize, _hurry: bool) -> bool {
        true
    }
    /// Asked of a stream that is rendered ahead while none wants frames: one short piece of work that
    /// is late, and whether there was any.
    fn late_work(&mut self) -> bool {
        false
    }
    /// The next frames, interleaved ([`Stream::rears`] says how many samples a frame), at the
    /// device's rate: `out` is wholly written.
    /// It allocates nothing, frees nothing, locks nothing, and does no I/O when it is on the
    /// audio thread (the web's, and the desktop's with nothing rendered ahead); a stream the
    /// desktop renders ahead (`audio/ahead.rs`) is rendered on a thread of the set-up thread's,
    /// where it may wait for threads of its maker's own ([`StreamMaker::threads`]). Returns
    /// whether there is more to come; after `false` it is not asked again.
    fn render(&mut self, out: &mut [f32]) -> bool;
    /// A control of its maker's own (music: 0 is mono). Between two blocks, on the thread that
    /// renders it.
    fn set(&mut self, control: u16, value: f32);
    /// Where it has got to. Never called while `render` may be: on the thread that renders it,
    /// between two blocks, or once the stream has left the audio thread.
    fn mark(&self) -> Mark;
}

impl<T: Stream + ?Sized> Stream for Box<T> {
    fn rears(&self) -> bool {
        (**self).rears()
    }

    fn ready(&mut self, frames: usize, hurry: bool) -> bool {
        (**self).ready(frames, hurry)
    }

    fn late_work(&mut self) -> bool {
        (**self).late_work()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        (**self).render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        (**self).set(control, value);
    }

    fn mark(&self) -> Mark {
        (**self).mark()
    }
}

impl std::fmt::Debug for dyn Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stream")
    }
}

/// A stream's place, in its maker's own terms. The engine carries it from [`Stream::mark`] to
/// [`StreamMaker::play`] and does not read it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark(pub [u64; 2]);

/// Builds streams from pieces. Given to the host by the game when the host starts; lives on the
/// host's set-up thread and is called nowhere else.
pub trait StreamMaker: Send {
    /// Keeps a piece's bytes. Builds nothing yet.
    fn load(&mut self, piece: u32, bytes: &[u8]) -> Result<(), String>;
    /// The device's rate from now on. What was built for another rate is dropped; what was
    /// built for this one is kept (a reopening for a new layout times nothing again).
    fn open(&mut self, rate: u32);
    /// One bounded step of building `piece` for the open rate. The set-up thread takes what is
    /// waiting for it between two steps.
    fn build(&mut self, piece: u32) -> Step<()>;
    /// A stream of a built piece, from its start or from a mark.
    fn play(&mut self, piece: u32, resume: Option<Mark>) -> Option<Box<dyn Stream>>;
    /// The piece's bytes, and all built from them, are not needed again.
    fn forget(&mut self, piece: u32);
    /// How many threads a stream made from now on may render on: 1 unless the host renders
    /// its streams ahead of the audio thread, never on it. A thread the maker starts for its
    /// streams calls `start` first (the host's priority for a render thread). Nothing by
    /// default.
    fn threads(&mut self, threads: usize, start: fn()) {
        let _ = (threads, start);
    }
}

/// What a frame asks of the streams, client to host. Plain data, so that a frame keeps its
/// derives: no stream, box, or closure crosses, only numbers and one piece's bytes, once. A
/// host trusts none of it: a command that names a slot, a piece, a bus, or a kind it does not
/// have, or carries a number that is not finite, does nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum StreamCommand {
    /// A piece's bytes, once, when the content is ready; `kind` names its maker.
    Load {
        piece: u32,
        kind: u16,
        bytes: Arc<[u8]>,
    },
    /// The piece in `slot`, on `bus`, at the linear `gain`, faded in over `fade` seconds; what
    /// the slot played fades out over the same `fade`. From its start, or from `at`, a place
    /// in its maker's terms (a performance joined in the middle).
    Play {
        slot: u8,
        piece: u32,
        bus: u8,
        gain: f32,
        fade: f32,
        at: Option<Mark>,
    },
    /// The slot's gain moves to `gain` in a straight line over `over` seconds.
    Gain { slot: u8, gain: f32, over: f32 },
    /// A control of the slot's stream ([`Stream::set`]).
    Set { slot: u8, control: u16, value: f32 },
    /// The slot's stream fades out over `fade` seconds and leaves.
    Stop { slot: u8, fade: f32 },
    /// The piece is not played again: its maker lets it go.
    Forget { piece: u32 },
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
