//! The sound a frame carries (docs/design/audio.md §2.4): **buffers** (one rendering of a sound
//! each: mono samples at the device's rate, which the client made with the synthesiser) and
//! **plays** ("that buffer, now, this loud, this far left"), with the levels and the mixer's
//! numbers. A host mixes them (`audio::Mixer` behind the engine's `audio` feature; a browser's
//! own nodes on the web) and knows nothing else: no sound definition, no rule, no event of the
//! game, no decibel, no setting.
//!
//! Linear gains and plain numbers cross. A host trusts none of them: a play that names no
//! buffer it holds, or carries a number that is not finite, plays nothing.
//!
//! No [`Frame`](super::Frame) carries an [`Audio`] yet: the field is added in the change that
//! makes a host read it (the frame's rule, `docs/dev/client.md` "The frame").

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
/// Music: streaming voices (`audio::stream`), never a buffer.
pub const BUS_MUSIC: u8 = 5;
/// Ambience: streaming voices, and sparse one-shot buffers over them.
pub const BUS_AMBIENCE: u8 = 6;

/// A frame's sound, client to host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Audio {
    /// The levels, every frame.
    pub params: AudioParams,
    /// The mixer's numbers, when they changed. A host plays nothing until it has them.
    pub mix: Option<MixParams>,
    /// The buffers rendered since the last frame: moved to the host, never copied.
    pub buffers: Vec<Buffer>,
    /// The ids of buffers the client dropped from its cache: the host frees them once nothing
    /// plays them.
    pub forget: Vec<u32>,
    /// The sounds that start within this frame.
    pub plays: Vec<Play>,
    /// Fade every play out now (the run was left). Streaming voices are not plays and go on.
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
}

/// The mixer's numbers (the content's mix file, in seconds and linear gains). A host holds each
/// within its own range, so no number here can ask for unbounded work or memory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MixParams {
    /// The most plays that sound at once.
    pub voices: u32,
    /// The most streaming voices that sound at once (music and ambience: notes, not tracks).
    pub streams: u32,
    /// Seconds a voice that gives way takes to fade out. It is never cut.
    pub steal_fade: f32,
    /// Seconds a changed level (the master, a bus, the focus fade) takes to arrive.
    pub smooth: f32,
    /// Seconds the other buses take to go down to a play's [`Play::duck`], from its start.
    pub duck_attack: f32,
    /// Seconds they take to come back, after that.
    pub duck_release: f32,
    /// Which buses a duck holds down. A play never ducks its own bus.
    pub ducked: [bool; BUSES],
    /// The limiter's ceiling: the largest sample that leaves the mixer, linear, at most 1.
    pub limiter_ceiling: f32,
    /// Seconds the limiter looks ahead, which is also how late the whole mix comes out.
    pub limiter_lookahead: f32,
    /// Seconds the limiter takes to let go of a full reduction.
    pub limiter_release: f32,
}

/// One rendering of a sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Buffer {
    /// The client's name for it, which [`Play::buffer`] and [`Audio::forget`] use. A buffer
    /// sent under an id the host holds replaces that one.
    pub id: u32,
    /// Mono samples at the device's rate. A buffer that is empty, or holds a sample that is
    /// not finite, is refused.
    pub samples: Vec<f32>,
}

/// One sound starting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    /// The buffer's id.
    pub buffer: u32,
    /// Seconds after this frame at which it starts: under one frame long.
    pub delay: f32,
    /// Linear gain.
    pub gain: f32,
    /// −1 is left, 1 is right, 0 the middle (and what mono output sends).
    pub pan: f32,
    /// The bus it sounds on: under [`BUSES`].
    pub bus: u8,
    /// Which play gives way when there are too many: the lowest goes first.
    pub priority: u8,
    /// The sound it is a rendering of: what [`Play::instances`] counts.
    pub group: u32,
    /// The most plays of this group that sound at once.
    pub instances: u8,
    /// The linear gain the ducked buses are held at while it starts; 1 ducks nothing.
    pub duck: f32,
}
