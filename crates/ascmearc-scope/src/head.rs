//! What the speaker reads the tracks with: a [`Stream`] in the game's mixer, on the audio thread. The window says what
//! it wants by a few atomic numbers ([`Wanted`]) and the head follows at the next block; it says back where it is
//! ([`Shown`]). It never waits, locks, or allocates.
//!
//! - **At a track's own speed and rate its samples go out as they are**, to the bit (but for the gain, if loudness is
//!   evened). Else each new sample is a sum of the old ones about it, under a windowed sinc: slower is also lower, as
//!   a tape is, and adds no fault of its own.
//! - **Nothing it does clicks**: a jump, another track, another speed, a loop's turn, a stop, and a start each fade from
//!   the one to the other in [`FADE`] seconds, a loop's turn in [`TURNS`]: of a stretch as short as 50 ms all but
//!   those is heard as it is.

use crate::track::{Frame, Track};
use ascmearc_engine::{Mark, Stream};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// Seconds from one sound to the next.
const FADE: f64 = 0.005;
const TURNS: f64 = 0.002;
/// Seconds that must be there before a track that ran dry goes on.
const AGAIN: f64 = 0.25;
/// Zeros of the sinc to either side.
const ZEROS: usize = 16;
/// Weights kept between two of them.
const FINE: usize = 512;

/// A number of `f64`, whole.
#[derive(Debug, Default)]
pub struct Number(AtomicU64);

impl Number {
    pub fn get(&self) -> f64 {
        f64::from_bits(self.0.load(Acquire))
    }

    pub fn set(&self, to: f64) {
        self.0.store(to.to_bits(), Release);
    }
}

/// What the window wants. Times are in seconds: the tracks may have different rates.
#[derive(Debug)]
pub struct Wanted {
    pub playing: AtomicBool,
    pub track: AtomicUsize,
    /// The track that was handed over last ([`Desk::hand`]), in place of that one.
    pub other: AtomicBool,
    pub speed: Number,
    /// Where to go, and how many times it was asked.
    jump: (Number, AtomicU32),
    /// Turns from the second to the first, if that is before it. What is played from elsewhere goes on until it comes
    /// there.
    pub turn: [Number; 2],
    /// Each track's.
    pub gains: Box<[Number]>,
}

impl Wanted {
    pub fn jump(&self, to: f64) {
        self.jump.0.set(to);
        self.jump.1.fetch_add(1, Release);
    }
}

/// Where the head is.
#[derive(Debug, Default)]
pub struct Shown {
    /// Whether it sounds.
    sounds: AtomicBool,
    /// Where it was before its last block and after it, and where the run began that this is of.
    before: Number,
    after: Number,
    since: Number,
    /// Whether that run began by a loop's turn.
    turned: AtomicBool,
    /// When that block was made, in seconds from [`Desk::begun`].
    when: Number,
    /// The jumps it has made of [`Wanted::jump`].
    jumps: AtomicU32,
}

/// A track on its way to the head, and one on its way back: the window throws it away, for that takes time.
#[derive(Debug)]
struct Tray {
    /// What was handed over last.
    now: Arc<Track>,
    fresh: Option<Arc<Track>>,
    old: Option<Arc<Track>>,
}

/// What the window and the head share.
#[derive(Debug)]
pub struct Desk {
    pub tracks: Box<[Arc<Track>]>,
    /// The head only tries this lock, and leaves it for the next block if the window has it.
    tray: Mutex<Tray>,
    pub wanted: Wanted,
    pub shown: Shown,
    begun: Instant,
}

impl Desk {
    pub fn new(tracks: impl IntoIterator<Item = Arc<Track>>) -> Desk {
        let tracks: Box<[_]> = tracks.into_iter().collect();
        let one = || {
            let number = Number::default();
            number.set(1.0);
            number
        };
        let (now, _) = Track::new(48_000, 0);
        let (fresh, old) = (None, None);
        Desk {
            tray: Mutex::new(Tray { now, fresh, old }),
            wanted: Wanted {
                playing: AtomicBool::new(false),
                track: AtomicUsize::new(0),
                other: AtomicBool::new(false),
                speed: one(),
                jump: Default::default(),
                turn: Default::default(),
                gains: tracks.iter().map(|_| one()).collect(),
            },
            tracks,
            shown: Shown::default(),
            begun: Instant::now(),
        }
    }

    fn tray(&self) -> MutexGuard<'_, Tray> {
        self.tray.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hands `track` over, to be heard where [`Wanted::other`] says so.
    pub fn hand(&self, track: &Arc<Track>) {
        let mut tray = self.tray();
        tray.now = Arc::clone(track);
        (tray.fresh, tray.old) = (Some(Arc::clone(track)), None);
    }

    /// Throws away what the head has given back.
    pub fn clear(&self) {
        let old = self.tray().old.take();
        drop(old);
    }

    /// The moment that is heard now, where a block is heard `delay` seconds after it was asked for.
    pub fn heard(&self, delay: f64) -> f64 {
        let shown = &self.shown;
        let (to, jumps) = &self.wanted.jump;
        if shown.jumps.load(Acquire) != jumps.load(Acquire) {
            return to.get();
        }
        if !shown.sounds.load(Acquire) {
            return shown.after.get();
        }
        let past = self.begun.elapsed().as_secs_f64() - shown.when.get() - delay;
        let at = shown.before.get() + past * self.wanted.speed.get();
        let since = shown.since.get();
        // What is heard may be some turns behind what is made.
        let [start, end] = [0, 1].map(|end| self.wanted.turn[end].get());
        if shown.turned.load(Acquire) && at < since && start < end {
            return end - (since - at).rem_euclid(end - start);
        }
        at.clamp(since, shown.after.get().max(since))
    }
}

/// The sinc's weights by the distance from its middle.
struct Kernel(Box<[f32]>);

impl Kernel {
    fn new() -> Kernel {
        let weight = |i: usize| {
            let x = i as f64 / FINE as f64;
            let window = 0.5 + 0.5 * (std::f64::consts::PI * x / ZEROS as f64).cos();
            let angle = std::f64::consts::PI * x;
            (if i == 0 { 1.0 } else { angle.sin() / angle } * window) as f32
        };
        Kernel((0..=ZEROS * FINE + 1).map(weight).collect())
    }

    /// `track` between two of its frames, at `at`, for steps of `step` frames.
    fn read(&self, track: &Track, at: f64, step: f64) -> Frame {
        // Larger steps leave out what the new rate has no room for.
        let narrow = (1.0 / step).min(1.0);
        let half = ZEROS as f64 / narrow;
        let mut sum = [0.0; 2];
        for old in (at - half).ceil() as i64..=(at + half).floor() as i64 {
            let away = (old as f64 - at).abs() * narrow * FINE as f64;
            let (place, rest) = (away as usize, away.fract() as f32);
            let (a, b) = (self.0[place], self.0[place + 1]);
            let weight = (a + (b - a) * rest) * narrow as f32;
            let frame = track.frame(old);
            sum = [sum[0] + weight * frame[0], sum[1] + weight * frame[1]];
        }
        sum
    }
}

/// One sound: a track read from a place on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Voice {
    track: usize,
    /// In the track's frames.
    at: f64,
    /// Its frames for each of the device's.
    step: f64,
    gain: f32,
    sounds: bool,
}

/// The tracks that a voice may read: the desk's, and after them the one that was handed over last, and the one before.
#[derive(Clone)]
struct Tracks {
    desk: Arc<Desk>,
    handed: [Arc<Track>; 2],
}

impl Tracks {
    fn of(&self, voice: Voice) -> &Track {
        self.at(voice.track)
    }

    fn at(&self, track: usize) -> &Track {
        let own = self.desk.tracks.len();
        match track.checked_sub(own) {
            None => &self.desk.tracks[track],
            Some(handed) => &self.handed[handed],
        }
    }
}

pub struct Head {
    desk: Arc<Desk>,
    tracks: Tracks,
    rate: f64,
    kernel: Kernel,
    now: Voice,
    /// What it fades from, the frames left of that, and all of them.
    old: Option<(Voice, [u32; 2])>,
    /// Whether it was in the stretch that repeats since it last jumped: at that one's end it turns.
    inside: bool,
}

impl Head {
    /// One for a device at `rate`, where the last one was.
    pub fn new(desk: Arc<Desk>, rate: u32) -> Head {
        let handed = Arc::clone(&desk.tray().now);
        let tracks = Tracks {
            desk: Arc::clone(&desk),
            handed: [Arc::clone(&handed), handed],
        };
        let track = desk.wanted.track.load(Relaxed);
        let own = f64::from(desk.tracks[track].rate);
        Head {
            tracks,
            now: Voice {
                track,
                at: (desk.shown.after.get() * own).round(),
                step: own / f64::from(rate),
                gain: 1.0,
                sounds: false,
            },
            old: None,
            inside: false,
            rate: f64::from(rate),
            kernel: Kernel::new(),
            desk,
        }
    }

    fn rate_of(&self, voice: Voice) -> f64 {
        f64::from(self.tracks.of(voice).rate)
    }

    pub fn seconds(&self) -> f64 {
        self.now.at / self.rate_of(self.now)
    }

    /// The stretch that repeats, in frames of `track`: to that one's end at most.
    fn turn(&self, track: usize) -> Option<[f64; 2]> {
        let (track, turn) = (self.tracks.at(track), &self.desk.wanted.turn);
        let [start, end] = [0, 1].map(|end| turn[end].get() * f64::from(track.rate));
        let end = match track.done() {
            true => end.min(track.ready() as f64),
            false => end,
        };
        let start = start.round();
        (start < end).then_some([start, end])
    }

    /// Takes the track that was handed over, if there is one. Nothing is thrown away here.
    fn take(&mut self) {
        let Ok(mut tray) = self.desk.tray.try_lock() else {
            return;
        };
        if tray.old.is_none()
            && let Some(fresh) = tray.fresh.take()
        {
            let [now, before] = &mut self.tracks.handed;
            let last = std::mem::replace(now, fresh);
            tray.old = Some(std::mem::replace(before, last));
            // What sounds is the one before now.
            if self.now.track == self.desk.tracks.len() {
                self.now.track += 1;
            }
        }
    }

    /// What is to sound from the next frame on, as the window has it, and in how many seconds.
    fn next(&mut self) -> (Voice, f64) {
        self.take();
        let (tracks, now) = (self.tracks.clone(), self.now);
        let (desk, wanted) = (&tracks.desk, &tracks.desk.wanted);
        let listed = wanted.track.load(Relaxed).min(desk.tracks.len() - 1);
        let track = match wanted.other.load(Acquire) {
            true => desk.tracks.len(),
            false => listed,
        };
        let sound = tracks.at(track);
        let own = f64::from(sound.rate);
        let mut at = match track == now.track {
            true => now.at,
            false => now.at * own / self.rate_of(now),
        };
        let jumps = wanted.jump.1.load(Acquire);
        if jumps != desk.shown.jumps.swap(jumps, Relaxed) {
            at = (wanted.jump.0.get() * own).round().max(0.0);
            self.inside = false;
        }
        let step = own / self.rate * wanted.speed.get();
        let gain = wanted.gains[listed].get() as f32;
        // At its own speed it is read at its own samples.
        if step == 1.0 {
            at = at.round();
        }
        let mut fade = FADE;
        let turn = self.turn(track);
        self.inside &= turn.is_some();
        if let Some([start, end]) = turn {
            self.inside |= (start..end).contains(&at);
            if self.inside && at >= end {
                (at, fade) = (start, TURNS);
            }
        }
        let (ready, done) = (sound.ready() as f64, sound.done());
        let mut sounds = wanted.playing.load(Relaxed);
        if done && at >= ready {
            at = ready;
            // It stops at its end, unless it was sent on just now.
            if sounds && jumps == wanted.jump.1.load(Acquire) {
                wanted.playing.store(false, Relaxed);
            }
            sounds = false;
        } else if sounds && !done {
            let ahead = if now.sounds { 4.0 * FADE } else { AGAIN };
            sounds = at + ahead * own < ready;
        }
        sounds &= at >= sound.begins() as f64;
        let voice = Voice {
            track,
            at,
            step,
            gain,
            sounds,
        };
        (voice, fade)
    }

    /// The next frame of `voice`, which goes on by one.
    fn read(tracks: &Tracks, kernel: &Kernel, voice: &mut Voice) -> Frame {
        if !voice.sounds {
            return [0.0; 2];
        }
        let track = tracks.of(*voice);
        let frame = match voice.step == 1.0 && voice.at.fract() == 0.0 {
            true => track.frame(voice.at as i64),
            false => kernel.read(track, voice.at, voice.step),
        };
        voice.at += voice.step;
        match voice.gain == 1.0 {
            true => frame,
            false => frame.map(|x| x * voice.gain),
        }
    }

    /// Fades from what sounds to `voice`, in so many seconds.
    fn go(&mut self, voice: Voice, fade: f64) {
        let (was, at) = (self.now, self.seconds());
        self.old = Some((was, [((fade * self.rate) as u32).max(1); 2]));
        self.now = voice;
        if !was.sounds || (self.seconds() - at).abs() * self.rate > 1.0 {
            self.desk.shown.since.set(self.seconds());
            self.desk.shown.turned.store(fade == TURNS, Release);
        }
    }
}

#[cfg(test)]
impl Head {
    /// What it would read next of `track` where it is, unless it is silent or on its way from one sound to the next.
    pub fn next_of(&self, track: &Track, frames: usize) -> Option<Vec<Frame>> {
        let mut next = Voice {
            gain: 1.0,
            ..self.now
        };
        let one = |_| {
            let frame = self.kernel.read(track, next.at, next.step);
            next.at += next.step;
            frame
        };
        let steady = self.old.is_none() && self.now.sounds;
        steady.then(|| (0..frames).map(one).collect())
    }

    /// Whether it is on its way from one sound to the next.
    pub fn fades(&self) -> bool {
        self.old.is_some()
    }
}

impl Stream for Head {
    fn render(&mut self, out: &mut [f32]) -> bool {
        let desk = Arc::clone(&self.desk);
        // One fade at a time: what is wanted meanwhile waits those few milliseconds.
        if self.old.is_none() {
            let (next, fade) = self.next();
            if next != self.now {
                self.go(next, fade);
            }
        }
        let (tracks, shown) = (self.tracks.clone(), &desk.shown);
        shown.before.set(self.seconds());
        let turn = self.turn(self.now.track);
        for out in out.as_chunks_mut::<2>().0 {
            if let Some([start, end]) = turn
                && self.now.sounds
            {
                self.inside |= (start..end).contains(&self.now.at);
                if self.inside && self.now.at >= end && self.old.is_none() {
                    let voice = Voice {
                        at: start,
                        ..self.now
                    };
                    self.go(voice, TURNS);
                    shown.before.set(self.seconds());
                }
            }
            let mut frame = Head::read(&tracks, &self.kernel, &mut self.now);
            if let Some((old, [left, all])) = &mut self.old {
                let part = *left as f32 / *all as f32;
                let was = Head::read(&tracks, &self.kernel, old);
                frame = [0, 1].map(|side| frame[side] + (was[side] - frame[side]) * part);
                *left -= 1;
                if *left == 0 {
                    self.old = None;
                }
            }
            *out = frame;
        }
        shown.after.set(self.seconds());
        shown.when.set(desk.begun.elapsed().as_secs_f64());
        shown.sounds.store(self.now.sounds, Release);
        true
    }

    fn set(&mut self, _: u16, _: f32) {}

    /// The desk knows where it was.
    fn mark(&self) -> Mark {
        Mark([0; 2])
    }
}

#[cfg(test)]
#[path = "head_tests.rs"]
mod tests;
