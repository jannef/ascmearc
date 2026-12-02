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
//! | channels | its gain curve's range and its pan curve's (four `u32`), its notes' tail in samples (`u64`), its section's players at the tier (`u16`) | 26 |
//! | curves | as a note ramp, from and to in samples from the pass's origin | 33 |
//! | levels | each patch's, dB (`f64`) | 8 |
//! | patches | a sound set's bytes (`ascmearc_synth::set`) | |
//!
//! The header ends with the quality tier the piece was timed at (`u8`) and the numbers its
//! section players differ by (eight `f64`, `section::Players`' fields in order), and the hall
//! (#2452: a byte, 1 with one, and five `f64`, `Reverb`'s fields in order; zeros without).
//!
//! A reader given damaged bytes finds lengths that do not add up and refuses them
//! ([`Timed::new`]); a record asked for by an index outside its table reads as nothing.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ops::Range;

use ascmearc_synth::cost::UNIT;
use ascmearc_synth::player::{LEVEL, Param, Patch, Player, Ramp, Setup, Start, Tables};
use ascmearc_synth::section::{self, Players};
use ascmearc_synth::{
    Hall, Loudness, Reverb, check::range, loudness::Momentary, set, tail_samples,
};

use crate::Error;
use crate::bytes::{Out, f64_at, i64_at, u16_at, u32_at, u64_at, u128_at};
use crate::clock::{Clock, Origins, cut_count};
use crate::pack::{BEND, GAIN, Line, PAN, PITCH, Piece, TIERS, hall_of, players_at, write_hall};
use crate::reading::Reading;

/// The format's number.
pub const KIND: u16 = 3;

/// Where the tier and the players' numbers are in the header.
const TIER_AT: usize = 127;
const PLAYERS_AT: usize = 128;
/// Where the hall is: its byte, then its five numbers.
const HALL_AT: usize = 192;

/// The header's size in bytes.
pub const HEADER: usize = 233;
const NOTE: usize = 52;
const RAMP: usize = 33;
const CHANNEL: usize = 26;

/// The music quality a piece is timed at (#2451; docs/dev/music.md "Section players").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    /// The highest tier whose cost fits the budget at the device's own rate (Max too); the
    /// lowest, held to the budget, when none does.
    #[default]
    Auto,
    /// Tier `k` of [`TIERS`]: the budget holds it as any piece (a lower rate when it is past
    /// it), but the last, Max, which plays at the device's rate whatever it costs.
    Tier(u8),
}

impl Quality {
    /// Max: every section at its written size, past the budget if it must be.
    pub const MAX: Quality = Quality::Tier(TIERS as u8 - 1);

    /// The quality as one byte: 0 automatic, `1 + k` tier `k`.
    pub fn byte(self) -> u8 {
        match self {
            Quality::Auto => 0,
            Quality::Tier(k) => k.saturating_add(1),
        }
    }

    /// Every quality: Auto, then the tiers.
    pub const ALL: [Quality; TIERS + 1] = [
        Quality::Auto,
        Quality::Tier(0),
        Quality::Tier(1),
        Quality::Tier(2),
        Quality::Tier(3),
    ];

    /// Its name in the settings file and on the command line.
    pub fn id(self) -> &'static str {
        match self {
            Quality::Auto => "auto",
            Quality::Tier(0) => "low",
            Quality::Tier(1) => "medium",
            Quality::Tier(2) => "high",
            Quality::Tier(_) => "max",
        }
    }

    /// The quality named `id` ([`Quality::id`]).
    pub fn from_id(id: &str) -> Option<Quality> {
        Quality::ALL.into_iter().find(|q| q.id() == id)
    }

    /// [`Quality::byte`] read back; `None` past the tiers.
    pub fn from_byte(byte: u8) -> Option<Quality> {
        match byte {
            0 => Some(Quality::Auto),
            k if usize::from(k) <= TIERS => Some(Quality::Tier(k - 1)),
            _ => None,
        }
    }
}

/// A music maker's `Load` (#2451): the quality's byte ([`Quality::byte`]), then the packed
/// piece. The client sends it; the desktop's maker and the web's worker read it ([`requested`]).
pub fn request(quality: Quality, packed: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(1 + packed.len());
    bytes.push(quality.byte());
    bytes.extend_from_slice(packed);
    bytes
}

/// A [`request`]'s quality and packed piece.
pub fn requested(bytes: &[u8]) -> Result<(Quality, &[u8]), Error> {
    let (&first, packed) = bytes
        .split_first()
        .ok_or_else(|| Error::new("an empty request"))?;
    let quality =
        Quality::from_byte(first).ok_or_else(|| Error::new(format!("a quality of {first}")))?;
    Ok((quality, packed))
}

/// The tier `quality` asks of `piece` on a device at `device` Hz, and the rate and hold it is
/// timed at: see [`Quality`]. `None`: no rate within the budget.
pub fn tier(piece: &Piece, device: u32, quality: Quality) -> Option<(usize, u32, u32)> {
    let m = &piece.music;
    let held = |t: usize| choose(device, piece.costs[t], m.budget, m.least_rate);
    let max = TIERS - 1;
    match quality {
        Quality::Tier(t) if usize::from(t) >= max => Some((max, device, 1)),
        Quality::Tier(t) => held(usize::from(t)).map(|(rate, hold)| (usize::from(t), rate, hold)),
        Quality::Auto => {
            let fits = (0..TIERS)
                .rev()
                .find(|&t| held(t).is_some_and(|(_, hold)| hold == 1));
            let t = fits.unwrap_or(0);
            held(t).map(|(rate, hold)| (t, rate, hold))
        }
    }
}
const LEVEL_SIZE: usize = 8;

/// The most samples a place or a length may count: a piece's 2^17 s at 2^20 Hz, with room.
const SAMPLES: u64 = 1 << 40;

/// Records a build's step makes at most, or frames of a patch's measuring.
pub const STEP: usize = 4096;

/// Bytes of the timed score a build's step zeroes at most: a megabyte.
const ZERO: usize = 1 << 20;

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
    /// Channels with no pan lane: each has one flat pan curve.
    unpanned: usize,
    patches: usize,
    set: usize,
}

impl Sizes {
    fn of(piece: &Piece) -> Sizes {
        let mut sizes = Sizes::begin(piece);
        sizes.ramps = lines(piece, &piece.ramps);
        sizes.curves = lines(piece, &piece.lanes);
        sizes.unpanned -= panned(&piece.lanes, &mut None);
        sizes
    }

    /// The sizes that need no walk over the lines: theirs are counted onto these
    /// ([`lines`], [`panned`]).
    fn begin(piece: &Piece) -> Sizes {
        Sizes {
            notes: piece.notes.len(),
            ramps: 0,
            channels: piece.channels.len(),
            curves: 0,
            unpanned: piece.channels.len(),
            patches: piece.patches.len(),
            set: set::pack(&piece.patches, &Loudness::DEFAULT, &[]).len(),
        }
    }

    /// Where each table begins (notes, ramps, channels, curves, levels, the patches), and the
    /// end.
    fn starts(&self) -> [usize; 7] {
        let mut starts = [HEADER; 7];
        let sizes = [
            self.notes * NOTE,
            self.ramps * RAMP,
            self.channels * CHANNEL,
            (self.curves + self.unpanned) * RAMP,
            self.patches * LEVEL_SIZE,
            self.set,
        ];
        for (k, size) in sizes.into_iter().enumerate() {
            starts[k + 1] = starts[k] + size;
        }
        starts
    }

    fn total(&self) -> usize {
        self.starts()[6]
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
    pub(crate) players: u16,
}

/// A timed score's layout, from its header: the tables' counts against the bytes' length.
fn layout(b: &[u8]) -> Result<Layout, Error> {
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
    Ok(layout)
}

impl<B: AsRef<[u8]>> Timed<B> {
    /// The timed score in `bytes`, checked: its kind, its tables' sizes against the bytes, and
    /// every index a record holds against its table. A damaged one is refused.
    pub fn new(bytes: B) -> Result<Timed<B>, Error> {
        let layout = layout(bytes.as_ref())?;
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
        if self.voices() == 0 || self.voices() as usize > ascmearc_synth::player::NOTES {
            return fail("its voices");
        }
        if self.peak() as usize > ascmearc_synth::player::VOICES
            || usize::from(self.bytes()[TIER_AT]) >= TIERS
            || self.players().check().is_err()
        {
            return fail("its players");
        }
        match self.read_hall() {
            Ok(None) => {}
            Ok(Some(hall)) if Hall::check(&hall).is_ok() => {}
            _ => return fail("its hall"),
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
            if !within(&c.gain, l.curves)
                || !within(&c.pan, l.curves)
                || c.tail > SAMPLES
                || c.players == 0
                || c.players > section::MOST
            {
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

    /// The notes a piece may sound at once: `limits.toml`'s `voices`.
    pub fn voices(&self) -> u32 {
        u32_at(self.bytes(), 10)
    }

    /// The most voices that sound at once, exactly, in samples (design §9.4), each section's
    /// players counted: the player's pool.
    pub fn peak(&self) -> u32 {
        u32_at(self.bytes(), 14)
    }

    /// The quality tier the piece was timed at (#2451): 0 to [`TIERS`] − 1.
    pub fn tier(&self) -> usize {
        usize::from(self.bytes()[TIER_AT])
    }

    /// How its sections' players differ.
    pub fn players(&self) -> Players {
        let b = self.bytes();
        let f = |k: usize| f64_at(b, PLAYERS_AT + 8 * k);
        Players {
            tuning: f(0),
            drift: f(1),
            period: f(2),
            vibrato_rate: f(3),
            vibrato_depth: f(4),
            onset: f(5),
            level: f(6),
            bright: f(7),
        }
    }

    /// The hall in the rear speakers (#2452), if the piece has one.
    pub fn hall(&self) -> Option<Reverb> {
        self.read_hall().ok().flatten()
    }

    fn read_hall(&self) -> Result<Option<Reverb>, Error> {
        let b = self.bytes();
        hall_of(
            b[HALL_AT],
            std::array::from_fn(|k| f64_at(b, HALL_AT + 1 + 8 * k)),
        )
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
            players: u16_at(b, at + 24),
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
            players: c.players,
            section: u64::from(n.channel),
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
            voices: self.peak().max(1) as usize,
            steal_fade: self.steal_fade(),
            players: self.players(),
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
    /// The same timed score with its bytes shared, as the desktop's streams hold them: moved
    /// into an `Arc`, not read or checked again.
    pub fn shared(self) -> Timed<std::sync::Arc<[u8]>> {
        Timed {
            bytes: std::sync::Arc::from(self.bytes),
            layout: self.layout,
        }
    }

    /// `packed` timed for a device at `rate` Hz at `quality`, whole: [`Build`]'s steps run to
    /// the end.
    pub fn build(packed: &[u8], rate: u32, quality: Quality) -> Result<Timed<Vec<u8>>, Error> {
        let mut build = Build::new(packed, rate, quality)?;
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
/// device's own when `cost × rate` is within `budget`; else `rate / k` for the smallest whole
/// `k` that divides `rate` and brings it within, never under `least_rate`; `None` when no `k`
/// does. `cost` is the piece's ([`Piece::cost`]), in thousandths of a planning voice
/// ([`UNIT`]); `budget` is in planning voices a second.
pub fn choose(rate: u32, cost: u64, budget: u64, least_rate: u32) -> Option<(u32, u32)> {
    let cost = u128::from(cost) * u128::from(rate);
    let budget = u128::from(budget) * u128::from(UNIT);
    for k in 1..=rate {
        if rate / k < least_rate && k > 1 {
            return None;
        }
        if rate.is_multiple_of(k) && cost <= budget * u128::from(k) {
            return Some((rate / k, k));
        }
    }
    None
}

/// Where a build has got to.
#[derive(Debug)]
enum Phase {
    /// The packed piece read and checked ([`Reading`]).
    Read(Box<Reading>),
    /// The tempo map's sums.
    Clock,
    /// The tables' sizes: the note ramps' records from ramp `k`, then the lanes'.
    SizeRamps(usize),
    SizeLanes(usize),
    /// The timed score's bytes zeroed, a piece at a time.
    Zero,
    /// The notes and their ramps, from note `k`.
    Notes(usize),
    /// Channel `c`'s curves, `param` 0 (gain) then 1 (pan), from lane `lane` (`None`: the
    /// param's lanes not begun).
    Curves {
        c: usize,
        param: u8,
        lane: Option<usize>,
    },
    Levels(usize, Option<Box<Measure>>),
    Peak(Box<Peak>),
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

/// What a build knows once the piece is read: the piece, its rate, and the tables being
/// written, each straight into its place in the timed score's bytes.
#[derive(Debug)]
struct Work {
    piece: Piece,
    clock: Clock,
    origins: Origins,
    rate: u32,
    hold: u32,
    /// The quality tier, and each channel's players at it.
    tier: usize,
    players: Vec<u16>,
    body: usize,
    /// Each channel's tail in samples at the rate.
    tails: Vec<u64>,
    sizes: Sizes,
    /// The last channel counted as having a pan lane, for [`Sizes`]' unpanned channels.
    panned: Option<u32>,
    /// The timed score's bytes, made at their full size once the sizes are known.
    bytes: Vec<u8>,
    /// Where the next record of each table goes: notes, ramps, channels, curves.
    cursors: [usize; 4],
    /// A step's records, before they are copied into their place.
    notes: Out,
    ramps: Out,
    channels: Out,
    curves: Out,
    ramp_count: u32,
    curve_count: u32,
    /// The current channel's gain curves, while its pan curves are written.
    gain: Range<u32>,
    /// The first curve of the current channel's current param.
    first: u32,
    /// Each note's sample, its life, and its players, for the peak.
    lives: Vec<(i64, u64, u16)>,
    /// The sample after the last voice's last.
    end: u64,
    levels: Vec<f64>,
}

/// A timed score being made, a step at a time (design §10.1, §11.1), so that the thread that
/// makes it can take a message between two: each step is a bounded piece of work (at most
/// about [`STEP`] records read, checked, counted, written, or swept, or a block of a patch's
/// measuring), so a step stays under a millisecond for a piece at [`NOTES`](crate::pack::NOTES).
/// It holds the packed bytes as given (`Arc<[u8]>` on the set-up thread: nothing is copied).
#[derive(Debug)]
pub struct Build<P: AsRef<[u8]>> {
    packed: P,
    device: u32,
    quality: Quality,
    phase: Phase,
    work: Option<Box<Work>>,
    /// The budgets the piece costs at its tier and rate, once it is read ([`Build::budgets`]).
    budgets: Option<u32>,
}

impl<P: AsRef<[u8]>> Build<P> {
    /// Begins timing `packed` for a device at `rate` Hz at `quality`; a rate outside 8 000 to
    /// 768 000 Hz is refused. The piece is read and checked, and the tier, the rate, and the
    /// hold chosen ([`tier`]), by the steps: a piece with no rate that fits the budget is
    /// refused by one, with its peak and the rate.
    pub fn new(packed: P, rate: u32, quality: Quality) -> Result<Build<P>, Error> {
        if !range::RATE.holds(f64::from(rate)) {
            return Err(Error::new(format!("a device at {rate} Hz")));
        }
        Ok(Build {
            packed,
            device: rate,
            quality,
            phase: Phase::Read(Box::new(Reading::new())),
            work: None,
            budgets: None,
        })
    }

    /// How many budgets (`[music].budget`, half a core of the planning voice) the piece costs
    /// at the tier and the rate chosen, rounded up and at least 1: the threads its voices are
    /// rendered on need be no more (docs/dev/music.md "Rendered ahead"). `None` until a step
    /// has read the piece.
    pub fn budgets(&self) -> Option<u32> {
        self.budgets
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
                self.work = None;
                Progress::Failed(e)
            }
        }
    }

    fn advance(&mut self) -> Result<Option<Timed<Vec<u8>>>, Error> {
        let phase = std::mem::replace(&mut self.phase, Phase::Done);
        if let Phase::Read(mut reading) = phase {
            self.phase = match reading.step(self.packed.as_ref())? {
                Some(piece) => {
                    let work = Work::new(piece, self.device, self.quality)?;
                    self.budgets = Some(work.budgets());
                    self.work = Some(Box::new(work));
                    Phase::Clock
                }
                None => Phase::Read(reading),
            };
            return Ok(None);
        }
        let Some(w) = self.work.as_deref_mut() else {
            return Err(Error::new("the build is over"));
        };
        self.phase = match phase {
            Phase::Read(_) | Phase::Done => return Err(Error::new("the build is over")),
            Phase::Clock => {
                if w.clock.extend(&w.piece.tempo, STEP) {
                    w.clock.finish(&w.piece);
                    w.origins = Origins::new(&w.piece, &w.clock)?;
                    Phase::SizeRamps(0)
                } else {
                    Phase::Clock
                }
            }
            Phase::SizeRamps(first) => {
                let last = (first + STEP).min(w.piece.ramps.len());
                w.sizes.ramps += lines(&w.piece, &w.piece.ramps[first..last]);
                if last == w.piece.ramps.len() {
                    Phase::SizeLanes(0)
                } else {
                    Phase::SizeRamps(last)
                }
            }
            Phase::SizeLanes(first) => {
                let last = (first + STEP).min(w.piece.lanes.len());
                let lanes = &w.piece.lanes[first..last];
                w.sizes.curves += lines(&w.piece, lanes);
                w.sizes.unpanned -= panned(lanes, &mut w.panned);
                if last == w.piece.lanes.len() {
                    w.allocate();
                    Phase::Zero
                } else {
                    Phase::SizeLanes(last)
                }
            }
            Phase::Zero => {
                if w.zero() {
                    Phase::Notes(0)
                } else {
                    Phase::Zero
                }
            }
            Phase::Notes(first) => {
                let count = w.piece.notes.len();
                let mut ramp = (w.piece.ramps).partition_point(|r| (r.owner as usize) < first);
                let (mut k, mut records) = (first, 0);
                while k < count && records < STEP {
                    let before = w.ramp_count;
                    ramp = w.note(k, ramp)?;
                    records += 1 + (w.ramp_count - before) as usize;
                    k += 1;
                }
                w.flush()?;
                if k == count {
                    Phase::Curves {
                        c: 0,
                        param: 0,
                        lane: None,
                    }
                } else {
                    Phase::Notes(k)
                }
            }
            Phase::Curves { c, param, lane } => {
                let next = w.curves(c, param, lane)?;
                w.flush()?;
                match next {
                    Some(lane) => Phase::Curves {
                        c,
                        param,
                        lane: Some(lane),
                    },
                    None if param == 0 => Phase::Curves {
                        c,
                        param: 1,
                        lane: None,
                    },
                    None if c + 1 < w.piece.channels.len() => Phase::Curves {
                        c: c + 1,
                        param: 0,
                        lane: None,
                    },
                    None => Phase::Levels(0, None),
                }
            }
            Phase::Levels(k, measure) => match w.measure(k, measure) {
                Some(m) => Phase::Levels(k, Some(m)),
                None if k + 1 == w.piece.patches.len() => {
                    let looped = w.piece.looped.is_some();
                    Phase::Peak(Box::new(Peak::new(
                        w.lives.len(),
                        w.body,
                        w.origins,
                        looped,
                    )))
                }
                None => Phase::Levels(k + 1, None),
            },
            Phase::Peak(mut peak) => match peak.step(&w.lives) {
                None => Phase::Peak(peak),
                Some(peak) => {
                    if peak as usize > ascmearc_synth::player::VOICES {
                        return Err(Error::new(format!(
                            "{peak} voices sound at once at {} Hz, the pool is {}",
                            w.rate,
                            ascmearc_synth::player::VOICES
                        )));
                    }
                    let work = self.work.take().expect("the build's work");
                    return Ok(Some(work.finish(peak)?));
                }
            },
        };
        Ok(None)
    }
}

impl Work {
    /// The tier, the rate, and the hold chosen for `piece` on a device at `device` Hz at
    /// `quality`; the clock begun.
    fn new(piece: Piece, device: u32, quality: Quality) -> Result<Work, Error> {
        let Some((tier, rate, hold)) = tier(&piece, device, quality) else {
            return Err(Error::new(format!(
                "a piece of {} voices costing {} planning voices has no rate within the budget \
                 at {device} Hz",
                piece.peak,
                piece.costs[0] as f64 / f64::from(UNIT)
            )));
        };
        let share = piece.music.quality[tier];
        let players = (piece.channels.iter())
            .map(|c| players_at(c.players, share))
            .collect();
        let tails = (0..piece.channels.len())
            .map(|c| {
                let patch = &piece.patches[usize::from(piece.channels[c].patch)];
                tail_samples(patch, f64::from(rate))
            })
            .collect();
        Ok(Work {
            clock: Clock::begin(&piece, rate),
            origins: Origins::ONCE,
            rate,
            hold,
            tier,
            players,
            body: piece.body(),
            tails,
            sizes: Sizes::begin(&piece),
            panned: None,
            bytes: Vec::new(),
            cursors: [0; 4],
            notes: Out::default(),
            ramps: Out::default(),
            channels: Out::default(),
            curves: Out::default(),
            ramp_count: 0,
            curve_count: 0,
            gain: 0..0,
            first: 0,
            lives: Vec::with_capacity(piece.notes.len()),
            end: 0,
            levels: Vec::with_capacity(piece.patches.len()),
            piece,
        })
    }

    /// The budgets the piece costs at its tier and its rate (as [`choose`] counts them),
    /// rounded up, at least 1.
    fn budgets(&self) -> u32 {
        let cost = u128::from(self.piece.costs[self.tier]) * u128::from(self.rate);
        let budget = u128::from(self.piece.music.budget) * u128::from(UNIT);
        u32::try_from(cost.div_ceil(budget.max(1)))
            .unwrap_or(u32::MAX)
            .max(1)
    }

    /// Room for the timed score's bytes, and each table's first place. The bytes are zeroed
    /// [`ZERO`] at a time ([`Work::zero`]): an allocator that hands back memory it had may
    /// clear tens of megabytes in one go otherwise.
    fn allocate(&mut self) {
        let starts = self.sizes.starts();
        self.bytes = Vec::with_capacity(self.sizes.total());
        self.cursors = [starts[0], starts[1], starts[2], starts[3]];
    }

    /// At most [`ZERO`] more of the bytes zeroed; whether they are all there.
    fn zero(&mut self) -> bool {
        let total = self.sizes.total();
        self.bytes.resize((self.bytes.len() + ZERO).min(total), 0);
        self.bytes.len() == total
    }

    /// The step's records copied into their tables' places: a table that would run past its
    /// size is refused, never written outside it.
    fn flush(&mut self) -> Result<(), Error> {
        let starts = self.sizes.starts();
        let outs = [
            &mut self.notes,
            &mut self.ramps,
            &mut self.channels,
            &mut self.curves,
        ];
        for (k, out) in outs.into_iter().enumerate() {
            let at = self.cursors[k];
            let end = at + out.0.len();
            if end > starts[k + 1] {
                return Err(Error::new("a timed score of another size than its count"));
            }
            self.bytes[at..end].copy_from_slice(&out.0);
            self.cursors[k] = end;
            out.0.clear();
        }
        Ok(())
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
        self.lives
            .push((at, length + tail, self.players[usize::from(n.channel)]));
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

    /// At most [`STEP`] of channel `c`'s curves of `param` (0 gain, 1 pan), from lane `lane`
    /// (`None`: the first of them); the next lane, or `None` once the param is done (and, after
    /// the pan's, the channel's record written).
    fn curves(&mut self, c: usize, param: u8, lane: Option<usize>) -> Result<Option<usize>, Error> {
        let lanes = &self.piece.lanes;
        let key = (c as u32, param);
        let start = lanes.partition_point(|l| (l.owner, l.param) < key);
        let stop = lanes.partition_point(|l| (l.owner, l.param) <= key);
        let pan = f64::from(self.piece.channels[c].pan) / 65536.0;
        let from = match lane {
            Some(lane) => lane,
            None => {
                self.first = self.curve_count;
                start
            }
        };
        let last = (from + STEP).min(stop);
        // A lane's pan is param 2 among the records, its channel's pan added.
        let (kind, offset) = if param == 1 { (2, pan) } else { (0, 0.0) };
        for l in &lanes[from..last] {
            self.curve_count += line(&mut self.curves, &self.clock, l, kind, 0, offset)?;
        }
        if last < stop {
            return Ok(Some(last));
        }
        if param == 0 {
            self.gain = self.first..self.curve_count;
            return Ok(None);
        }
        if start == stop {
            // No pan lane: the channel's pan, flat over everything.
            write_ramp(&mut self.curves, 0, 0, pan, pan, 2);
            self.curve_count += 1;
        }
        let out = &mut self.channels;
        out.u32(self.gain.start);
        out.u32(self.gain.end);
        out.u32(self.first);
        out.u32(self.curve_count);
        out.u64(self.tails[c]);
        out.u16(self.players[c]);
        Ok(None)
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
                    players: self.piece.music.players,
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
                        players: 1,
                        section: 0,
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

    /// The header, the levels, and the patches written; every table checked to have filled its
    /// place exactly. The timed score is built, so only its layout is read back: the full
    /// check of [`Timed::new`] is for bytes from elsewhere.
    fn finish(mut self, peak: u32) -> Result<Timed<Vec<u8>>, Error> {
        let starts = self.sizes.starts();
        if self.cursors != [starts[1], starts[2], starts[3], starts[4]] {
            return Err(Error::new("a timed score of another size than its count"));
        }
        let mut out = Out::with_capacity(HEADER);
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
        out.len(self.sizes.set);
        out.u8(u8::try_from(self.tier).unwrap_or(u8::MAX));
        for (_, value, _) in self.piece.music.players.fields() {
            out.f64(value);
        }
        write_hall(&mut out, self.piece.music.hall);
        debug_assert_eq!(out.0.len(), HEADER);
        for &level in &self.levels {
            out.f64(level);
        }
        let set = set::pack(&self.piece.patches, &Loudness::DEFAULT, &[]);
        let levels = starts[4];
        if out.0.len() - HEADER != starts[5] - levels || set.len() != self.sizes.set {
            return Err(Error::new("a timed score of another size than its count"));
        }
        self.bytes[..HEADER].copy_from_slice(&out.0[..HEADER]);
        self.bytes[levels..starts[5]].copy_from_slice(&out.0[HEADER..]);
        self.bytes[starts[5]..].copy_from_slice(&set);
        let layout = layout(&self.bytes)?;
        Ok(Timed {
            bytes: self.bytes,
            layout,
        })
    }
}

/// The records `lines` become (see [`pieces`]).
fn lines(piece: &Piece, lines: &[Line]) -> usize {
    lines.iter().map(|l| pieces(piece, l)).sum()
}

/// The channels among `lanes` (sorted by channel, then param) that have a pan lane and are not
/// `last`, the one counted before: each counted once, `last` moved on.
fn panned(lanes: &[Line], last: &mut Option<u32>) -> usize {
    let mut count = 0;
    for l in lanes.iter().filter(|l| l.param == 1) {
        if *last != Some(l.owner) {
            *last = Some(l.owner);
            count += 1;
        }
    }
    count
}

/// The most of the voices `lives` (each note's sample from its pass's origin, and its life)
/// that sound at once, in samples: a voice occupies `[a, a + life)` (design §9.4). The lead
/// (the notes before `body`) and the first two passes as they are placed; and, when the piece
/// loops, every pair of passes after, at each length a turn has (`q`, and `q + 1` when the
/// pass is not whole). [`Peak`]'s steps run to the end: the build takes them one at a time.
#[cfg(test)]
pub(crate) fn most(lives: &[(i64, u64, u16)], body: usize, o: Origins, looped: bool) -> u32 {
    let mut peak = Peak::new(lives.len(), body, o, looped);
    loop {
        if let Some(most) = peak.step(lives) {
            return most;
        }
    }
}

/// Some of the voices placed on one pass's origin: `lives[from..to]`, each start at
/// `origin + at`.
#[derive(Clone, Copy, Debug, Default)]
struct Pass {
    from: usize,
    to: usize,
    origin: i64,
}

/// [`most`] a bounded number of voices at a time: each sweep merges two passes' starts (each
/// already in order, since the notes are sorted by onset and a sample is a rising function of
/// the position) and keeps the ends of the voices sounding in a heap, the soonest on top. An
/// end frees its place before a start on the same sample takes one. A note is as many voices
/// as its players.
#[derive(Debug)]
pub(crate) struct Peak {
    sweeps: [[Pass; 2]; 3],
    count: usize,
    sweep: usize,
    /// The next voice of each of the sweep's two passes.
    next: [usize; 2],
    /// The notes sounding: each one's end and its players, the soonest on top.
    ends: BinaryHeap<Reverse<(i64, u16)>>,
    /// Their players, together.
    sounding: u32,
    most: u32,
}

impl Peak {
    pub(crate) fn new(len: usize, body: usize, o: Origins, looped: bool) -> Peak {
        let all = Pass {
            from: 0,
            to: len,
            origin: o.origin as i64,
        };
        let pass = |origin: u64| Pass {
            from: body,
            to: len,
            origin: origin as i64,
        };
        let mut sweeps = [[Pass::default(); 2]; 3];
        let count = if looped {
            let (o1, _) = o.turn(o.origin, o.carry);
            sweeps[0] = [all, pass(o1)];
            let turns = if o.r == 0 { 1 } else { 2 };
            for extra in 0..turns {
                sweeps[1 + extra] = [pass(0), pass(o.q + extra as u64)];
            }
            1 + turns
        } else {
            sweeps[0][0] = all;
            1
        };
        Peak {
            sweeps,
            count,
            sweep: 0,
            next: [0, 0],
            ends: BinaryHeap::new(),
            sounding: 0,
            most: 0,
        }
    }

    /// At most [`STEP`] voices swept; the peak once every sweep is done.
    pub(crate) fn step(&mut self, lives: &[(i64, u64, u16)]) -> Option<u32> {
        let mut swept = 0;
        while self.sweep < self.count {
            let passes = self.sweeps[self.sweep];
            let start = |k: usize, next: usize| {
                let p = passes[k];
                let i = p.from + next;
                (i < p.to).then(|| (p.origin + lives[i].0, lives[i].1, lives[i].2))
            };
            loop {
                if swept == STEP {
                    return None;
                }
                let first = start(0, self.next[0]);
                let second = start(1, self.next[1]);
                let (a, life, players) = match (first, second) {
                    (None, None) => break,
                    (Some(x), Some(y)) if y.0 < x.0 => {
                        self.next[1] += 1;
                        y
                    }
                    (Some(x), _) => {
                        self.next[0] += 1;
                        x
                    }
                    (None, Some(y)) => {
                        self.next[1] += 1;
                        y
                    }
                };
                while let Some(&Reverse((end, gone))) = self.ends.peek()
                    && end <= a
                {
                    self.ends.pop();
                    self.sounding -= u32::from(gone);
                }
                self.ends.push(Reverse((a + life as i64, players)));
                self.sounding += u32::from(players);
                self.most = self.most.max(self.sounding);
                swept += 1;
            }
            self.sweep += 1;
            self.next = [0, 0];
            self.ends.clear();
            self.sounding = 0;
        }
        Some(self.most)
    }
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
