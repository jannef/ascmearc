//! The player: a fixed pool of note voices, started on their samples and summed into two channels.
//!
//! The player has no queue and no clock of events. Whoever walks a score calls [`Player::start`]
//! for the notes that begin in the next block, at their offsets in it, then [`Player::render`] for
//! that block. To play a note without a score, [`Player::note`] takes a patch, a key, a length in
//! seconds, and a gain, and the block is rendered with [`NoTables`]: the same samples as the
//! [`Start`] it stands for.
//!
//! - **A voice keeps indices, not borrows.** A note's ramps and its channel's curves are records it
//!   reads by index from the [`Tables`] it is given at each block, a few integers that only move
//!   forward. So a voice is the same size whatever its note holds, and holds no reference into the
//!   score.
//! - **Control values on a fixed grid.** The gain (dB, then `libm::exp`), the pitch's ratio
//!   (semitones, then `libm::exp2`), and the pan's two gains are computed at every [`GRID`]th
//!   sample **counted from the note's pass origin**, and drawn straight between. The grid is
//!   anchored to a sample number, not to a block, so any cut into blocks gives the same samples;
//!   and to the pass, so every pass of a loop computes the very same numbers.
//! - **A note reads its channel as a function of the time since its pass began**, to the end of its
//!   life: a tail that rings past the turn keeps the value its pass ended with.
//! - **Voices are summed in the order they started**, the score's order, never the pool's.
//! - **Pan** is constant-power, and at pan 0 both gains are `√½`, one number, so a centred channel
//!   is the same in both ears to the bit. `set_mono` reads every pan as 0.
//! - **The pool** is `voices` places that sound and as many again for voices giving way. A note
//!   that finds `voices` sounding makes the quietest of them (the oldest of the quietest) give way
//!   over `steal_fade`, a straight fall to zero; a note that finds no place at all (more than
//!   `voices` gave way within one fade) is not played. A compiled piece never steals: the rule is
//!   for generative patterns, and is tested alone.
//! - **Section players** (`section.rs`): a note of `players` above 1 is that many voices, each its
//!   patch as one instrument (`section::soloist`) at its own seat, tuning, vibrato, level,
//!   brightness, and entry, each `1 / √players` in power. A note of one player is the patch as
//!   written, its unison copies and all, to the bit.
//! - **Groups** (`crew.rs`): the places are kept in a fixed number of groups, place `p` in group `p
//!   % groups`, and a [`Crew`] renders each span's groups (one after another, or each on a thread
//!   of its own). One group is rendered straight into the sums; more write each place's samples
//!   apart, which the player then adds in the voices' order: the same additions, so the same bits,
//!   for any number of groups.
//! - **Nothing is allocated, freed, or locked** after [`Player::new`]; the work in a block is
//!   bounded by the pool. The internals are `f64`, and each sample of the sum under 10⁻²⁰ is
//!   written as zero, so the output holds zeros and numbers above 10⁻²⁰ and nothing between.

use core::f64::consts::{FRAC_1_SQRT_2, LN_10, PI};
use core::ops::Range as Span;

use crate::check::{self, Error, Problem, Range};
use crate::crew::{Crew, InTurn, Job};
use crate::filter;
use crate::lanes;
use crate::note::{self, Note, NoteVoice};
use crate::section::{self, Entry, Musician, Players, Vary};
use crate::singer::{Store, Throat};
use crate::slot;
use crate::sound::{PatchLimits, Sound};
use alloc::boxed::Box;
use alloc::vec::Vec;

/// Samples between two control values, counted from a note's pass origin.
pub const GRID: u64 = 32;

/// The most notes a piece may sound at once, each before its section's players: [`VOICES`] is this
/// times [`section::MOST`].
pub const NOTES: usize = 128;

/// The most note voices a player may have: every note at once played by a full section.
pub const VOICES: usize = NOTES * section::MOST as usize;

/// The range of [`Setup::steal_fade`].
pub const STEAL_FADE: Range = Range {
    min: 0.001,
    max: 0.1,
};

/// dB: a patch's level, which brings it to the reference.
pub const LEVEL: Range = Range {
    min: -96.0,
    max: 96.0,
};

/// What a section player's noise seed is apart from the next one's (an odd 64-bit constant).
const PLAYER_SEED: u64 = 0xD1B5_4A32_D192_ED03;

/// Frames summed at once: the accumulators live on the stack.
pub const CHUNK: usize = 256;

/// Notes not yet begun a player holds, as a multiple of its voices: what one block may start.
pub const PENDING: usize = 4;

/// A record a sounding note reads: a straight line of one param from `start` to `end`. A
/// note ramp's `from` and `to` are samples of the note's life; a channel curve's are samples
/// from its pass's origin, below zero in the lead. Before `from` the value is `start`, after
/// `to` it is `end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    /// The sample the line starts at.
    pub from: i64,
    /// The sample the line ends at.
    pub to: i64,
    /// The value at `from` and before.
    pub start: f64,
    /// The value at `to` and after.
    pub end: f64,
    /// What it moves.
    pub param: Param,
}

/// What a ramp moves: added to the note's or the channel's own value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Param {
    /// dB.
    Gain,
    /// Semitones: a note's only.
    Pitch,
    /// −1 left to 1 right: a channel's only.
    Pan,
}

impl Ramp {
    /// The line's value at `x`.
    fn value(&self, x: i64) -> f64 {
        if x <= self.from {
            self.start
        } else if x >= self.to {
            self.end
        } else {
            let share = (x - self.from) as f64 / (self.to - self.from) as f64;
            self.start + (self.end - self.start) * share
        }
    }
}

/// What a sounding note reads. The synth defines it and knows no byte format; the timed score
/// implements it over its bytes. An index outside the tables is the caller's error.
pub trait Tables {
    /// A note ramp, by value.
    fn ramp(&self, index: u32) -> Ramp;
    /// A segment of a channel's curve, by value.
    fn curve(&self, index: u32) -> Ramp;
}

/// A record that is not there: nothing, flat.
const NOTHING: Ramp = Ramp {
    from: 0,
    to: 0,
    start: 0.0,
    end: 0.0,
    param: Param::Gain,
};

/// No tables: what a player whose notes have no ramps and no curves renders with, as every
/// note of [`Player::note`] is. A note that names a record anyway reads a flat zero, which
/// moves nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoTables;

impl Tables for NoTables {
    fn ramp(&self, _: u32) -> Ramp {
        NOTHING
    }

    fn curve(&self, _: u32) -> Ramp {
        NOTHING
    }
}

/// A note to start: plain numbers. A note borrows nothing and copies no list.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    /// Its patch: an index into [`Setup::patches`].
    pub patch: u16,
    /// Its noise's seed.
    pub seed: u64,
    /// Samples it sounds, before its tail: at least 1.
    pub length: u64,
    /// Semitones, 60 = middle C.
    pub pitch: f64,
    /// dB: its own gain and its channel's.
    pub gain_db: f64,
    /// Samples of its life already past: 0, but on a resume.
    pub age: u64,
    /// Its own ramps: indices into [`Tables::ramp`], sorted by `from`.
    pub ramps: Span<u32>,
    /// Its channel's gain segments over its pass: indices into [`Tables::curve`].
    pub gain: Span<u32>,
    /// Its channel's pan segments: the same.
    pub pan: Span<u32>,
    /// Its pass's first sample, in the player's samples: where its curves and its grid count
    /// from.
    pub origin: u64,
    /// The voices that play it: 1, the patch as written; more, its section's players
    /// (`section.rs`), at most [`section::MOST`].
    pub players: u16,
    /// Its section's seed: who its players are.
    pub section: u64,
}

/// A sounding note's new end, and what it reads from there on ([`Player::tie`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Tie {
    /// Its length from its onset, in samples.
    pub length: u64,
    /// The note it goes on as; `None`: only its end moves.
    pub leg: Option<Leg>,
}

/// The note a tied note goes on as: a [`Start`]'s fields, but for the sound, which sounds already.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    /// The sample it goes on as it from.
    pub at: i64,
    /// The sample its ramps are counted from: where it would have begun.
    pub onset: i64,
    /// The sample its curves are counted from: its pass's origin.
    pub origin: i64,
    /// dB, as [`Start::gain_db`].
    pub gain_db: f64,
    /// As [`Start::ramps`].
    pub ramps: Span<u32>,
    /// As [`Start::gain`].
    pub gain: Span<u32>,
    /// As [`Start::pan`].
    pub pan: Span<u32>,
    /// Samples its level and pan take from where they were to where the leg has them.
    pub over: u64,
}

/// A patch: a sound that passes [`crate::validate_patch`], and its level.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    /// The sound the notes play.
    pub sound: Sound,
    /// dB: what brings it to the reference loudness ([`Level`](crate::Level) measures it).
    pub level: f64,
}

/// What a player is made from.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    /// The patches, which a note names by its index.
    pub patches: Vec<Patch>,
    /// Note voices sounding at once: 1 to [`VOICES`].
    pub voices: usize,
    /// Seconds a voice that gives way takes to go.
    pub steal_fade: f64,
    /// How a section's players differ.
    pub players: Players,
}

/// A walk through one param's records, forward only.
#[derive(Clone, Copy, Debug)]
struct Walk {
    /// The record in force: the last of its param whose `from` has come, or the first.
    /// `end` when there is none of its param.
    at: u32,
    /// The next record of its param after `at`, or `end`.
    next: u32,
    end: u32,
    /// `Some`: a note ramp of this param; `None`: a curve segment.
    param: Option<Param>,
    /// Whether `at` and `next` have been found: on the first value asked, where the tables
    /// are at hand.
    ready: bool,
}

impl Walk {
    fn new(span: &Span<u32>, param: Option<Param>) -> Walk {
        Walk {
            at: span.start,
            next: span.end,
            end: span.end.max(span.start),
            param,
            ready: false,
        }
    }

    fn record(&self, tables: &impl Tables, index: u32) -> Ramp {
        match self.param {
            Some(_) => tables.ramp(index),
            None => tables.curve(index),
        }
    }

    /// The first record of the walk's param at `index` or after it, or `end`.
    fn following(&self, tables: &impl Tables, mut index: u32) -> u32 {
        while index < self.end {
            if self
                .param
                .is_none_or(|param| tables.ramp(index).param == param)
            {
                return index;
            }
            index += 1;
        }
        self.end
    }

    /// The value at `x`, which never goes back; 0 with no record.
    fn value(&mut self, tables: &impl Tables, x: i64) -> f64 {
        if !self.ready {
            self.ready = true;
            self.at = self.following(tables, self.at);
            self.next = self.following(tables, self.at.saturating_add(1));
        }
        if self.at >= self.end {
            return 0.0;
        }
        while self.next < self.end && self.record(tables, self.next).from <= x {
            self.at = self.next;
            self.next = self.following(tables, self.at + 1);
        }
        self.record(tables, self.at).value(x)
    }
}

/// The control values at one grid point.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Values {
    gain: f64,
    ratio: f64,
    left: f64,
    right: f64,
    /// dB: the note's own gain and its gain ramps, without its patch's level or its channel's
    /// curve: the dynamic a layer's `bright` follows (`brass.rs`).
    dynamic: f64,
}

/// A note's controls: its own numbers, its walks, and the grid.
#[derive(Clone, Copy, Debug)]
struct Control {
    /// The pass's first sample.
    origin: u64,
    /// The player's sample of the note's life's first: its first sample less its age.
    onset: i64,
    /// dB: the note's gain and its patch's level.
    gain_db: f64,
    /// Semitones from the patch's root.
    semitones: f64,
    /// dB: the note's own gain (and a player's brightness).
    dynamic_db: f64,
    /// A section's player: its seat on the pan, its tuning on the pitch.
    musician: Option<Musician>,
    gain_ramp: Walk,
    pitch_ramp: Walk,
    gain_curve: Walk,
    pan_curve: Walk,
    /// The sample the curves are counted from: the pass's origin, or a leg's ([`Leg::origin`]).
    curves: i64,
    /// The note it goes on as from a sample still ahead, and what is left of its own levels since
    /// it did.
    leg: Option<Onward>,
    carried: Option<Carried>,
    /// The player's sample of the grid point behind (below zero for a note of the lead that
    /// starts in the stream's first samples): `now` is its values, `next` the next's.
    grid: i64,
    now: Values,
    next: Values,
}

/// A [`Leg`] in a voice: its walks begun, and its gain as a change of the note's.
#[derive(Clone, Copy, Debug)]
struct Onward {
    at: i64,
    onset: i64,
    origin: i64,
    gain_db: f64,
    gain_ramp: Walk,
    pitch_ramp: Walk,
    gain_curve: Walk,
    pan_curve: Walk,
    over: u64,
}

/// How far the levels were from a leg's where it began (gain, dynamic, pan), fading to nothing
/// over `over` samples.
#[derive(Clone, Copy, Debug)]
struct Carried {
    at: i64,
    over: u64,
    levels: [f64; 3],
}

impl Control {
    /// The gain and the dynamic in dB, and the pan, at the player's sample `point`.
    #[inline(always)]
    fn levels(&mut self, tables: &impl Tables, point: i64) -> [f64; 3] {
        let pass = point - self.curves;
        let ramp = self.gain_ramp.value(tables, point - self.onset);
        let db = self.gain_db + ramp + self.gain_curve.value(tables, pass);
        let pan = self.pan_curve.value(tables, pass);
        [db, self.dynamic_db + ramp, pan]
    }

    /// The levels of a note held over a seam, from the leg's start on.
    #[cold]
    #[inline(never)]
    fn onward(&mut self, tables: &impl Tables, point: i64) -> [f64; 3] {
        if let Some(leg) = self.leg.take_if(|leg| leg.at <= point) {
            self.go_on(tables, leg, point);
        }
        let mut levels = self.levels(tables, point);
        if let Some(carried) = self.carried {
            let share = 1.0 - (point - carried.at) as f64 / carried.over as f64;
            if share > 0.0 {
                for (level, off) in levels.iter_mut().zip(carried.levels) {
                    *level += share * off;
                }
            } else {
                self.carried = None;
            }
        }
        levels
    }

    /// Goes on as `leg` from `point`, the first grid point it is due at.
    fn go_on(&mut self, tables: &impl Tables, leg: Onward, point: i64) {
        let before = self.levels(tables, point);
        (self.onset, self.curves) = (leg.onset, leg.origin);
        self.gain_db += leg.gain_db;
        self.dynamic_db += leg.gain_db;
        (self.gain_ramp, self.pitch_ramp) = (leg.gain_ramp, leg.pitch_ramp);
        (self.gain_curve, self.pan_curve) = (leg.gain_curve, leg.pan_curve);
        let after = self.levels(tables, point);
        self.carried = Some(Carried {
            at: point,
            over: leg.over.max(1),
            levels: core::array::from_fn(|k| before[k] - after[k]),
        });
    }

    /// The values at the player's sample `point`, a grid point.
    fn at(&mut self, tables: &impl Tables, point: i64) -> Values {
        let [db, dynamic, mut pan] = if self.leg.is_some() || self.carried.is_some() {
            self.onward(tables, point)
        } else {
            self.levels(tables, point)
        };
        let mut semitones = self.semitones + self.pitch_ramp.value(tables, point - self.onset);
        if let Some(musician) = &self.musician {
            semitones += musician.detune(point - self.origin as i64);
            pan += musician.seat;
        }
        let pan = pan.clamp(-1.0, 1.0);
        let (left, right) = pan_gains(pan);
        Values {
            gain: libm::exp(db * (LN_10 / 20.0)),
            ratio: libm::exp2(semitones / 12.0),
            left,
            right,
            dynamic,
        }
    }

    /// The grid point at or before the player's sample `sample`, counted from the origin.
    fn grid_before(&self, sample: u64) -> i64 {
        let since = sample as i64 - self.origin as i64;
        sample as i64 - since.rem_euclid(GRID as i64)
    }

    /// Sets the grid around `sample`, the voice's first.
    fn begin(&mut self, tables: &impl Tables, sample: u64) {
        self.grid = self.grid_before(sample);
        self.now = self.at(tables, self.grid);
        self.next = self.at(tables, self.grid + GRID as i64);
    }

    /// The values at the player's sample `sample`, drawn straight between the grid points;
    /// `sample` only moves forward, one at a time.
    #[inline(always)]
    fn values(&mut self, tables: &impl Tables, sample: u64) -> Values {
        let (sample, grid) = (sample as i64, GRID as i64);
        if sample >= self.grid + grid {
            self.grid += grid;
            self.now = self.next;
            self.next = self.at(tables, self.grid + grid);
        }
        let share = (sample - self.grid) as f64 / GRID as f64;
        let line = |now: f64, next: f64| now + (next - now) * share;
        Values {
            gain: line(self.now.gain, self.next.gain),
            ratio: line(self.now.ratio, self.next.ratio),
            left: line(self.now.left, self.next.left),
            right: line(self.now.right, self.next.right),
            dynamic: line(self.now.dynamic, self.next.dynamic),
        }
    }
}

/// A pan's two gains: constant power, and at 0 both exactly `√½`.
fn pan_gains(pan: f64) -> (f64, f64) {
    if pan == 0.0 {
        return (FRAC_1_SQRT_2, FRAC_1_SQRT_2);
    }
    // Hard right is silence in the left ear, as hard left is in the right (`sin(0)`): the
    // cosine of a quarter turn is not quite zero.
    if pan >= 1.0 {
        return (0.0, 1.0);
    }
    let angle = (pan + 1.0) * PI / 4.0;
    (libm::cos(angle), libm::sin(angle))
}

/// A place in the pool, holding a voice.
#[derive(Clone, Debug)]
struct Place {
    voice: Note,
    control: Control,
    /// The player's sample of its first sample.
    begin: u64,
    /// Giving way: the player's sample its fall starts on, the note's that took its place.
    /// `None`: sounding.
    leaving: Option<u64>,
    /// Whether its controls have been set: on its first sample.
    begun: bool,
    /// What a tie finds it by, its note's onset and seed; its samples late, as a section's player;
    /// and its note's own gain.
    note: (i64, u64),
    late: u64,
    note_db: f64,
}

/// What a group must be: home, between two of a crew's renders.
const HOME: &str = "a crew gives every group back";

/// A fixed share of a player's places, rendered by one thread (`crew.rs`): with `g` groups,
/// place `p` is group `p % g`'s `p / g`th, so the places a pool fills first are spread over
/// every group. It holds its places' voices and their delay lines, and, in a player of more
/// than one group, each place's samples of the span it rendered last, for the player to sum.
#[derive(Clone, Debug)]
pub struct Group {
    places: Vec<Option<Place>>,
    /// The plucks' delay lines: `stride` samples for each place, made with the pool.
    lines: Vec<f32>,
    /// The singers' throats: `singers` for each place, none when no patch sings.
    throats: Vec<Throat>,
    /// The most line and the most throats one note of any patch needs.
    stride: usize,
    singers: usize,
    /// Each place's left and right of a span (`2k` and `2k + 1`); none in a player of one
    /// group, which sums as it renders.
    sums: Vec<[f64; CHUNK]>,
}

impl Group {
    fn new(places: usize, (stride, singers): (usize, usize), apart: bool) -> Group {
        Group {
            places: vec![None; places],
            lines: vec![0.0; places * stride],
            throats: vec![Throat::SILENT; places * singers],
            stride,
            singers,
            sums: if apart {
                vec![[0.0; CHUNK]; 2 * places]
            } else {
                Vec::new()
            },
        }
    }

    /// Renders `job`'s span of every voice it holds into the voice's own sums (zero where it
    /// is silent). A group of a player of one group holds no sums, and renders nothing here.
    pub fn render<T: Tables>(&mut self, tables: &T, job: &Job) {
        let (stride, singers) = (self.stride, self.singers);
        let places = self.places.iter_mut().zip(self.sums.as_chunks_mut::<2>().0);
        for (k, (place, [left, right])) in places.enumerate() {
            let Some(place) = place else {
                continue;
            };
            left[job.span.clone()].fill(0.0);
            right[job.span.clone()].fill(0.0);
            let store = Store {
                lines: &mut self.lines[k * stride..(k + 1) * stride],
                throats: &mut self.throats[k * singers..(k + 1) * singers],
            };
            play(place, store, tables, job, (left, right));
        }
    }

    /// Whether it holds no voice.
    pub fn idle(&self) -> bool {
        self.places.iter().all(Option::is_none)
    }
}

/// Renders `place`'s frames of `job`'s span into `sums`, from its first sample.
#[inline(always)]
fn play<T: Tables>(
    place: &mut Place,
    mut store: Store,
    tables: &T,
    job: &Job,
    (left, right): (&mut [f64; CHUNK], &mut [f64; CHUNK]),
) {
    let from = (place.begin.saturating_sub(job.first) as usize).max(job.span.start);
    let Place {
        voice,
        control,
        leaving,
        begun,
        ..
    } = place;
    let run = Run {
        tables,
        first: job.first,
        frames: from..job.span.end,
        steal: job.steal,
        mono: job.mono,
        leaving: *leaving,
    };
    match voice {
        Note::Mono(voice) => run.play(voice, control, begun, &mut store, left, right),
        Note::Stereo(voice) => run.play(voice, control, begun, &mut store, left, right),
    }
}

/// The player: see the module's documentation.
#[derive(Clone, Debug)]
pub struct Player {
    rate: u32,
    patches: Vec<Patch>,
    /// Each patch as one of its section's players plays it (`section::soloist`), and its
    /// section's width.
    soloists: Vec<(Sound, f64)>,
    /// How a section's players differ.
    numbers: Players,
    /// Each patch's root, as a key number.
    roots: Vec<f64>,
    /// The places, in their groups: at least one.
    groups: Vec<Option<Box<Group>>>,
    /// How many places: twice the voices.
    places: usize,
    /// The places holding a voice, in the order their notes started.
    order: Vec<usize>,
    /// Notes started for a sample not yet reached, in the order they were started.
    pending: Vec<(u64, Start)>,
    voices: usize,
    /// The steal's fall, in samples.
    steal: u64,
    /// The next sample's number: samples rendered since the player was made or reset.
    position: u64,
    mono: bool,
}

impl Player {
    /// A player for `setup` on a device at `rate` Hz: its pool made, every patch checked
    /// against [`PatchLimits::CEILING`] (the loader checks them against the data's limits).
    pub fn new(setup: &Setup, rate: u32) -> Result<Player, Error> {
        Player::new_in(setup, rate, 1)
    }

    /// [`Player::new`] with its places in `groups` groups (held within 1 and its places), for
    /// a crew that renders that many at once ([`Crew::groups`]).
    pub fn new_in(setup: &Setup, rate: u32, groups: usize) -> Result<Player, Error> {
        check::validate_rate(rate)?;
        let error = |field, value: f64, range| Error {
            layer: None,
            field,
            problem: Problem::OutOfRange { value, range },
        };
        let voices = Range::new(1.0, VOICES as f64);
        if !voices.holds(setup.voices as f64) {
            return Err(error("voices", setup.voices as f64, voices));
        }
        if !STEAL_FADE.holds(setup.steal_fade) {
            return Err(error("steal_fade", setup.steal_fade, STEAL_FADE));
        }
        if let Err((field, value, range)) = setup.players.check() {
            return Err(error(field, value, range));
        }
        for patch in &setup.patches {
            check::validate_patch(&patch.sound, &PatchLimits::CEILING)?;
            if !LEVEL.holds(patch.level) {
                return Err(error("level", patch.level, LEVEL));
            }
        }
        let places = 2 * setup.voices;
        let stride = (setup.patches.iter())
            .map(|patch| note::lines(&patch.sound, f64::from(rate)))
            .max()
            .unwrap_or(0);
        let singers = (setup.patches.iter())
            .map(|patch| note::throats(&patch.sound))
            .max()
            .unwrap_or(0);
        let count = groups.clamp(1, places);
        let groups = (0..count)
            .map(|k| {
                Some(Box::new(Group::new(
                    (places - k).div_ceil(count),
                    (stride, singers),
                    count > 1,
                )))
            })
            .collect();
        Ok(Player {
            rate,
            patches: setup.patches.clone(),
            soloists: (setup.patches.iter())
                .map(|patch| (section::soloist(&patch.sound), section::width(&patch.sound)))
                .collect(),
            numbers: setup.players,
            roots: (setup.patches.iter())
                .map(|patch| f64::from(patch.sound.root.unwrap_or(69)))
                .collect(),
            groups,
            places,
            order: Vec::with_capacity(places),
            pending: Vec::with_capacity(PENDING * setup.voices),
            voices: setup.voices,
            steal: (libm::ceil(setup.steal_fade * f64::from(rate)) as u64).max(1),
            position: 0,
            mono: false,
        })
    }

    /// Place `index`.
    fn place(&self, index: usize) -> &Option<Place> {
        let count = self.groups.len();
        let group = self.groups[index % count].as_ref().expect(HOME);
        &group.places[index / count]
    }

    /// Place `index`, to change.
    fn place_mut(&mut self, index: usize) -> &mut Option<Place> {
        let count = self.groups.len();
        let group = self.groups[index % count].as_mut().expect(HOME);
        &mut group.places[index / count]
    }

    /// Starts `note` `offset` frames into the next block rendered. It is let in on its own
    /// sample, as the block is rendered, so what it finds there (who is sounding, who gives
    /// way) does not depend on where blocks are cut. A note of no patch is not played, nor one
    /// that finds no place, nor one past what a player holds of notes not yet begun ([`PENDING`]
    /// times its voices: more than a block of a compiled piece starts).
    pub fn start(&mut self, note: &Start, offset: u32) {
        if usize::from(note.patch) >= self.patches.len()
            || self.pending.len() >= PENDING * self.voices
        {
            return;
        }
        let begin = self.position + u64::from(offset);
        self.pending.push((begin, note.clone()));
    }

    /// Starts one note of `patch` (an index into [`Setup::patches`]) at `key` (semitones, 60 =
    /// middle C, fractions allowed), held `length` seconds before its tail, at `gain_db` dB
    /// (0: as the patch is levelled), `offset` frames into the next block rendered: the plain
    /// way to play a note, with no [`Tables`] to write. Render it with [`NoTables`].
    ///
    /// It is [`Player::start`] with the [`Start`] that [`Player::note_start`] makes, so it
    /// gives the very same samples, and it is let in, or not, by the same rules. Every such note
    /// of a patch has the patch's own noise seed, so it sounds the same each time it is played;
    /// for other noise, change the `seed` of `note_start`'s [`Start`] and call `start`. Like
    /// `start` it allocates nothing: call it on the audio thread, between two [`Player::render`]s.
    ///
    /// ```
    /// use ascmearc_synth::player::{NoTables, Patch, Player, Setup};
    /// use ascmearc_synth::section::Players;
    /// use ascmearc_synth::{Layer, Move, Sound, Wave};
    ///
    /// // A patch: a sound with a root, the key its numbers are written at.
    /// let mut layer = Layer::new(Wave::Triangle);
    /// layer.freq = Some(Move::fixed(440.0));
    /// layer.hold = 0.5;
    /// let mut sound = Sound::new("flute", vec![layer]);
    /// sound.root = Some(69);
    /// let setup = Setup {
    ///     patches: vec![Patch { sound, level: 0.0 }],
    ///     voices: 8,
    ///     steal_fade: 0.01,
    ///     players: Players::DEFAULT,
    /// };
    /// let mut player = Player::new(&setup, 48_000)?;
    ///
    /// // Middle C for a quarter of a second, 6 dB down, from the next block's first frame.
    /// player.note(0, 60.0, 0.25, -6.0, 0);
    /// let mut out = vec![0.0_f32; 2 * 48_000]; // one second, two channels interleaved
    /// for block in out.chunks_mut(2 * 256) {
    ///     player.render(&NoTables, block);
    /// }
    /// assert!(out.iter().any(|&sample| sample != 0.0));
    /// assert_eq!(player.sounding(), 0); // the note and its tail are over
    /// # Ok::<(), ascmearc_synth::Error>(())
    /// ```
    pub fn note(&mut self, patch: u16, key: f64, length: f64, gain_db: f64, offset: u32) {
        let note = self.note_start(patch, key, length, gain_db);
        self.start(&note, offset);
    }

    /// The [`Start`] that [`Player::note`] plays with the same numbers: no ramps and no curves,
    /// one player, the patch's own seed (its slot 0's, so every such note of a patch has the
    /// same noise), `length` seconds rounded to samples (at least one), and as its pass the
    /// player's own samples from 0. A note of no patch is given seed 0, and is not played.
    pub fn note_start(&self, patch: u16, key: f64, length: f64, gain_db: f64) -> Start {
        let seed = self.patches.get(usize::from(patch)).map_or(0, |patch| {
            let sound = &patch.sound;
            slot::seed(sound.seed.as_deref().unwrap_or(&sound.id), 0)
        });
        // `as` holds NaN and below zero to 0, too long to `u64::MAX`.
        let length = (libm::round(length * f64::from(self.rate)) as u64).max(1);
        Start {
            patch,
            seed,
            length,
            pitch: key,
            gain_db,
            age: 0,
            ramps: 0..0,
            gain: 0..0,
            pan: 0..0,
            origin: 0,
            players: 1,
            section: 0,
        }
    }

    /// Lets `note` in on the player's sample `begin`, every voice having been rendered up to it
    /// and those that have ended let go: its one voice, or its section's players, in turn.
    fn admit(&mut self, note: &Start, begin: u64) {
        let players = note.players.clamp(1, section::MOST);
        if players == 1 {
            self.admit_voice(note, begin, None);
            return;
        }
        let rate = f64::from(self.rate);
        let (_, width) = self.soloists[usize::from(note.patch)];
        for k in 0..players {
            let musician = Musician::new(&self.numbers, note.section, (k, players), width, rate);
            let entry = Entry::new(&self.numbers, note.seed, k, rate);
            self.admit_voice(note, begin, Some((k, musician, entry)));
        }
    }

    /// Lets in one voice of `note` on the player's sample `begin`: the note as written, or
    /// player `k` of its section, who is `musician` and enters as `entry` says.
    fn admit_voice(&mut self, note: &Start, begin: u64, player: Option<(u16, Musician, Entry)>) {
        // A note that finds no free place is dropped before it makes anyone give way, as the
        // engine's pool drops it: no voice falls for a note that is not played.
        let Some(free) = (0..self.places).find(|&index| self.place(index).is_none()) else {
            return;
        };
        if self.sounding() >= self.voices {
            self.give_way(begin);
        }
        let count = self.groups.len();
        let group = self.groups[free % count].as_deref_mut().expect(HOME);
        let singers = group.singers;
        let throats = &mut group.throats[free / count * singers..(free / count + 1) * singers];
        let patch = &self.patches[usize::from(note.patch)];
        let onset = begin as i64 - note.age as i64;
        // A singer's slow unevenness runs on from note to note, and every pass has the same.
        let since = (onset - note.origin as i64) as f64 / f64::from(self.rate);
        let mut late = 0;
        let (voice, gain_db, dynamic_db, musician, begin) = match player {
            None => {
                let life = (note.length, note.age);
                let vary = Vary {
                    since,
                    who: u64::from(note.patch),
                    ..Vary::NONE
                };
                let voice = Note::new(&patch.sound, self.rate, note.seed, life, &vary, throats);
                (voice, note.gain_db + patch.level, note.gain_db, None, begin)
            }
            Some((k, musician, entry)) => {
                // A player enters `delay` late and ends with the note: within it, so a note
                // shorter than the delay ends no later than its life the pool's peak counts.
                let delay = entry.delay.min(note.length.saturating_sub(1));
                let length = note.length.saturating_sub(delay).max(1);
                late = delay;
                let (age, begin) = match note.age.checked_sub(delay) {
                    Some(age) => (age, begin),
                    None => (0, begin + (delay - note.age)),
                };
                let vary = Vary {
                    vibrato_rate: musician.vibrato_rate,
                    vibrato_depth: musician.vibrato_depth,
                    vibrato_phase: entry.vibrato,
                    mouth: musician.mouth,
                    pitch: musician.pitch,
                    since,
                    who: note
                        .section
                        .wrapping_add(u64::from(k + 1).wrapping_mul(PLAYER_SEED)),
                };
                // Each player its own noise: a stream past the note's.
                let seed = (note.seed).wrapping_add(u64::from(k + 1).wrapping_mul(PLAYER_SEED));
                let sound = &self.soloists[usize::from(note.patch)].0;
                let voice = Note::new(sound, self.rate, seed, (length, age), &vary, throats);
                let share = section::share_db(note.players.clamp(1, section::MOST));
                let gain_db = note.gain_db + patch.level + share + musician.level;
                let dynamic_db = note.gain_db + musician.bright;
                (voice, gain_db, dynamic_db, Some(musician), begin)
            }
        };
        let walk = Walk::new;
        let control = Control {
            origin: note.origin,
            onset,
            gain_db,
            semitones: note.pitch - self.roots[usize::from(note.patch)],
            dynamic_db,
            musician,
            gain_ramp: walk(&note.ramps, Some(Param::Gain)),
            pitch_ramp: walk(&note.ramps, Some(Param::Pitch)),
            gain_curve: walk(&note.gain, None),
            pan_curve: walk(&note.pan, None),
            curves: note.origin as i64,
            leg: None,
            carried: None,
            grid: 0,
            now: Values {
                gain: 0.0,
                ratio: 1.0,
                left: 0.0,
                right: 0.0,
                dynamic: 0.0,
            },
            next: Values {
                gain: 0.0,
                ratio: 1.0,
                left: 0.0,
                right: 0.0,
                dynamic: 0.0,
            },
        };
        *self.place_mut(free) = Some(Place {
            voice,
            control,
            begin,
            leaving: None,
            begun: false,
            note: (onset, note.seed),
            late,
            note_db: note.gain_db,
        });
        self.order.push(free);
    }

    /// The note of `seed` that began (or would have, at its age) on the player's sample `onset`,
    /// started by now and not yet falling, given another end, and what it goes on as. One that does
    /// not sound is left alone. The samples are those of a note started so in the first place, but
    /// for a move with no `over` ([`crate::sound::Move`]), which keeps the length it was started
    /// with.
    pub fn tie(&mut self, onset: i64, seed: u64, tie: &Tie) {
        // A note that begins on this very sample is not in its place yet.
        self.let_go(self.position);
        self.admit_until(self.position);
        let places = (self.groups.iter_mut().flatten()).flat_map(|group| group.places.iter_mut());
        for place in places.flatten().filter(|p| p.note == (onset, seed)) {
            let length = tie.length.saturating_sub(place.late);
            place.voice.hold_to(length);
            let Some(leg) = &tie.leg else { continue };
            place.control.leg = Some(Onward {
                at: leg.at,
                onset: leg.onset,
                origin: leg.origin,
                gain_db: leg.gain_db - place.note_db,
                gain_ramp: Walk::new(&leg.ramps, Some(Param::Gain)),
                pitch_ramp: Walk::new(&leg.ramps, Some(Param::Pitch)),
                gain_curve: Walk::new(&leg.gain, None),
                pan_curve: Walk::new(&leg.pan, None),
                over: leg.over,
            });
            place.note_db = leg.gain_db;
        }
    }

    /// The quietest sounding voice (the oldest of them) gives way, its fall starting on the
    /// player's sample `from`.
    fn give_way(&mut self, from: u64) {
        let mut quietest: Option<(f64, usize)> = None;
        for &index in &self.order {
            let Some(place) = self.place(index) else {
                continue;
            };
            if place.leaving.is_some() {
                continue;
            }
            // A note that has not begun is the newest, and its envelope's zero is not quiet.
            let level = if place.begun {
                place.control.now.gain * place.voice.level()
            } else {
                f64::INFINITY
            };
            if quietest.is_none_or(|(least, _)| level < least) {
                quietest = Some((level, index));
            }
        }
        if let Some((_, index)) = quietest
            && let Some(place) = self.place_mut(index)
        {
            place.leaving = Some(from);
        }
    }

    /// The next block, stereo and interleaved: `out.len() / 2` frames. The voices read their
    /// ramps and their channels' curves from `tables`, by index.
    ///
    /// # Panics
    ///
    /// If `out`'s length is odd.
    pub fn render(&mut self, tables: &impl Tables, out: &mut [f32]) {
        self.render_with(tables, &mut InTurn(1), out);
    }

    /// [`Player::render`], its groups rendered by `crew` (`crew.rs`): the same bits whoever
    /// renders them.
    ///
    /// # Panics
    ///
    /// If `out`'s length is odd, or the crew does not give a group back.
    pub fn render_with<T: Tables, C: Crew<T>>(
        &mut self,
        tables: &T,
        crew: &mut C,
        out: &mut [f32],
    ) {
        assert!(out.len().is_multiple_of(2), "two channels, interleaved");
        for chunk in out.chunks_mut(2 * CHUNK) {
            self.render_chunk(tables, crew, chunk);
        }
    }

    fn render_chunk<T: Tables, C: Crew<T>>(&mut self, tables: &T, crew: &mut C, out: &mut [f32]) {
        let frames = out.len() / 2;
        let mut left = [0.0_f64; CHUNK];
        let mut right = [0.0_f64; CHUNK];
        let first = self.position;
        let mut done = 0;
        loop {
            let now = first + done as u64;
            self.let_go(now);
            self.admit_until(now);
            // Up to the next note's sample, or the chunk's end.
            let until = (self.pending.iter())
                .map(|&(begin, _)| begin)
                .filter(|&begin| begin < first + frames as u64)
                .min()
                .map_or(frames, |begin| (begin - first) as usize);
            let job = Job {
                first,
                span: done..until,
                steal: self.steal,
                mono: self.mono,
            };
            if self.groups.len() == 1 {
                self.render_span(tables, &job, &mut left, &mut right);
            } else {
                crew.render(tables, &mut self.groups, &job);
                self.sum(&job, &mut left, &mut right);
            }
            done = until;
            if done == frames {
                break;
            }
        }
        for (frame, pair) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            pair[0] = filter::flush(left[frame]) as f32;
            pair[1] = filter::flush(right[frame]) as f32;
        }
        self.position += frames as u64;
        self.let_go(self.position);
    }

    /// Lets in, in the order they were started, the notes whose sample is `now` or before.
    fn admit_until(&mut self, now: u64) {
        let mut index = 0;
        while index < self.pending.len() {
            if self.pending[index].0 <= now {
                let (begin, note) = self.pending.remove(index);
                self.admit(&note, begin.max(now));
            } else {
                index += 1;
            }
        }
    }

    /// Frees the places whose voices have ended by the player's sample `now`: every sample of
    /// their life, or of their fall, made.
    fn let_go(&mut self, now: u64) {
        let (groups, steal) = (&mut self.groups, self.steal);
        let count = groups.len();
        self.order.retain(|&index| {
            let group = groups[index % count].as_mut().expect(HOME);
            let place = &mut group.places[index / count];
            let ended = place.as_ref().is_none_or(|place| {
                place.begin < now
                    && (place.voice.finished()
                        || place.leaving.is_some_and(|from| now >= from + steal))
            });
            if ended {
                *place = None;
            }
            !ended
        });
    }

    /// A player of one group: adds every voice's frames of `job`'s span into the two sums, in
    /// the order the voices started.
    fn render_span(
        &mut self,
        tables: &impl Tables,
        job: &Job,
        left: &mut [f64; CHUNK],
        right: &mut [f64; CHUNK],
    ) {
        let group = self.groups[0].as_deref_mut().expect(HOME);
        let (stride, singers) = (group.stride, group.singers);
        for &index in &self.order {
            let Some(place) = &mut group.places[index] else {
                continue;
            };
            let store = Store {
                lines: &mut group.lines[index * stride..(index + 1) * stride],
                throats: &mut group.throats[index * singers..(index + 1) * singers],
            };
            play(place, store, tables, job, (left, right));
        }
    }

    /// A player of groups, once its crew has rendered `job`: adds each voice's samples of the
    /// span into the two sums, in the order the voices started. These are the very additions
    /// [`Player::render_span`] makes (a voice silent on a frame adds a zero there, which
    /// changes no sum: a sum that starts at `+0` is never `−0`).
    fn sum(&self, job: &Job, left: &mut [f64; CHUNK], right: &mut [f64; CHUNK]) {
        let count = self.groups.len();
        for &index in &self.order {
            let group = self.groups[index % count].as_deref().expect(HOME);
            let k = index / count;
            let (from, to) = (&group.sums[2 * k], &group.sums[2 * k + 1]);
            for frame in job.span.clone() {
                left[frame] += from[frame];
                right[frame] += to[frame];
            }
        }
    }

    /// Every note into its tail: each falls from where it is.
    ///
    /// Notes started for a sample not yet reached are let go too, unheard.
    pub fn release_all(&mut self) {
        self.pending.clear();
        for group in self.groups.iter_mut().flatten() {
            for place in group.places.iter_mut().flatten() {
                place.voice.release();
            }
        }
    }

    /// Every voice free, and the samples counted from 0 again. No allocation; the work is
    /// bounded by the pool.
    pub fn reset(&mut self) {
        self.reset_at(0);
    }

    /// Every voice free, and the next sample's number `position`: a stream that begins in the
    /// middle of its piece (a resume) counts its samples as the piece does, so its notes' origins
    /// are the piece's. No allocation; the work is bounded by the pool.
    pub fn reset_at(&mut self, position: u64) {
        for group in self.groups.iter_mut().flatten() {
            group.places.fill(None);
        }
        self.order.clear();
        self.pending.clear();
        self.position = position;
    }

    /// Reads every pan as 0 (`true`), or as written: from the next block on.
    pub fn set_mono(&mut self, mono: bool) {
        self.mono = mono;
    }

    /// The voices sounding now: those giving way and those that have ended not counted.
    pub fn sounding(&self) -> usize {
        (self.order.iter())
            .filter(|&&index| {
                self.place(index)
                    .as_ref()
                    .is_some_and(|place| place.leaving.is_none() && !place.voice.finished())
            })
            .count()
    }

    /// The next sample's number: samples rendered since the player was made or reset.
    pub fn position(&self) -> u64 {
        self.position
    }
}

/// One voice's frames of a span: what [`Run::play`] needs besides the voice.
struct Run<'a, T> {
    tables: &'a T,
    /// The chunk's first sample.
    first: u64,
    frames: Span<usize>,
    steal: u64,
    mono: bool,
    leaving: Option<u64>,
}

impl<T: Tables> Run<'_, T> {
    /// Adds `voice`'s frames into the two sums, each placed by its controls ([`lanes::place`]);
    /// stops at its end, or at the end of its fall when it gives way.
    fn play<const N: usize>(
        &self,
        voice: &mut NoteVoice<N>,
        control: &mut Control,
        begun: &mut bool,
        store: &mut Store,
        left: &mut [f64; CHUNK],
        right: &mut [f64; CHUNK],
    ) {
        let (steal, leaving) = (self.steal, self.leaving);
        for frame in self.frames.clone() {
            let sample = self.first + frame as u64;
            if voice.finished() || leaving.is_some_and(|from| sample >= from + steal) {
                break;
            }
            if !*begun {
                control.begin(self.tables, sample);
                *begun = true;
            }
            let values = control.values(self.tables, sample);
            let mut gain = values.gain;
            if let Some(from) = leaving
                && sample >= from
            {
                // A straight fall that reaches zero on its last sample.
                gain *= 1.0 - (sample - from + 1) as f64 / steal as f64;
            }
            let out = voice.next_at(values.ratio, values.dynamic, store);
            let (l, r) = lanes::place(out, gain, (values.left, values.right), self.mono);
            left[frame] += l;
            right[frame] += r;
        }
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
