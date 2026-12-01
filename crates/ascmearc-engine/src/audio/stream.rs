//! Streaming voices: sound that is made while it plays, for what has no end to render
//! beforehand (music, ambience; docs/design/audio.md §2.5, §15). A streaming voice is the
//! synthesiser's own [`Voice`], run inside the mixer's callback.
//!
//! # The contract a sequencer writes to
//!
//! Nothing here is a sequencer; this is what one is given.
//!
//! - **The clock.** The mixer counts the frames it has made since it was built
//!   ([`Mixer::clock`](super::Mixer::clock)); that count is the only time there is. A
//!   sequencer reads it (the output publishes it after every block) and writes every event's
//!   [`StreamEvent::at`] against it. An event is applied **on its frame, to the sample**,
//!   wherever a block's edge falls: the same events give the same samples in any cut into
//!   blocks.
//! - **Look-ahead.** A sequencer stays ahead of the clock by more than the longest stretch it
//!   may be kept from running, and hands its events over in the order of their frames through
//!   a lock-free single-producer queue. The callback moves them into the mixer's own queue
//!   ([`Mixer::stream`](super::Mixer::stream)) while that has room
//!   ([`Mixer::stream_room`](super::Mixer::stream_room): [`QUEUE`] events).
//! - **Late is now, and counted.** An event whose frame has passed is applied on the next
//!   frame made, and [`Counts::late`](super::Counts::late) goes up: music that is late is
//!   still played, since dropping a note-on would leave its part silent for the note's
//!   length. Events are applied in the order they were handed over, so one that is out of
//!   order waits for those before it and is late by that much.
//! - **A note is a voice.** [`Change::Start`] carries a [`Voice`] made by the sequencer's
//!   thread ([`Voice::new`] allocates nothing, but it validates, which is work the callback is
//!   spared): the patch already transposed, its length the note's. The voice plays from its
//!   first sample on the event's frame and frees its place when it has made its last, so a
//!   note needs no "off". It can be minutes long: the mixer holds no limit on a voice's length.
//! - **Levels move in lines.** A voice sounds at `its samples × its level × its track's level`,
//!   and both levels are ramps: [`Change::Level`] and [`Change::Track`] send one to a new gain
//!   in `over` equal steps from wherever it is, the first step on the event's frame, so it is
//!   there on frame `at + over − 1`. A slow swell is one event; a curve (an equal-power
//!   crossfade of two tracks) is a few, end to end. No level ever jumps unless an event asks
//!   for it with a ramp of no frames.
//! - **Keys.** A sequencer names its voices with [`Start::key`] and later events reach every
//!   sounding voice of that key. Keys need not be unique: one key for a note addresses the
//!   note, one for a part addresses the part (a section's swell is then one event).
//! - **Tracks.** [`TRACKS`] levels, each over the voices started on it: what a crossfade of
//!   two pieces, or holding the music down under a stinger, moves. A track's level stays as it
//!   was left; nothing resets it.
//! - **Buses.** A voice sounds on the bus it names
//!   ([`BUS_MUSIC`](crate::frontend::BUS_MUSIC), [`BUS_AMBIENCE`](crate::frontend::BUS_AMBIENCE)),
//!   under that bus's level and the master, ducked as that bus is, and limited with
//!   everything else.
//! - **Too many notes.** Streaming voices have a pool of their own
//!   ([`MixParams::streams`](crate::frontend::MixParams::streams), at most [`STREAMS_MAX`]),
//!   so music never takes a sound effect's voice nor gives one up. It follows the same rule
//!   (`pool.rs`): `group` and `instances` bound a part's polyphony (one instance is a
//!   monophonic part, each note fading the last out over the steal fade), and `priority` says
//!   which notes go first when the pool is full (a melody over its accompaniment).
//!
//! # How many
//!
//! [`STREAMS_MAX`] is 96 and the mix file's `streams` is meant to be 48. A place is held by a
//! note from its start to the end of its release, so a legato line holds two. An orchestral
//! reduction of the size the title music needs (the *Rheingold* prelude) is a pedal of two or
//! three voices, eight horn parts entering in canon (sixteen with their overlaps), and three
//! or four string and woodwind figures of moving notes (eight to twenty): about forty at its
//! fullest, which 48 holds with room and 96 holds doubled.
//!
//! The ceiling is what bounds the callback's work and the mixer's memory. Measured with the
//! oscillators as they are now (a release build on an M-series laptop, 48 kHz): 48 voices of
//! four layers each take 3.8 % of one core, of one layer 1.5 %; so the ceiling's 96 at four
//! layers is under 8 %, 0.4 ms of a 5.3 ms block. A [`Voice`] is 5 kB by value, so the pool's
//! places are 1 MB and the queue's events 1.3 MB, made once. The synthesiser's filter is
//! still to come, and the numbers are measured again with it.

use ascmearc_synth::Voice;

/// The most streaming voices a mixer can be asked to sound at once.
pub const STREAMS_MAX: usize = 96;

/// How many track levels there are.
pub const TRACKS: usize = 4;

/// How many events the mixer holds that are not yet due.
pub const QUEUE: usize = 256;

/// Something a sequencer wants done on a frame of the mixer's clock.
#[derive(Clone, Debug)]
pub struct StreamEvent {
    /// The frame it is done on.
    pub at: u64,
    pub change: Change,
}

/// What is done.
// A `Start` is far larger than the rest, and stays inline: a box would be memory the audio
// thread has to free.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum Change {
    /// A voice starts.
    Start(Start),
    /// The level of every voice of `key` goes to `gain` over `over` frames.
    Level { key: u32, gain: f32, over: u32 },
    /// Every voice of `key` fades to nothing over `over` frames and frees its place. For a
    /// note cut short; one left alone ends by itself.
    End { key: u32, over: u32 },
    /// The level of `track` goes to `gain` over `over` frames.
    Track { track: u8, gain: f32, over: u32 },
    /// Every streaming voice fades to nothing over `over` frames and frees its place.
    Silence { over: u32 },
}

/// A streaming voice starting.
#[derive(Clone, Debug)]
pub struct Start {
    /// The sequencer's name for it.
    pub key: u32,
    /// What it plays: made at the mixer's rate ([`Mixer::rate`](super::Mixer::rate)).
    pub voice: Voice,
    /// The bus it sounds on.
    pub bus: u8,
    /// The track whose level it is under: below [`TRACKS`].
    pub track: u8,
    /// The level it starts at, linear.
    pub gain: f32,
    /// −1 is left, 1 is right. Fixed for the voice's life.
    pub pan: f32,
    /// As a play's (`pool.rs`).
    pub priority: u8,
    pub group: u32,
    pub instances: u8,
}

/// The events that are not yet due, in the order they came: a ring made once.
#[derive(Clone, Debug)]
pub struct Queue {
    events: Box<[Option<StreamEvent>]>,
    first: usize,
    count: usize,
}

impl Default for Queue {
    fn default() -> Queue {
        Queue {
            events: (0..QUEUE).map(|_| None).collect(),
            first: 0,
            count: 0,
        }
    }
}

impl Queue {
    /// How many more events it takes.
    pub fn room(&self) -> usize {
        self.events.len() - self.count
    }

    /// Adds an event at the end, unless it is full.
    pub fn push(&mut self, event: StreamEvent) -> bool {
        if self.room() == 0 {
            return false;
        }
        let place = (self.first + self.count) % self.events.len();
        self.events[place] = Some(event);
        self.count += 1;
        true
    }

    /// The frame of the first event.
    pub fn next_at(&self) -> Option<u64> {
        self.events[self.first].as_ref().map(|event| event.at)
    }

    /// Takes the first event if its frame is `clock` or before.
    pub fn pop_due(&mut self, clock: u64) -> Option<StreamEvent> {
        if self.next_at()? > clock {
            return None;
        }
        let event = self.events[self.first].take();
        self.first = (self.first + 1) % self.events.len();
        self.count -= 1;
        event
    }
}
