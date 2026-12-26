//! What networks sing and play of a piece, beside the synthesiser's voices: the [`Chorus`] of a
//! [`MusicStream`](crate::MusicStream).
//!
//! Each breath ([`crate::networks::Breath`]) is performed and then made, by [`crate::sing`], some
//! seconds before it sounds, a little with every block and the first to sound first. What is not done
//! when its time comes is done at once: how the work falls is a matter of time alone, and the samples
//! are the same. A performance is kept, up to [`KEPT`] bytes of them, the oldest let go first: a loop
//! and a part that comes again cost only the voice.
//!
//! Unlike the synthesiser's voices this allocates, and a block may take long: a stream with a chorus
//! is rendered ahead of the audio thread, never on it.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::ops::Range;

use ascmearc_neural::{HOP, RATE};
use ascmearc_synth::{Tables, pan_gains};

use crate::Error;
use crate::networks::{Breath, Networks};
use crate::resample::Resampler;
use crate::sing::{Artist, Line, Performance, Rehearsal, Studio, Take};
use crate::timed::TimedScore;
use crate::told::{Told, loud};

/// The artists of a program, by the names that its pieces have for them
/// ([`Networks::names`]).
pub type Artists = BTreeMap<String, Artist>;

/// The most bytes of performances that are kept: some two hours of one voice.
pub const KEPT: usize = 8 << 20;
/// Seconds before a breath sounds that its work may begin.
const AHEAD: u64 = 4;
/// Pieces of work a second for each breath that is on its way: twice as many as a second of a breath
/// of six has.
const PIECES: u64 = 130;
/// Samples from one place to the next where a breath's loudness and pan are worked out.
const GRID: usize = 64;

/// How far a breath is.
#[derive(Debug)]
enum Stage {
    Rehearsed(Box<Rehearsal>),
    Made(Box<Take>),
    /// All of its sound is there; also of one that cannot be sung.
    Done,
}

/// A breath on its way.
#[derive(Debug)]
struct Coming {
    index: u32,
    breath: Breath,
    /// Which of the chorus's artists sings it.
    artist: usize,
    line: Line,
    /// The stream's sample of its pass's first, and of its own.
    origin: i64,
    at: i64,
    stage: Stage,
    /// The place of its sound's first sample among the breath's own, in the resampler's steps.
    first: i64,
    sound: Vec<f32>,
}

/// The performances that are kept, and which came first.
#[derive(Debug, Default)]
struct Kept {
    all: BTreeMap<u32, Performance>,
    order: VecDeque<u32>,
    bytes: usize,
}

impl Kept {
    fn keep(&mut self, breath: u32, performance: Performance) {
        let size = |performance: &Performance| size_of_val(performance.moments.as_slice());
        self.bytes += size(&performance);
        self.order.push_back(breath);
        self.all.insert(breath, performance);
        while self.bytes > KEPT
            && let Some(first) = self.order.pop_front()
        {
            self.bytes -= self.all.remove(&first).as_ref().map_or(0, size);
        }
    }
}

/// The networks' voices of a piece that is playing.
#[derive(Debug)]
pub struct Chorus {
    artists: Arc<Artists>,
    networks: Networks,
    /// For each of the piece's networks: the artist's name, and room to work in.
    studios: Vec<Studio>,
    /// See [`ascmearc_neural::Asked::draws`].
    draws: usize,
    resampler: Resampler,
    /// Samples made.
    position: u64,
    /// Whether every pan is read as 0.
    pub(crate) mono: bool,
    /// The pass and the breath that come next.
    origin: u64,
    carry: u128,
    next: u32,
    coming: Vec<Coming>,
    kept: Kept,
    /// Work that is due, in pieces times the rate.
    owed: u64,
}

impl Chorus {
    /// The chorus of `timed` at its beginning, each breath the best of so many draws; `None` for a
    /// piece without networks. Refused where the piece names one that is not among `artists`.
    pub(crate) fn new<B: AsRef<[u8]>>(
        timed: &TimedScore<B>,
        artists: Arc<Artists>,
        draws: usize,
    ) -> Result<Option<Self>, Error> {
        if timed.breaths() == 0 {
            return Ok(None);
        }
        let networks = timed.networks()?;
        let studio = |name: &String| {
            let artist = artists.get(name);
            let missing = || Error::invalid(alloc::format!("no network is named \"{name}\""));
            let artist = artist.ok_or_else(missing)?;
            if !artist.fits() {
                return Err(Error::invalid(alloc::format!(
                    "the numbers of \"{name}\" do not fit its networks"
                )));
            }
            Ok(Studio::new(artist))
        };
        let studios = networks
            .names
            .iter()
            .map(studio)
            .collect::<Result<_, Error>>()?;
        let origins = timed.origins();
        Ok(Some(Self {
            studios,
            networks,
            artists,
            draws,
            resampler: Resampler::new(RATE, timed.rate()),
            position: 0,
            mono: false,
            origin: origins.origin,
            carry: origins.carry,
            next: 0,
            coming: Vec::new(),
            kept: Kept::default(),
            owed: 0,
        }))
    }

    /// Puts it to the stream's sample `position` in the pass that begins at `origin`, the first one or
    /// a later one. What was performed is kept.
    pub(crate) fn put<B: AsRef<[u8]>>(
        &mut self,
        timed: &TimedScore<B>,
        (position, origin, carry): (u64, u64, u128),
        later: bool,
    ) {
        (self.position, self.origin, self.carry) = (position, origin, carry);
        self.next = if later { timed.breaths_body() } else { 0 };
        (self.owed, self.coming) = (0, Vec::new());
    }

    /// Whether a breath sounds or is on its way.
    pub(crate) fn sounds(&self) -> bool {
        !self.coming.is_empty()
    }

    /// Adds the next frames to `out`, two samples each.
    pub(crate) fn add<B: AsRef<[u8]>>(&mut self, timed: &TimedScore<B>, out: &mut [f32]) {
        let (from, frames) = (self.position as i64, out.len() / 2);
        let to = from + frames as i64;
        let rate = u64::from(timed.rate());
        self.meet(timed, to + (AHEAD * rate) as i64);
        // What sounds now first, whatever it takes.
        for k in 0..self.coming.len() {
            while !self.coming[k].covers(to, &self.resampler) {
                self.work(k);
            }
        }
        self.owed += frames as u64 * PIECES * self.coming.len() as u64;
        while self.owed >= rate {
            self.owed -= rate;
            let undone = |coming: &Coming| !matches!(coming.stage, Stage::Done);
            let Some(k) = self.coming.iter().position(undone) else {
                self.owed = 0;
                break;
            };
            self.work(k);
        }
        for coming in &mut self.coming {
            let gain = self.artists[&self.networks.names[coming.artist]].gain;
            coming.add(timed, &self.resampler, gain, from..to, out, self.mono);
        }
        let resampler = &self.resampler;
        (self.coming).retain(|c| !(matches!(c.stage, Stage::Done) && c.ends(resampler) <= to));
        self.position = to as u64;
    }

    /// Takes in the breaths that begin before the stream's sample `until`.
    fn meet<B: AsRef<[u8]>>(&mut self, timed: &TimedScore<B>, until: i64) {
        loop {
            while let Some(breath) = timed.breath(self.next) {
                let at = self.origin as i64 + breath.at;
                if at >= until {
                    return;
                }
                // One that is over, where the stream begins in the middle.
                if at + breath.length as i64 > self.position as i64 {
                    let coming = self.begin(timed, breath, at);
                    self.coming.extend(coming);
                }
                self.next += 1;
            }
            if !timed.looped() || timed.breaths_body() == timed.breaths() {
                return;
            }
            let (origin, carry) = timed.origins().turn(self.origin, self.carry);
            if origin as i64 >= until {
                return;
            }
            (self.origin, self.carry, self.next) = (origin, carry, timed.breaths_body());
        }
    }

    /// A breath's line; `None` for one that cannot be sung.
    fn begin<B: AsRef<[u8]>>(
        &self,
        timed: &TimedScore<B>,
        breath: Breath,
        at: i64,
    ) -> Option<Coming> {
        let artist = usize::from(breath.network);
        let own = self.artists.get(self.networks.names.get(artist)?)?;
        let line = line(timed, &self.networks, &breath, own);
        let stage = match self.kept.all.get(&self.next) {
            Some(performance) => Stage::Made(Box::new(Take::new(own, &line, performance)?)),
            None => Stage::Rehearsed(Box::new(Rehearsal::new(own, &line, self.draws)?)),
        };
        let mut coming = Coming {
            index: self.next,
            breath,
            artist,
            line,
            origin: self.origin as i64,
            at,
            stage,
            first: 0,
            sound: Vec::new(),
        };
        coming.place(&self.resampler);
        Some(coming)
    }

    /// Does one piece of work on a breath that is not done.
    fn work(&mut self, k: usize) {
        let coming = &mut self.coming[k];
        let artist = &self.artists[&self.networks.names[coming.artist]];
        match &mut coming.stage {
            Stage::Rehearsed(rehearsal) => {
                if rehearsal.go_on(artist) {
                    return;
                }
                let performance = rehearsal.performance();
                let take = (performance.as_ref()).and_then(|p| Take::new(artist, &coming.line, p));
                coming.stage = take.map_or(Stage::Done, |take| Stage::Made(Box::new(take)));
                coming.place(&self.resampler);
                if let Some(performance) = performance {
                    self.kept.keep(coming.index, performance);
                }
            }
            Stage::Made(take) => {
                if !take.go_on(artist, &mut self.studios[coming.artist], &mut coming.sound) {
                    coming.stage = Stage::Done;
                }
            }
            Stage::Done => {}
        }
    }
}

/// What `artist` sings in a breath.
fn line<B: AsRef<[u8]>>(
    timed: &TimedScore<B>,
    networks: &Networks,
    breath: &Breath,
    artist: &Artist,
) -> Line {
    let told = timed.told(networks, breath, artist.zero);
    let width = artist.performer.shape().manner;
    let manner = |told: &Told| {
        let all = artist.manner.iter().chain(&told.manner).copied();
        all.take(width).collect::<Vec<_>>()
    };
    let end = breath.length as f64 / f64::from(timed.rate());
    // Up to 0.6 s after its end.
    let frames = ((end + 0.6) * f64::from(RATE)) as usize / HOP;
    Line {
        manner: told.iter().flat_map(manner).collect(),
        notes: told.iter().map(|told| told.note).collect(),
        loud: loud(&told),
        vowels: timed.vowels(networks, breath, frames),
        consonants: timed.consonants(networks, breath),
        end: end as f32,
        seed: breath.seed,
    }
}

impl Coming {
    /// Where the sound's first sample is, once the take has said it.
    fn place(&mut self, resampler: &Resampler) {
        if let Stage::Made(take) = &self.stage {
            self.first = resampler.steps(f64::from(take.first()));
        }
    }

    /// The step of the sound that sounds at the stream's sample `at`.
    fn step(&self, at: i64, resampler: &Resampler) -> i64 {
        (at - self.at) * resampler.stride() - self.first
    }

    /// Whether the sound is there up to the stream's sample `to`.
    fn covers(&self, to: i64, resampler: &Resampler) -> bool {
        match self.stage {
            Stage::Done => true,
            // The voice comes some 0.2 s before the breath's beginning.
            Stage::Rehearsed(_) => to <= self.at - resampler.steps(0.3) / resampler.stride(),
            Stage::Made(_) => resampler.needs(self.step(to, resampler)) <= self.sound.len() as i64,
        }
    }

    /// The stream's sample after its last, once it is done.
    fn ends(&self, resampler: &Resampler) -> i64 {
        self.at + resampler.after(self.first, self.sound.len())
    }

    /// Adds its samples of `span` to `out`.
    fn add<B: AsRef<[u8]>>(
        &self,
        timed: &TimedScore<B>,
        resampler: &Resampler,
        gain: f64,
        span: Range<i64>,
        out: &mut [f32],
        mono: bool,
    ) {
        if self.sound.is_empty() || self.ends(resampler) <= span.start {
            return;
        }
        // The two sides' strengths at a sample of the stream.
        let sides = |at: i64| {
            let curve = |range: &Range<u32>| value(range, at - self.origin, |k| timed.curve(k));
            let mix = timed.mixes(&self.breath);
            let begun = mix.take_while(|swell| swell.from <= at - self.at).last();
            let moved = begun.map_or(0.0, |swell| swell.value((at - self.at) as f64));
            let db = gain + self.breath.mix + moved + curve(&self.breath.gain);
            let pan = if mono {
                0.0
            } else {
                curve(&self.breath.pan).clamp(-1.0, 1.0)
            };
            let (left, right) = pan_gains(pan);
            let strength = libm::exp(db * (core::f64::consts::LN_10 / 20.0));
            [left * strength, right * strength]
        };
        let grid = GRID as i64;
        let mut now = [0.0; 2];
        let mut next = None;
        for (at, frame) in (span.start..).zip(out.as_chunks_mut::<2>().0) {
            let share = at.rem_euclid(grid);
            if share == 0 || next.is_none() {
                now = next.unwrap_or_else(|| sides(at - share));
                next = Some(sides(at - share + grid));
            }
            let sample = resampler.sample(&self.sound, self.step(at, resampler));
            for (k, side) in frame.iter_mut().enumerate() {
                let to = next.map_or(0.0, |next| next[k]);
                let strength = now[k] + (to - now[k]) * (share as f64 / GRID as f64);
                *side += (f64::from(sample) * strength) as f32;
            }
        }
    }
}

/// The value of a channel's curve at `at`: its last line that has begun, or its first; 0 with none.
fn value(range: &Range<u32>, at: i64, line: impl Fn(u32) -> ascmearc_synth::Ramp) -> f64 {
    let (mut low, mut high) = (range.start, range.end);
    if low >= high {
        return 0.0;
    }
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if line(middle).from <= at {
            low = middle;
        } else {
            high = middle;
        }
    }
    line(low).value(at)
}

#[cfg(test)]
#[path = "chorus_tests.rs"]
mod tests;
