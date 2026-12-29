//! What a moment of a piece was made of, as a stack trace tells of a call: each source that sounds in it, along the way
//! of its sound from the score to the mix, with what every stage made for the moment and what it listened to for that.
//! It blames nobody.
//!
//! Nothing is kept while a piece plays but a number of each breath's samples. Its networks answer the same for the same,
//! so a [`trace`](Made::trace) makes the breaths of the moment again, from the same score and with the same artists, and
//! keeps what their stages make. Where the number is another, it says so and shows none of it.

mod stages;
mod text;

use crate::track::Track;
use ascmearc_music::sing::{Performance, Rehearsal, Seen, Studio, Take};
use ascmearc_music::soundings::{SoundingId, UNHEARD, hashed};
use ascmearc_music::{Cast, MusicStream, Playback, Sounding, TimedScore};
use ascmearc_neural::RATE;
use ascmearc_score::report::Compiled;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};

/// Frames of the track that the mixer's limiter is remembered by: 10 ms.
const CELL: usize = 480;
/// Seconds that a cursor's moment is long.
const MOMENT: f64 = 0.01;
/// The most seconds that a breath's sound reaches over its line at either end, or a copy is late.
const AROUND: f64 = 1.5;
/// Seconds that most breaths are shorter than.
const BREATH: f64 = 15.0;

/// What is said of a file.
pub const OUTSIDE: &str = "A file from outside: nothing to trace.";

/// What is told of a piece while it plays.
#[derive(Clone, Debug, Default)]
pub struct Told {
    sounds: Arc<Mutex<BTreeMap<SoundingId, u64>>>,
    /// The least gain of the mixer's limiter in each [`CELL`], and how many frames there were.
    limited: Arc<Mutex<(Vec<f32>, usize)>>,
}

impl Told {
    pub fn teller(&self) -> impl Fn(SoundingId, u64) + Send + Sync + 'static {
        let sounds = Arc::clone(&self.sounds);
        move |id, hash| {
            let mut sounds = sounds.lock().unwrap_or_else(PoisonError::into_inner);
            sounds.insert(id, hash);
        }
    }

    /// The limiter's gain in the next frames.
    pub fn limited(&self, gains: impl Iterator<Item = f32>) {
        let mut limited = self.limited.lock().unwrap_or_else(PoisonError::into_inner);
        let (cells, count) = &mut *limited;
        for gain in gains {
            if count.is_multiple_of(CELL) {
                cells.push(1.0);
            }
            *count += 1;
            if let Some(cell) = cells.last_mut() {
                *cell = cell.min(gain);
            }
        }
    }

    /// The gain in dB where the limiter turned these frames down the most.
    fn turned_down(&self, from: usize, to: usize) -> f32 {
        let limited = self.limited.lock().unwrap_or_else(PoisonError::into_inner);
        let cells = limited.0.iter().take(to.div_ceil(CELL)).skip(from / CELL);
        20.0 * cells.fold(1.0, |least: f32, gain| least.min(*gain)).log10()
    }
}

/// All that a piece was made from.
#[derive(Debug)]
pub struct Made {
    /// Its score, from the checkout's root.
    pub path: String,
    pub abc: String,
    pub compiled: Compiled,
    pub playback: Playback,
    pub timed: TimedScore<Arc<[u8]>>,
    pub cast: Cast,
    /// Frames that the mixer's limiter looks ahead, by which all is heard later.
    pub late: u64,
    /// Seconds in which that lets go.
    pub release: f32,
    pub told: Told,
}

/// What one stage did.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub stage: &'static str,
    /// In its own unit, and what it made of it.
    pub says: String,
    /// The seconds of the track in which what it made is heard.
    pub made: Option<[f64; 2]>,
    /// Those in which it listened for that, if to more.
    pub heard: Option<[f64; 2]>,
}

/// A source, or what all of them pass.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub title: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub title: String,
    pub sources: Vec<Source>,
}

/// A breath made again.
struct Again {
    sounding: Sounding,
    /// When its sound begins, in seconds of its line.
    first: f32,
    performance: Performance,
    seen: Seen,
    sound: Vec<f32>,
    /// Whether it is what was played; `None` where that is not made yet.
    same: Option<bool>,
}

impl Made {
    fn device(&self) -> f64 {
        f64::from(self.timed.rate()) * f64::from(self.timed.rate_divisor())
    }

    /// The track's second at which the stream's sample `at` is heard.
    fn second(&self, at: f64) -> f64 {
        (at * f64::from(self.timed.rate_divisor()) + self.late as f64) / self.device()
    }

    /// The stream's sample that is heard at a second of the track.
    fn sample(&self, second: f64) -> f64 {
        (second * self.device() - self.late as f64) / f64::from(self.timed.rate_divisor())
    }

    /// The track's seconds from which to which a breath sounds.
    fn sounds(&self, again: &Again) -> [f64; 2] {
        let begins = self.second(again.sounding.at as f64) + f64::from(again.first);
        [begins, begins + again.sound.len() as f64 / f64::from(RATE)]
    }

    fn again(&self, sounding: Sounding) -> Option<Again> {
        let artist = self.cast.artist(&sounding.artist)?;
        let mut rehearsal = Rehearsal::new(artist, &sounding.line)?;
        while rehearsal.go_on(artist) {}
        let performance = rehearsal.performance()?;
        let mut take = Take::new(artist, &sounding.line, &performance)?.seen();
        let first = take.first();
        let (mut studio, mut sound) = (Studio::new(artist), Vec::new());
        while take.go_on(artist, &mut studio, &mut sound) {}
        let told = self.told.sounds.lock();
        let told = told.unwrap_or_else(PoisonError::into_inner);
        let told = told.get(&sounding.id()).copied();
        Some(Again {
            sounding,
            first,
            performance,
            seen: take.stages()?,
            same: told.map(|told| told == hashed(UNHEARD, &sound)),
            sound,
        })
    }

    /// Several at once: an orchestra has many.
    fn all_again(&self, sung: Vec<Sounding>) -> Vec<Again> {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
        let sung: Vec<_> = (sung.into_iter())
            .map(|one| Mutex::new(Some(one)))
            .collect();
        let next = AtomicUsize::new(0);
        let work = || {
            let mut own = Vec::new();
            while let Some(one) = sung.get(next.fetch_add(1, Relaxed)) {
                let one = one.lock().unwrap_or_else(PoisonError::into_inner).take();
                own.extend(one.and_then(|one| self.again(one)));
            }
            own
        };
        let mut all: Vec<Again> = std::thread::scope(|scope| {
            let hands: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
            let made = hands.into_iter().filter_map(|hand| hand.join().ok());
            made.flatten().collect()
        });
        all.sort_by_key(|again| again.sounding.id());
        all
    }

    /// Whether the `track` is there up to where every breath that sounds in these seconds was played to its end, or
    /// nearly: long ones take longer.
    pub fn ready(&self, track: &Track, [_, to]: [f64; 2]) -> bool {
        track.ready() as f64 >= (to + BREATH).min(track.seconds()) * f64::from(track.rate)
    }

    /// What `track` was made of between two of its seconds, or at one.
    pub fn trace(&self, track: &Track, [from, to]: [f64; 2]) -> Result<Trace, String> {
        let to = to.max(from + MOMENT).min(track.seconds());
        if (track.ready() as f64) < (to * f64::from(track.rate)).floor() {
            return Err("This is not made yet.".into());
        }
        let trouble = |error: ascmearc_music::Error| error.to_string();
        let networks = self.timed.networks().map_err(trouble)?;
        let stream = MusicStream::new(self.timed.clone()).map_err(trouble)?;
        let stream = stream.sung_by(self.cast.clone()).map_err(trouble)?;
        let until = self.sample(to + AROUND).max(0.0) as u64;
        let (mut sung, struck) = stream.soundings(until * u64::from(self.timed.rate_divisor()));
        sung.retain(|sounding| {
            let ends = self.second(sounding.at as f64) + f64::from(sounding.line.end);
            from < ends + AROUND
        });
        let mut again = self.all_again(sung);
        again.retain(|again| {
            let [begins, ends] = self.sounds(again);
            let seats = again.sounding.seats(&self.timed, again.sounding.at);
            let late = seats.iter().fold(0.0, |most: f64, seat| most.max(seat[2]));
            begins < to && from < ends + late / f64::from(self.timed.rate())
        });
        // The players of a breath together, the loudest breath first.
        let mut breaths = BTreeMap::<(i64, u64), Vec<Again>>::new();
        for again in again {
            let (origin, seed, _) = again.sounding.id();
            breaths.entry((origin, seed)).or_default().push(again);
        }
        let loud = |all: &Vec<Again>| {
            let power = |again| 10f64.powf(self.loud(again, [from, to]) / 10.0);
            10.0 * all.iter().map(power).sum::<f64>().log10()
        };
        let mut breaths: Vec<_> = (breaths.into_values())
            .map(|all| (loud(&all), all))
            .collect();
        breaths.sort_by(|a, b| b.0.total_cmp(&a.0));
        let breaths = breaths.iter();
        let breaths = breaths.map(|(loud, all)| self.breath(&networks, *loud, all, [from, to]));

        let [a, b] = [from, to].map(|at| self.sample(at) as i64);
        let struck = (struck.iter()).filter(|note| note.at < b && a < note.at + note.life as i64);
        let mut sources: Vec<_> = breaths
            .chain(struck.map(|note| self.struck(note)))
            .collect();
        let count = match sources.len() {
            1 => "1 source".into(),
            n => format!("{n} sources"),
        };
        sources.push(self.shared(track, [from, to]));
        Ok(Trace {
            title: format!("{} at {}: {count}", self.path, text::range([from, to])),
            sources,
        })
    }
}

#[cfg(test)]
#[path = "trace_tests.rs"]
mod tests;
