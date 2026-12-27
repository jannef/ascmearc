//! The mixer: buffers and plays in, the device's frames out (docs/design/audio.md §6). It is
//! what an output's real-time callback runs, and it is written for that place: after
//! [`Mixer::new`] nothing here allocates, frees, locks, logs, or does work whose length
//! depends on anything but the block asked for and the few items handed to it
//! (`tests/audio_no_alloc.rs` runs a whole script of it under `assert_no_alloc`).
//!
//! ```text
//! a play: its buffer's planes × the 2×2 matrix of its gain, pan, and width ─▶ left, right
//!         its feed × gain × √½ ─────────────────────────────────────────────▶ the feed
//! a stream: its front × its gain ─▶ left, right; a hall's rear pair × its gain ─▶ the rear plane
//!   ─▶ its bus × the bus's level × ducking ─▶ the sum × master × focus × the speakers' fade
//!   ─▶ the layout's fold ─▶ the limiter ─▶ the device's channels, exact zeros in the rest
//! ```
//!
//! **Three doors in, two out**, one for each thread that talks to it (§2.3): [`Command`]s from
//! the host's thread (the levels, plays, a stop: plain values), [`Supply`]s from the set-up
//! thread (buffers and forgets), and [`Mixer::process`] from the device; back out, each item
//! with its name, [`Garbage`] for the set-up thread to free ([`Mixer::garbage`], and
//! [`Mixer::let_go`] when the mixer is done with) and the numbers of buffers asked for and not
//! held ([`Mixer::misses`]). The mixer owns no ring: an output moves items between its rings
//! and these calls. **It never drops a buffer**: what it lets go of leaves by a door, and what
//! a door cannot take stays in the mixer and is offered again.
//!
//! **Time is the frame count.** Everything that moves is a function of the frame's number or
//! is stepped once a frame (the ramps, the ducks, the limiter, the voices' positions), and
//! nothing reads a block's length. So a mix is the same samples, to the bit, however the
//! output cuts it into blocks, as long as each command arrives before the same frame; and
//! every time of the mix file and of a play is turned into frames at the device's rate, so the
//! same seconds are the same sound at every rate.
//!
//! **It trusts nothing.** A command with a number that is not finite or out of its range, a
//! bus or a buffer number that does not exist, a buffer of a shape no rendering has: each does
//! nothing and is counted ([`Counts`]); a finite gain or time past its ceiling is held at it.
//! The mixer's own numbers are held, not refused: a time of the mix file that is not finite,
//! or not above zero, is none.

use super::duck::{Duck, Ducks};
use super::layout::Layout;
use super::limiter::{LOOKAHEAD_MAX, Limiter, Limits};
use super::pool::{Head, Pool};
use super::ramp::{Ramp, frames};
use super::slots::{Left, STREAMS, Slots, Start};
use ascmearc_engine::{BUSES, MixParams, Play, Speakers, Stream};
use std::f32::consts::FRAC_1_SQRT_2;
use std::f64::consts::FRAC_PI_4;
use std::ops::Deref;

/// The most plays a mixer can be asked to sound at once.
pub const VOICES_MAX: usize = 64;

/// How many buffers a mixer's table holds: the ceiling of a sound set's buffers (the limits'
/// `buffers`, docs/design/audio.md §3.5), so any set the loader accepts fits. A buffer's
/// number in the set is its place in the table.
pub const TABLE: usize = 4096;

/// The device rates a mixer is made for, in Hz: every rate hardware offers (§6.5).
pub const RATES: (u32, u32) = (8000, 768_000);

/// The longest a play may wait for its start, in seconds.
pub const DELAY_MAX: f32 = 10.0;

/// The largest gain a play or a level may have (24 dB): a larger one is held at it.
pub const GAIN_MAX: f32 = 16.0;

/// How many missed buffers the mixer keeps for [`Mixer::misses`] between two calls.
pub const MISSES: usize = 64;

/// How many refused buffers the mixer can keep for [`Mixer::garbage`] at once.
pub const REFUSALS: usize = 16;

/// The largest cache of buffers, in megabytes at 48 000 Hz: the limits' ceiling for `cache_mb`.
pub const CACHE_MB_MAX: f32 = 256.0;

/// A megabyte, in bytes.
pub const MEGABYTE: f64 = 1_048_576.0;

/// The bytes of buffers an output holds at `rate` for the limits' `cache_mb` (counted at
/// 48 000 Hz, every plane counted, and scaled with the rate, so that the same seconds of sound
/// are held at every rate; docs/design/audio.md §2.6). The desktop's set-up thread holds this
/// much, and the web's worklet has a region of this size.
pub fn cache_bytes(cache_mb: f32, rate: u32) -> usize {
    let cache = f64::from(cache_mb.clamp(0.0, CACHE_MB_MAX)) * MEGABYTE;
    (cache * f64::from(rate) / 48000.0) as usize
}

/// The longest any time of the mix file may be, in seconds.
const TIME_MAX: f32 = 10.0;

/// Frames mixed in one go: the size of the mixer's own scratch memory. A longer block is made
/// in pieces of this, which changes no sample.
pub(super) const BLOCK: usize = 256;

// The mixer's own channels: left, right, the LFE feed, and the rear plane (`layout.rs`).
pub(super) use super::layout::INNER;

/// What the host's thread hands the mixer, between blocks: plain values, a frame's worth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// The mixer's numbers. Until the first of these, nothing plays.
    Mix(MixParams),
    /// The levels: the master's and each bus's, linear. Each moves to its new value over
    /// [`MixParams::smooth`].
    Levels { master: f32, buses: [f32; BUSES] },
    /// Fades the whole mix out (true) or back in (false), over [`MixParams::smooth`]: the
    /// host's window lost or got the focus.
    Hush(bool),
    /// The Speakers setting. A layout other than the one in use is taken between a fade out
    /// and a fade in, each over [`MixParams::smooth`], so it does not click.
    Speakers(Speakers),
    /// A play, in the seam's seconds: the mixer turns them into frames at its rate.
    Play(Play),
    /// Every play fades out over the steal fade.
    Stop,
}

/// What the set-up thread hands the mixer, between blocks: buffers, and the streams and what
/// they do, in each slot's order (docs/design/music.md §11.2).
#[derive(Debug)]
pub enum Supply<B, S = Box<dyn Stream>> {
    /// A rendering for an empty place of the table: `channels` (1 or 2) planes of samples, and
    /// the feed's plane last if `lfe`. The mixer keeps the handle until the number is
    /// forgotten and then hands it back ([`Mixer::garbage`]): it never drops it.
    Buffer {
        number: u32,
        channels: u8,
        lfe: bool,
        samples: B,
    },
    /// The number's buffer is not played again; it comes back once no voice reads it.
    Forget { number: u32 },
    /// A stream for `slot`, on `bus` at the linear `gain`, faded in over `fade` seconds; the
    /// slot's current stream fades out over the same `fade`. If both of the slot's places are
    /// taken, it is given back ([`Mixer::supply`]) to be offered again: the older of the two
    /// goes over the steal fade at once, so it waits no longer than that. The mixer hands the
    /// stream back when it is done with it ([`Garbage::Stream`]): it never drops it.
    Start {
        slot: u8,
        serial: u32,
        stream: S,
        bus: u8,
        gain: f32,
        fade: f32,
    },
    /// The slot's current stream's gain moves to `gain` in a straight line over `over` seconds.
    Gain { slot: u8, gain: f32, over: f32 },
    /// A control of the slot's current stream.
    Set { slot: u8, control: u16, value: f32 },
    /// The slot's current stream fades out over `fade` seconds and leaves.
    Stop { slot: u8, fade: f32 },
}

impl<B, S> Supply<B, S> {
    /// The stream slot it is for.
    pub fn slot(&self) -> Option<u8> {
        match self {
            Supply::Buffer { .. } | Supply::Forget { .. } => None,
            Supply::Start { slot, .. }
            | Supply::Gain { slot, .. }
            | Supply::Set { slot, .. }
            | Supply::Stop { slot, .. } => Some(*slot),
        }
    }
}

/// What the mixer lets go of, with its name, for the set-up thread to free.
#[derive(Debug, PartialEq)]
pub enum Garbage<B, S = Box<dyn Stream>> {
    /// A buffer forgotten (or held when the mixer let go of everything): its place in the
    /// table is free again.
    Buffer { number: u32, samples: B },
    /// A buffer the mixer did not take: its number is outside the table or its place was not
    /// free, or it has no frames or a shape no rendering has. Its place, if it has one, is as
    /// it was.
    Refused { number: u32, samples: B },
    /// A stream, with its slot, its serial, and how it left.
    Stream {
        slot: u8,
        serial: u32,
        left: Left,
        stream: S,
    },
}

/// What the mixer refused or could not do, since it was made. Each wraps rather than stops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Commands and supplies that did nothing: a number out of range or not finite, a buffer
    /// number or a bus that does not exist, a play before the mixer had its numbers.
    pub refused: u32,
    /// Plays the pool's rule dropped.
    pub dropped: u32,
    /// Plays of a buffer the table did not hold: each played nothing.
    pub missed: u32,
    /// Ducks not begun because [`DUCKS`](super::duck::DUCKS) were running.
    pub unducked: u32,
}

/// The mix file's numbers as the mixer uses them: frames, each within its range.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Numbers {
    steal_fade: u32,
    smooth: u32,
    duck_attack: u32,
    duck_release: u32,
    spares: [bool; BUSES],
}

/// A buffer's planes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Shape {
    /// Two channels, left then right; else one.
    stereo: bool,
    /// A last plane with the feed.
    lfe: bool,
    /// Frames in each plane.
    frames: usize,
}

/// One place of the table.
#[derive(Debug)]
struct Entry<B> {
    samples: Option<B>,
    shape: Shape,
    /// How many voices are playing it.
    users: u32,
    /// Forgotten: it plays no more, and leaves once `users` is 0.
    forgotten: bool,
    /// A play found it missing, and the miss is reported: it is not reported again until a
    /// buffer comes.
    reported: bool,
}

impl<B> Entry<B> {
    const fn empty() -> Entry<B> {
        Entry {
            samples: None,
            shape: Shape {
                stereo: false,
                lfe: false,
                frames: 0,
            },
            users: 0,
            forgotten: false,
            reported: false,
        }
    }

    fn held(&self) -> bool {
        self.samples.is_some() && !self.forgotten
    }
}

/// A play's part of a voice.
#[derive(Clone, Copy, Debug)]
struct Playing {
    number: u32,
    /// The next frame of the buffer; under zero while the delay runs.
    position: i64,
    /// The duck it begins as it starts; 1 for none.
    duck: f32,
    /// What its first and second planes are multiplied by for the left (`[0]`) and the right
    /// (`[1]`): its gain, pan, and width (§6.2). A mono buffer has no second plane.
    gains: [[f32; 2]; 2],
    /// What its feed is multiplied by.
    lfe: f32,
}

/// The mixer's working memory for one piece of a block.
#[derive(Debug)]
pub(super) struct Scratch {
    /// Each bus's sum: left, right, the feed, and the rear plane.
    buses: [[[f32; BLOCK]; INNER]; BUSES],
    /// Whether anything was put on the bus in this piece.
    used: [bool; BUSES],
    /// The buses' sum.
    sum: [[f32; BLOCK]; INNER],
}

impl Scratch {
    /// The bus's channels, silent if this is the piece's first use of it.
    pub(super) fn bus(&mut self, bus: u8, frames: usize) -> &mut [[f32; BLOCK]; INNER] {
        let index = usize::from(bus);
        if !self.used[index] {
            self.used[index] = true;
            for channel in &mut self.buses[index] {
                channel[..frames].fill(0.0);
            }
        }
        &mut self.buses[index]
    }
}

/// The mixer, over buffers of any handle `B` that reads as samples and streams of any handle `S`:
/// the desktop's are `Arc<[f32]>` (the set-up thread keeps the other reference, so nothing the
/// mixer lets go of is freed where it is) and `Box<dyn Stream>` (handed back whole, to be
/// freed by the set-up thread). Made on a thread that may allocate, then moved to where the
/// audio is made.
#[derive(Debug)]
pub struct Mixer<B, S = Box<dyn Stream>> {
    rate: u32,
    /// The device's channels.
    channels: usize,
    /// The device's own layout: what the Speakers setting `Auto` writes in.
    device: Layout,
    layout: Layout,
    /// A layout asked for, taken once the output has faded out.
    next: Option<Layout>,
    /// The speakers' fade: 1, or to 0 and back around a change of layout.
    switch: Ramp,
    /// Frames the output has been silent for while a layout waits: once the limiter holds
    /// nothing but silence, the layout changes.
    quiet: u32,
    /// Frames made since it was built.
    clock: u64,
    numbers: Option<Numbers>,
    table: Box<[Entry<B>]>,
    /// The forgotten places no voice reads any more, ready to leave: a stack.
    ready: Box<[u32]>,
    ready_count: usize,
    /// Buffers and streams it did not take, to hand back.
    refusals: [Option<Garbage<B, S>>; REFUSALS],
    /// Numbers of buffers missed, to report.
    missed: [u32; MISSES],
    missed_count: usize,
    /// Where [`Mixer::let_go`] is in the table.
    letting_go: usize,
    plays: Pool<Playing>,
    slots: Slots<S>,
    buses: [Ramp; BUSES],
    master: Ramp,
    /// 1, or on its way to 0 while the host's window is not focused.
    focus: Ramp,
    ducks: Ducks,
    limiter: Limiter<INNER>,
    scratch: Box<Scratch>,
    counts: Counts,
}

impl<B: Deref<Target = [f32]>, S: Stream> Mixer<B, S> {
    /// A mixer for a device at `rate` Hz with `channels` channels, with all the memory it will
    /// ever use; `None` for a rate outside [`RATES`] or no channels. It is silent until it is
    /// given its numbers ([`Command::Mix`]) and levels ([`Command::Levels`]): no number of the
    /// mix is written in code. Its layout is the channel count's guess until it is told the
    /// Speakers setting.
    pub fn new(rate: u32, channels: usize) -> Option<Mixer<B, S>> {
        Mixer::for_device(rate, channels, Layout::guess(channels))
    }

    /// A mixer as [`Mixer::new`] makes it, on a device whose own layout is `device` (what its
    /// system says its channels are: [`Layout::from_positions`]). A layout that names a slot
    /// the device does not have is the count's guess.
    pub fn for_device(rate: u32, channels: usize, device: Layout) -> Option<Mixer<B, S>> {
        if !(RATES.0..=RATES.1).contains(&rate) || channels == 0 {
            return None;
        }
        let device = if device.fits(channels) {
            device
        } else {
            Layout::guess(channels)
        };
        let open = Limits {
            ceiling: 1.0,
            lookahead: 0,
            release: 1,
        };
        Some(Mixer {
            rate,
            channels,
            device,
            layout: device,
            next: None,
            switch: Ramp::at(1.0),
            quiet: 0,
            clock: 0,
            numbers: None,
            table: (0..TABLE).map(|_| Entry::empty()).collect(),
            ready: vec![0; TABLE].into_boxed_slice(),
            ready_count: 0,
            refusals: [const { None }; REFUSALS],
            missed: [0; MISSES],
            missed_count: 0,
            letting_go: 0,
            plays: Pool::new(VOICES_MAX),
            slots: Slots::new(),
            buses: [Ramp::at(0.0); BUSES],
            master: Ramp::at(0.0),
            focus: Ramp::at(1.0),
            ducks: Ducks::default(),
            limiter: Limiter::new(rate, open),
            scratch: Box::new(Scratch {
                buses: [[[0.0; BLOCK]; INNER]; BUSES],
                used: [false; BUSES],
                sum: [[0.0; BLOCK]; INNER],
            }),
            counts: Counts::default(),
        })
    }

    /// The rate it mixes at: what buffers must be rendered for.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The device's channels: what a frame of [`Mixer::process`] is.
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// The layout it writes in now.
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Frames made since it was built.
    pub fn clock(&self) -> u64 {
        self.clock
    }

    /// How many frames late the mix comes out: the limiter's look-ahead.
    pub fn latency(&self) -> u32 {
        self.limiter.limits().lookahead
    }

    pub fn counts(&self) -> Counts {
        self.counts
    }

    /// How many voices hold a place: fading ones too.
    pub fn sounding(&self) -> usize {
        self.plays.voices().count()
    }

    /// How many streams the slots hold: fading and ended ones too, until they leave.
    pub fn streams(&self) -> usize {
        self.slots.held()
    }

    /// Does what the host's thread said.
    pub fn command(&mut self, command: Command) {
        match command {
            Command::Mix(mix) => self.set_mix(&mix),
            Command::Levels { master, buses } => self.set_levels(master, &buses),
            Command::Hush(hushed) => {
                let frames = self.numbers.map_or(0, |numbers| numbers.smooth);
                self.focus.aim(if hushed { 0.0 } else { 1.0 }, frames);
            }
            Command::Speakers(speakers) => self.set_speakers(speakers),
            Command::Play(play) => self.play(play),
            Command::Stop => {
                let fade = self.numbers.map_or(0, |numbers| numbers.steal_fade);
                for voice in self.plays.voices_mut() {
                    voice.leave(fade);
                }
            }
        }
    }

    /// Whether [`Mixer::supply`] can take anything now: it has room to keep a buffer it would
    /// refuse. An output takes from its ring from the set-up thread only while this holds.
    pub fn can_supply(&self) -> bool {
        self.refusals.iter().any(Option::is_none)
    }

    /// Does what the set-up thread said. A buffer or a stream it does not take is kept, to be
    /// handed back by [`Mixer::garbage`]; if there is no room to keep it ([`Mixer::can_supply`]
    /// was false), it is given back here, untouched, for the output to offer again. A start for
    /// a slot whose two places are taken is given back too ([`Supply::Start`]): the output
    /// offers it again before anything behind it.
    pub fn supply(&mut self, supply: Supply<B, S>) -> Result<(), Supply<B, S>> {
        match supply {
            Supply::Buffer {
                number,
                channels,
                lfe,
                samples,
            } => {
                let planes = usize::from(channels) + usize::from(lfe);
                let fits = matches!(channels, 1 | 2)
                    && !samples.is_empty()
                    && samples.len().is_multiple_of(planes);
                match self.table.get_mut(number as usize) {
                    Some(entry) if fits && entry.samples.is_none() => {
                        *entry = Entry {
                            shape: Shape {
                                stereo: channels == 2,
                                lfe,
                                frames: samples.len() / planes,
                            },
                            samples: Some(samples),
                            ..Entry::empty()
                        };
                    }
                    _ => {
                        let Some(place) = self.refusals.iter_mut().find(|place| place.is_none())
                        else {
                            return Err(Supply::Buffer {
                                number,
                                channels,
                                lfe,
                                samples,
                            });
                        };
                        *place = Some(Garbage::Refused { number, samples });
                        self.refuse();
                    }
                }
            }
            Supply::Forget { number } => match self.table.get_mut(number as usize) {
                Some(entry) if entry.held() => {
                    entry.forgotten = true;
                    if entry.users == 0 {
                        self.ready[self.ready_count] = number;
                        self.ready_count += 1;
                    }
                }
                _ => self.refuse(),
            },
            Supply::Start {
                slot,
                serial,
                stream,
                bus,
                gain,
                fade,
            } => return self.start(slot, serial, stream, bus, gain, fade),
            Supply::Gain { slot, gain, over } => match self.slot(slot) {
                Some(slot) if gain_ok(gain) && time_ok(over) => {
                    let over = self.time(over);
                    self.slots.gain(slot, gain.min(GAIN_MAX), over);
                }
                _ => self.refuse(),
            },
            Supply::Set {
                slot,
                control,
                value,
            } => match self.slot(slot) {
                Some(slot) if value.is_finite() => self.slots.set(slot, control, value),
                _ => self.refuse(),
            },
            Supply::Stop { slot, fade } => match self.slot(slot) {
                Some(slot) if time_ok(fade) => {
                    let fade = self.time(fade);
                    self.slots.stop(slot, fade);
                }
                _ => self.refuse(),
            },
        }
        Ok(())
    }

    /// A slot's index, if it has one.
    fn slot(&self, slot: u8) -> Option<usize> {
        Some(usize::from(slot)).filter(|&slot| slot < STREAMS)
    }

    /// Seconds of a fade as frames at the mixer's rate, held at the longest time.
    fn time(&self, seconds: f32) -> u32 {
        frames(seconds, self.rate).min(frames(TIME_MAX, self.rate))
    }

    /// [`Supply::Start`]. It is taken before the mixer has its numbers, which may come in the
    /// same block (a stream resumed on a device just opened): it sounds once they come.
    fn start(
        &mut self,
        slot: u8,
        serial: u32,
        stream: S,
        bus: u8,
        gain: f32,
        fade: f32,
    ) -> Result<(), Supply<B, S>> {
        let fits = usize::from(bus) < BUSES && gain_ok(gain) && time_ok(fade);
        let Some(index) = self.slot(slot).filter(|_| fits) else {
            let Some(place) = self.refusals.iter_mut().find(|place| place.is_none()) else {
                return Err(Supply::Start {
                    slot,
                    serial,
                    stream,
                    bus,
                    gain,
                    fade,
                });
            };
            *place = Some(Garbage::Stream {
                slot,
                serial,
                left: Left::Refused,
                stream,
            });
            self.refuse();
            return Ok(());
        };
        let start = Start {
            slot: index,
            serial,
            stream,
            bus,
            gain: gain.min(GAIN_MAX),
            fade: self.time(fade),
        };
        let steal = self.numbers.map_or(0, |numbers| numbers.steal_fade);
        self.slots
            .start(start, steal)
            .map_err(|start| Supply::Start {
                slot,
                serial,
                stream: start.stream,
                bus,
                gain,
                fade,
            })
    }

    /// Keeps an item the garbage door gave back that is not the one it was offered (a sink
    /// that breaks its word): as a refusal, or, with no room, forgotten, which frees nothing
    /// here.
    fn keep(&mut self, item: Garbage<B, S>) {
        match self.refusals.iter_mut().find(|place| place.is_none()) {
            Some(place) => *place = Some(item),
            None => std::mem::forget(item),
        }
    }

    /// Hands what is ready to leave to `sink`, each item with its name: the buffers and streams
    /// it refused, then the streams that have faded out or ended, then the forgotten buffers no
    /// voice reads any more. An item `sink` gives back (its ring is full) stays in the mixer,
    /// not sounding and not playable, and is offered again at the next call; nothing after it
    /// is offered before it. The work is the items handed, and the slots' few places.
    pub fn garbage(&mut self, mut sink: impl FnMut(Garbage<B, S>) -> Result<(), Garbage<B, S>>) {
        for place in &mut self.refusals {
            let Some(item) = place.take() else {
                continue;
            };
            if let Err(back) = sink(item) {
                *place = Some(back);
                return;
            }
        }
        while let Some((slot, index)) = self.slots.next(false) {
            let Some((serial, left, stream)) = self.slots.take(slot, index) else {
                break;
            };
            let item = Garbage::Stream {
                slot: slot as u8,
                serial,
                left,
                stream,
            };
            match sink(item) {
                Ok(()) => {}
                Err(Garbage::Stream {
                    serial,
                    left,
                    stream,
                    ..
                }) => {
                    self.slots.put_back(slot, index, serial, left, stream);
                    return;
                }
                Err(other) => {
                    self.keep(other);
                    return;
                }
            }
        }
        while let Some(&number) = self.ready[..self.ready_count].last() {
            let entry = &mut self.table[number as usize];
            let Some(samples) = entry.samples.take() else {
                self.ready_count -= 1;
                continue;
            };
            match sink(Garbage::Buffer { number, samples }) {
                Ok(()) => {
                    *entry = Entry::empty();
                    self.ready_count -= 1;
                }
                Err(Garbage::Buffer { samples, .. } | Garbage::Refused { samples, .. }) => {
                    entry.samples = Some(samples);
                    return;
                }
                Err(other) => {
                    // The entry stays as it was taken: forgotten, with nothing to hand.
                    self.keep(other);
                    return;
                }
            }
        }
    }

    /// Reports each buffer a play missed since the last call to `sink`, once a buffer: a number
    /// is reported again only after a buffer has come under it. A report `sink` refuses (its
    /// ring is full) is dropped, and the next play of that buffer reports it again.
    pub fn misses(&mut self, mut sink: impl FnMut(u32) -> bool) {
        for &number in &self.missed[..self.missed_count] {
            if !sink(number) {
                self.table[number as usize].reported = false;
            }
        }
        self.missed_count = 0;
    }

    /// Lets go of everything it holds, one item a call, each with its name; `None` once it
    /// holds nothing: what it refused, the streams (each as it was: current, leaving, ended),
    /// and the buffers. Every voice stops at once (this is for a mixer whose device has
    /// closed: the callback's state calls it until `None` in its `Drop`).
    pub fn let_go(&mut self) -> Option<Garbage<B, S>> {
        if self.letting_go == 0 {
            for place in self.plays.places() {
                *place = None;
            }
            self.ready_count = 0;
            self.missed_count = 0;
        }
        if let Some(place) = self.refusals.iter_mut().find(|place| place.is_some()) {
            return place.take();
        }
        if let Some((slot, index)) = self.slots.next(true)
            && let Some((serial, left, stream)) = self.slots.take(slot, index)
        {
            return Some(Garbage::Stream {
                slot: slot as u8,
                serial,
                left,
                stream,
            });
        }
        while self.letting_go < TABLE {
            let number = self.letting_go;
            self.letting_go += 1;
            let entry = &mut self.table[number];
            if let Some(samples) = entry.samples.take() {
                *entry = Entry::empty();
                return Some(Garbage::Buffer {
                    number: number as u32,
                    samples,
                });
            }
        }
        self.letting_go = 0;
        None
    }

    /// Makes the next frames: `out` is interleaved, [`Mixer::channels`] samples a frame, and is
    /// wholly overwritten (samples past the last whole frame are silence).
    pub fn process(&mut self, out: &mut [f32]) {
        let channels = self.channels;
        let whole = out.len() / channels * channels;
        let (out, rest) = out.split_at_mut(whole);
        rest.fill(0.0);
        let frames = whole / channels;
        let mut done = 0;
        while done < frames {
            let mut count = (frames - done).min(BLOCK);
            // Up to the next start of a play that ducks, so that its duck begins on it.
            for voice in self.plays.voices() {
                match usize::try_from(-voice.body.position) {
                    Ok(wait) if wait > 0 && voice.body.duck < 1.0 => count = count.min(wait),
                    _ => {}
                }
            }
            self.mix(&mut out[done * channels..(done + count) * channels], count);
            done += count;
            self.clock += count as u64;
        }
    }

    fn refuse(&mut self) {
        self.counts.refused = self.counts.refused.wrapping_add(1);
    }

    fn set_mix(&mut self, mix: &MixParams) {
        let time = |seconds: f32| frames(seconds, self.rate).min(frames(TIME_MAX, self.rate));
        self.numbers = Some(Numbers {
            steal_fade: time(mix.steal_fade),
            smooth: time(mix.smooth),
            duck_attack: time(mix.duck_attack).max(1),
            duck_release: time(mix.duck_release).max(1),
            spares: mix.spares,
        });
        self.plays.set_limit(mix.voices as usize);
        self.limiter.set(Limits {
            ceiling: mix.limiter_ceiling,
            lookahead: frames(mix.limiter_lookahead, self.rate)
                .min(frames(LOOKAHEAD_MAX, self.rate)),
            release: time(mix.limiter_release),
        });
    }

    fn set_levels(&mut self, master: f32, buses: &[f32; BUSES]) {
        let frames = self.numbers.map_or(0, |numbers| numbers.smooth);
        let mut refused = false;
        let mut aim = |ramp: &mut Ramp, gain: f32| {
            if gain_ok(gain) {
                ramp.aim(gain.min(GAIN_MAX), frames);
            } else {
                refused = true;
            }
        };
        aim(&mut self.master, master);
        for (ramp, &gain) in self.buses.iter_mut().zip(buses) {
            aim(ramp, gain);
        }
        if refused {
            self.refuse();
        }
    }

    fn set_speakers(&mut self, speakers: Speakers) {
        let layout = Layout::choose(speakers, self.channels, self.device);
        let Some(numbers) = self.numbers else {
            // Nothing sounds yet: nothing to fade.
            self.layout = layout;
            self.next = None;
            return;
        };
        if layout == self.layout {
            if self.next.take().is_some() {
                self.switch.aim(1.0, numbers.smooth);
            }
            return;
        }
        self.next = Some(layout);
        self.quiet = 0;
        self.switch.aim(0.0, numbers.smooth);
    }

    fn play(&mut self, play: Play) {
        let Some(numbers) = self.numbers else {
            return self.refuse();
        };
        let Some((left, right)) = pan(play.pan) else {
            return self.refuse();
        };
        let number = play.buffer as usize;
        if number >= TABLE
            || !gain_ok(play.gain)
            || !play.width.is_finite()
            || usize::from(play.bus) >= BUSES
            || !(0.0..=DELAY_MAX).contains(&play.delay)
            || !play.duck.is_finite()
        {
            return self.refuse();
        }
        let entry = &mut self.table[number];
        if !entry.held() {
            self.counts.missed = self.counts.missed.wrapping_add(1);
            if !entry.reported && self.missed_count < MISSES {
                entry.reported = true;
                self.missed[self.missed_count] = play.buffer;
                self.missed_count += 1;
            }
            return;
        }
        let gain = play.gain.min(GAIN_MAX);
        let (left, right) = (gain * left, gain * right);
        let gains = if entry.shape.stereo {
            // The mid kept, the side times the width, then the pan (§6.2).
            let width = play.width.clamp(0.0, 1.0);
            let (near, far) = ((1.0 + width) * 0.5, (1.0 - width) * 0.5);
            [[near * left, far * left], [far * right, near * right]]
        } else {
            [[left, 0.0], [right, 0.0]]
        };
        let head = Head {
            group: play.group,
            priority: play.priority,
            gain,
            bus: play.bus,
        };
        let body = Playing {
            number: play.buffer,
            position: -i64::from(frames(play.delay, self.rate)),
            duck: play.duck.clamp(0.0, 1.0),
            gains,
            lfe: gain * FRAC_1_SQRT_2,
        };
        match (self.plays).admit(head, play.instances, body, numbers.steal_fade) {
            Some(_) => self.table[number].users += 1,
            None => self.counts.dropped = self.counts.dropped.wrapping_add(1),
        }
    }

    /// Makes `count` frames, at most [`BLOCK`], into `out`, with no ducking play starting
    /// after the first.
    fn mix(&mut self, out: &mut [f32], count: usize) {
        let Some(numbers) = self.numbers else {
            // No numbers yet: nothing sounds, and nothing is in the limiter to come out.
            out.fill(0.0);
            return;
        };
        let scratch = &mut *self.scratch;
        scratch.used = [false; BUSES];
        self.ducks.retire(self.clock);

        // The plays.
        for place in self.plays.places() {
            let Some(voice) = place else { continue };
            let number = voice.body.number as usize;
            let entry = &self.table[number];
            let shape = entry.shape;
            let samples = entry.samples.as_deref().unwrap_or(&[]);
            let length = if samples.is_empty() { 0 } else { shape.frames };
            // Where in this piece its first frame falls, if it has not begun.
            let waiting = voice.body.position <= 0;
            let wait = usize::try_from(-voice.body.position).unwrap_or(0);
            // One told to go before it began never begins.
            let mut ended = voice.gone() || (voice.leaving() && waiting);
            if !ended && wait < count {
                if voice.body.position == 0 && voice.body.duck < 1.0 {
                    let begun = self.ducks.begin(Duck {
                        bus: voice.head.bus,
                        depth: voice.body.duck,
                        start: self.clock,
                        attack: numbers.duck_attack,
                        release: numbers.duck_release,
                    });
                    if !begun {
                        self.counts.unducked = self.counts.unducked.wrapping_add(1);
                    }
                }
                let from = usize::try_from(voice.body.position)
                    .unwrap_or(0)
                    .min(length);
                let run = (count - wait).min(length - from);
                let plane = |index: usize| &samples[index * length + from..][..run];
                let first = plane(0);
                let second = if shape.stereo { plane(1) } else { first };
                let feed = shape.lfe.then(|| plane(usize::from(shape.stereo) + 1));
                let [to_left, to_right] = voice.body.gains;
                let lfe = voice.body.lfe;
                let [left, right, low, ..] = scratch.bus(voice.head.bus, count);
                for frame in 0..run {
                    let fade = voice.fade();
                    let one = first[frame] * fade;
                    let at = wait + frame;
                    if shape.stereo {
                        let two = second[frame] * fade;
                        left[at] += one * to_left[0] + two * to_left[1];
                        right[at] += one * to_right[0] + two * to_right[1];
                    } else {
                        left[at] += one * to_left[0];
                        right[at] += one * to_right[0];
                    }
                    if let Some(feed) = feed {
                        low[at] += feed[frame] * fade * lfe;
                    }
                }
                ended = voice.gone() || from + run >= length;
            }
            voice.body.position += count as i64;
            if ended {
                *place = None;
                let entry = &mut self.table[number];
                entry.users = entry.users.saturating_sub(1);
                if entry.forgotten && entry.users == 0 {
                    self.ready[self.ready_count] = number as u32;
                    self.ready_count += 1;
                }
            }
        }

        // The streams.
        self.slots.mix(count, scratch);

        // The buses, each under its level and the ducks, into the sum.
        let sum = &mut scratch.sum;
        for channel in sum.iter_mut() {
            channel[..count].fill(0.0);
        }
        let ducking = !self.ducks.idle();
        for (bus, level) in self.buses.iter_mut().enumerate() {
            if !scratch.used[bus] {
                level.skip(count as u32);
                continue;
            }
            let channels = &scratch.buses[bus];
            let ducked = ducking && !numbers.spares[bus];
            for frame in 0..count {
                let mut gain = level.advance();
                if ducked {
                    gain *= self.ducks.gain(bus as u8, self.clock + frame as u64);
                }
                for (sum, channel) in sum.iter_mut().zip(channels) {
                    sum[frame] += channel[frame] * gain;
                }
            }
        }

        // The master, the focus fade, and the speakers' fade; the layout; the limiter.
        let look = self.limiter.limits().lookahead;
        for (frame, device) in out.chunks_exact_mut(self.channels).enumerate() {
            let switch = self.switch.advance();
            let gain = self.master.advance() * self.focus.advance() * switch;
            let inner = sum.each_ref().map(|channel| channel[frame] * gain);
            let limited = self.limiter.frame(self.layout.fold(inner));
            self.layout.write(limited, device);
            // A new layout once the limiter holds nothing but silence, so that nothing of the
            // old one comes out in the new one's channels.
            if let Some(next) = self.next
                && switch == 0.0
            {
                self.quiet += 1;
                if self.quiet > look {
                    self.layout = next;
                    self.next = None;
                    self.quiet = 0;
                    self.switch.aim(1.0, numbers.smooth);
                }
            }
        }
    }
}

/// Whether `gain` is a gain a voice or a level can have.
fn gain_ok(gain: f32) -> bool {
    gain.is_finite() && gain >= 0.0
}

/// A stream's fade or ramp time, in seconds: finite and not negative (a start's, a gain's, and
/// a stop's alike).
fn time_ok(seconds: f32) -> bool {
    seconds.is_finite() && seconds >= 0.0
}

/// A pan's two gains, constant-power (§6.2): with `θ = (pan + 1) π / 4`, the left is `cos θ`
/// and the right `sin θ`. Each side is computed from its own end, as `cos` and `sin` of the
/// angle from the nearer end, so a pan and its mirror are the same two numbers swapped, to the
/// bit: the ends are exactly 1 and 0, and the middle is `√½` in both ears. A pan past an end is
/// that end; one that is not finite is none.
fn pan(pan: f32) -> Option<(f32, f32)> {
    if !pan.is_finite() {
        return None;
    }
    let pan = f64::from(pan.clamp(-1.0, 1.0));
    if pan == 0.0 {
        return Some((FRAC_1_SQRT_2, FRAC_1_SQRT_2));
    }
    let angle = (1.0 - pan.abs()) * FRAC_PI_4;
    let (near, far) = (libm::cos(angle) as f32, libm::sin(angle) as f32);
    Some(if pan < 0.0 { (near, far) } else { (far, near) })
}
