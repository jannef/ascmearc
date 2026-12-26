//! What networks sing and play of a piece, beside the synthesiser's voices: the [`Chorus`] of a
//! [`MusicStream`](crate::MusicStream).
//!
//! Each breath ([`crate::networks::Breath`]) is performed and then made, by [`crate::sing`], ahead of
//! its time, a little with every block: always the one whose sound is done the least far. What is not
//! done when its time comes is done at once: how the work falls is a matter of time alone, and the
//! samples are the same.
//!
//! A performance is kept while there is room ([`KEPT`]), so a loop's later passes, a stream begun
//! again, and one that goes on at a mark perform nothing that was kept. A repeat that the score writes
//! out is other breaths, performed anew. Of the sound only what is to come is held, up to [`AHEAD`]
//! seconds of it, 0.7 MB; and of each breath on its way what [`Take`] says.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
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
const KEPT: usize = 8 << 20;
/// Seconds before a breath sounds that its work may begin, and half its own length more, for the
/// performer has all of it to do before the first sample; and how far ahead its sound is made.
const AHEAD: i64 = 4;
/// Seconds more than it is asked for that a chorus makes ready before it begins: a breath that begins
/// soon after has not had the time before it that others have.
const SOON: i64 = 1;
/// Pieces of work a second for each breath on its way. Each second of one has some 50 with 4 draws, and
/// 90 with 16, at most 60 of them before its first sample.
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

/// The performances that are kept, and their bytes.
#[derive(Debug, Default)]
struct Kept {
    all: BTreeMap<u32, Performance>,
    bytes: usize,
}

impl Kept {
    /// Keeps one if there is room. None is let go for it: in a loop that one would come again first.
    fn keep(&mut self, breath: u32, performance: Performance) {
        let size = size_of_val(performance.moments.as_slice());
        if self.bytes + size <= KEPT && !self.all.contains_key(&breath) {
            self.bytes += size;
            self.all.insert(breath, performance);
        }
    }
}

/// The networks' voices of a piece that is playing.
#[derive(Debug)]
pub(crate) struct Chorus {
    artists: Arc<Artists>,
    networks: Networks,
    /// For each of the piece's networks: the artist's name, and room to work in.
    studios: Vec<Studio>,
    /// See [`ascmearc_neural::Asked::draws`].
    draws: usize,
    resampler: Resampler,
    /// Samples made.
    position: u64,
    /// The breaths in the order in which their work begins: of the first pass, and of a later one.
    order: [Vec<u32>; 2],
    /// See [`moved`].
    moved: Vec<i64>,
    /// The pass that is met now, whether it is a later one, and the next place in its order.
    origin: u64,
    carry: u128,
    later: bool,
    next: usize,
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
        // Those of a choir each need a seed and a place of their own.
        let mut breaths = (0..timed.breaths()).filter_map(|k| timed.breath(k));
        if breaths.any(|breath| breath.players > 1) {
            return Err(Error::invalid("a network's voice has more than one player"));
        }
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
        let order = |first: u32| {
            let mut order: Vec<u32> = (first..timed.breaths()).collect();
            order.sort_by_key(|k| timed.breath(*k).map(|breath| breath.at - lead(&breath)));
            order
        };
        let origins = timed.origins();
        let apart = |network: u16| artists[&networks.names[usize::from(network)]].apart;
        Ok(Some(Self {
            moved: moved(timed, apart),
            order: [order(0), order(timed.breaths_body())],
            studios,
            networks,
            artists,
            draws,
            resampler: Resampler::new(RATE, timed.rate()),
            position: 0,
            later: false,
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
    pub(crate) fn put(&mut self, (position, origin, carry): (u64, u64, u128), later: bool) {
        (self.position, self.origin, self.carry) = (position, origin, carry);
        (self.later, self.next) = (later, 0);
        (self.owed, self.coming) = (0, Vec::new());
    }

    /// Whether a breath sounds or is on its way.
    pub(crate) fn sounds(&self) -> bool {
        !self.coming.is_empty()
    }

    /// See [`crate::MusicStream::ready`].
    pub(crate) fn ready<B: AsRef<[u8]>>(
        &mut self,
        timed: &TimedScore<B>,
        frames: usize,
        hurry: bool,
    ) -> bool {
        let to = self.position as i64 + frames as i64 + SOON * i64::from(timed.rate());
        self.meet(timed, to);
        let resampler = &self.resampler;
        if hurry {
            self.coming.retain(|coming| coming.covers(to, resampler));
            return true;
        }
        // One breath is finished before the next, the shortest first, so that a hurry leaves out few.
        // After those that sound soon, the first sound of each whose work should have begun before now.
        let ahead = self.position as i64 + AHEAD * i64::from(timed.rate());
        let next = |open: &dyn Fn(&Coming) -> bool| {
            let open = (0..self.coming.len()).filter(|k| open(&self.coming[*k]));
            open.min_by_key(|k| self.coming[*k].breath.length)
        };
        let soon = next(&|coming| !coming.covers(to, resampler));
        let late = |coming: &Coming| {
            let begun = matches!(coming.stage, Stage::Done) || !coming.sound.is_empty();
            !begun && coming.at - lead(&coming.breath) < ahead
        };
        let Some(k) = soon.or_else(|| next(&late)) else {
            return true;
        };
        self.work(k);
        false
    }

    /// Adds the next frames to `out`, two samples each; `mono` reads every pan as 0.
    pub(crate) fn add<B: AsRef<[u8]>>(
        &mut self,
        timed: &TimedScore<B>,
        out: &mut [f32],
        mono: bool,
    ) {
        let (from, frames) = (self.position as i64, out.len() / 2);
        let to = from + frames as i64;
        self.meet(timed, to);
        self.catch_up(to);
        self.work_ahead(frames, to, timed.rate());
        for coming in &mut self.coming {
            let gain = self.artists[&self.networks.names[coming.artist]].gain;
            coming.add(timed, &self.resampler, gain, from..to, out, mono);
            coming.forget(to, &self.resampler);
        }
        let resampler = &self.resampler;
        (self.coming).retain(|c| !(matches!(c.stage, Stage::Done) && c.ends(resampler) <= to));
        self.position = to as u64;
    }

    /// Does all that is needed up to the stream's sample `to`, however long it takes, and says how
    /// many pieces of work that was.
    fn catch_up(&mut self, to: i64) -> usize {
        let mut pieces = 0;
        for k in 0..self.coming.len() {
            while !self.coming[k].covers(to, &self.resampler) {
                self.work(k);
                pieces += 1;
            }
        }
        pieces
    }

    /// Does the work that is due after so many frames more, up to the stream's sample `to`.
    fn work_ahead(&mut self, frames: usize, to: i64, rate: u32) {
        let (rate, until) = (u64::from(rate), to + AHEAD * i64::from(rate));
        self.owed += frames as u64 * PIECES * self.coming.len() as u64;
        while self.owed >= rate {
            self.owed -= rate;
            let done = |k: &usize| self.coming[*k].done(&self.resampler);
            let open = |k: &usize| match self.coming[*k].stage {
                Stage::Rehearsed(_) => true,
                Stage::Made(_) => self.coming[*k].sound.is_empty() || done(k) < until,
                Stage::Done => false,
            };
            let Some(k) = (0..self.coming.len()).filter(open).min_by_key(done) else {
                self.owed = 0;
                break;
            };
            self.work(k);
        }
    }

    /// Takes in the breaths whose work begins before the stream's sample `to`.
    fn meet<B: AsRef<[u8]>>(&mut self, timed: &TimedScore<B>, to: i64) {
        let until = to + AHEAD * i64::from(timed.rate());
        loop {
            while let Some(&index) = self.order[usize::from(self.later)].get(self.next) {
                let Some(breath) = timed.breath(index) else {
                    return;
                };
                let at = self.origin as i64 + breath.at + self.moved[index as usize];
                if at - lead(&breath) >= until {
                    return;
                }
                // One that is over, where the stream begins in the middle.
                if at + breath.length as i64 > self.position as i64 {
                    let coming = self.begin(timed, index, breath, at);
                    self.coming.extend(coming);
                }
                self.next += 1;
            }
            if !timed.looped() || self.order[1].is_empty() {
                return;
            }
            let (origin, carry) = timed.origins().turn(self.origin, self.carry);
            if origin as i64 >= until {
                return;
            }
            (self.origin, self.carry) = (origin, carry);
            (self.later, self.next) = (true, 0);
        }
    }

    /// A breath's line; `None` for one that cannot be sung.
    fn begin<B: AsRef<[u8]>>(
        &self,
        timed: &TimedScore<B>,
        index: u32,
        breath: Breath,
        at: i64,
    ) -> Option<Coming> {
        let artist = usize::from(breath.network);
        let own = self.artists.get(self.networks.names.get(artist)?)?;
        let line = line(timed, &self.networks, &breath, own);
        let stage = match self.kept.all.get(&index) {
            Some(performance) => Stage::Made(Box::new(Take::new(own, &line, performance)?)),
            None => Stage::Rehearsed(Box::new(Rehearsal::new(own, &line, self.draws)?)),
        };
        let mut coming = Coming {
            index,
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

/// How many samples each breath sounds after its time, or before it, all of it as one: by its own
/// chance up to its artist's `apart`, and no more than a quarter of the voice's rest on either side.
/// What a breath of the lead has before the loop, or one of the body before its turn, is a rest too.
fn moved<B: AsRef<[u8]>>(timed: &TimedScore<B>, apart: impl Fn(u16) -> f64) -> Vec<i64> {
    let (origin, body) = (timed.origins().origin as i64, timed.breaths_body());
    let end = match timed.looped() {
        true => timed.loop_length() as i64,
        false => i64::MAX,
    };
    // How far each may go, and each voice's last one so far with its end.
    let mut most: Vec<i64> = Vec::new();
    let mut far = Vec::new();
    for (part, from, to) in [(0..body, -origin, 0), (body..timed.breaths(), 0, end)] {
        let mut last = BTreeMap::new();
        for breath in part.filter_map(|k| timed.breath(k)) {
            let ends = breath.at + breath.length as i64;
            let before = last.insert(breath.channel, (most.len(), ends));
            let rest = breath.at - before.map_or(from, |(_, ends)| ends);
            if let Some((k, _)) = before {
                most[k] = most[k].min(rest);
            }
            most.push(rest);
            // From -1 to 1.
            let chance = (breath.seed >> 32) as f64 / f64::from(1_u32 << 31) - 1.0;
            far.push((chance * apart(breath.network) * f64::from(timed.rate())) as i64);
        }
        for (k, ends) in last.into_values() {
            most[k] = most[k].min(to - ends);
        }
    }
    let within = |(far, most): (i64, i64)| {
        let most = most.max(0) / 4;
        far.clamp(-most, most)
    };
    far.into_iter().zip(most).map(within).collect()
}

/// Samples more than [`AHEAD`] before a breath that its work begins.
fn lead(breath: &Breath) -> i64 {
    breath.length as i64 / 2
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

    /// The stream's sample up to which its sound is done; its beginning before there is any.
    fn done(&self, resampler: &Resampler) -> i64 {
        match self.sound.is_empty() {
            true => self.at,
            false => self.ends(resampler),
        }
    }

    /// Lets go of what sounds no more after the stream's sample `to`, some of it at a time.
    fn forget(&mut self, to: i64, resampler: &Resampler) {
        let heard = resampler
            .passed(self.step(to, resampler))
            .min(self.sound.len());
        if heard >= RATE as usize / 4 {
            self.sound.drain(..heard);
            self.first += resampler.old(heard);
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
