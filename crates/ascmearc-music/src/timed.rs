//! The timed score: a piece at one sample rate, as flat records of integers and floats in bytes.
//! [`TimedBuilder`] makes it from a packed piece in bounded steps; [`TimedScore`] reads it, and
//! implements the player's [`Tables`].
//!
//! After the build **nothing about the piece is computed again**: every sample number by
//! the clock's one rounding, every fixed-point value turned into an `f64` (exactly), every
//! line cut where the tempo turns, the patches' levels measured (by the synth's [`Level`]),
//! the exact voice peak, and the hold the budget asks for.
//!
//! **The layout** (little-endian; a header of `HEADER` bytes, then the tables one after another):
//!
//! | Table | A record | Bytes |
//! |---|---|---|
//! | notes | the synth's, then the networks' breaths, whose patch is their network: `at` (`i64`, samples from its pass's origin), `length` (`u64`, at least 1), pitch and gain (`f64`), seed (`u64`), channel and patch (`u16`), its ramps' range (two `u32`) | 52 |
//! | note ramps | from, to (`i64`, samples of the note's life), start, end (`f64`), param (`u8`: 0 gain, 1 pitch, 2 pan, 3 a vowel, 4 a consonant, and of a breath's 5 a last consonant, 6 a written note) | 33 |
//! | channels | its gain curve's range and its pan curve's (four `u32`), its notes' tail in samples (`u64`), its section's players at the tier (`u16`) | 26 |
//! | curves | as a note ramp, from and to in samples from the pass's origin | 33 |
//! | levels | each patch's, dB (`f64`) | 8 |
//! | patches | a list of sounds' bytes (`ascmearc_synth::bank`, with its own version) | |
//! | phones | a sound of the words: its numbers in order (`f64`) | 312 |
//! | networks | their names and the signs of their words ([`crate::networks`]) | |
//!
//! The header ends with the quality tier the piece was timed at (`u8`) and the numbers its
//! section players differ by (eight `f64`, `section::Players`' fields in order), and the hall (a
//! byte, 1 with one, and five `f64`, `Reverb`'s fields in order; zeros without), the count of the phones,
//! the count of the breaths, how many of them are the lead's, and the bytes of the networks (four `u32`);
//! last, the most plucked voices that sound at once (`u32`).
//!
//! A reader given damaged bytes finds lengths that do not add up and refuses them
//! ([`TimedScore::new`]); a record asked for by an index outside its table reads as nothing.

use alloc::collections::BinaryHeap;
use core::cmp::Reverse;
use core::ops::Range;

use ascmearc_synth::cost::UNIT;
use ascmearc_synth::level::Level;
use ascmearc_synth::player::{self, Param, Patch, Setup, Start, Tables};
use ascmearc_synth::section::{self, Players};
use ascmearc_synth::{Hall, Phone, Reverb, bank, check::range, tail_samples};

use crate::Error;
use crate::bytes::{Out, f64_at, i64_at, u16_at, u32_at, u64_at, u128_at};
use crate::clock::{Clock, Origins, cut_count};
use crate::networks::Networks;
use crate::packed::{
    By, GAIN, PAN, PHONE, PITCH, PackedPiece, Ramp, RampParam, TIERS, hall_of, players_of,
    write_hall, write_phone,
};
use crate::reading::Reading;
use alloc::boxed::Box;
use alloc::vec::Vec;

/// The format's number.
pub(crate) const KIND: u16 = 14;

/// Where the tier and the players' numbers are in the header.
const TIER_AT: usize = 127;
const PLAYERS_AT: usize = 128;
/// Where the hall is: its byte, then its five numbers.
const HALL_AT: usize = 192;

/// The header's size in bytes.
pub(crate) const HEADER: usize = 253;
/// Where the count of the phones is.
const PHONES_AT: usize = 233;
/// Where the networks' counts are: their breaths, the lead's among them, their names' and signs' bytes.
const BREATHS_AT: usize = 237;
/// Where the most plucked voices at once is.
const PLUCKED_AT: usize = 249;
const NOTE: usize = 52;
const RAMP: usize = 33;
const CHANNEL: usize = 26;

/// The music quality a piece is timed at: how many of each section's players it plays
/// ([`PlaybackLimits::quality`](crate::PlaybackLimits::quality)).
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

/// A request to time a piece, as one buffer, for a program that hands it to another thread or module, which
/// reads it back with [`requested`]: the quality, the packed piece (empty: none), the one with its
/// networks, if there is one ([`Playback::by_patches`](crate::Playback::by_patches)), and whose each voice of each
/// scene is, if several share it ([`Reel::part`](crate::Reel::part)).
pub fn request(
    quality: Quality,
    packed: &[u8],
    sung: Option<&[u8]>,
    shares: &[Vec<u8>],
) -> Vec<u8> {
    let sung = sung.unwrap_or_default();
    let shares = match shares {
        [] => Vec::new(),
        shares => crate::bind(&shares.iter().map(Vec::as_slice).collect::<Vec<_>>()),
    };
    let mut bytes = Vec::with_capacity(9 + packed.len() + shares.len() + sung.len());
    bytes.push(quality.byte());
    for part in [packed, &shares] {
        bytes.extend_from_slice(&(part.len() as u32).to_le_bytes());
        bytes.extend_from_slice(part);
    }
    bytes.extend_from_slice(sung);
    bytes
}

/// What a [`request`] asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request<'a> {
    /// The quality.
    pub quality: Quality,
    /// The packed piece; empty where it is wanted with its networks only.
    pub packed: &'a [u8],
    /// The piece with its networks.
    pub sung: Option<&'a [u8]>,
    /// Whose each voice is, to every channel of every scene; no scene where nobody shares it.
    pub shares: Vec<Vec<u8>>,
}

impl Request<'_> {
    /// How many share it: 0 for a piece that is played whole.
    pub fn parts(&self) -> u8 {
        let last = self.shares.iter().flatten().max();
        last.map_or(0, |&last| last.saturating_add(1))
    }
}

/// Reads a [`request`].
pub fn requested(bytes: &[u8]) -> Result<Request<'_>, Error> {
    let short = || Error::damaged("a request that is cut short");
    let (&first, rest) = bytes.split_first().ok_or_else(short)?;
    let quality =
        Quality::from_byte(first).ok_or_else(|| Error::damaged(format!("a quality of {first}")))?;
    fn part(rest: &[u8]) -> Option<(&[u8], &[u8])> {
        let (length, rest) = rest.split_first_chunk()?;
        rest.split_at_checked(u32::from_le_bytes(*length) as usize)
    }
    let (packed, rest) = part(rest).ok_or_else(short)?;
    let (shares, sung) = part(rest).ok_or_else(short)?;
    let shares = match shares {
        [] => Vec::new(),
        shares => crate::unbind(shares)?
            .into_iter()
            .map(<[u8]>::to_vec)
            .collect(),
    };
    Ok(Request {
        shares,
        quality,
        packed,
        sung: Some(sung).filter(|sung| !sung.is_empty()),
    })
}

/// The tier `quality` asks of `piece` on a device at `device` Hz, the rate it is timed at, and
/// the device's rate divided by it ([`TimedScore::rate_divisor`]): see [`Quality`]. `None`: no
/// rate within the budget.
pub fn tier(piece: &PackedPiece, device: u32, quality: Quality) -> Option<(usize, u32, u32)> {
    let m = &piece.limits;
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

/// How many budgets ([`PlaybackLimits::budget`](crate::PlaybackLimits::budget)) `packed` costs at the tier and
/// the rate it is timed at ([`tier`]), rounded up and at least 1: with a budget a thread's share of the work, the
/// threads its voices are rendered on need be no more (a [`Band`](crate::Band)'s). Only its head is read.
pub fn budgets(packed: &[u8], device: u32, quality: Quality) -> Result<u32, Error> {
    let head = Reading::head(packed)?;
    let (cost, rate) = match tier(&head, device, quality) {
        Some((tier, rate, _)) => (head.costs[tier], rate),
        // It is refused when it is timed.
        None => (0, 0),
    };
    let cost = u128::from(cost) * u128::from(rate);
    let budget = u128::from(head.limits.budget) * u128::from(UNIT);
    let budgets = u32::try_from(cost.div_ceil(budget.max(1)));
    Ok(budgets.unwrap_or(u32::MAX).max(1))
}

const LEVEL_SIZE: usize = 8;

/// The most samples a place or a length may count: a piece's 2^17 s at 2^20 Hz, with room.
const SAMPLES: u64 = 1 << 40;

/// Records a build's step makes at most (a patch's measuring steps by the synth's
/// [`ascmearc_synth::level::STEP`]).
pub(crate) const STEP: usize = 4096;

/// Bytes of the timed score a build's step zeroes at most.
const ZERO: usize = 1 << 20;

/// The size of the timed score of `packed`, in bytes: the one home of that number, for a program
/// that places it in memory of its own. It is the same at every rate. A program that holds the
/// piece read already asks it instead ([`PackedPiece::timed_size`]), and reads the bytes once.
pub fn timed_size(packed: &[u8]) -> Result<usize, Error> {
    Ok(PackedPiece::read(packed)?.timed_size())
}

impl PackedPiece {
    /// The size of its timed score, in bytes ([`timed_size`]).
    pub fn timed_size(&self) -> usize {
        Sizes::of(self).total()
    }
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
    bank: usize,
    phones: usize,
    cast: usize,
}

impl Sizes {
    fn of(piece: &PackedPiece) -> Sizes {
        let mut sizes = Sizes::begin(piece);
        sizes.ramps = lines(piece, &piece.ramps);
        sizes.curves = lines(piece, &piece.lanes);
        sizes.unpanned -= panned(&piece.lanes, &mut None);
        sizes
    }

    /// The sizes that need no walk over the lines: theirs are counted onto these
    /// ([`lines`], [`panned`]).
    fn begin(piece: &PackedPiece) -> Sizes {
        Sizes {
            notes: piece.notes.len(),
            ramps: 0,
            channels: piece.channels.len(),
            curves: 0,
            unpanned: piece.channels.len(),
            patches: piece.patches.len(),
            bank: bank::write(&piece.patches).len(),
            phones: piece.phones.len(),
            cast: cast(&piece.networks).len(),
        }
    }

    /// Where each table begins (notes, ramps, channels, curves, levels, the patches, the
    /// phones, the networks), and the end.
    fn starts(&self) -> [usize; 9] {
        let mut starts = [HEADER; 9];
        let sizes = [
            self.notes * NOTE,
            self.ramps * RAMP,
            self.channels * CHANNEL,
            (self.curves + self.unpanned) * RAMP,
            self.patches * LEVEL_SIZE,
            self.bank,
            self.phones * PHONE,
            self.cast,
        ];
        for (k, size) in sizes.into_iter().enumerate() {
            starts[k + 1] = starts[k] + size;
        }
        starts
    }

    fn total(&self) -> usize {
        self.starts()[8]
    }
}

/// The records a line becomes: one, and one more for each tempo segment that begins inside it.
fn pieces(piece: &PackedPiece, line: &Ramp) -> usize {
    if line.param.sung() {
        return 1;
    }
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
    bank: usize,
    phones: usize,
    breaths: usize,
    breaths_body: usize,
    cast: usize,
    notes_at: usize,
    ramps_at: usize,
    channels_at: usize,
    curves_at: usize,
    levels_at: usize,
    bank_at: usize,
    phones_at: usize,
    cast_at: usize,
}

/// A piece at one sample rate. Immutable, and generic over what holds its bytes:
/// `TimedScore<Vec<u8>>` as built, `TimedScore<Arc<[u8]>>` shared between streams
/// ([`TimedScore::shared`]), or `TimedScore<&'static [u8]>` over memory placed by hand
/// ([`TimedScore::new`]).
#[derive(Clone, Debug)]
pub struct TimedScore<B: AsRef<[u8]>> {
    bytes: B,
    layout: Layout,
    muted: alloc::sync::Arc<alloc::collections::BTreeSet<u16>>,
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
        return Err(Error::damaged("a timed score shorter than its header"));
    }
    if u16_at(b, 0) != KIND {
        return Err(Error::damaged("not a timed score"));
    }
    let count = |at| u32_at(b, at) as usize;
    let mut layout = Layout {
        notes: count(99),
        body: count(103),
        ramps: count(107),
        channels: count(111),
        curves: count(115),
        patches: count(119),
        bank: count(123),
        phones: count(PHONES_AT),
        breaths: count(BREATHS_AT),
        breaths_body: count(BREATHS_AT + 4),
        cast: count(BREATHS_AT + 8),
        ..Layout::default()
    };
    // On a 32-bit target a damaged pair of counts may be past a `usize`.
    let apart = || Error::damaged("a timed score's tables do not add up");
    let notes = (layout.notes.checked_add(layout.breaths)).ok_or_else(apart)?;
    let sizes = [
        (notes, NOTE),
        (layout.ramps, RAMP),
        (layout.channels, CHANNEL),
        (layout.curves, RAMP),
        (layout.patches, LEVEL_SIZE),
        (layout.bank, 1),
        (layout.phones, PHONE),
        (layout.cast, 1),
    ];
    let mut at = HEADER;
    let mut starts = [0; 8];
    for (k, (n, size)) in sizes.into_iter().enumerate() {
        starts[k] = at;
        at = n
            .checked_mul(size)
            .and_then(|s| at.checked_add(s))
            .ok_or_else(apart)?;
    }
    if at != b.len() {
        return Err(apart());
    }
    [
        layout.notes_at,
        layout.ramps_at,
        layout.channels_at,
        layout.curves_at,
        layout.levels_at,
        layout.bank_at,
        layout.phones_at,
        layout.cast_at,
    ] = starts;
    Ok(layout)
}

impl<B: AsRef<[u8]>> TimedScore<B> {
    /// The timed score in `bytes`, checked: its kind, its tables' sizes against the bytes, and
    /// every index a record holds against its table. A damaged one is refused.
    pub fn new(bytes: B) -> Result<TimedScore<B>, Error> {
        let layout = layout(bytes.as_ref())?;
        let timed = TimedScore {
            bytes,
            layout,
            muted: Default::default(),
        };
        timed.check()?;
        Ok(timed)
    }

    /// Every index against its table, and the header's numbers against their ranges.
    fn check(&self) -> Result<(), Error> {
        let l = &self.layout;
        let fail = |what: &str| Err(Error::damaged(format!("a damaged timed score: {what}")));
        let networks = self.networks()?;
        if l.body > l.notes
            || l.breaths_body > l.breaths
            || l.channels == 0
            || l.patches + networks.names.len() == 0
        {
            return fail("its counts");
        }
        let rate = self.rate();
        if !range::RATE.holds(f64::from(rate)) || self.rate_divisor() == 0 {
            return fail("its rate");
        }
        if self.voices() == 0 || self.voices() as usize > ascmearc_synth::player::NOTES {
            return fail("its voices");
        }
        if self.peak() as usize > ascmearc_synth::player::VOICES
            || self.plucked() > self.peak()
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
        if (self.looped() || self.leads_on().is_some())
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
        // The lines of the synth's notes, then those of the breaths.
        let lines = match l.breaths {
            0 => l.ramps,
            _ => self.note(l.notes as u32).ramps.start as usize,
        };
        let mut last = i64::MIN;
        for k in 0..l.notes + l.breaths {
            let n = self.note(k as u32);
            let (players, own) = if k < l.notes {
                (l.patches, 0..lines)
            } else {
                (networks.names.len(), lines..l.ramps)
            };
            if k == l.notes {
                last = i64::MIN;
            }
            if !within(&n.ramps, own.end)
                || (n.ramps.start as usize) < own.start
                || usize::from(n.channel) >= l.channels
                || usize::from(n.patch) >= players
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
        let place = |x: i64| x.unsigned_abs() <= 2 * SAMPLES;
        for k in lines..l.ramps {
            let (param, r) = self.line(k as u32);
            if r.from > r.to
                || !place(r.from)
                || !place(r.to)
                || !param.is_some_and(|param| networks.holds(param, r.start, r.end))
            {
                return fail("a line of a breath");
            }
        }
        for k in (0..lines).chain(l.ramps..l.ramps + l.curves) {
            let r = if k < l.ramps {
                self.ramp(k as u32)
            } else {
                self.curve((k - l.ramps) as u32)
            };
            let param = RampParam::of_player(r.param);
            let ranges = match param {
                // A channel's pan and its lane's, added.
                Some(RampParam::Pan) => Some([(2 * PAN.0, 2 * PAN.1); 2]),
                param => param.and_then(|param| param.of_note(l.phones)),
            };
            let Some([start, end]) = ranges else {
                return fail("a ramp");
            };
            if !holds(db(r.start), start)
                || !holds(db(r.end), end)
                || r.from > r.to
                || !place(r.from)
                || !place(r.to)
            {
                return fail("a ramp");
            }
            let sound = |value: f64, vowel| self.phone(value as u32).check(vowel).is_ok();
            if !match param {
                Some(RampParam::Vowel) => sound(r.start, true) && sound(r.end, true),
                Some(RampParam::Consonant) => sound(r.start, false),
                _ => true,
            } {
                return fail("a sound of the words");
            }
        }
        Ok(())
    }

    /// The bytes.
    pub fn bytes(&self) -> &[u8] {
        self.bytes.as_ref()
    }

    /// The rate the piece is timed for: the device's divided by [`TimedScore::rate_divisor`].
    pub fn rate(&self) -> u32 {
        u32_at(self.bytes(), 2)
    }

    /// What the device's rate was divided by to fit the budget, and so how many times each frame
    /// is written (the hold): 1 unless the piece is past
    /// [`PlaybackLimits::budget`](crate::PlaybackLimits::budget) at the device's own rate.
    pub fn rate_divisor(&self) -> u32 {
        u32_at(self.bytes(), 6)
    }

    /// The notes a piece may sound at once: its
    /// [`PlaybackLimits::voices`](crate::PlaybackLimits::voices).
    pub fn voices(&self) -> u32 {
        u32_at(self.bytes(), 10)
    }

    /// The most voices that sound at once, exactly, in samples, each section's players counted:
    /// the player's pool.
    pub fn peak(&self) -> u32 {
        u32_at(self.bytes(), 14)
    }

    /// The most voices of plucked patches that sound at once, counted as [`TimedScore::peak`] is:
    /// the player's delay lines. A voice that gives way ends no later than it would have, so it
    /// is enough for a pool that steals too.
    pub fn plucked(&self) -> u32 {
        u32_at(self.bytes(), PLUCKED_AT)
    }

    /// The quality tier the piece was timed at: 0 to [`TIERS`] − 1.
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

    /// The hall in the rear speakers, if the piece has one.
    pub fn hall(&self) -> Option<Reverb> {
        self.read_hall().ok().flatten()
    }

    fn read_hall(&self) -> Result<Option<Reverb>, Error> {
        let b = self.bytes();
        hall_of(
            b[HALL_AT],
            core::array::from_fn(|k| f64_at(b, HALL_AT + 1 + 8 * k)),
        )
    }

    pub(crate) fn steal_fade(&self) -> f64 {
        f64_at(self.bytes(), 18)
    }

    /// Whether the piece loops.
    pub fn looped(&self) -> bool {
        self.bytes()[26] == 1
    }

    /// A scene's length in whole samples at [`TimedScore::rate`], where the next one begins
    /// ([`Playback::scene`](crate::Playback::scene)); its last notes may sound on.
    pub fn leads_on(&self) -> Option<u64> {
        (self.bytes()[26] == 2).then(|| self.origins().q)
    }

    /// The loop's arithmetic; [`Origins::ONCE`]'s without a loop.
    pub(crate) fn origins(&self) -> Origins {
        let b = self.bytes();
        Origins {
            origin: u64_at(b, 27),
            carry: u128_at(b, 35),
            q: u64_at(b, 51),
            r: u128_at(b, 59),
            den: u128_at(b, 75),
        }
    }

    /// Where its loop begins, in samples at [`TimedScore::rate`]: the lead's length, the notes
    /// before the loop's start; 0 for a piece with no loop.
    pub fn loop_start(&self) -> u64 {
        self.origins().origin
    }

    /// A pass of its loop, in whole samples at [`TimedScore::rate`]: a pass is this or one
    /// sample more, so that the loop never drifts however long it plays; 0 for a piece with no
    /// loop.
    pub fn loop_length(&self) -> u64 {
        self.origins().q
    }

    /// A piece with no loop: the sample after its last voice's last.
    pub fn end(&self) -> u64 {
        u64_at(self.bytes(), 91)
    }

    /// How many breaths, and how many of them are the lead's.
    pub(crate) fn breath_counts(&self) -> (u32, u32) {
        (self.layout.breaths as u32, self.layout.breaths_body as u32)
    }

    /// The bytes of the networks' names and signs.
    pub(crate) fn cast(&self) -> &[u8] {
        let at = self.layout.cast_at;
        &self.bytes()[at..at + self.layout.cast]
    }

    /// Note ramp `k` as a breath's line, and what it is; past the table, nothing.
    pub(crate) fn line(&self, k: u32) -> (Option<RampParam>, player::Ramp) {
        let at = self.layout.ramps_at + k as usize * RAMP;
        let byte = self.bytes().get(at + 32).copied();
        (byte.and_then(RampParam::of_byte), self.ramp(k))
    }

    /// How many notes the synth plays.
    pub fn notes(&self) -> u32 {
        self.layout.notes as u32
    }

    /// The first note of the body: the lead is the notes before it.
    pub(crate) fn body(&self) -> u32 {
        self.layout.body as u32
    }

    /// Note `k`'s sample, counted from its pass's origin.
    pub(crate) fn at(&self, k: u32) -> i64 {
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

    /// The same piece without these voices, by their channels: the others sound as they do with them, to the bit.
    #[must_use]
    pub fn without(mut self, muted: alloc::collections::BTreeSet<u16>) -> Self {
        self.muted = alloc::sync::Arc::new(muted);
        self
    }

    /// Whether a voice is left out.
    pub(crate) fn mutes(&self, channel: u16) -> bool {
        self.muted.contains(&channel)
    }

    /// Each patch's level, in dB.
    pub fn levels(&self) -> impl Iterator<Item = f64> + '_ {
        (0..self.layout.patches)
            .map(|k| f64_at(self.bytes(), self.layout.levels_at + k * LEVEL_SIZE))
    }

    /// What a player of this piece is made from: its patches with their levels, its pool.
    pub fn setup(&self) -> Result<Setup, Error> {
        let l = &self.layout;
        let sounds = bank::read(&self.bytes()[l.bank_at..l.bank_at + l.bank])?;
        if sounds.len() != l.patches {
            return Err(Error::damaged(
                "a timed score's patches and levels disagree",
            ));
        }
        Ok(Setup {
            patches: sounds
                .into_iter()
                .zip(self.levels())
                .map(|(sound, level)| Patch { sound, level })
                .collect(),
            voices: self.peak().max(1) as usize,
            plucked: self.plucked() as usize,
            steal_fade: self.steal_fade(),
            players: self.players(),
        })
    }

    fn record(&self, at: usize) -> player::Ramp {
        let b = self.bytes();
        player::Ramp {
            from: i64_at(b, at),
            to: i64_at(b, at + 8),
            start: f64_at(b, at + 16),
            end: f64_at(b, at + 24),
            param: (b.get(at + 32).copied())
                .and_then(RampParam::of_byte)
                .and_then(RampParam::player)
                .unwrap_or(Param::Gain),
        }
    }
}

/// A record that is not there: nothing, flat.
const NOTHING: player::Ramp = player::Ramp {
    from: 0,
    to: 0,
    start: 0.0,
    end: 0.0,
    param: Param::Gain,
};

impl<B: AsRef<[u8]>> Tables for TimedScore<B> {
    fn ramp(&self, index: u32) -> player::Ramp {
        if index as usize >= self.layout.ramps {
            return NOTHING;
        }
        self.record(self.layout.ramps_at + index as usize * RAMP)
    }

    fn curve(&self, index: u32) -> player::Ramp {
        if index as usize >= self.layout.curves {
            return NOTHING;
        }
        self.record(self.layout.curves_at + index as usize * RAMP)
    }

    fn phone(&self, index: u32) -> Phone {
        let mut phone = Phone::default();
        if (index as usize) < self.layout.phones {
            let at = self.layout.phones_at + index as usize * PHONE;
            for (k, x) in phone.numbers().enumerate() {
                *x = f64_at(self.bytes(), at + 8 * k);
            }
        }
        phone
    }
}

impl TimedScore<Vec<u8>> {
    /// The same timed score with its bytes shared, for several streams of it: moved into an
    /// `Arc`, not read or checked again. On a target with atomic pointers only (`Arc`'s own
    /// condition: not on a processor without them, such as a Cortex-M0).
    #[cfg(target_has_atomic = "ptr")]
    pub fn shared(self) -> TimedScore<alloc::sync::Arc<[u8]>> {
        TimedScore {
            bytes: alloc::sync::Arc::from(self.bytes),
            layout: self.layout,
            muted: self.muted,
        }
    }

    /// `packed` timed for a device at `rate` Hz at `quality`, whole: [`TimedBuilder`]'s steps run to
    /// the end.
    pub fn build(packed: &[u8], rate: u32, quality: Quality) -> Result<TimedScore<Vec<u8>>, Error> {
        let mut build = TimedBuilder::new(packed, rate, quality)?;
        loop {
            match build.step() {
                Progress::More => {}
                Progress::Done(timed) => return Ok(timed),
                Progress::Failed(e) => return Err(e),
            }
        }
    }
}

/// What a step of a [`TimedBuilder`] says.
#[derive(Debug)]
pub enum Progress {
    /// Not done yet: another step.
    More,
    /// The timed score, made.
    Done(TimedScore<Vec<u8>>),
    /// Refused, and why: the build is over.
    Failed(Error),
}

/// The rate a piece is timed for on a device at `rate`, and its hold: the device's own when
/// `cost × rate` is within `budget`; else `rate / k` for the smallest whole `k` that divides
/// `rate` and brings it within, never under `least_rate`; `None` when no `k` does. `cost` is the
/// piece's at its tier ([`PackedPiece::costs`]), in thousandths of a planning voice ([`UNIT`]);
/// `budget` is in planning voices a second.
pub(crate) fn choose(rate: u32, cost: u64, budget: u64, least_rate: u32) -> Option<(u32, u32)> {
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
    /// Channel `c`'s curves, its gain's then its pan's, from lane `lane` (`None`: the
    /// param's lanes not begun).
    Curves {
        c: usize,
        param: RampParam,
        lane: Option<usize>,
    },
    /// Patch `k`'s level being measured.
    Levels(usize, Option<Box<Level>>),
    Peak(Box<Peak>),
    Done,
}

/// What a build knows once the piece is read: the piece, its rate, and the tables being
/// written, each straight into its place in the timed score's bytes.
#[derive(Debug)]
struct Work {
    piece: PackedPiece,
    clock: Clock,
    origins: Origins,
    rate: u32,
    hold: u32,
    /// The quality tier, and each channel's players at it.
    tier: usize,
    players: Vec<u16>,
    /// The first note of the loop's body, and the first breath.
    bodies: [usize; 2],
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
    /// Each note's life, for the peak.
    lives: Vec<Life>,
    /// The sample after the last voice's last.
    end: u64,
    levels: Vec<f64>,
}

/// A timed score being made, a step at a time, so that the thread that makes it can take a
/// message between two: each step is a bounded piece of work (at most about `STEP` records
/// read, checked, counted, written, or swept, or a block of a patch's measuring), so a step stays
/// under a millisecond for a piece at [`NOTES`](crate::packed::NOTES). It holds the packed bytes
/// as given (an `Arc<[u8]>` is not copied).
#[derive(Debug)]
pub struct TimedBuilder<P: AsRef<[u8]>> {
    packed: P,
    device: u32,
    quality: Quality,
    phase: Phase,
    work: Option<Box<Work>>,
}

impl<P: AsRef<[u8]>> TimedBuilder<P> {
    /// Begins timing `packed` for a device at `rate` Hz at `quality`; a rate outside
    /// `range::RATE` is refused. The piece is read and checked, and the tier, the rate, and the
    /// hold chosen ([`tier`]), by the steps: a piece with no rate that fits the budget is
    /// refused by one, with its peak and the rate.
    pub fn new(packed: P, rate: u32, quality: Quality) -> Result<TimedBuilder<P>, Error> {
        if !range::RATE.holds(f64::from(rate)) {
            return Err(Error::UnsupportedRate(rate));
        }
        Ok(TimedBuilder {
            packed,
            device: rate,
            quality,
            phase: Phase::Read(Box::new(Reading::new())),
            work: None,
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
                self.work = None;
                Progress::Failed(e)
            }
        }
    }

    fn advance(&mut self) -> Result<Option<TimedScore<Vec<u8>>>, Error> {
        let phase = core::mem::replace(&mut self.phase, Phase::Done);
        if let Phase::Read(mut reading) = phase {
            self.phase = match reading.step(self.packed.as_ref())? {
                Some(piece) => {
                    let work = Work::new(piece, self.device, self.quality)?;
                    self.work = Some(Box::new(work));
                    Phase::Clock
                }
                None => Phase::Read(reading),
            };
            return Ok(None);
        }
        let Some(w) = self.work.as_deref_mut() else {
            return Err(Error::invalid("the build is over"));
        };
        self.phase = match phase {
            Phase::Read(_) | Phase::Done => return Err(Error::invalid("the build is over")),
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
                        param: RampParam::Gain,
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
                    None if param == RampParam::Gain => Phase::Curves {
                        c,
                        param: RampParam::Pan,
                        lane: None,
                    },
                    None if c + 1 < w.piece.channels.len() => Phase::Curves {
                        c: c + 1,
                        param: RampParam::Gain,
                        lane: None,
                    },
                    None if w.piece.patches.is_empty() => w.peak(),
                    None => Phase::Levels(0, None),
                }
            }
            Phase::Levels(k, measure) => match w.measure(k, measure) {
                Some(m) => Phase::Levels(k, Some(m)),
                None if k + 1 == w.piece.patches.len() => w.peak(),
                None => Phase::Levels(k + 1, None),
            },
            Phase::Peak(mut peak) => match peak.step(&w.lives) {
                None => Phase::Peak(peak),
                Some([peak, plucked]) => {
                    if peak as usize > ascmearc_synth::player::VOICES {
                        return Err(Error::invalid(format!(
                            "{peak} voices sound at once at {} Hz, the pool is {}",
                            w.rate,
                            ascmearc_synth::player::VOICES
                        )));
                    }
                    let work = self.work.take().expect("the build's work");
                    return Ok(Some(work.finish(peak, plucked)?));
                }
            },
        };
        Ok(None)
    }
}

impl Work {
    /// The tier, the rate, and the hold chosen for `piece` on a device at `device` Hz at
    /// `quality`; the clock begun.
    fn new(piece: PackedPiece, device: u32, quality: Quality) -> Result<Work, Error> {
        let Some((tier, rate, hold)) = tier(&piece, device, quality) else {
            return Err(Error::OverBudget {
                peak: piece.peak,
                rate: device,
            });
        };
        let share = piece.limits.quality[tier];
        let players = (piece.channels.iter())
            .map(|c| match c.by {
                By::Patch(patch) => {
                    players_of(&piece.patches[usize::from(patch)], c.players, share)
                }
                // How many of these are made is the cast's to say (`crate::Section`).
                By::Network(_) => c.players,
            })
            .collect();
        let tails = (0..piece.channels.len())
            .map(|c| match piece.channels[c].by {
                By::Patch(patch) => {
                    tail_samples(&piece.patches[usize::from(patch)], f64::from(rate))
                }
                By::Network(_) => 0,
            })
            .collect();
        Ok(Work {
            clock: Clock::begin(&piece, rate),
            origins: Origins::ONCE,
            rate,
            hold,
            tier,
            players,
            bodies: piece.bodies(),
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

    /// Whether the piece has a loop.
    fn turns(&self) -> bool {
        self.piece.looped.is_some_and(|l| l.to.is_none())
    }

    /// The peak's count begun, once every level is known.
    fn peak(&self) -> Phase {
        let (looped, body) = (self.turns(), self.bodies[0]);
        let peak = Peak::new(self.lives.len(), body, self.origins, looped);
        Phase::Peak(Box::new(peak))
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
                return Err(Error::invalid(
                    "a timed score of another size than its count",
                ));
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
            self.ramp_count += line(&mut self.ramps, &self.clock, r, at, 0.0)?;
            ramp += 1;
        }
        let tail = self.tails[usize::from(n.channel)];
        // A piece with no loop ends after its last voice: its origin is 0.
        let last = (self.origins.origin as i64 + at)
            .checked_add((length + tail) as i64)
            .ok_or_else(|| Error::invalid("a note past the arithmetic"))?;
        self.end = self.end.max(last.max(0) as u64);
        if k < self.piece.played {
            let players = self.players[usize::from(n.channel)];
            let plucked = match self.piece.channels[usize::from(n.channel)].by {
                By::Patch(patch) if self.piece.patches[usize::from(patch)].plucked() => players,
                _ => 0,
            };
            self.lives.push((at, length + tail, [players, plucked]));
        }
        let out = &mut self.notes;
        out.i64(at);
        out.u64(length);
        out.f64(f64::from(n.pitch) / 65536.0);
        out.f64(f64::from(n.gain) / 65536.0);
        out.u64(n.seed);
        out.u16(n.channel);
        out.u16(n.by);
        out.u32(first);
        out.u32(self.ramp_count);
        Ok(ramp)
    }

    /// At most [`STEP`] of channel `c`'s curves of `param` (the gain or the pan), from lane `lane`
    /// (`None`: the first of them); the next lane, or `None` once the param is done (and, after
    /// the pan's, the channel's record written).
    fn curves(
        &mut self,
        c: usize,
        param: RampParam,
        lane: Option<usize>,
    ) -> Result<Option<usize>, Error> {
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
        // A lane's pan has its channel's pan added.
        let offset = if param == RampParam::Pan { pan } else { 0.0 };
        for l in &lanes[from..last] {
            self.curve_count += line(&mut self.curves, &self.clock, l, 0, offset)?;
        }
        if last < stop {
            return Ok(Some(last));
        }
        if param == RampParam::Gain {
            self.gain = self.first..self.curve_count;
            return Ok(None);
        }
        if start == stop {
            // No pan lane: the channel's pan, flat over everything.
            write_ramp(&mut self.curves, 0, 0, pan, pan, RampParam::Pan);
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

    /// One step of measuring patch `k` (the synth's [`Level`]); `None` once its level is known.
    fn measure(&mut self, k: usize, level: Option<Box<Level>>) -> Option<Box<Level>> {
        // One under a tone is made as loud as the one it is: a mute takes what it takes.
        let patches = &self.piece.patches;
        let open = patches[..k]
            .iter()
            .position(|open| open.id == patches[k].id);
        if let Some(open) = open {
            self.levels.push(self.levels[open]);
            return None;
        }
        let mut level = level.unwrap_or_else(|| {
            let music = &self.piece.limits;
            // Checked by the piece's reader.
            let level = Level::new(&self.piece.patches[k], music.reference, music.window);
            Box::new(level.expect("a checked patch"))
        });
        match level.step() {
            None => Some(level),
            Some(db) => {
                self.levels.push(db);
                None
            }
        }
    }

    /// The header, the levels, and the patches written; every table checked to have filled its
    /// place exactly. The timed score is built, so only its layout is read back: the full
    /// check of [`TimedScore::new`] is for bytes from elsewhere.
    fn finish(mut self, peak: u32, plucked: u32) -> Result<TimedScore<Vec<u8>>, Error> {
        let starts = self.sizes.starts();
        if self.cursors != [starts[1], starts[2], starts[3], starts[4]] {
            return Err(Error::invalid(
                "a timed score of another size than its count",
            ));
        }
        let mut out = Out::with_capacity(HEADER);
        out.u16(KIND);
        out.u32(self.rate);
        out.u32(self.hold);
        out.u32(self.piece.limits.voices);
        out.u32(peak);
        out.f64(self.piece.limits.steal_fade);
        out.u8((self.piece.looped).map_or(0, |l| if l.to.is_some() { 2 } else { 1 }));
        let o = self.origins;
        out.u64(o.origin);
        out.u128(o.carry);
        out.u64(o.q);
        out.u128(o.r);
        out.u128(o.den);
        out.u64(if self.turns() { 0 } else { self.end });
        out.len(self.piece.played);
        out.len(self.bodies[0]);
        out.len(self.ramp_count as usize);
        out.len(self.piece.channels.len());
        out.len(self.curve_count as usize);
        out.len(self.piece.patches.len());
        out.len(self.sizes.bank);
        out.u8(u8::try_from(self.tier).unwrap_or(u8::MAX));
        for (_, value, _) in self.piece.limits.players.fields() {
            out.f64(value);
        }
        write_hall(&mut out, self.piece.limits.hall);
        out.len(self.sizes.phones);
        out.len(self.piece.notes.len() - self.piece.played);
        out.len(self.bodies[1]);
        out.len(self.sizes.cast);
        out.u32(plucked);
        debug_assert_eq!(out.0.len(), HEADER);
        for &level in &self.levels {
            out.f64(level);
        }
        let bank = bank::write(&self.piece.patches);
        let levels = starts[4];
        if out.0.len() - HEADER != starts[5] - levels || bank.len() != self.sizes.bank {
            return Err(Error::invalid(
                "a timed score of another size than its count",
            ));
        }
        self.bytes[..HEADER].copy_from_slice(&out.0[..HEADER]);
        self.bytes[levels..starts[5]].copy_from_slice(&out.0[HEADER..]);
        self.bytes[starts[5]..starts[6]].copy_from_slice(&bank);
        let mut phones = Out::default();
        (self.piece.phones.iter()).for_each(|p| write_phone(&mut phones, *p));
        self.bytes[starts[6]..starts[7]].copy_from_slice(&phones.0);
        self.bytes[starts[7]..].copy_from_slice(&cast(&self.piece.networks));
        let layout = layout(&self.bytes)?;
        Ok(TimedScore {
            bytes: self.bytes,
            layout,
            muted: Default::default(),
        })
    }
}

/// The networks' names and signs as bytes.
fn cast(networks: &Networks) -> Vec<u8> {
    let mut out = Out::default();
    networks.write(&mut out);
    out.0
}

/// The records `lines` become (see [`pieces`]).
fn lines(piece: &PackedPiece, lines: &[Ramp]) -> usize {
    lines.iter().map(|l| pieces(piece, l)).sum()
}

/// The channels among `lanes` (sorted by channel, then param) that have a pan lane and are not
/// `last`, the one counted before: each counted once, `last` moved on.
fn panned(lanes: &[Ramp], last: &mut Option<u32>) -> usize {
    let mut count = 0;
    for l in lanes.iter().filter(|l| l.param == RampParam::Pan) {
        if *last != Some(l.owner) {
            *last = Some(l.owner);
            count += 1;
        }
    }
    count
}

/// A note as the peak counts it: its sample from its pass's origin, its life in samples, and its
/// voices, all of them and the plucked ones.
type Life = (i64, u64, [u16; 2]);

/// The most of the voices `lives` that sound at once, and the most of the plucked ones: a voice
/// occupies `[a, a + life)`, in samples. The lead (the notes before `body`) and the first two
/// passes as they are placed; and, when the piece loops, every pair of passes after, at each
/// length a turn has (`q`, and `q + 1` when the pass is not whole). [`Peak`]'s steps run to the
/// end: the build takes them one at a time.
#[cfg(test)]
pub(crate) fn most(lives: &[Life], body: usize, o: Origins, looped: bool) -> [u32; 2] {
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

/// The most voices sounding at once, counted a bounded number of voices at a time (`most`, the
/// tests' whole count, is its steps run to the end): each sweep merges two passes' starts (each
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
    /// The notes sounding: each one's end and its voices, the soonest on top.
    ends: BinaryHeap<Reverse<(i64, [u16; 2])>>,
    /// Their voices, together, and the plucked ones.
    sounding: [u32; 2],
    most: [u32; 2],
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
            sounding: [0; 2],
            most: [0; 2],
        }
    }

    /// At most [`STEP`] voices swept; the peak once every sweep is done.
    pub(crate) fn step(&mut self, lives: &[Life]) -> Option<[u32; 2]> {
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
                let (a, life, voices) = match (first, second) {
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
                    for (sounding, gone) in self.sounding.iter_mut().zip(gone) {
                        *sounding -= u32::from(gone);
                    }
                }
                self.ends.push(Reverse((a + life as i64, voices)));
                for (k, voices) in voices.into_iter().enumerate() {
                    self.sounding[k] += u32::from(voices);
                    self.most[k] = self.most[k].max(self.sounding[k]);
                }
                swept += 1;
            }
            self.sweep += 1;
            self.next = [0, 0];
            self.ends.clear();
            self.sounding = [0; 2];
        }
        Some(self.most)
    }
}

/// Writes `l` as records, cut at every tempo segment that begins inside it, each end at its
/// sample less `base` and the line's exact value there plus `offset`; the count written.
fn line(out: &mut Out, clock: &Clock, l: &Ramp, base: i64, offset: f64) -> Result<u32, Error> {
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
    if l.param.sung() {
        let at = (clock.at(l.from)? - base, clock.at(l.to)? - base);
        write_ramp(out, at.0, at.1, start, end, l.param);
        return Ok(1);
    }
    let cuts = clock.cuts(l.from, l.to);
    let mut a = l.from;
    let mut count = 0;
    for &b in cuts.iter().chain(core::iter::once(&l.to)) {
        write_ramp(
            out,
            clock.at(a)? - base,
            clock.at(b)? - base,
            value(a) + offset,
            value(b) + offset,
            l.param,
        );
        count += 1;
        a = b;
    }
    Ok(count)
}

fn write_ramp(out: &mut Out, from: i64, to: i64, start: f64, end: f64, param: RampParam) {
    out.i64(from);
    out.i64(to);
    out.f64(start);
    out.f64(end);
    out.u8(param.byte());
}

#[cfg(test)]
#[path = "timed_tests.rs"]
mod tests;
