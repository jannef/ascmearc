//! The timed score (design §10.1): a piece at one sample rate, as flat records of integers and
//! floats in bytes. [`Build`] makes it from a packed piece in bounded steps; [`Timed`] reads
//! it, and implements the player's [`Tables`].
//!
//! After the build **nothing about the piece is computed again**: every sample number by
//! [`Clock`]'s one rounding, every fixed-point value turned into an `f64` (exactly), every
//! line cut where the tempo turns, the patches' levels measured, the exact voice peak, and the
//! hold the budget asks for.
//!
//! **The layout** (little-endian; [`HEADER`] bytes, then the tables one after another):
//!
//! | Table | A record | Bytes |
//! |---|---|---|
//! | notes | `at` (`i64`, samples from its pass's origin), `length` (`u64`, at least 1), pitch and gain (`f64`), seed (`u64`), channel and patch (`u16`), its ramps' range (two `u32`) | 52 |
//! | note ramps | from, to (`i64`, samples of the note's life), start, end (`f64`), param (`u8`: 0 gain, 1 pitch, 2 pan) | 33 |
//! | channels | its gain curve's range and its pan curve's (four `u32`), its notes' tail in samples (`u64`) | 24 |
//! | curves | as a note ramp, from and to in samples from the pass's origin | 33 |
//! | levels | each patch's, dB (`f64`) | 8 |
//! | patches | a sound set's bytes (`ascmearc_synth::set`) | |
//!
//! A reader given damaged bytes finds lengths that do not add up and refuses them
//! ([`Timed::new`]); a record asked for by an index outside its table reads as nothing.

use std::ops::Range;

use ascmearc_synth::player::{LEVEL, Param, Patch, Player, Ramp, Setup, Start, Tables};
use ascmearc_synth::{Loudness, check::range, loudness::Momentary, set, tail_samples};

use crate::Error;
use crate::bytes::{Out, f64_at, i64_at, u16_at, u32_at, u64_at, u128_at};
use crate::clock::{Clock, Origins, cut_count};
use crate::pack::{BEND, GAIN, Line, PAN, PITCH, Piece};

/// The format's number.
pub const KIND: u16 = 1;

/// The header's size in bytes.
pub const HEADER: usize = 127;
const NOTE: usize = 52;
const RAMP: usize = 33;
const CHANNEL: usize = 24;
const LEVEL_SIZE: usize = 8;

/// The most samples a place or a length may count: a piece's 2^17 s at 2^20 Hz, with room.
const SAMPLES: u64 = 1 << 40;

/// Records a build's step makes at most, or frames of a patch's measuring.
pub const STEP: usize = 4096;

/// The rate a patch's level is measured at, whatever the device's (design §9.3).
pub const LEVEL_RATE: u32 = 48_000;

/// The size of the timed score of `packed`, in bytes: the one home of that number (design
/// §10.1). It is the same at every rate.
pub fn timed_size(packed: &[u8]) -> Result<usize, Error> {
    let piece = Piece::read(packed)?;
    Ok(Sizes::of(&piece).total())
}

/// A piece's table sizes, in records.
#[derive(Clone, Copy, Debug)]
struct Sizes {
    notes: usize,
    ramps: usize,
    channels: usize,
    curves: usize,
    patches: usize,
    set: usize,
}

impl Sizes {
    fn of(piece: &Piece) -> Sizes {
        let lines =
            |lines: &[Line]| -> usize { lines.iter().map(|l| pieces(piece, l)).sum::<usize>() };
        let unpanned = (0..piece.channels.len())
            .filter(|&c| {
                !piece
                    .lanes
                    .iter()
                    .any(|l| l.owner as usize == c && l.param == 1)
            })
            .count();
        Sizes {
            notes: piece.notes.len(),
            ramps: lines(&piece.ramps),
            channels: piece.channels.len(),
            curves: lines(&piece.lanes) + unpanned,
            patches: piece.patches.len(),
            set: set::pack(&piece.patches, &Loudness::DEFAULT, &[]).len(),
        }
    }

    fn total(&self) -> usize {
        HEADER
            + self.notes * NOTE
            + self.ramps * RAMP
            + self.channels * CHANNEL
            + self.curves * RAMP
            + self.patches * LEVEL_SIZE
            + self.set
    }
}

/// The records a line becomes: one, and one more for each tempo segment that begins inside it.
fn pieces(piece: &Piece, line: &Line) -> usize {
    1 + cut_count(&piece.tempo, line.from, line.to)
}

/// Where each table begins, and its count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Layout {
    notes: usize,
    body: usize,
    ramps: usize,
    channels: usize,
    curves: usize,
    patches: usize,
    set: usize,
    notes_at: usize,
    ramps_at: usize,
    channels_at: usize,
    curves_at: usize,
    levels_at: usize,
    set_at: usize,
}

/// A piece at one sample rate. Immutable, and generic over what holds its bytes:
/// `Timed<Arc<[u8]>>` on the desktop, `Timed<&'static [u8]>` over the worklet's memory.
#[derive(Clone, Debug)]
pub struct Timed<B: AsRef<[u8]>> {
    bytes: B,
    layout: Layout,
}

/// A note's record.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NoteRecord {
    pub(crate) at: i64,
    pub(crate) length: u64,
    pub(crate) pitch: f64,
    pub(crate) gain: f64,
    pub(crate) seed: u64,
    pub(crate) channel: u16,
    pub(crate) patch: u16,
    pub(crate) ramps: Range<u32>,
}

/// A channel's record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChannelRecord {
    pub(crate) gain: Range<u32>,
    pub(crate) pan: Range<u32>,
    pub(crate) tail: u64,
}

impl<B: AsRef<[u8]>> Timed<B> {
    /// The timed score in `bytes`, checked: its kind, its tables' sizes against the bytes, and
    /// every index a record holds against its table. A damaged one is refused.
    pub fn new(bytes: B) -> Result<Timed<B>, Error> {
        let b = bytes.as_ref();
        if b.len() < HEADER {
            return Err(Error::new("a timed score shorter than its header"));
        }
        if u16_at(b, 0) != KIND {
            return Err(Error::new("not a timed score"));
        }
        let count = |at| u32_at(b, at) as usize;
        let mut layout = Layout {
            notes: count(99),
            body: count(103),
            ramps: count(107),
            channels: count(111),
            curves: count(115),
            patches: count(119),
            set: count(123),
            ..Layout::default()
        };
        let sizes = [
            (layout.notes, NOTE),
            (layout.ramps, RAMP),
            (layout.channels, CHANNEL),
            (layout.curves, RAMP),
            (layout.patches, LEVEL_SIZE),
            (layout.set, 1),
        ];
        let mut at = HEADER;
        let mut starts = [0; 6];
        for (k, (n, size)) in sizes.into_iter().enumerate() {
            starts[k] = at;
            at = n
                .checked_mul(size)
                .and_then(|s| at.checked_add(s))
                .ok_or_else(|| Error::new("a timed score's tables do not add up"))?;
        }
        if at != b.len() {
            return Err(Error::new("a timed score's tables do not add up"));
        }
        [
            layout.notes_at,
            layout.ramps_at,
            layout.channels_at,
            layout.curves_at,
            layout.levels_at,
            layout.set_at,
        ] = starts;
        let timed = Timed { bytes, layout };
        timed.check()?;
        Ok(timed)
    }

    /// Every index against its table, and the header's numbers against their ranges.
    fn check(&self) -> Result<(), Error> {
        let l = &self.layout;
        let fail = |what: &str| Err(Error::new(format!("a damaged timed score: {what}")));
        if l.body > l.notes || l.channels == 0 || l.patches == 0 {
            return fail("its counts");
        }
        let rate = self.rate();
        if !range::RATE.holds(f64::from(rate)) || self.hold() == 0 {
            return fail("its rate");
        }
        if self.voices() == 0 || self.voices() as usize > ascmearc_synth::player::VOICES {
            return fail("its voices");
        }
        let o = self.origins();
        // `Q` is `D × B`, at most 2^80: so `carry + 2r`, under `4Q`, fits.
        if self.looped()
            && (o.q == 0
                || o.q > SAMPLES
                || o.den == 0
                || o.den > 1 << 80
                || o.r >= o.den
                || o.carry >= 2 * o.den)
        {
            return fail("its loop");
        }
        if o.origin > SAMPLES || self.end() > SAMPLES {
            return fail("its length");
        }
        let within = |r: &Range<u32>, n: usize| r.start <= r.end && r.end as usize <= n;
        for k in 0..l.channels {
            let c = self.channel(k as u16);
            if !within(&c.gain, l.curves) || !within(&c.pan, l.curves) || c.tail > SAMPLES {
                return fail("a channel");
            }
        }
        let db = |x: f64| x * 65536.0;
        let holds = |x: f64, (low, high): (i64, i64)| x >= low as f64 && x <= high as f64;
        let mut last = i64::MIN;
        for k in 0..l.notes {
            let n = self.note(k as u32);
            if !within(&n.ramps, l.ramps)
                || usize::from(n.channel) >= l.channels
                || usize::from(n.patch) >= l.patches
                || n.length == 0
                || n.length > SAMPLES
                || n.at.unsigned_abs() > SAMPLES
                || !holds(db(n.pitch), PITCH)
                || !holds(db(n.gain), GAIN)
                || n.at < last
            {
                return fail("a note");
            }
            last = n.at;
        }
        for k in 0..(l.ramps + l.curves) {
            let r = if k < l.ramps {
                self.ramp(k as u32)
            } else {
                self.curve((k - l.ramps) as u32)
            };
            let range = match r.param {
                Param::Gain => GAIN,
                Param::Pitch => BEND,
                // A channel's pan and its lane's, added.
                Param::Pan => (2 * PAN.0, 2 * PAN.1),
            };
            let place = |x: i64| x.unsigned_abs() <= 2 * SAMPLES;
            if !holds(db(r.start), range)
                || !holds(db(r.end), range)
                || r.from > r.to
                || !place(r.from)
                || !place(r.to)
            {
                return fail("a ramp");
            }
        }
        Ok(())
    }

    /// The bytes.
    pub fn bytes(&self) -> &[u8] {
        self.bytes.as_ref()
    }

    /// The rate the piece is timed for: the device's divided by the hold.
    pub fn rate(&self) -> u32 {
        u32_at(self.bytes(), 2)
    }

    /// How many times each frame is written (design §11.5): 1 but past the budget.
    pub fn hold(&self) -> u32 {
        u32_at(self.bytes(), 6)
    }

    /// The pool's size.
    pub fn voices(&self) -> u32 {
        u32_at(self.bytes(), 10)
    }

    /// The most voices that sound at once, exactly, in samples (design §9.4).
    pub fn peak(&self) -> u32 {
        u32_at(self.bytes(), 14)
    }

    pub(crate) fn steal_fade(&self) -> f64 {
        f64_at(self.bytes(), 18)
    }

    /// Whether the piece loops.
    pub fn looped(&self) -> bool {
        self.bytes()[26] != 0
    }

    /// The loop's arithmetic (design §10.2); [`Origins::ONCE`]'s without a loop.
    pub fn origins(&self) -> Origins {
        let b = self.bytes();
        Origins {
            origin: u64_at(b, 27),
            carry: u128_at(b, 35),
            q: u64_at(b, 51),
            r: u128_at(b, 59),
            den: u128_at(b, 75),
        }
    }

    /// A piece with no loop: the sample after its last voice's last.
    pub fn end(&self) -> u64 {
        u64_at(self.bytes(), 91)
    }

    /// How many notes.
    pub fn notes(&self) -> u32 {
        self.layout.notes as u32
    }

    /// The first note of the body: the lead is the notes before it.
    pub fn body(&self) -> u32 {
        self.layout.body as u32
    }

    /// Note `k`'s sample, counted from its pass's origin.
    pub fn at(&self, k: u32) -> i64 {
        i64_at(self.bytes(), self.layout.notes_at + k as usize * NOTE)
    }

    pub(crate) fn note(&self, k: u32) -> NoteRecord {
        let (b, at) = (self.bytes(), self.layout.notes_at + k as usize * NOTE);
        NoteRecord {
            at: i64_at(b, at),
            length: u64_at(b, at + 8),
            pitch: f64_at(b, at + 16),
            gain: f64_at(b, at + 24),
            seed: u64_at(b, at + 32),
            channel: u16_at(b, at + 40),
            patch: u16_at(b, at + 42),
            ramps: u32_at(b, at + 44)..u32_at(b, at + 48),
        }
    }

    pub(crate) fn channel(&self, c: u16) -> ChannelRecord {
        let (b, at) = (
            self.bytes(),
            self.layout.channels_at + usize::from(c) * CHANNEL,
        );
        ChannelRecord {
            gain: u32_at(b, at)..u32_at(b, at + 4),
            pan: u32_at(b, at + 8)..u32_at(b, at + 12),
            tail: u64_at(b, at + 16),
        }
    }

    /// Note `k` started on its pass's `origin`, `age` samples into its life.
    pub(crate) fn start(&self, k: u32, origin: u64, age: u64) -> Start {
        let n = self.note(k);
        let c = self.channel(n.channel);
        Start {
            patch: n.patch,
            seed: n.seed,
            length: n.length,
            pitch: n.pitch,
            gain_db: n.gain,
            age,
            ramps: n.ramps,
            gain: c.gain,
            pan: c.pan,
            origin,
        }
    }

    /// Note `k`'s life in samples: its length and its channel's tail.
    pub(crate) fn life(&self, k: u32) -> u64 {
        let n = self.note(k);
        n.length + self.channel(n.channel).tail
    }

    /// Each patch's level, in dB.
    pub fn levels(&self) -> impl Iterator<Item = f64> + '_ {
        (0..self.layout.patches)
            .map(|k| f64_at(self.bytes(), self.layout.levels_at + k * LEVEL_SIZE))
    }

    /// What a player of this piece is made from: its patches with their levels, its pool.
    pub fn setup(&self) -> Result<Setup, Error> {
        let l = &self.layout;
        let set = set::Set::read(&self.bytes()[l.set_at..l.set_at + l.set])?;
        if set.sounds.len() != l.patches {
            return Err(Error::new("a timed score's patches and levels disagree"));
        }
        Ok(Setup {
            patches: set
                .sounds
                .into_iter()
                .zip(self.levels())
                .map(|(sound, level)| Patch { sound, level })
                .collect(),
            voices: self.voices() as usize,
            steal_fade: self.steal_fade(),
        })
    }

    fn record(&self, at: usize) -> Ramp {
        let b = self.bytes();
        Ramp {
            from: i64_at(b, at),
            to: i64_at(b, at + 8),
            start: f64_at(b, at + 16),
            end: f64_at(b, at + 24),
            param: match b.get(at + 32) {
                Some(1) => Param::Pitch,
                Some(2) => Param::Pan,
                _ => Param::Gain,
            },
        }
    }
}

/// A record that is not there: nothing, flat.
const NOTHING: Ramp = Ramp {
    from: 0,
    to: 0,
    start: 0.0,
    end: 0.0,
    param: Param::Gain,
};

impl<B: AsRef<[u8]>> Tables for Timed<B> {
    fn ramp(&self, index: u32) -> Ramp {
        if index as usize >= self.layout.ramps {
            return NOTHING;
        }
        self.record(self.layout.ramps_at + index as usize * RAMP)
    }

    fn curve(&self, index: u32) -> Ramp {
        if index as usize >= self.layout.curves {
            return NOTHING;
        }
        self.record(self.layout.curves_at + index as usize * RAMP)
    }
}

impl Timed<Vec<u8>> {
    /// `packed` timed for a device at `rate` Hz, whole: [`Build`]'s steps run to the end.
    pub fn build(packed: &[u8], rate: u32) -> Result<Timed<Vec<u8>>, Error> {
        let mut build = Build::new(packed, rate)?;
        loop {
            match build.step() {
                Progress::More => {}
                Progress::Done(timed) => return Ok(timed),
                Progress::Failed(e) => return Err(e),
            }
        }
    }
}

/// What a step of a [`Build`] says.
#[derive(Debug)]
pub enum Progress {
    More,
    Done(Timed<Vec<u8>>),
    Failed(Error),
}

/// The rate a piece is timed for on a device at `rate`, and its hold (design §11.5): the
/// device's own when `peak × rate` is within `budget`; else `rate / k` for the smallest whole
/// `k` that divides `rate` and brings it within, never under `least_rate`; `None` when no `k`
/// does.
pub fn choose(rate: u32, peak: u32, budget: u64, least_rate: u32) -> Option<(u32, u32)> {
    let cost = u128::from(peak) * u128::from(rate);
    for k in 1..=rate {
        if rate / k < least_rate && k > 1 {
            return None;
        }
        if rate.is_multiple_of(k) && cost <= u128::from(budget) * u128::from(k) {
            return Some((rate / k, k));
        }
    }
    None
}

/// Where a build has got to.
#[derive(Debug)]
enum Phase {
    Notes(usize),
    Curves(usize),
    Levels(usize, Option<Box<Measure>>),
    Peak,
    Done,
}

/// A patch's root note, one second long, rendered at [`LEVEL_RATE`] and measured as audio §4.6
/// measures a sound: the loudest window.
#[derive(Debug)]
struct Measure {
    player: Player,
    samples: Vec<f32>,
    frames: usize,
    rendered: usize,
    momentary: Momentary,
}

/// A timed score being made, a step at a time (design §10.1: a few thousand records, or a block
/// of a patch's measuring, a step), so that the thread that makes it can take a message between
/// two. The unpacking and the peak are one step each.
#[derive(Debug)]
pub struct Build {
    piece: Piece,
    clock: Clock,
    origins: Origins,
    device: u32,
    rate: u32,
    hold: u32,
    phase: Phase,
    body: usize,
    /// Each channel's tail in samples at the rate.
    tails: Vec<u64>,
    notes: Out,
    ramps: Out,
    ramp_count: u32,
    channels: Out,
    curves: Out,
    curve_count: u32,
    /// Each note's sample and its life, for the peak.
    lives: Vec<(i64, u64)>,
    /// The sample after the last voice's last.
    end: u64,
    levels: Vec<f64>,
}

impl Build {
    /// Begins timing `packed` for a device at `rate` Hz: the piece read and checked, the rate
    /// and the hold chosen. A rate outside 8 000 to 768 000 Hz, or one with no divisor that
    /// fits the budget, is refused with the piece's peak and the rate.
    pub fn new(packed: &[u8], rate: u32) -> Result<Build, Error> {
        if !range::RATE.holds(f64::from(rate)) {
            return Err(Error::new(format!("a device at {rate} Hz")));
        }
        let piece = Piece::read(packed)?;
        let m = piece.music;
        let Some((timed, hold)) = choose(rate, piece.peak, m.budget, m.least_rate) else {
            return Err(Error::new(format!(
                "a piece of {} voices has no rate within the budget at {rate} Hz",
                piece.peak
            )));
        };
        let clock = Clock::new(&piece, timed);
        let origins = Origins::new(&piece, &clock)?;
        let sizes = Sizes::of(&piece);
        let tails = (0..piece.channels.len())
            .map(|c| {
                let patch = &piece.patches[usize::from(piece.channels[c].patch)];
                tail_samples(patch, f64::from(timed))
            })
            .collect();
        Ok(Build {
            body: piece.body(),
            clock,
            origins,
            device: rate,
            rate: timed,
            hold,
            phase: Phase::Notes(0),
            tails,
            notes: Out::with_capacity(sizes.notes * NOTE),
            ramps: Out::with_capacity(sizes.ramps * RAMP),
            ramp_count: 0,
            channels: Out::with_capacity(sizes.channels * CHANNEL),
            curves: Out::with_capacity(sizes.curves * RAMP),
            curve_count: 0,
            lives: Vec::with_capacity(sizes.notes),
            end: 0,
            levels: Vec::with_capacity(sizes.patches),
            piece,
        })
    }

    /// The device's rate the build is for.
    pub fn device(&self) -> u32 {
        self.device
    }

    /// One bounded step.
    pub fn step(&mut self) -> Progress {
        match self.advance() {
            Ok(Some(timed)) => Progress::Done(timed),
            Ok(None) => Progress::More,
            Err(e) => {
                self.phase = Phase::Done;
                Progress::Failed(e)
            }
        }
    }

    fn advance(&mut self) -> Result<Option<Timed<Vec<u8>>>, Error> {
        match std::mem::replace(&mut self.phase, Phase::Done) {
            Phase::Notes(first) => {
                let last = (first + STEP).min(self.piece.notes.len());
                let mut ramp = self
                    .piece
                    .ramps
                    .partition_point(|r| (r.owner as usize) < first);
                for k in first..last {
                    ramp = self.note(k, ramp)?;
                }
                self.phase = if last == self.piece.notes.len() {
                    Phase::Curves(0)
                } else {
                    Phase::Notes(last)
                };
            }
            Phase::Curves(c) => {
                self.channel(c)?;
                self.phase = if c + 1 == self.piece.channels.len() {
                    Phase::Levels(0, None)
                } else {
                    Phase::Curves(c + 1)
                };
            }
            Phase::Levels(k, measure) => {
                self.phase = match self.measure(k, measure) {
                    Some(m) => Phase::Levels(k, Some(m)),
                    None if k + 1 == self.piece.patches.len() => Phase::Peak,
                    None => Phase::Levels(k + 1, None),
                };
            }
            Phase::Peak => {
                let peak = self.peak();
                if peak > self.piece.music.voices {
                    return Err(Error::new(format!(
                        "{peak} voices sound at once at {} Hz, the pool is {}",
                        self.rate, self.piece.music.voices
                    )));
                }
                return Ok(Some(self.finish(peak)?));
            }
            Phase::Done => return Err(Error::new("the build is over")),
        }
        Ok(None)
    }

    /// Note `k`'s record and its ramps', from ramp `ramp`; the next note's first ramp.
    fn note(&mut self, k: usize, mut ramp: usize) -> Result<usize, Error> {
        let n = self.piece.notes[k];
        let at = self.clock.at(n.onset)?;
        let length = (self.clock.at(n.end)? - at).max(1) as u64;
        let first = self.ramp_count;
        while let Some(r) = self.piece.ramps.get(ramp).filter(|r| r.owner as usize == k) {
            let param = r.param;
            self.ramp_count += line(&mut self.ramps, &self.clock, r, param, at, 0.0)?;
            ramp += 1;
        }
        let tail = self.tails[usize::from(n.channel)];
        // A piece with no loop ends after its last voice: its origin is 0.
        let last = (self.origins.origin as i64 + at)
            .checked_add((length + tail) as i64)
            .ok_or_else(|| Error::new("a note past the arithmetic"))?;
        self.end = self.end.max(last.max(0) as u64);
        self.lives.push((at, length + tail));
        let out = &mut self.notes;
        out.i64(at);
        out.u64(length);
        out.f64(f64::from(n.pitch) / 65536.0);
        out.f64(f64::from(n.gain) / 65536.0);
        out.u64(n.seed);
        out.u16(n.channel);
        out.u16(self.piece.channels[usize::from(n.channel)].patch);
        out.u32(first);
        out.u32(self.ramp_count);
        Ok(ramp)
    }

    /// Channel `c`'s record and its curves.
    fn channel(&mut self, c: usize) -> Result<(), Error> {
        let pan = f64::from(self.piece.channels[c].pan) / 65536.0;
        let mut ranges = [0..0, 0..0];
        for (param, range) in ranges.iter_mut().enumerate() {
            let first = self.curve_count;
            let lanes = (self.piece.lanes.iter())
                .filter(|l| l.owner as usize == c && usize::from(l.param) == param);
            let offset = if param == 1 { pan } else { 0.0 };
            let mut any = false;
            for l in lanes {
                any = true;
                // A lane's pan is param 2 among the records.
                let kind = if param == 1 { 2 } else { 0 };
                self.curve_count += line(&mut self.curves, &self.clock, l, kind, 0, offset)?;
            }
            if !any && param == 1 {
                // No pan lane: the channel's pan, flat over everything.
                write_ramp(&mut self.curves, 0, 0, pan, pan, 2);
                self.curve_count += 1;
            }
            *range = first..self.curve_count;
        }
        let out = &mut self.channels;
        out.u32(ranges[0].start);
        out.u32(ranges[0].end);
        out.u32(ranges[1].start);
        out.u32(ranges[1].end);
        out.u64(self.tails[c]);
        Ok(())
    }

    /// One step of measuring patch `k`; `None` once its level is known.
    fn measure(&mut self, k: usize, measure: Option<Box<Measure>>) -> Option<Box<Measure>> {
        let sound = &self.piece.patches[k];
        let mut m = match measure {
            Some(m) => m,
            None => {
                let setup = Setup {
                    patches: vec![Patch {
                        sound: sound.clone(),
                        level: 0.0,
                    }],
                    voices: 1,
                    steal_fade: self.piece.music.steal_fade,
                };
                // Checked by the piece's reader.
                let mut player = Player::new(&setup, LEVEL_RATE).expect("a checked patch");
                let length = u64::from(LEVEL_RATE);
                player.start(
                    &Start {
                        patch: 0,
                        seed: ascmearc_synth::slot::seed(
                            sound.seed.as_deref().unwrap_or(&sound.id),
                            0,
                        ),
                        length,
                        pitch: f64::from(sound.root.unwrap_or(69)),
                        gain_db: 0.0,
                        age: 0,
                        ramps: 0..0,
                        gain: 0..0,
                        pan: 0..0,
                        origin: 0,
                    },
                    0,
                );
                let frames = (length + tail_samples(sound, f64::from(LEVEL_RATE))) as usize;
                Box::new(Measure {
                    player,
                    samples: vec![0.0; 2 * frames],
                    frames,
                    rendered: 0,
                    momentary: Momentary::new(2, frames, LEVEL_RATE, self.piece.music.window),
                })
            }
        };
        if m.rendered < m.frames {
            let (from, end) = (m.rendered, (m.rendered + STEP).min(m.frames));
            let Measure {
                player, samples, ..
            } = &mut *m;
            player.render(&Empty, &mut samples[2 * from..2 * end]);
            m.rendered = end;
            return Some(m);
        }
        if m.momentary.measured() < m.frames {
            let Measure {
                samples, momentary, ..
            } = &mut *m;
            momentary.measure(STEP, |channel, frame| samples[2 * frame + channel]);
            return Some(m);
        }
        let level = match m.momentary.loudness() {
            Some(loudness) => (self.piece.music.reference - loudness).clamp(LEVEL.min, LEVEL.max),
            None => 0.0,
        };
        self.levels.push(level);
        None
    }

    /// The most voices that sound at once, in samples (design §9.4): see [`most`].
    fn peak(&self) -> u32 {
        most(
            &self.lives,
            self.body,
            self.origins,
            self.piece.looped.is_some(),
        )
    }

    fn finish(&mut self, peak: u32) -> Result<Timed<Vec<u8>>, Error> {
        let set = set::pack(&self.piece.patches, &Loudness::DEFAULT, &[]);
        let sizes = Sizes::of(&self.piece);
        let mut out = Out::with_capacity(sizes.total());
        out.u16(KIND);
        out.u32(self.rate);
        out.u32(self.hold);
        out.u32(self.piece.music.voices);
        out.u32(peak);
        out.f64(self.piece.music.steal_fade);
        out.u8(u8::from(self.piece.looped.is_some()));
        let o = self.origins;
        out.u64(o.origin);
        out.u128(o.carry);
        out.u64(o.q);
        out.u128(o.r);
        out.u128(o.den);
        out.u64(if self.piece.looped.is_some() {
            0
        } else {
            self.end
        });
        out.len(self.piece.notes.len());
        out.len(self.body);
        out.len(self.ramp_count as usize);
        out.len(self.piece.channels.len());
        out.len(self.curve_count as usize);
        out.len(self.piece.patches.len());
        out.len(set.len());
        debug_assert_eq!(out.0.len(), HEADER);
        for table in [&self.notes, &self.ramps, &self.channels, &self.curves] {
            out.0.extend_from_slice(&table.0);
        }
        for &level in &self.levels {
            out.f64(level);
        }
        out.0.extend_from_slice(&set);
        if out.0.len() != sizes.total() {
            return Err(Error::new("a timed score of another size than its count"));
        }
        Timed::new(out.0)
    }
}

/// The most of the voices `lives` (each note's sample from its pass's origin, and its life)
/// that sound at once, in samples: a voice occupies `[a, a + life)` (design §9.4). The lead
/// (the notes before `body`) and the first two passes as they are placed; and, when the piece
/// loops, every pair of passes after, at each length a turn has (`q`, and `q + 1` when the
/// pass is not whole).
pub(crate) fn most(lives: &[(i64, u64)], body: usize, o: Origins, looped: bool) -> u32 {
    let body = &lives[body..];
    let mut most = 0;
    let mut events = Vec::with_capacity(4 * lives.len());
    place(&mut events, lives, o.origin as i64);
    if looped {
        let (o1, _) = o.turn(o.origin, o.carry);
        place(&mut events, body, o1 as i64);
        most = most.max(sweep(&mut events));
        let turns = if o.r == 0 { 1 } else { 2 };
        for extra in 0..turns {
            events.clear();
            place(&mut events, body, 0);
            place(&mut events, body, (o.q + extra) as i64);
            most = most.max(sweep(&mut events));
        }
    } else {
        most = sweep(&mut events);
    }
    most
}

/// Each voice of `lives` placed on its pass's `origin`: a start and an end.
fn place(events: &mut Vec<(i64, i32)>, lives: &[(i64, u64)], origin: i64) {
    for &(at, life) in lives {
        let a = origin + at;
        events.push((a, 1));
        events.push((a + life as i64, -1));
    }
}

/// The most of the voices in `events` that sound on one sample: an end frees its place before
/// a start on the same sample takes one.
fn sweep(events: &mut [(i64, i32)]) -> u32 {
    events.sort_unstable();
    let (mut now, mut most) = (0_i32, 0_i32);
    for &(_, step) in events.iter() {
        now += step;
        most = most.max(now);
    }
    most as u32
}

/// The tables of a lone note: none.
struct Empty;

impl Tables for Empty {
    fn ramp(&self, _: u32) -> Ramp {
        NOTHING
    }

    fn curve(&self, _: u32) -> Ramp {
        NOTHING
    }
}

/// Writes `l` as records, cut at every tempo segment that begins inside it, each end at its
/// sample less `base` and the line's exact value there plus `offset`; the count written.
fn line(
    out: &mut Out,
    clock: &Clock,
    l: &Line,
    param: u8,
    base: i64,
    offset: f64,
) -> Result<u32, Error> {
    let start = f64::from(l.start) / 65536.0;
    let end = f64::from(l.end) / 65536.0;
    let value = |t: u64| {
        if t == l.from {
            start
        } else if t == l.to {
            end
        } else {
            let share = (t - l.from) as f64 / (l.to - l.from) as f64;
            start + (end - start) * share
        }
    };
    let cuts = clock.cuts(l.from, l.to);
    let mut a = l.from;
    let mut count = 0;
    for &b in cuts.iter().chain(std::iter::once(&l.to)) {
        write_ramp(
            out,
            clock.at(a)? - base,
            clock.at(b)? - base,
            value(a) + offset,
            value(b) + offset,
            param,
        );
        count += 1;
        a = b;
    }
    Ok(count)
}

fn write_ramp(out: &mut Out, from: i64, to: i64, start: f64, end: f64, param: u8) {
    out.i64(from);
    out.i64(to);
    out.f64(start);
    out.f64(end);
    out.u8(param);
}

#[cfg(test)]
#[path = "timed_tests.rs"]
mod tests;
