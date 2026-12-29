//! What a moment of a piece was made of, as a stack trace tells of a call: each source that sounds in it, along the way
//! of its sound from the score to the mix, with what every stage made for the moment and what it listened to for that.
//! It blames nobody.
//!
//! Nothing is kept while a piece plays but a number of each breath's samples. Its networks answer the same for the same,
//! so a [`trace`](Made::trace) makes the breaths of the moment again, from the same score and with the same artists, and
//! keeps what their stages make. Where the number is another, it says so and shows none of it.

mod stages;
mod text;

use crate::piece::{STAGES, Without};
use crate::staff::Text;
use crate::track::Track;
use crate::voices::Voice;
use crate::words::Syllable;
use ascmearc_engine::MixParams;
use ascmearc_music::sing::{Performance, Rehearsal, Seen, Studio, Take};
use ascmearc_music::soundings::{SoundingId, Soundings, UNHEARD, hashed};
use ascmearc_music::{Cast, MusicStream, Playback, Sounding, TimedScore};
use ascmearc_neural::RATE;
use ascmearc_score::report::Compiled;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};

/// The stage of what could not be traced.
const TROUBLE: &str = "trouble";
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
    pub words: Vec<Syllable>,
    pub text: Text,
    pub voices: Vec<Voice>,
    pub playback: Playback,
    pub timed: TimedScore<Arc<[u8]>>,
    pub cast: Cast,
    /// Frames that the mixer's limiter looks ahead, by which all is heard later.
    pub late: u64,
    /// The mixer's numbers.
    pub params: MixParams,
    /// The stream's samples before its first beat.
    pub opening: u64,
    /// Whether its track is to wait: something else is wanted sooner.
    pub waits: Arc<AtomicBool>,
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
    /// Its voice's number among the score's.
    pub channel: Option<u16>,
    pub rows: Vec<Row>,
}

impl Source {
    /// Whether something of it could not be told.
    pub fn trouble(&self) -> bool {
        self.rows.iter().any(|row| row.stage == TROUBLE)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub title: String,
    pub sources: Vec<Source>,
}

/// A breath made again, or why it wasn't.
struct Again {
    sounding: Sounding,
    made: Result<Remade, String>,
}

struct Remade {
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
    pub fn second(&self, at: f64) -> f64 {
        (at * f64::from(self.timed.rate_divisor()) + self.late as f64) / self.device()
    }

    /// The stream's sample that is heard at a second of the track.
    fn sample(&self, second: f64) -> f64 {
        (second * self.device() - self.late as f64) / f64::from(self.timed.rate_divisor())
    }

    /// The names of voices and stages left out; where the voices are most, of the others: "all but Loge".
    pub fn names(&self, without: &Without) -> Vec<String> {
        let muted = &without.voices;
        let all = self.voices.iter();
        let (out, left): (Vec<_>, Vec<_>) = all.partition(|voice| muted.contains(&voice.channel));
        let names = |all: &[&Voice]| {
            all.iter()
                .map(|voice| voice.name.clone())
                .collect::<Vec<_>>()
        };
        let mut all = match out.len() <= left.len() || left.is_empty() {
            true => names(&out),
            false => vec![format!("all but {}", names(&left).join(", "))],
        };
        let stages = STAGES.iter().zip(without.stages);
        let stages = stages.filter(|(_, off)| *off);
        all.extend(stages.map(|((name, _), _)| format!("the {name}")));
        all
    }

    /// The track's seconds from which to which a breath sounds, or as its line has it.
    fn sounds(&self, again: &Again) -> [f64; 2] {
        let beat = self.second(again.sounding.at as f64);
        match &again.made {
            Ok(made) => {
                let begins = beat + f64::from(made.first);
                [begins, begins + made.sound.len() as f64 / f64::from(RATE)]
            }
            Err(_) => {
                let line = &again.sounding.line;
                let first = line.notes.iter().map(|note| note.on);
                let first = first.chain(line.consonants.iter().map(|(held, _)| held.at));
                [first.fold(0.0, f32::min), line.end].map(|at| beat + f64::from(at))
            }
        }
    }

    fn again(&self, sounding: &Sounding) -> Result<Remade, String> {
        let artist = self.cast.artist(&sounding.artist);
        let artist = artist.ok_or("its artist is not there")?;
        let rehearsal = Rehearsal::new(artist, &sounding.line);
        let mut rehearsal = rehearsal.ok_or("its line does not fit its performer")?;
        while rehearsal.go_on(artist) {}
        let performance = rehearsal.performance().ok_or("it has no performance")?;
        let take = Take::new(artist, &sounding.line, &performance);
        let mut take = take.ok_or("nothing sounds in its performance")?.seen();
        let first = take.first();
        let (mut studio, mut sound) = (Studio::new(artist), Vec::new());
        while take.go_on(artist, &mut studio, &mut sound) {}
        let told = self.told.sounds.lock();
        let told = told.unwrap_or_else(PoisonError::into_inner);
        let told = told.get(&sounding.id()).copied();
        Ok(Remade {
            first,
            performance,
            seen: take.stages().ok_or("its stages kept nothing")?,
            same: told.map(|told| told == hashed(UNHEARD, &sound)),
            sound,
        })
    }

    /// Every one of `sung`, by `again`, several at once: an orchestra has many.
    fn all_again(
        sung: Vec<Sounding>,
        again: impl Fn(&Sounding) -> Result<Remade, String> + Sync,
    ) -> Vec<Again> {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
        // What nobody comes to is told of too.
        let made: Vec<_> = (sung.iter())
            .map(|_| Mutex::new(Err("the work on it broke off".to_string())))
            .collect();
        let next = AtomicUsize::new(0);
        let work = || {
            loop {
                let k = next.fetch_add(1, Relaxed);
                let (Some(one), Some(place)) = (sung.get(k), made.get(k)) else {
                    return;
                };
                if let Ok(one) = catch_unwind(AssertUnwindSafe(|| again(one))) {
                    *place.lock().unwrap_or_else(PoisonError::into_inner) = one;
                }
            }
        };
        std::thread::scope(|scope| {
            (0..threads).for_each(|_| drop(scope.spawn(work)));
        });
        let made = made.into_iter();
        let made = made.map(|made| made.into_inner().unwrap_or_else(PoisonError::into_inner));
        let all = sung.into_iter().zip(made);
        all.map(|(sounding, made)| Again { sounding, made })
            .collect()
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
        let Soundings {
            mut sung,
            unsung,
            struck,
            ..
        } = stream.soundings(until * u64::from(self.timed.rate_divisor()));
        sung.retain(|sounding| {
            let ends = self.second(sounding.at as f64) + f64::from(sounding.line.end);
            from < ends + AROUND
        });
        let mut again = Self::all_again(sung, |sounding| self.again(sounding));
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
        let unsung =
            (unsung.iter()).filter(|(at, breath)| *at < b && a < at + breath.length as i64);
        let unsung = unsung.map(|(at, breath)| self.unsung(*at, breath));
        let struck = (struck.iter()).filter(|note| note.at < b && a < note.at + note.life as i64);
        let struck = struck.map(|note| self.struck(note));
        let mut sources: Vec<_> = breaths.chain(unsung).chain(struck).collect();
        let mut count = match sources.len() {
            1 => "1 source".into(),
            n => format!("{n} sources"),
        };
        match sources.iter().filter(|source| source.trouble()).count() {
            0 => {}
            n => count += &format!(", {n} OF THEM NOT TRACED"),
        }
        sources.push(self.shared(track, [from, to]));
        Ok(Trace {
            title: format!("{} at {}: {count}", self.path, text::range([from, to])),
            sources,
        })
    }
}

impl Trace {
    /// The same for who heard the piece without some of it, called `names`: that is still told of.
    pub fn heard_without(mut self, without: &Without, names: &[String]) -> Trace {
        let muted = &without.voices;
        if names.is_empty() {
            return self;
        }
        self.title += &format!("; HEARD WITHOUT {}", names.join(", "));
        for source in &mut self.sources {
            match source.channel {
                Some(channel) if muted.contains(&channel) => source.title += " (MUTED, not heard)",
                Some(_) => {}
                None => source.title += ", with what was left out: not what was heard",
            }
        }
        self
    }
}

#[cfg(test)]
#[path = "trace_tests.rs"]
mod tests;
