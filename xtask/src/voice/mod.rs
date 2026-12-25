//! `cargo xtask voice`: fits a singer's numbers to recordings of real singers
//! (`docs/dev/voice-training.md`: the plan, the material, the score, the results). MATERIAL is the
//! folder with the unpacked collections; a CONFIG is `xtask/voices/<id>.toml`, its manifest the
//! `.csv` beside it; a PATCH is `FILE.toml:ID`.
//!
//! - `test VOICES MATERIAL`: whether the score puts what we know in its order.
//! - `strangers VOICES MATERIAL`: whether growls and noises it was not mended with fall in theirs.
//! - `score CONFIG PART MATERIAL PATCH...`: how near each patch is to the real takes of a part.
//! - `why CONFIG PART MATERIAL PATCH` (or `organ`, `sandpaper`): the measures in which it is furthest from them, and which way.
//! - `time CONFIG MATERIAL PATCH`: how long one try takes.
//! - `train CONFIG PATCH SEED MATERIAL OUT [--threads N] [--wait FILE]`: one seed's search, a run
//!   for each crowd of each stage of the config, from PATCH; every round goes to `OUT/<id>-<seed>.csv`, each run's
//!   patch to `OUT/<id>-<seed>-<crowd>.toml`. It rests while FILE is there; stopped and started again
//!   with the same words, it goes on.
//! - `numbers CONFIG BEFORE AFTER`: the trained numbers of two patches side by side.
//! - `excerpts CONFIG PART MATERIAL PATCH OUT.wav`: a part's excerpts sung by PATCH, or as they are
//!   (`real`), to listen to. Never into the repository.
//! - `phrase PATCH SONG OUT.wav`: PATCH sings a phrase (`xtask/voices/songs/`), 48 kHz.

mod cma;
mod dsp;
mod ear;
mod score;
mod sing;

use ascmearc_simulation::rng::Rng;
use ascmearc_synth::numbers::Number;
use ascmearc_synth::{File, Vowel};
use cma::{Cma, unit};
use dsp::{RATE, median};
use ear::{Kind, Measure, TERMS};
use score::{Judge, Take, Terms, total};
use serde::Deserialize;
use sing::{Song, Voice};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// `xtask/voices/<id>.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    kind: Kind,
    /// The searches, each from where the one before ended; the last word of a seed is the last's.
    #[serde(default)]
    stage: Vec<Stage>,
    /// Other voices of the kind, whose takes also say how much real ones differ.
    #[serde(default)]
    beside: Vec<String>,
    /// The least and the most of each number searched; the others stay as the patch has them.
    range: BTreeMap<String, (f64, f64)>,
}

/// One search of a few of the numbers.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stage {
    name: String,
    /// The numbers that move: those whose names begin so.
    moves: Vec<String>,
    /// Whether it hears the held notes alone.
    held: bool,
    /// The crowd of each run.
    crowds: Vec<usize>,
    /// The first step, a share of each range.
    step: f64,
}

/// A phrase of `xtask/voices/songs/`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Phrase {
    notes: Vec<(f64, f64)>,
    end: f64,
    vowel: Vowel,
    says: Vec<(f64, Vowel, f64)>,
    loud: Vec<(f64, f64)>,
}

/// One number searched: 0 to 1 is `low` to `high`, by the logarithm where they lie far apart.
struct Axis {
    name: String,
    low: f64,
    high: f64,
}

impl Axis {
    fn log(&self) -> bool {
        self.low > 0.0 && self.high > 4.0 * self.low
    }

    fn value(&self, at: f64) -> f64 {
        let at = at.clamp(0.0, 1.0);
        let value = if self.log() {
            self.low * (self.high / self.low).powf(at)
        } else {
            self.low + (self.high - self.low) * at
        };
        value.clamp(self.low, self.high)
    }

    fn place(&self, value: f64) -> f64 {
        let at = if self.log() {
            (value.max(self.low) / self.low).ln() / (self.high / self.low).ln()
        } else {
            (value - self.low) / (self.high - self.low)
        };
        at.clamp(0.0, 1.0)
    }
}

const ROWS: &str = include_str!("../../../assets/data/sounds/vowels.toml");
const SINGERS: &str = include_str!("../../../crates/ascmearc-synth/tests/singers.toml");

type Heard<'a> = Vec<(&'a Take, Vec<Measure>)>;

const USAGE: &str = "usage: cargo xtask voice <test | strangers | score | why | time | train | numbers | excerpts | phrase> ... (xtask/src/voice/mod.rs)";

pub fn run(args: &[String]) -> Result<(), String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["test", voices, material] => test(Path::new(voices), Path::new(material)),
        ["strangers", voices, material] => test_strangers(Path::new(voices), Path::new(material)),
        ["score", config, part, material, ref patches @ ..] => {
            let lesson = Lesson::load(config, Path::new(material), &[part])?;
            println!("{:<34}{}", "", heads());
            for patch in patches {
                let (terms, score) = lesson.judge_voice(&voice(patch)?, part, &PLACES)?;
                println!("{patch:<34}{}", line(&terms, score));
            }
            let (terms, score) = total(&lesson.judge_real(part));
            println!("{:<34}{}", "the real takes", line(&terms, score));
            Ok(())
        }
        ["time", config, material, patch] => {
            let lesson = Lesson::load(config, Path::new(material), &[])?;
            let voice = every_control(&voice(patch)?)?;
            let takes: Vec<&Song> = of(&lesson.heard, "training")
                .map(|(t, _)| &t.song)
                .collect();
            let start = std::time::Instant::now();
            let sung = sing::takes(&voice, &takes, 0.0)?;
            let sing = start.elapsed().as_secs_f64();
            for (x, song) in sung.iter().zip(&takes) {
                std::hint::black_box(lesson.judge.hear(x, song));
            }
            let all = start.elapsed().as_secs_f64();
            let long: f64 = takes.iter().map(|s| s.end).sum();
            println!(
                "{long:.1} s of song: {sing:.3} s to sing, {:.3} s to hear",
                all - sing
            );
            Ok(())
        }
        ["why", config, part, material, patch] => {
            let lesson = Lesson::load(config, Path::new(material), &[part])?;
            lesson.why(patch, part)
        }
        ["train", config, patch, seed, material, out, ref flags @ ..] => {
            let flag = |name: &str| {
                let at = flags.iter().position(|f| *f == name)?;
                flags.get(at + 1).copied()
            };
            let threads = flag("--threads").map_or(Ok(4), str::parse);
            let work = Work {
                threads: threads.map_err(|_| "--threads N")?,
                wait: flag("--wait").map(PathBuf::from),
            };
            let seed = seed.parse().map_err(|_| "SEED is a number")?;
            let lesson = Lesson::load(config, Path::new(material), &["training", "validation"])?;
            train(&lesson, patch, seed, Path::new(out), &work)
        }
        ["numbers", config, before, after] => numbers(config, before, after),
        ["phrase", patch, song, out] => phrase(patch, song, out),
        ["excerpts", config, part, material, patch, out] => {
            excerpts(config, part, material, patch, out)
        }
        _ => Err(USAGE.into()),
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn voice(patch: &str) -> Result<Voice, String> {
    let (path, id) = patch.rsplit_once(':').ok_or("a patch is FILE.toml:ID")?;
    find(&read(Path::new(path))?, id)
}

fn find(file: &str, id: &str) -> Result<Voice, String> {
    let form = |e: toml::de::Error| e.to_string();
    let file: File = toml::from_str(file).map_err(form)?;
    let sound = file.sounds.into_iter().find(|s| s.id == id);
    let rows = toml::from_str::<File>(ROWS).map_err(form)?.vowels;
    Voice::of(sound.ok_or(format!("no patch `{id}`"))?, rows)
}

/// The singer with every control a search may move: those the patch leaves out are the neutral
/// singer's, which do nothing.
fn every_control(voice: &Voice) -> Result<Voice, String> {
    let neutral = find(SINGERS, "neutral")?;
    let mut voice = voice.clone();
    let (own, plain) = (&mut voice.patch.layers[0], &neutral.patch.layers[0]);
    own.tremolo = own.tremolo.or(plain.tremolo);
    own.highpass = own.highpass.or(plain.highpass);
    for (own, plain) in own.formants.iter_mut().zip(plain.formants) {
        *own = own.or(plain);
    }
    if let Some(lowpass) = &mut own.lowpass {
        lowpass.over = lowpass.over.or(Some(0.25));
    }
    Ok(voice)
}

/// The stretches of the singer's slow curves (seconds into the player) a patch is judged at.
const PLACES: [f64; 4] = [0.0, 11.3, 23.7, 41.9];

/// A voice's config, and the real takes of its manifest as they are heard.
struct Lesson {
    id: String,
    config: Config,
    judge: Judge,
    /// The takes of each part that was asked for, and always the training's and those that only
    /// say how much a singer's takes differ (`spread`).
    heard: Vec<(Take, Vec<Measure>)>,
}

impl Lesson {
    fn load(config: &str, material: &Path, parts: &[&str]) -> Result<Lesson, String> {
        let path = Path::new(config);
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("a config")?;
        let config: Config = toml::from_str(&read(path)?).map_err(|e| e.to_string())?;
        let mut takes = score::manifest(&read(&path.with_extension("csv"))?)?;
        for other in &config.beside {
            let other = score::manifest(&read(&path.with_file_name(format!("{other}.csv")))?)?;
            let known = |t: &Take| ["training", "spread"].contains(&t.part.as_str());
            takes.extend(other.into_iter().filter(known).map(|mut take| {
                take.part = "spread".into();
                take
            }));
        }
        let mut heard = Vec::new();
        for take in takes {
            if ["training", "spread"].contains(&take.part.as_str())
                || parts.contains(&take.part.as_str())
            {
                let x = take.samples(material)?;
                let measures = ear::hear(&x, &take.song.notes, config.kind);
                heard.push((take, measures));
            }
        }
        let known = of(&heard, "training").chain(of(&heard, "spread"));
        let known: Heard = known.map(|(t, m)| (t, m.clone())).collect();
        let judge = Judge::new(config.kind, &known)?;
        Ok(Lesson {
            id: id.into(),
            judge,
            config,
            heard,
        })
    }

    /// The voice singing every take of `part`, at each of `places`.
    fn judge_voice(
        &self,
        voice: &Voice,
        part: &str,
        places: &[f64],
    ) -> Result<(Terms, f64), String> {
        self.judge_some(voice, part, places, |_| true)
    }

    /// The same on the takes `which` lets through.
    fn judge_some(
        &self,
        voice: &Voice,
        part: &str,
        places: &[f64],
        which: impl FnMut(&Take) -> bool,
    ) -> Result<(Terms, f64), String> {
        Ok(total(&self.each_take(voice, part, places, which)?))
    }

    fn each_take(
        &self,
        voice: &Voice,
        part: &str,
        places: &[f64],
        mut which: impl FnMut(&Take) -> bool,
    ) -> Result<Vec<Terms>, String> {
        let all = of(&self.heard, part);
        let takes: Vec<&(Take, Vec<Measure>)> = all.filter(|(t, _)| which(t)).collect();
        let songs: Vec<&Song> = takes.iter().map(|(take, _)| &take.song).collect();
        let mut all = Vec::new();
        for from in places {
            for (x, (take, real)) in sing::takes(voice, &songs, *from)?.iter().zip(&takes) {
                all.push(self.judge.terms(&self.judge.hear(x, &take.song), real));
            }
        }
        Ok(all)
    }

    /// Prints the measures the voice misses most, by the mean of their differences over the takes
    /// (above 0 ours has more), and the means of ours and of the real takes.
    fn why(&self, patch: &str, part: &str) -> Result<(), String> {
        let takes: Vec<&(Take, Vec<Measure>)> = of(&self.heard, part).collect();
        let songs: Vec<&Song> = takes.iter().map(|(take, _)| &take.song).collect();
        let mut off = vec![Vec::new(); takes.first().map_or(0, |(_, m)| m.len())];
        let mut both = vec![Vec::new(); off.len()];
        let sung = sung(patch, &songs)?;
        for (x, (take, real)) in sung.iter().zip(&takes) {
            let ours = self.judge.hear(x, &take.song);
            for (all, off) in off.iter_mut().zip(self.judge.off(&ours, real)) {
                all.extend(off);
            }
            for (all, (a, b)) in both.iter_mut().zip(ours.iter().zip(real)) {
                all.extend(a.value.zip(b.value));
            }
        }
        let means = off.iter().map(|all| dsp::mean(all));
        let mut list: Vec<_> = means.zip(&takes[0].1).zip(&both).collect();
        list.sort_by(|a, b| b.0.0.abs().total_cmp(&a.0.0.abs()));
        for ((off, measure), both) in &list {
            let (ours, real): (Vec<f64>, Vec<f64>) = both.iter().copied().unzip();
            println!(
                "{off:>7.2}  {:<10} {:<32} {:>8.3} {:>8.3}",
                TERMS[measure.term],
                measure.name,
                dsp::mean(&ours),
                dsp::mean(&real)
            );
        }
        Ok(())
    }

    /// The real takes of `part`, each against the other take most like it of its own or the
    /// training's part. They are not of the same notes, so what one lacks is nobody's miss.
    fn judge_real(&self, part: &str) -> Vec<Terms> {
        of(&self.heard, part)
            .filter_map(|(take, heard)| {
                let mut other = self.partner(take)?.clone();
                for (other, own) in other.iter_mut().zip(heard) {
                    other.value = other.value.filter(|_| own.value.is_some());
                }
                Some(self.judge.terms(heard, &other))
            })
            .collect()
    }

    fn partner(&self, take: &Take) -> Option<&Vec<Measure>> {
        let key = |take: &Take| {
            let keys: Vec<f64> = take.song.notes.iter().map(|(_, k)| *k).collect();
            dsp::mean(&keys)
        };
        let like = self.heard.iter().filter(|(other, _)| {
            other.file != take.file
                && other.singer == take.singer
                && (self.judge.kind == Kind::Growl || other.manner == take.manner)
                && other.song.vowel == take.song.vowel
                && (other.song.notes.len() > 1) == (take.song.notes.len() > 1)
        });
        like.min_by(|(a, _), (b, _)| {
            (key(a) - key(take))
                .abs()
                .total_cmp(&(key(b) - key(take)).abs())
        })
        .map(|(_, heard)| heard)
    }

    /// Something that is no voice, singing every take of `part`.
    fn judge_other(&self, part: &str, sound: impl Fn(&Song) -> Vec<f64>) -> Vec<Terms> {
        of(&self.heard, part)
            .map(|(take, real)| {
                let heard = self.judge.hear(&sound(&take.song), &take.song);
                self.judge.terms(&heard, real)
            })
            .collect()
    }

    fn space(&self, voice: &Voice) -> Result<Vec<Axis>, String> {
        let list = voice.numbers();
        let mut axes = Vec::new();
        for (name, (low, high)) in &self.config.range {
            let known = list.iter().find(|n| n.name == *name);
            let known = known.ok_or(format!("the patch has no number `{name}`"))?;
            axes.push(Axis {
                name: name.clone(),
                low: low.max(known.low),
                high: high.min(known.high),
            });
        }
        Ok(axes)
    }
}

fn of<'a>(
    heard: &'a [(Take, Vec<Measure>)],
    part: &'a str,
) -> impl Iterator<Item = &'a (Take, Vec<Measure>)> {
    heard.iter().filter(move |(take, _)| take.part == part)
}

fn heads() -> String {
    TERMS.iter().map(|t| format!("{t:>10}")).collect::<String>() + "     SCORE"
}

fn line(terms: &Terms, score: f64) -> String {
    let each = terms
        .iter()
        .map(|t| t.map_or(format!("{:>10}", "-"), |t| format!("{t:>10.3}")));
    each.collect::<String>() + &format!("{score:>10.3}")
}

/// `songs` by a patch, by the `organ`, or by the `sandpaper`.
fn sung(patch: &str, songs: &[&Song]) -> Result<Vec<Vec<f64>>, String> {
    match patch {
        "organ" => Ok(songs.iter().map(|s| organ(s)).collect()),
        "sandpaper" => Ok(songs.iter().map(|s| sandpaper(s)).collect()),
        _ => sing::takes(&voice(patch)?, songs, 0.0),
    }
}

/// A part's excerpts one after the other as PATCH sings them, or the `real` ones, each as loud.
fn excerpts(
    config: &str,
    part: &str,
    material: &str,
    patch: &str,
    out: &str,
) -> Result<(), String> {
    let takes = score::manifest(&read(&Path::new(config).with_extension("csv"))?)?;
    let takes: Vec<&Take> = takes.iter().filter(|t| t.part == part).collect();
    let songs: Vec<&Song> = takes.iter().map(|t| &t.song).collect();
    let sung = if patch == "real" {
        let each = takes.iter().map(|t| t.samples(Path::new(material)));
        each.collect::<Result<_, _>>()?
    } else {
        sung(patch, &songs)?
    };
    let mut all: Vec<f32> = Vec::new();
    for x in sung {
        let level = (x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64).sqrt();
        all.extend(x.iter().map(|x| (0.08 * x / level.max(1e-9)) as f32));
        all.extend([0.0; RATE as usize / 3]);
    }
    let bytes = crate::sfx::wav::encode_channels(&[&all], RATE);
    write_to(Path::new(out), bytes)
}

/// A tone of eight partials, as still as an organ's.
fn organ(song: &Song) -> Vec<f64> {
    let mut turn = 0.0;
    let one = |k: usize| {
        let at = k as f64 / f64::from(RATE);
        let key = song
            .notes
            .iter()
            .rev()
            .find(|(from, _)| *from <= at)
            .unwrap_or(&song.notes[0])
            .1;
        turn += 440.0 * 2_f64.powf((key - 69.0) / 12.0) / f64::from(RATE);
        let partial = |n: u32| (std::f64::consts::TAU * turn * f64::from(n)).sin() / f64::from(n);
        (1..=8).map(partial).sum::<f64>() * 0.1 * (at / 0.03).min(1.0)
    };
    (0..(song.end * f64::from(RATE)) as usize)
        .map(one)
        .collect()
}

/// White noise through a low-pass at 1 kHz.
fn sandpaper(song: &Song) -> Vec<f64> {
    let mut rng = Rng::stream(1, "sandpaper");
    let mut held = 0.0;
    let one = |_| {
        held += 0.13 * (unit(&mut rng) - 0.5 - held);
        held
    };
    (0..(song.end * f64::from(RATE)) as usize)
        .map(one)
        .collect()
}

/// How far the score would move with other excerpts of the same kind: the spread over 200 draws of
/// as many excerpts from these. `takes` has every excerpt once for each of `places`.
fn doubt(takes: &[Terms], places: usize) -> f64 {
    let mut rng = Rng::stream(1, "doubt");
    let count = takes.len() / places;
    let draw = |_| {
        let one = |_| (unit(&mut rng) * count as f64) as usize;
        let drawn: Vec<usize> = (0..count).map(one).collect();
        let each = (0..places).flat_map(|p| drawn.iter().map(move |k| p * count + k));
        total(&each.map(|k| takes[k]).collect::<Vec<_>>()).1
    };
    dsp::spread(&(0..200).map(draw).collect::<Vec<_>>())
}

/// Noises the score was not mended with: `pink`, a `breath` through three resonances, a `rumble` of
/// 200 to 500 Hz, and a `rattle`, noise beaten 30 times a second.
fn noise(which: &str, song: &Song) -> Vec<f64> {
    let mut rng = Rng::stream(2, which);
    let bands: &[(f64, f64, f64)] = match which {
        "breath" => &[(500.0, 5.0, 1.0), (1100.0, 6.0, 0.5), (2600.0, 8.0, 0.25)],
        "rumble" => &[(320.0, 1.1, 1.0)],
        _ => &[],
    };
    let mut slow = [0.0; 3];
    let mut held = vec![(0.0, 0.0); bands.len()];
    let one = |k: usize| {
        let white = unit(&mut rng) - 0.5;
        if bands.is_empty() {
            // Three low-passes a decade and a half apart add up to nearly 3 dB an octave.
            for (x, share) in slow.iter_mut().zip([0.004, 0.06, 0.6]) {
                *x += share * (white - *x);
            }
            let pink = 4.0 * slow[0] + slow[1] + 0.25 * slow[2];
            let beat = std::f64::consts::TAU * 30.0 * k as f64 / f64::from(RATE);
            return if which == "rattle" {
                pink * (0.55 + 0.45 * beat.sin())
            } else {
                pink
            };
        }
        let each = bands
            .iter()
            .zip(&mut held)
            .map(|((hertz, q, gain), (low, band))| {
                let f = 2.0 * (std::f64::consts::PI * hertz / f64::from(RATE)).sin();
                *low += f * *band;
                *band += f * (white - *low - *band / q);
                gain * *band
            });
        each.sum()
    };
    (0..(song.end * f64::from(RATE)) as usize)
        .map(one)
        .collect()
}

/// What the score was not mended with: other singers' growls are to be nearer than any noise.
fn test_strangers(voices: &Path, material: &Path) -> Result<(), String> {
    let config = voices.join("growl.toml").display().to_string();
    let lesson = Lesson::load(&config, material, &["validation"])?;
    let mut growls = Vec::new();
    for take in score::manifest(&read(&voices.join("growl_strangers.csv"))?)? {
        let heard = ear::hear(&take.samples(material)?, &take.song.notes, Kind::Growl);
        let like = of(&lesson.heard, "validation").filter(|(t, _)| t.song.vowel == take.song.vowel);
        let terms: Vec<Terms> = like
            .map(|(_, real)| lesson.judge.terms(&heard, real))
            .collect();
        growls.push((format!("{} {}", take.singer, take.manner), terms));
    }
    growls.sort_by(|a, b| a.0.cmp(&b.0));
    let mut rows: Vec<(String, Vec<Terms>, usize)> = Vec::new();
    for (name, terms) in growls {
        match rows.last_mut().filter(|(last, _, _)| *last == name) {
            Some((_, all, _)) => all.extend(terms),
            None => rows.push((name, terms, 1)),
        }
    }
    for id in ["growl_a", "growl_b"] {
        let voice = find(SINGERS, id)?;
        let terms = lesson.each_take(&voice, "validation", &PLACES, |_| true)?;
        rows.push((id.into(), terms, PLACES.len()));
    }
    let voices = rows.len();
    for which in ["pink", "breath", "rumble", "rattle"] {
        let terms = lesson.judge_other("validation", |song| noise(which, song));
        rows.push((which.into(), terms, 1));
    }
    println!("other growls, other noises\n{:<18}{}", "", heads());
    let mut found = Vec::new();
    for (name, takes, places) in &rows {
        let ((terms, score), sure) = (total(takes), doubt(takes, *places));
        println!("{name:<18}{} ± {sure:.3}", line(&terms, score));
        found.push((score, sure));
    }
    let far = |(score, sure): &(f64, f64)| score + 2.0 * sure;
    let last = found[..voices].iter().map(far).fold(f64::MIN, f64::max);
    let first = found[voices..]
        .iter()
        .map(|(score, sure)| score - 2.0 * sure);
    if last < first.fold(f64::MAX, f64::min) {
        println!("ok   every growl under every noise, by more than two doubts of each");
        Ok(())
    } else {
        Err("a noise is not clearly behind every growl".into())
    }
}

/// The score's test: every line is to be over the next of its voice.
fn test(voices: &Path, material: &Path) -> Result<(), String> {
    let ours = |id: &str| match id {
        "woglinde_b" => voice(&format!("{}:{id}", voices.join("heard.toml").display())),
        _ => find(SINGERS, id),
    };
    let mut scores = BTreeMap::new();
    for (config, ids) in [
        ("wellgunde", &["wellgunde"][..]),
        ("woglinde", &["woglinde", "woglinde_b"]),
        ("woglinde_straight", &["woglinde", "woglinde_b"]),
        ("growl", &["growl_a", "growl_b"]),
    ] {
        let config = voices.join(format!("{config}.toml"));
        let part = "validation";
        let lesson = Lesson::load(&config.display().to_string(), material, &[part])?;
        println!(
            "{} ({} pairs of real takes)\n{:<14}{}",
            lesson.id,
            lesson.judge.pairs,
            "",
            heads()
        );
        let mut row = |name: &str, takes: Vec<Terms>, places: usize| {
            let ((terms, score), sure) = (total(&takes), doubt(&takes, places));
            println!("{name:<14}{} ± {sure:.3}", line(&terms, score));
            scores.insert(format!("{} {name}", lesson.id), (score, sure));
        };
        row("real", lesson.judge_real(part), 1);
        for id in ids {
            row(
                id,
                lesson.each_take(&ours(id)?, part, &PLACES, |_| true)?,
                PLACES.len(),
            );
        }
        row("organ", lesson.judge_other(part, organ), 1);
        row("sandpaper", lesson.judge_other(part, sandpaper), 1);
    }
    let order = [
        ("wellgunde real", "wellgunde wellgunde"),
        ("wellgunde wellgunde", "woglinde woglinde"),
        ("woglinde real", "woglinde woglinde"),
        ("woglinde woglinde", "woglinde woglinde_b"),
        ("growl real", "growl growl_a"),
        ("growl real", "growl growl_b"),
        ("wellgunde wellgunde", "wellgunde organ"),
        ("wellgunde wellgunde", "wellgunde sandpaper"),
        ("woglinde woglinde_b", "woglinde organ"),
        ("woglinde woglinde_b", "woglinde sandpaper"),
        ("growl growl_a", "growl organ"),
        ("growl growl_b", "growl organ"),
        ("growl growl_a", "growl sandpaper"),
        ("growl growl_b", "growl sandpaper"),
    ];
    let mut failed = 0;
    for (near, far) in order {
        let ((a, x), (b, y)) = (scores[near], scores[far]);
        failed += usize::from(a >= b);
        let word = if a < b { "ok  " } else { "FAIL" };
        // Under 2 the takes are too few to tell them apart.
        println!(
            "{word} {near} under {far}: by {:.1} doubts",
            (b - a) / x.hypot(y)
        );
    }
    if failed > 0 {
        return Err(format!("{failed} of {} fail", order.len()));
    }
    Ok(())
}

/// How a search may use the machine.
struct Work {
    threads: usize,
    wait: Option<PathBuf>,
}

impl Work {
    /// `job` of each of `0..count`.
    fn each<T: Send>(&self, count: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
        while self.wait.as_ref().is_some_and(|file| file.exists()) {
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        let next = AtomicUsize::new(0);
        let done = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..self.threads {
                scope.spawn(|| {
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        if k >= count {
                            break;
                        }
                        let made = job(k);
                        done.lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push((k, made));
                    }
                });
            }
        });
        let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
        done.sort_by_key(|(k, _)| *k);
        done.into_iter().map(|(_, made)| made).collect()
    }
}

fn set(voice: &Voice, axes: &[Axis], at: &[f64]) -> Result<Voice, String> {
    let mut voice = voice.clone();
    let list = axes.iter().zip(at).map(|(axis, at)| Number {
        name: axis.name.clone(),
        value: axis.value(*at),
        low: axis.low,
        high: axis.high,
    });
    voice.set(&list.collect::<Vec<_>>())?;
    Ok(voice)
}

/// A setting that cannot be sung scores this.
const WORST: f64 = 99.0;

fn train(lesson: &Lesson, patch: &str, seed: u64, out: &Path, work: &Work) -> Result<(), String> {
    let id = patch.rsplit(':').next().unwrap_or_default();
    let name = format!("{id}-{seed}");
    let mut base = every_control(&voice(patch)?)?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    // Every score is written down as it comes, so a run that was stopped goes on where it was: the
    // same seed draws the same crowds.
    let journal = out.join(format!("{name}.scores"));
    let known = std::fs::read_to_string(&journal).unwrap_or_default();
    let whole = known.rfind('\n').map_or("", |end| &known[..=end]);
    write_to(&journal, whole)?;
    let numbers = |line: &str| -> Vec<f64> { line.split(' ').flat_map(str::parse).collect() };
    let mut kept_scores = std::fs::OpenOptions::new()
        .append(true)
        .open(&journal)
        .map_err(|e| e.to_string())?;
    let mut journal = whole.lines().map(numbers);
    let mut log = String::from("stage,crowd,round,best,median,step,middle,validation");
    TERMS.iter().for_each(|t| _ = write!(log, ",{t}"));
    log.push('\n');
    let mut rng = Rng::stream(seed, &format!("voice/{id}"));
    for stage in &lesson.config.stage {
        let axes: Vec<Axis> = (lesson.space(&base)?.into_iter())
            .filter(|axis| {
                stage
                    .moves
                    .iter()
                    .any(|m| axis.name.starts_with(m.as_str()))
            })
            .collect();
        let list = base.numbers();
        let place = |axis: &Axis| {
            let known = list.iter().find(|n| n.name == axis.name);
            known.map_or(0.5, |n| axis.place(n.value))
        };
        let start: Vec<f64> = axes.iter().map(place).collect();
        let hears = |take: &Take| !stage.held || take.song.notes.len() == 1;
        let score = |at: &[f64], part: &str, places: &[f64], drawn: &[usize]| {
            let mut count = 0;
            let some = |take: &Take| {
                count += usize::from(hears(take));
                hears(take) && (drawn.is_empty() || drawn.contains(&(count - 1)))
            };
            set(&base, &axes, at)
                .and_then(|v| lesson.judge_some(&v, part, places, some))
                .unwrap_or(([None; 7], WORST))
        };
        let (terms, before) = score(&start, "training", &PLACES, &[]);
        println!("{name} {}: {} numbers\n{}", stage.name, axes.len(), heads());
        println!("{}", line(&terms, before));
        // Every run starts from the stage's own start, a little off; the best of them goes on.
        let mut kept = (before, start.clone());
        for crowd in &stage.crowds {
            let off = |x: &f64| (x + stage.step * (2.0 * unit(&mut rng) - 1.0)).clamp(0.02, 0.98);
            let mut cma = Cma::new(start.iter().map(off).collect(), stage.step, *crowd);
            let mut past: Vec<(f64, f64)> = Vec::new();
            let last = loop {
                let from = [60.0 * unit(&mut rng)];
                let tried = cma.ask(&mut rng);
                // Half of the excerpts, the same for every try of the round.
                let many = of(&lesson.heard, "training")
                    .filter(|(t, _)| hears(t))
                    .count();
                let mut drawn: Vec<usize> = (0..many).collect();
                rng.shuffle(&mut drawn);
                drawn.truncate(many.div_ceil(2));
                let scores = match journal.next() {
                    Some(known) if known.len() == tried.len() => known,
                    Some(_) => return Err(format!("{name}.scores is of another search")),
                    None => {
                        let one = |k: usize| score(&tried[k], "training", &from, &drawn).1;
                        let scores = work.each(tried.len(), one);
                        let line: Vec<String> = scores.iter().map(f64::to_string).collect();
                        writeln!(kept_scores, "{}", line.join(" ")).map_err(|e| e.to_string())?;
                        scores
                    }
                };
                let first = |a: &usize, b: &usize| scores[*a].total_cmp(&scores[*b]);
                let best = (0..scores.len()).min_by(first).unwrap_or(0);
                cma.tell(&tried, &scores);
                past.push((scores[best], median(&scores)));
                let (round, step) = (past.len(), cma.step());
                let (least, middle) = (scores[best], median(&scores));
                let row = format!(
                    "{},{crowd},{round},{least:.4},{middle:.4},{step:.5}",
                    stage.name
                );
                log.push_str(&row);
                let stop = stagnant(&past, axes.len(), *crowd) || step < 1e-3 * stage.step;
                if round.is_multiple_of(20) || stop {
                    let parts = ["training", "validation"];
                    let both = work.each(2, |k| score(&cma.mean, parts[k], &PLACES, &[]));
                    let now = set(&base, &axes, &cma.mean)?.toml(&format!("{name}-now"))?;
                    write_to(&out.join(format!("{name}-now.toml")), now)?;
                    let _ = write!(log, ",{:.4},{:.4}", both[0].1, both[1].1);
                    both[0]
                        .0
                        .iter()
                        .for_each(|t| _ = write!(log, ",{:.3}", t.unwrap_or(0.0)));
                    write_to(&out.join(format!("{name}.csv")), &log)?;
                }
                log.push('\n');
                if stop {
                    break tried[best].clone();
                }
            };
            // The middle of the crowd, or the best of the last, whichever holds elsewhere.
            let ends = [cma.mean.clone(), last];
            let held = work.each(4, |k| {
                score(
                    &ends[k / 2],
                    ["training", "validation"][k % 2],
                    &PLACES,
                    &[],
                )
            });
            let end = usize::from(held[2].1 < held[0].1);
            let ((terms, train), (_, other)) = (held[2 * end], held[2 * end + 1]);
            let run = format!("{name}-{}-{crowd}", stage.name);
            println!("{run}: {} rounds", past.len());
            println!("{}   validation {other:.3}", line(&terms, train));
            let file = set(&base, &axes, &ends[end])?.toml(&run)?;
            write_to(&out.join(format!("{run}.toml")), &file)?;
            if train < kept.0 {
                kept = (train, ends[end].clone());
            }
        }
        base = set(&base, &axes, &kept.1)?;
    }
    write_to(&out.join(format!("{name}.toml")), &base.toml(&name)?)?;
    write_to(&out.join(format!("{name}.csv")), &log)
}

/// Hansen's stagnation: over the last rounds neither the best nor the median got better.
fn stagnant(past: &[(f64, f64)], numbers: usize, crowd: usize) -> bool {
    let span = (120 + 30 * numbers / crowd).max(past.len() / 5);
    if past.len() < span {
        return false;
    }
    let past = &past[past.len() - span..];
    let third = span * 3 / 10;
    let middle = |x: &[(f64, f64)], which: fn(&(f64, f64)) -> f64| {
        median(&x.iter().map(which).collect::<Vec<_>>())
    };
    [|x: &(f64, f64)| x.0, |x: &(f64, f64)| x.1]
        .iter()
        .all(|which| middle(&past[span - third..], *which) >= middle(&past[..third], *which) - 1e-3)
}

fn write_to(path: &Path, text: impl AsRef<[u8]>) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn numbers(config: &str, before: &str, after: &str) -> Result<(), String> {
    let config: Config = toml::from_str(&read(Path::new(config))?).map_err(|e| e.to_string())?;
    let (before, after) = (voice(before)?.numbers(), voice(after)?.numbers());
    for (a, b) in before
        .iter()
        .filter_map(|a| Some((a, after.iter().find(|b| b.name == a.name)?)))
    {
        let range = config.range.get(&a.name);
        let Some((low, high)) = range else { continue };
        let edge = {
            let axis = Axis {
                name: String::new(),
                low: *low,
                high: *high,
            };
            !(0.02..=0.98).contains(&axis.place(b.value))
        };
        println!(
            "| {} | {:.4} | {:.4} |{}",
            a.name,
            a.value,
            b.value,
            if edge { " edge |" } else { " |" }
        );
    }
    Ok(())
}

fn phrase(patch: &str, song: &str, out: &str) -> Result<(), String> {
    let voice = voice(patch)?;
    let of: Phrase = toml::from_str(&read(Path::new(song))?).map_err(|e| e.to_string())?;
    let song = Song {
        notes: of.notes,
        end: of.end,
        vowel: of.vowel,
        says: of.says,
        loud: of.loud,
    };
    let x = sing::sing(&voice, &[&song], 0.0, 48_000, sing::TAIL)?.swap_remove(0);
    let x: Vec<f32> = x.iter().map(|x| *x as f32).collect();
    write_to(
        Path::new(out),
        crate::sfx::wav::encode_channels(&[&x], 48_000),
    )
}
