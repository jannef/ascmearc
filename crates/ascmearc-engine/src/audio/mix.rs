//! The mixer: commands in, stereo frames out (docs/design/audio.md §6). It is what an output's
//! real-time callback runs, and it is written for that place: after [`Mixer::new`] nothing
//! here allocates, frees, locks, logs, or does work whose length depends on anything but the
//! block asked for (`tests/audio_no_alloc.rs` runs a whole script of it under
//! `assert_no_alloc`).
//!
//! ```text
//! a play:   buffer × gain × pan ─┐
//! a stream: voice × level × track × pan ─┴▶ its bus × the bus's level × ducking
//!                                           ─▶ the sum × master × focus ─▶ limiter ─▶ out
//! ```
//!
//! **Time is the frame count.** Everything that moves is a function of the frame's number or
//! is stepped once a frame (the ramps, the ducks, the limiter, the voices' positions), and
//! nothing reads a block's length. So a mix is the same samples, to the bit, however the
//! output cuts it into blocks, as long as each command arrives before the same frame; and
//! every time of the mix file is turned into frames at the device's rate, so the same seconds
//! are the same sound at every rate.
//!
//! **It trusts nothing.** A command with a number that is not finite or out of its range, a
//! bus or a slot that does not exist, a play of a buffer it does not hold: each does nothing
//! and is counted ([`Counts`]).

use super::duck::{Duck, Ducks};
use super::limiter::{LOOKAHEAD_MAX, Limiter, Limits};
use super::pool::{Head, Pool};
use super::ramp::{Ramp, frames};
use super::stream::{Change, Queue, STREAMS_MAX, Start, StreamEvent, TRACKS};
use crate::frontend::{BUSES, MixParams};
use std::f64::consts::FRAC_PI_4;

/// The most plays a mixer can be asked to sound at once.
pub const VOICES_MAX: usize = 64;

/// How many buffers a mixer holds: the slots of its table.
pub const SLOTS: usize = 4096;

/// The longest a play may wait for its start, in seconds.
pub const DELAY_MAX: f32 = 10.0;

/// The longest any time of the mix file may be, in seconds.
const TIME_MAX: f32 = 10.0;

/// Frames mixed in one go: the size of the mixer's own scratch memory. A longer block is made
/// in pieces of this, which changes no sample.
const BLOCK: usize = 256;

/// The device rates a mixer is made for: the synthesiser's own range.
const RATES: (u32, u32) = (8000, 192_000);

/// What an output hands the mixer, between blocks.
#[derive(Debug)]
pub enum Command {
    /// The mixer's numbers. Until the first of these, nothing plays.
    Mix(MixParams),
    /// The levels: the master's and each bus's, linear. Each moves to its new value over
    /// [`MixParams::smooth`].
    Levels { master: f32, buses: [f32; BUSES] },
    /// Fades the whole mix out (true) or back in (false), over [`MixParams::smooth`]: the
    /// host's window lost or got the focus.
    Hush(bool),
    /// A buffer for an empty slot of the table. The mixer keeps the memory until the slot is
    /// forgotten, and then gives it back ([`Mixer::garbage`]): it never frees it.
    Buffer { slot: u16, samples: Box<[f32]> },
    /// The slot's buffer is not played again; its memory comes back once no voice plays it.
    Forget { slot: u16 },
    /// A play.
    Play(Play),
    /// Every play fades out over the steal fade. Streaming voices go on.
    Stop,
}

/// A play as the mixer takes it: the seam's, with the buffer's slot for its id and frames for
/// seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub slot: u16,
    /// Frames from the next one made to its first sample.
    pub delay: u32,
    pub gain: f32,
    pub pan: f32,
    pub bus: u8,
    pub priority: u8,
    pub group: u32,
    pub instances: u8,
    pub duck: f32,
}

/// Memory the mixer is done with, for the output to send back to a thread that may free it.
#[derive(Debug)]
pub struct Garbage {
    /// The table's slot it was in, which is free again.
    pub slot: u16,
    pub samples: Box<[f32]>,
}

/// What the mixer refused or could not do, since it was made. Each wraps rather than stops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Commands and stream events that did nothing: a number out of range or not finite, a
    /// slot or a bus that does not exist, a play before the mixer had its numbers.
    pub refused: u32,
    /// Plays and streaming voices the pool's rule dropped.
    pub dropped: u32,
    /// Stream events applied after their frame.
    pub late: u32,
    /// Stream events that found the queue full.
    pub overflowed: u32,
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
    ducked: [bool; BUSES],
}

/// One slot of the buffer table.
#[derive(Debug, Default)]
struct Slot {
    samples: Option<Box<[f32]>>,
    /// How many voices are playing it.
    users: u32,
    forgotten: bool,
}

/// A play's part of a voice.
#[derive(Clone, Copy, Debug)]
struct Playing {
    slot: u16,
    /// The next sample of the buffer; under zero while the delay runs.
    position: i64,
    /// The duck it begins as it starts; 1 for none.
    duck: f32,
}

/// A streaming voice's part of a voice.
#[derive(Clone, Debug)]
struct Streaming {
    key: u32,
    track: u8,
    voice: ascmearc_synth::Voice,
    level: Ramp,
    /// It was told to end: when its level is at rest it is done.
    ending: bool,
}

/// The mixer's working memory for one piece of a block.
#[derive(Debug)]
struct Scratch {
    /// Each bus's sum, left and right.
    buses: [[[f32; BLOCK]; 2]; BUSES],
    /// Whether anything was put on the bus in this piece.
    used: [bool; BUSES],
    /// A streaming voice's samples.
    voice: [f32; BLOCK],
    /// Each track's level, frame by frame.
    tracks: [[f32; BLOCK]; TRACKS],
    /// The buses' sum.
    sum: [[f32; BLOCK]; 2],
}

impl Scratch {
    /// The bus's two channels, silent if this is the piece's first use of it.
    fn bus(&mut self, bus: u8, frames: usize) -> &mut [[f32; BLOCK]; 2] {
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

/// The mixer. Made on a thread that may allocate, then moved to where the audio is made.
#[derive(Debug)]
pub struct Mixer {
    rate: u32,
    /// Frames made since it was built.
    clock: u64,
    numbers: Option<Numbers>,
    slots: Box<[Slot]>,
    /// How many slots are forgotten and not yet given back.
    forgotten: usize,
    plays: Pool<Playing>,
    streams: Pool<Streaming>,
    queue: Queue,
    tracks: [Ramp; TRACKS],
    buses: [Ramp; BUSES],
    master: Ramp,
    /// 1, or on its way to 0 while the host's window is not focused.
    focus: Ramp,
    ducks: Ducks,
    limiter: Limiter,
    scratch: Box<Scratch>,
    counts: Counts,
}

impl Mixer {
    /// A mixer for a device at `rate` Hz (held within 8 to 192 kHz), with all the memory it
    /// will ever use. It is silent until it is given its numbers ([`Command::Mix`]) and
    /// levels ([`Command::Levels`]): no number of the mix is written in code.
    pub fn new(rate: u32) -> Mixer {
        let rate = rate.clamp(RATES.0, RATES.1);
        let open = Limits {
            ceiling: 1.0,
            lookahead: 0,
            release: 1,
        };
        Mixer {
            rate,
            clock: 0,
            numbers: None,
            slots: (0..SLOTS).map(|_| Slot::default()).collect(),
            forgotten: 0,
            plays: Pool::new(VOICES_MAX),
            streams: Pool::new(STREAMS_MAX),
            queue: Queue::default(),
            tracks: [Ramp::at(1.0); TRACKS],
            buses: [Ramp::at(0.0); BUSES],
            master: Ramp::at(0.0),
            focus: Ramp::at(1.0),
            ducks: Ducks::default(),
            limiter: Limiter::new(rate, open),
            scratch: Box::new(Scratch {
                buses: [[[0.0; BLOCK]; 2]; BUSES],
                used: [false; BUSES],
                voice: [0.0; BLOCK],
                tracks: [[1.0; BLOCK]; TRACKS],
                sum: [[0.0; BLOCK]; 2],
            }),
            counts: Counts::default(),
        }
    }

    /// The rate it mixes at: what buffers and streaming voices must be made for.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Frames made since it was built: the clock stream events are written against.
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

    /// How many voices hold a place, plays and streaming voices: fading ones too.
    pub fn sounding(&self) -> (usize, usize) {
        (self.plays.voices().count(), self.streams.voices().count())
    }

    /// Does what an output was told. A buffer that is not taken (its slot is held or does not
    /// exist) comes straight back, for the output to send where it can be freed.
    pub fn command(&mut self, command: Command) -> Option<Garbage> {
        match command {
            Command::Mix(mix) => self.set_mix(&mix),
            Command::Levels { master, buses } => self.set_levels(master, &buses),
            Command::Hush(hushed) => {
                let frames = self.numbers.map_or(0, |numbers| numbers.smooth);
                self.focus.aim(if hushed { 0.0 } else { 1.0 }, frames);
            }
            Command::Buffer { slot, samples } => return self.take_buffer(slot, samples),
            Command::Forget { slot } => match self.slots.get_mut(usize::from(slot)) {
                Some(held) if held.samples.is_some() && !held.forgotten => {
                    held.forgotten = true;
                    self.forgotten += 1;
                }
                _ => self.refuse(),
            },
            Command::Play(play) => self.play(play),
            Command::Stop => {
                let fade = self.numbers.map_or(0, |numbers| numbers.steal_fade);
                for voice in self.plays.voices_mut() {
                    voice.leave(fade);
                }
            }
        }
        None
    }

    /// The memory of one forgotten buffer that no voice plays any more, if there is one. An
    /// output asks after each block, until `None` or until it has nowhere to send it.
    pub fn garbage(&mut self) -> Option<Garbage> {
        if self.forgotten == 0 {
            return None;
        }
        let (slot, held) = (self.slots.iter_mut().enumerate())
            .find(|(_, held)| held.forgotten && held.users == 0)?;
        let samples = held.samples.take()?;
        held.forgotten = false;
        self.forgotten -= 1;
        Some(Garbage {
            slot: slot as u16,
            samples,
        })
    }

    /// How many more stream events the mixer's queue takes.
    pub fn stream_room(&self) -> usize {
        self.queue.room()
    }

    /// Hands over a stream event (`stream.rs` has the contract). False, and counted, if the
    /// queue was full: an output looks at [`Mixer::stream_room`] before it takes an event
    /// from the sequencer's queue.
    pub fn stream(&mut self, event: StreamEvent) -> bool {
        let taken = self.queue.push(event);
        if !taken {
            self.counts.overflowed = self.counts.overflowed.wrapping_add(1);
        }
        taken
    }

    /// Makes the next frames: `out` is interleaved stereo, left first, and is wholly
    /// overwritten (an odd last sample is silence).
    pub fn process(&mut self, out: &mut [f32]) {
        let (frames, rest) = out.as_chunks_mut::<2>();
        rest.fill(0.0);
        let mut done = 0;
        while done < frames.len() {
            while let Some(event) = self.queue.pop_due(self.clock) {
                if event.at < self.clock {
                    self.counts.late = self.counts.late.wrapping_add(1);
                }
                self.change(event.change);
            }
            // Up to the next event's frame, so that it is applied on it.
            let mut count = (frames.len() - done).min(BLOCK);
            if let Some(at) = self.queue.next_at() {
                count = count.min(usize::try_from(at - self.clock).unwrap_or(usize::MAX));
            }
            // And up to the next start of a play that ducks, so that its duck begins on it.
            for voice in self.plays.voices() {
                match usize::try_from(-voice.body.position) {
                    Ok(wait) if wait > 0 && voice.body.duck < 1.0 => count = count.min(wait),
                    _ => {}
                }
            }
            self.mix(&mut frames[done..done + count]);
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
            ducked: mix.ducked,
        });
        self.plays.set_limit(mix.voices as usize);
        self.streams.set_limit(mix.streams as usize);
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
            if gain.is_finite() && gain >= 0.0 {
                ramp.aim(gain, frames);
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

    fn take_buffer(&mut self, slot: u16, samples: Box<[f32]>) -> Option<Garbage> {
        match self.slots.get_mut(usize::from(slot)) {
            Some(held) if held.samples.is_none() && !samples.is_empty() => {
                held.samples = Some(samples);
                None
            }
            _ => {
                self.refuse();
                Some(Garbage { slot, samples })
            }
        }
    }

    fn play(&mut self, play: Play) {
        let Some(numbers) = self.numbers else {
            return self.refuse();
        };
        let delay_max = frames(DELAY_MAX, self.rate);
        let held = (self.slots.get(usize::from(play.slot)))
            .is_some_and(|held| held.samples.is_some() && !held.forgotten);
        let Some((left, right)) = pan(play.pan) else {
            return self.refuse();
        };
        if !held
            || !gain_ok(play.gain)
            || usize::from(play.bus) >= BUSES
            || play.delay > delay_max
            || play.duck.is_nan()
        {
            return self.refuse();
        }
        let head = Head {
            group: play.group,
            priority: play.priority,
            gain: play.gain,
            bus: play.bus,
            left: play.gain * left,
            right: play.gain * right,
        };
        let body = Playing {
            slot: play.slot,
            position: -i64::from(play.delay),
            duck: play.duck.clamp(0.0, 1.0),
        };
        match (self.plays).admit(head, play.instances, body, numbers.steal_fade) {
            Some(_) => self.slots[usize::from(play.slot)].users += 1,
            None => self.counts.dropped = self.counts.dropped.wrapping_add(1),
        }
    }

    /// Applies a stream event, on its frame.
    fn change(&mut self, change: Change) {
        match change {
            Change::Start(start) => self.start(start),
            Change::Level { key, gain, over } => {
                if !gain_ok(gain) {
                    return self.refuse();
                }
                for voice in self.streams.voices_mut() {
                    if voice.body.key == key && !voice.body.ending {
                        voice.body.level.aim(gain, over);
                    }
                }
            }
            Change::End { key, over } => {
                for voice in self.streams.voices_mut() {
                    if voice.body.key == key {
                        voice.body.end(over);
                    }
                }
            }
            Change::Track { track, gain, over } => match self.tracks.get_mut(usize::from(track)) {
                Some(level) if gain_ok(gain) => level.aim(gain, over),
                _ => self.refuse(),
            },
            Change::Silence { over } => {
                for voice in self.streams.voices_mut() {
                    voice.body.end(over);
                }
            }
        }
    }

    fn start(&mut self, start: Start) {
        let Some(numbers) = self.numbers else {
            return self.refuse();
        };
        let Some((left, right)) = pan(start.pan) else {
            return self.refuse();
        };
        if !gain_ok(start.gain)
            || usize::from(start.bus) >= BUSES
            || usize::from(start.track) >= TRACKS
        {
            return self.refuse();
        }
        let head = Head {
            group: start.group,
            priority: start.priority,
            gain: start.gain,
            bus: start.bus,
            left,
            right,
        };
        let body = Streaming {
            key: start.key,
            track: start.track,
            voice: start.voice,
            level: Ramp::at(start.gain),
            ending: false,
        };
        if (self.streams)
            .admit(head, start.instances, body, numbers.steal_fade)
            .is_none()
        {
            self.counts.dropped = self.counts.dropped.wrapping_add(1);
        }
    }

    /// Makes `out.len()` frames, at most [`BLOCK`], with no stream event due inside them and
    /// no ducking play starting after the first.
    fn mix(&mut self, out: &mut [[f32; 2]]) {
        let count = out.len();
        let Some(numbers) = self.numbers else {
            // No numbers yet: nothing sounds, and nothing is in the limiter to come out.
            out.fill([0.0; 2]);
            return;
        };
        let scratch = &mut *self.scratch;
        scratch.used = [false; BUSES];
        self.ducks.retire(self.clock);

        // The plays.
        for place in self.plays.places() {
            let Some(voice) = place else { continue };
            let samples = self.slots[usize::from(voice.body.slot)].samples.as_deref();
            let samples = samples.unwrap_or(&[]);
            // Where in this piece its first sample falls, if it has not begun.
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
                let from = usize::try_from(voice.body.position).unwrap_or(0);
                let from = from.min(samples.len());
                let run = (count - wait).min(samples.len() - from);
                let [left, right] = scratch.bus(voice.head.bus, count);
                let window = from..from + run;
                let into = left[wait..].iter_mut().zip(&mut right[wait..]);
                if voice.leaving() {
                    for ((left, right), &sample) in into.zip(&samples[window]) {
                        let sample = sample * voice.fade();
                        *left += sample * voice.head.left;
                        *right += sample * voice.head.right;
                    }
                } else {
                    for ((left, right), &sample) in into.zip(&samples[window]) {
                        *left += sample * voice.head.left;
                        *right += sample * voice.head.right;
                    }
                }
                ended = voice.gone() || from + run >= samples.len();
            }
            voice.body.position += count as i64;
            if ended {
                let slot = &mut self.slots[usize::from(voice.body.slot)];
                slot.users = slot.users.saturating_sub(1);
                *place = None;
            }
        }

        // The streaming voices, under their tracks' levels.
        if self.streams.voices().next().is_none() {
            for level in &mut self.tracks {
                level.skip(count as u32);
            }
        } else {
            for (level, track) in self.tracks.iter_mut().zip(&mut scratch.tracks) {
                for gain in &mut track[..count] {
                    *gain = level.advance();
                }
            }
        }
        for place in self.streams.places() {
            let Some(voice) = place else { continue };
            if voice.gone() || voice.body.done() {
                *place = None;
                continue;
            }
            voice.body.voice.render(&mut scratch.voice[..count]);
            let used = &mut scratch.used[usize::from(voice.head.bus)];
            let [left, right] = &mut scratch.buses[usize::from(voice.head.bus)];
            if !*used {
                *used = true;
                left[..count].fill(0.0);
                right[..count].fill(0.0);
            }
            let track = &scratch.tracks[usize::from(voice.body.track)];
            let leaving = voice.leaving();
            for frame in 0..count {
                let mut gain = voice.body.level.advance() * track[frame];
                if leaving {
                    gain *= voice.fade();
                }
                let sample = scratch.voice[frame] * gain;
                left[frame] += sample * voice.head.left;
                right[frame] += sample * voice.head.right;
            }
            if voice.gone() || voice.body.done() {
                *place = None;
            }
        }

        // The buses, each under its level and the ducks, into the sum.
        let [sum_left, sum_right] = &mut scratch.sum;
        sum_left[..count].fill(0.0);
        sum_right[..count].fill(0.0);
        let ducking = !self.ducks.idle();
        for (bus, level) in self.buses.iter_mut().enumerate() {
            if !scratch.used[bus] {
                level.skip(count as u32);
                continue;
            }
            let [left, right] = &scratch.buses[bus];
            let ducked = ducking && numbers.ducked[bus];
            for frame in 0..count {
                let mut gain = level.advance();
                if ducked {
                    gain *= self.ducks.gain(bus as u8, self.clock + frame as u64);
                }
                sum_left[frame] += left[frame] * gain;
                sum_right[frame] += right[frame] * gain;
            }
        }

        // The master and the focus fade, and out through the limiter.
        for (frame, out) in out.iter_mut().enumerate() {
            let gain = self.master.advance() * self.focus.advance();
            *out = (self.limiter).frame([sum_left[frame] * gain, sum_right[frame] * gain]);
        }
    }
}

impl Streaming {
    /// Fades it to nothing over `frames` and marks it done with. Told twice, it keeps the
    /// first fade.
    fn end(&mut self, frames: u32) {
        if !self.ending {
            self.ending = true;
            self.level.aim(0.0, frames);
        }
    }

    /// Whether it has no more to play: its voice made its last sample, or it was ended and
    /// has faded.
    fn done(&self) -> bool {
        self.voice.finished() || (self.ending && self.level.steady())
    }
}

/// Whether `gain` is a gain a voice or a level can have.
fn gain_ok(gain: f32) -> bool {
    gain.is_finite() && gain >= 0.0
}

/// A pan's two gains, constant-power (§6.2): with `θ = (pan + 1) π / 4`, the left is `cos θ`
/// and the right `sin θ`. A pan past an end is that end; one that is no number is none.
fn pan(pan: f32) -> Option<(f32, f32)> {
    if pan.is_nan() {
        return None;
    }
    let angle = (f64::from(pan.clamp(-1.0, 1.0)) + 1.0) * FRAC_PI_4;
    Some((libm::cos(angle) as f32, libm::sin(angle) as f32))
}
