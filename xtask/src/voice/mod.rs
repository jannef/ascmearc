//! `cargo xtask voice`: fits a singer's numbers to recordings of real singers
//! (`docs/dev/voice-training.md`: the plan, the material, the score, the results). MATERIAL is the
//! folder with the recordings, and holds the lists of takes in `private/takes`; a CONFIG is
//! `xtask/voices/<id>.toml`, its list `<id>.csv` there; a PATCH is `FILE.toml:ID`.
//!
//! - `test VOICES MATERIAL`: whether the score puts what we know in its order.
//! - `score CONFIG PART MATERIAL PATCH...`: how near each patch is to the real takes of a part.
//!   After `--curves FOLDER` in PATCH's place, those that follow sing the performances there
//!   (`tools/voice-net/curves`), a file for each take.
//! - `hear CONFIG MATERIAL FILE.wav...`: how near sounds of any notes are to the training's real takes (a
//!   woman's voice alone, no hall): in each term the mean over the quarter of the takes nearest to it. Not how notes meet.
//!   `hear --without SINGER ...` leaves her own takes out of the real ones;
//!   `hear --why CONFIG MATERIAL FILE.wav`: one sound's measures, the strangest first.
//! - `faults CONFIG PART MATERIAL`: whether the score hears faults put into the real takes of a part.
//! - `resung CONFIG PART MATERIAL FOLDER`: how near sound made elsewhere is, stored in FOLDER at the
//!   recordings' paths and seconds; what is not there is left out, and named.
//! - `why CONFIG PART MATERIAL PATCH` (or `organ`, `sandpaper`): the measures in which it is furthest from them, and which way.
//! - `time CONFIG MATERIAL PATCH`: how long one try takes.
//! - `train CONFIG PATCH SEED MATERIAL OUT [--threads N] [--wait FILE] [--until SECONDS] [--curves FOLDER]`: one seed's
//!   search, a run for each crowd of each stage of the config, from PATCH. The rounds go to
//!   `OUT/<id>-<seed>.csv`, each run's patch to `OUT/<id>-<seed>-<stage>-<crowd>.toml`. It rests while FILE
//!   is there, and at SECONDS (since 1970) it stops; started again with the same words, it goes on.
//! - `simplify CONFIG PATCH MATERIAL OUT.toml [--threads N]`: what each number is worth, and the patch
//!   with those that are worth nothing put back to the neutral singer's.
//! - `apart CONFIG MATERIAL PATCH...`: how far apart the patches sound.
//! - `numbers CONFIG BEFORE AFTER`: the trained numbers of two patches side by side.
//! - `excerpts CONFIG PART MATERIAL PATCH OUT.wav`: a part's excerpts sung by PATCH, or as they are
//!   (`real`), to listen to. Never into the repository.
//! - `phrase PATCH SONG OUT.wav [CURVES.csv]`: PATCH sings a phrase (`xtask/voices/songs/`), 48 kHz, or its
//!   performance (seconds, key, dB, dB of brightness).

mod cma;
mod dsp;
mod ear;
mod faults;
mod hearing;
mod score;
mod sing;
mod stop;

use ascmearc_simulation::rng::Rng;
use ascmearc_synth::numbers::Number;
use ascmearc_synth::{File, Vowel};
use cma::{Cma, fold, unit};
use dsp::{RATE, median};
use ear::{Measure, TERMS};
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

/// The performance of a take beside the others' in `folder`: `<the file's name>@<its second>.csv`.
fn perform(take: &mut Take, folder: &str) -> Result<(), String> {
    let stem = Path::new(&take.file).file_stem().and_then(|s| s.to_str());
    let name = format!("{}@{:.2}.csv", stem.ok_or("a file's name")?, take.from);
    take.song.curves = sing::curves(&read(&Path::new(folder).join(name))?)?;
    Ok(())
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

const USAGE: &str = "usage: cargo xtask voice <test | score | hear | resung | faults | why | time | train | simplify | apart | numbers | excerpts | phrase> ... (xtask/src/voice/mod.rs)";

pub fn run(args: &[String]) -> Result<(), String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["test", voices, material] => test(Path::new(voices), Path::new(material)),
        ["score", config, part, material, ref patches @ ..] => {
            let mut lesson = Lesson::load(config, Path::new(material), &[part], None)?;
            println!("{:<34}{}", "", heads());
            let mut words = patches.iter();
            while let Some(mut patch) = words.next() {
                if *patch == "--curves" {
                    let folder = words.next().ok_or("--curves FOLDER")?;
                    for (take, _) in lesson.heard.iter_mut().filter(|(t, _)| t.part == *part) {
                        perform(take, folder)?;
                    }
                    println!("the curves of {folder}");
                    patch = words.next().ok_or("--curves FOLDER PATCH")?;
                }
                let (terms, score) = lesson.judge_voice(&voice(patch)?, part, &PLACES)?;
                println!("{patch:<34}{}", line(&terms, score));
            }
            let (terms, score) = total(&lesson.judge_real(part));
            println!("{:<34}{}", "the real takes", line(&terms, score));
            Ok(())
        }
        ["hear", "--why", config, material, file] => {
            let lesson = Lesson::load(config, Path::new(material), &[], None)?;
            lesson.why_file(&score::sound(Path::new(file))?)
        }
        [
            "hear",
            "--without",
            singer,
            config,
            material,
            ref files @ ..,
        ] => Lesson::load(config, Path::new(material), &[], Some(singer))?.hear_files(files),
        ["hear", config, material, ref files @ ..] => {
            Lesson::load(config, Path::new(material), &[], None)?.hear_files(files)
        }
        ["faults", config, part, material] => {
            let material = Path::new(material);
            Lesson::load(config, material, &[part], None)?.faults(part, material)
        }
        ["resung", config, part, material, folder] => {
            let lesson = Lesson::load(config, Path::new(material), &[part], None)?;
            let (mut all, mut real) = (Vec::new(), Vec::new());
            println!("{:<50}{}", "", heads());
            for (take, heard) in of(&lesson.heard, part) {
                let name = format!(
                    "{} {:.2}",
                    take.file.rsplit('/').next().unwrap_or(""),
                    take.from
                );
                let Ok(bytes) = std::fs::read(Path::new(folder).join(&take.file)) else {
                    println!("{name:<50}not there");
                    continue;
                };
                // Not put in the booth: it was learned from recordings that have theirs.
                let ours = ear::hear(
                    &take.cut(&bytes)?,
                    &take.song.notes,
                    (&lesson.judge.pool, None),
                );
                let terms = lesson.judge.terms(&ours, heard);
                println!("{name:<50}{}", line(&terms, total(&[terms]).1));
                all.push(terms);
                real.extend(lesson.beside(take, heard));
            }
            for (name, all) in [("resung", all), ("another real take", real)] {
                let (terms, score) = total(&all);
                println!(
                    "{:<50}{}",
                    format!("{name}, {}", all.len()),
                    line(&terms, score)
                );
            }
            Ok(())
        }
        ["time", config, material, patch] => {
            let lesson = Lesson::load(config, Path::new(material), &[], None)?;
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
            let lesson = Lesson::load(config, Path::new(material), &[part], None)?;
            lesson.why(patch, part)
        }
        ["train", config, patch, seed, material, out, ref flags @ ..] => {
            let work = Work::of(flags)?;
            let seed = seed.parse().map_err(|_| "SEED is a number")?;
            let mut lesson = Lesson::load(
                config,
                Path::new(material),
                &["training", "validation"],
                None,
            )?;
            if let Some(folder) = flags.iter().position(|f| *f == "--curves") {
                let folder = flags.get(folder + 1).ok_or("--curves FOLDER")?;
                let sung =
                    |take: &&mut (Take, _)| ["training", "validation"].contains(&&*take.0.part);
                for (take, _) in lesson.heard.iter_mut().filter(sung) {
                    perform(take, folder)?;
                }
            }
            train(&lesson, patch, seed, Path::new(out), &work)
        }
        ["simplify", config, patch, material, out, ref flags @ ..] => {
            let lesson = Lesson::load(config, Path::new(material), &[], None)?;
            simplify(&lesson, patch, Path::new(out), &Work::of(flags)?)
        }
        ["apart", config, material, ref patches @ ..] => apart(
            &Lesson::load(config, Path::new(material), &[], None)?,
            patches,
        ),
        ["numbers", config, before, after] => numbers(config, before, after),
        ["phrase", patch, song, out] => phrase(patch, song, out, None),
        ["phrase", patch, song, out, curves] => phrase(patch, song, out, Some(curves)),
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
    /// The recordings, by the numbers the pool knows them by.
    files: Vec<String>,
    /// The takes of each part that was asked for, and always the training's and those that only
    /// say how much a singer's takes differ (`spread`).
    heard: Vec<(Take, Vec<Measure>)>,
}

/// The threads that hear the real takes at the start.
const LOADERS: usize = 3;

/// The takes a voice's list names. The recordings and their lists are not in the repository.
fn listed(material: &Path, id: &str) -> Result<Vec<Take>, String> {
    let list = material.join("private/takes").join(format!("{id}.csv"));
    score::manifest(&read(&list)?)
}

impl Lesson {
    /// `but`: a singer left out of the real voices, to judge her own takes fairly.
    fn load(
        config: &str,
        material: &Path,
        parts: &[&str],
        but: Option<&str>,
    ) -> Result<Lesson, String> {
        let path = Path::new(config);
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("a config")?;
        let config: Config = toml::from_str(&read(path)?).map_err(|e| e.to_string())?;
        let mut takes = listed(material, id)?;
        for other in &config.beside {
            let other = listed(material, other)?;
            let known = |t: &Take| ["training", "spread"].contains(&t.part.as_str());
            takes.extend(other.into_iter().filter(known).map(|mut take| {
                take.part = "spread".into();
                take
            }));
        }
        takes.extend(listed(material, "women")?);
        let known = |t: &Take| ["training", "spread", "women"].contains(&t.part.as_str());
        takes.retain(|t| known(t) || parts.contains(&t.part.as_str()));
        takes.retain(|t| but.is_none() || t.singer.split(' ').next() != but);
        let mut files: Vec<String> = takes.iter().map(|t| t.file.clone()).collect();
        files.sort();
        files.dedup();
        let from = |t: &Take| files.binary_search(&t.file).ok();
        let mut sounds = Vec::new();
        let mut pool = Vec::new();
        for take in &takes {
            let x = take.samples(material)?;
            if let Some(from) = from(take).filter(|_| known(take)) {
                let own = ear::moments(&x, &take.song.notes);
                // Two moments 40 ms apart are as good as one.
                pool.extend(own.into_iter().step_by(2).map(|moment| (from, moment)));
            }
            sounds.push(x);
        }
        let pool = hearing::Pool::new(pool);
        let each: Vec<(&Take, &Vec<f64>)> = takes.iter().zip(&sounds).collect();
        let hear =
            |(take, x): &(&Take, &Vec<f64>)| ear::hear(x, &take.song.notes, (&pool, from(take)));
        let parts = each.chunks(each.len().div_ceil(LOADERS));
        let measures: Vec<Vec<Measure>> = std::thread::scope(|scope| {
            let hear = &hear;
            let work: Vec<_> = parts
                .map(|part| scope.spawn(move || part.iter().map(hear).collect::<Vec<_>>()))
                .collect();
            let done = work
                .into_iter()
                .flat_map(|w| w.join().expect("a take heard"));
            done.collect()
        });
        let heard: Vec<(Take, Vec<Measure>)> = takes.into_iter().zip(measures).collect();
        let known = heard.iter().filter(|(t, _)| known(t));
        let known: Heard = known.map(|(t, m)| (t, m.clone())).collect();
        let judge = Judge::new(&known, pool)?;
        Ok(Lesson {
            files,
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
        Ok(total(&self.each_take(voice, part, places, |_| true)?))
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

    /// Prints both scores of sounds whose notes nobody wrote down.
    fn hear_files(&self, files: &[&str]) -> Result<(), String> {
        println!("{:<50}{}", "", heads());
        for file in files {
            let x = score::sound(Path::new(file))?;
            let (terms, score) = self.judge_file(&x)?;
            let name = Path::new(file).file_stem().unwrap_or_default();
            let voiced = 100.0 * hearing::notes(&x)?.1;
            let line = line(&terms, score);
            println!(
                "{:<50.50}{line}  {voiced:>3.0} % voice",
                name.to_string_lossy()
            );
        }
        Ok(())
    }

    /// Prints the second score's measures of a sound beside the women's median, those furthest from it
    /// first, over the spread of the women's own (half of what lies between their 16th and 84th of a hundred).
    fn why_file(&self, x: &[f64]) -> Result<(), String> {
        let ours = ear::hear(x, &hearing::notes(x)?.0, (&self.judge.pool, None));
        let mut list = Vec::new();
        for (k, own) in ours
            .iter()
            .enumerate()
            .filter(|(_, m)| m.term >= ear::SECOND)
        {
            let real = of(&self.heard, "women").filter_map(|(_, m)| m[k].value);
            let mut real: Vec<f64> = real.collect();
            real.sort_by(f64::total_cmp);
            let at = |share: usize| real[(real.len() - 1) * share / 100];
            if let (Some(value), true) = (own.value, real.len() > 20) {
                let spread = (0.5 * (at(84) - at(16))).max(1e-9);
                list.push(((value - at(50)) / spread, own, value, at(50)));
            }
        }
        list.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        for (off, measure, ours, real) in list {
            let term = TERMS[measure.term];
            println!(
                "{off:>7.2}  {term:<8} {:<26} {ours:>9.4} {real:>9.4}",
                measure.name
            );
        }
        Ok(())
    }

    /// The real takes of `part` as they are and with each fault, beside another real take of the singer.
    fn faults(&self, part: &str, material: &Path) -> Result<(), String> {
        let mut takes = Vec::new();
        for (take, _) in of(&self.heard, part) {
            if let Some(other) = self.partner(take) {
                takes.push((take, take.samples(material)?, other));
            }
        }
        let judge = |fault: Option<faults::Fault>| {
            let each = takes.iter().map(|(take, x, other)| {
                let notes = &take.song.notes;
                let x = match fault {
                    Some(fault) => faults::spoil(x, &ear::cycles_and_notes(x, notes), fault),
                    None => x.clone(),
                };
                // Its own recording's moments are no fair measure of its colour.
                let from = self.files.binary_search(&take.file).ok();
                let ours = ear::hear(&x, notes, (&self.judge.pool, from));
                let mut other = (*other).clone();
                for (other, own) in other.iter_mut().zip(&ours) {
                    other.value = other.value.filter(|_| own.value.is_some());
                }
                self.judge.terms(&ours, &other)
            });
            total(&each.collect::<Vec<_>>())
        };
        println!("{:<34}{}", "", heads());
        let (plain, base) = judge(None);
        println!(
            "{:<34}{}",
            format!("{} real takes", takes.len()),
            line(&plain, base)
        );
        let mut missed = Vec::new();
        for (name, own, strengths) in faults::FAULTS {
            let mut last = (base, score::first(&plain));
            for (fault, how) in strengths.into_iter().zip(["weak", "strong"]) {
                let (terms, score) = judge(Some(fault));
                let gained = |k: usize| terms[k].unwrap_or(0.0) - plain[k].unwrap_or(0.0);
                let second = ear::SECOND..TERMS.len() - 1;
                let most = second.max_by(|a, b| gained(*a).total_cmp(&gained(*b)));
                let heard = TERMS[most.expect("a term")];
                println!("{name:<27}{how:<7}{}  most: {heard}", line(&terms, score));
                let first = score::first(&terms);
                for (which, up) in [("second", score > last.0), ("first", first > last.1)] {
                    if !up {
                        missed.push(format!("{which}: {name}, {how}: not worse"));
                    }
                }
                if heard != own {
                    missed.push(format!(
                        "second: {name}, {how}: heard as {heard}, not {own}"
                    ));
                }
                last = (score, first);
            }
        }
        println!("missed: {}\n{}", missed.len(), missed.join("\n"));
        Ok(())
    }

    /// The real takes of `part`, each against the other take most like it of its own or the
    /// training's part. They are not of the same notes, so what one lacks is nobody's miss.
    fn judge_real(&self, part: &str) -> Vec<Terms> {
        of(&self.heard, part)
            .filter_map(|(take, heard)| self.beside(take, heard))
            .collect()
    }

    fn beside(&self, take: &Take, heard: &[Measure]) -> Option<Terms> {
        let mut other = self.partner(take)?.clone();
        for (other, own) in other.iter_mut().zip(heard) {
            other.value = other.value.filter(|_| own.value.is_some());
        }
        Some(self.judge.terms(heard, &other))
    }

    /// A sound of any notes against the nine women's real takes: what it is like on whatever vowel and
    /// pitch, in each term the quarter of them nearest to it.
    fn judge_file(&self, x: &[f64]) -> Result<(Terms, f64), String> {
        let ours = ear::hear(x, &hearing::notes(x)?.0, (&self.judge.pool, None));
        // Notes too short to move in are no fault where the real take's were long.
        let life = TERMS.iter().position(|t| *t == "life");
        let each = of(&self.heard, "women").map(|(_, real)| {
            let mut real = real.clone();
            for (real, own) in real.iter_mut().zip(&ours) {
                real.value = real
                    .value
                    .filter(|_| Some(own.term) != life || own.value.is_some());
            }
            self.judge.terms(&ours, &real)
        });
        let each: Vec<Terms> = each.collect();
        let mut terms: Terms = std::array::from_fn(|k| {
            let mut all: Vec<f64> = each.iter().filter_map(|t| t[k]).collect();
            all.sort_by(f64::total_cmp);
            (!all.is_empty()).then(|| dsp::mean(&all[..all.len().div_ceil(4)]))
        });
        for (term, name) in terms.iter_mut().zip(TERMS) {
            *term = term.filter(|_| !["joins", "meets"].contains(&name));
        }
        Ok(total(&[terms]))
    }

    fn partner(&self, take: &Take) -> Option<&Vec<Measure>> {
        let key = |take: &Take| {
            let keys: Vec<f64> = take.song.notes.iter().map(|(_, k)| *k).collect();
            dsp::mean(&keys)
        };
        let like = self.heard.iter().filter(|(other, _)| {
            other.file != take.file
                && other.singer == take.singer
                && other.manner == take.manner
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
    let of = |terms: &[&str]| terms.iter().map(|t| format!("{t:>9}")).collect::<String>();
    let (old, new) = TERMS.split_at(ear::SECOND);
    format!(
        "{}   SCORE | first:{}   score",
        of(&new[..new.len() - 1]),
        of(old)
    )
}

fn line(terms: &Terms, score: f64) -> String {
    let of = |terms: &[Option<f64>]| {
        let each = terms
            .iter()
            .map(|t| t.map_or(format!("{:>9}", "-"), |t| format!("{t:>9.2}")));
        each.collect::<String>()
    };
    let (old, new) = terms.split_at(ear::SECOND);
    format!(
        "{}{score:>8.3} |       {}{:>8.3}",
        of(&new[..new.len() - 1]),
        of(old),
        score::first(terms)
    )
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
    let id = Path::new(config).file_stem().and_then(|s| s.to_str());
    let takes = listed(Path::new(material), id.ok_or("a config")?)?;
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
    ] {
        let config = voices.join(format!("{config}.toml"));
        let part = "validation";
        let lesson = Lesson::load(&config.display().to_string(), material, &[part], None)?;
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
        ("wellgunde wellgunde", "wellgunde organ"),
        ("wellgunde wellgunde", "wellgunde sandpaper"),
        ("woglinde woglinde_b", "woglinde organ"),
        ("woglinde woglinde_b", "woglinde sandpaper"),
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
    /// When it is to stop, in seconds since 1970.
    until: Option<u64>,
}

impl Work {
    fn of(flags: &[&str]) -> Result<Work, String> {
        let flag = |name: &str| {
            let at = flags.iter().position(|f| *f == name)?;
            flags.get(at + 1).copied()
        };
        let threads = flag("--threads").map_or(Ok(4), str::parse);
        let until = flag("--until").map(str::parse).transpose();
        Ok(Work {
            threads: threads.map_err(|_| "--threads N")?,
            until: until.map_err(|_| "--until SECONDS")?,
            wait: flag("--wait").map(PathBuf::from),
        })
    }

    fn over(&self) -> bool {
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs());
        self.until.is_some_and(|until| now >= until)
    }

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
        value: axis.value(fold(*at)),
        low: axis.low,
        high: axis.high,
    });
    voice.set(&list.collect::<Vec<_>>())?;
    Ok(voice)
}

/// What it costs to have every number a whole range away from the start.
const PRICE: f64 = 0.1;

/// A setting that cannot be sung scores this.
const WORST: f64 = 99.0;

/// Everything a run works out by singing, a line each in `<name>.scores`: a run that was stopped is
/// started again, reads what it knows, and goes on, for the same seed draws the same crowds.
struct Journal {
    known: std::vec::IntoIter<Vec<f64>>,
    file: std::fs::File,
}

impl Journal {
    fn open(path: &Path) -> Result<Journal, String> {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let whole = text.rfind('\n').map_or("", |end| &text[..=end]);
        write_to(path, whole)?;
        let numbers = |line: &str| line.split(' ').flat_map(str::parse).collect();
        let known: Vec<Vec<f64>> = whole.lines().map(numbers).collect();
        let file = std::fs::OpenOptions::new().append(true).open(path);
        Ok(Journal {
            known: known.into_iter(),
            file: file.map_err(|e| e.to_string())?,
        })
    }

    /// The next line, `count` long, or what `work` makes of it.
    fn next(&mut self, count: usize, work: impl FnOnce() -> Vec<f64>) -> Result<Vec<f64>, String> {
        if let Some(known) = self.known.next() {
            let right = known.len() == count;
            return right
                .then_some(known)
                .ok_or("the journal is of another search".into());
        }
        let new = work();
        let line: Vec<String> = new.iter().map(f64::to_string).collect();
        writeln!(self.file, "{}", line.join(" ")).map_err(|e| e.to_string())?;
        Ok(new)
    }
}

/// Why a run ended.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    /// It is shown that nothing worth having is left to win (`stop.rs`).
    Converged,
    /// The axes or the step were past what numbers can hold.
    Broken,
    /// The clock: no proof of anything. Started again, it goes on.
    NotConverged,
}

fn train(lesson: &Lesson, patch: &str, seed: u64, out: &Path, work: &Work) -> Result<(), String> {
    let id = patch.rsplit(':').next().unwrap_or_default();
    let name = format!("{id}-{seed}");
    let mut base = every_control(&voice(patch)?)?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut journal = Journal::open(&out.join(format!("{name}.scores")))?;
    let mut log = String::from(
        "stage,crowd,round,best,median,longest,middling,training,validation,least rate,most rate",
    );
    TERMS.iter().for_each(|t| _ = write!(log, ",{t}"));
    log.push('\n');
    let mut rng = Rng::stream(seed, &format!("voice/{id}"));
    for stage in &lesson.config.stage {
        let moves = |axis: &Axis| {
            let begins = |m: &String| axis.name.starts_with(m.as_str());
            stage.moves.iter().any(begins)
        };
        let axes: Vec<Axis> = lesson.space(&base)?.into_iter().filter(moves).collect();
        let list = base.numbers();
        let place = |axis: &Axis| {
            let known = list.iter().find(|n| n.name == axis.name);
            known.map_or(0.5, |n| axis.place(n.value))
        };
        let start: Vec<f64> = axes.iter().map(place).collect();
        // `at` singing the excerpts of `part`, `from` so many seconds.
        let score = |at: &[f64], part: &str, from: f64| {
            set(&base, &axes, at)
                .and_then(|v| lesson.judge_voice(&v, part, &[from]))
                .unwrap_or(([None; TERMS.len()], WORST))
        };
        // On every excerpt, at each place: training, validation, and training's terms.
        const FULL: usize = 2 + TERMS.len();
        let full = |at: &[f64]| -> Vec<f64> {
            let each = work.each(2 * PLACES.len(), |k| {
                score(at, ["training", "validation"][k % 2], PLACES[k / 2])
            });
            let of = |which: usize, what: &dyn Fn(&(Terms, f64)) -> f64| {
                let all: Vec<f64> = each.iter().skip(which).step_by(2).map(what).collect();
                dsp::mean(&all)
            };
            let terms = (0..TERMS.len()).map(|t| of(0, &|(terms, _)| terms[t].unwrap_or(0.0)));
            [of(0, &|x| x.1), of(1, &|x| x.1)]
                .into_iter()
                .chain(terms)
                .collect()
        };
        let show = |full: &[f64]| {
            let terms: Terms = std::array::from_fn(|t| Some(full[2 + t]));
            println!("{}   validation {:.3}", line(&terms, full[0]), full[1]);
        };
        let before = journal.next(FULL, || full(&start))?;
        println!("{name} {}: {} numbers\n{}", stage.name, axes.len(), heads());
        show(&before);
        // Every run starts from the stage's own start, a little off; the best of them goes on.
        let mut kept = (before[0], start.clone());
        for crowd in &stage.crowds {
            let off = |x: &f64| (x + stage.step * (2.0 * unit(&mut rng) - 1.0)).clamp(0.02, 0.98);
            let mut cma = Cma::new(start.iter().map(off).collect(), stage.step, *crowd);
            let run = format!("{name}-{}-{crowd}", stage.name);
            let (mut course, mut widths) = (Vec::new(), Vec::new());
            // The best middle any checkpoint had, by the full training score.
            let mut best: (Vec<f64>, Vec<f64>) = (vec![f64::MAX; FULL], start.clone());
            let mut round = 0;
            let (end, last) = loop {
                round += 1;
                let from = 60.0 * unit(&mut rng);
                let tried = cma.ask(&mut rng);
                // The whole crowd hears all the excerpts. A half drawn for each round makes a large
                // crowd run after that half's own best, and its step grows without end.
                // Straying from the start has a small price, by the square of the way: what the score
                // does not hear stays near where an ear once put it.
                let strays = |at: &Vec<f64>| {
                    let each = at.iter().zip(&start).map(|(x, y)| (x - y).powi(2));
                    PRICE * each.sum::<f64>() / start.len() as f64
                };
                let one = |k: usize| score(&tried[k], "training", from).1 + strays(&tried[k]);
                let scores = journal.next(*crowd, || work.each(*crowd, one))?;
                let first = |a: &usize, b: &usize| scores[*a].total_cmp(&scores[*b]);
                let first = (0..*crowd).min_by(first).unwrap_or(0);
                cma.tell(&tried, &scores);
                let (longest, middling) = cma.spread();
                let (least, middle) = (scores[first], median(&scores));
                let _ = write!(
                    log,
                    "{},{crowd},{round},{least:.4},{middle:.4},{longest:.4},{middling:.4}",
                    stage.name
                );
                let mut end = cma.broken().then_some(End::Broken);
                if round % stop::EVERY == 0 || end.is_some() {
                    let now = journal.next(FULL, || full(&cma.mean))?;
                    course.push(now[0]);
                    widths.push(middling);
                    let (least, most) = stop::rate(&course).unwrap_or((f64::NAN, f64::NAN));
                    let _ = write!(log, ",{:.4},{:.4},{least:.4},{most:.4}", now[0], now[1]);
                    now[2..].iter().for_each(|t| _ = write!(log, ",{t:.3}"));
                    if now[0] < best.0[0] {
                        let file = set(&base, &axes, &cma.mean)?.toml(&run)?;
                        write_to(&out.join(format!("{run}.toml")), &file)?;
                        best = (now, cma.mean.clone());
                    }
                    if stop::settled(&widths) && stop::ended(&course) {
                        end = Some(End::Converged);
                    }
                    if round % 100 == 0 {
                        write_to(&out.join(format!("{name}.csv")), &log)?;
                    }
                }
                log.push('\n');
                if end.is_none() && work.over() {
                    end = Some(End::NotConverged);
                }
                if let Some(end) = end {
                    break (end, tried[first].clone());
                }
            };
            write_to(&out.join(format!("{name}.csv")), &log)?;
            if end == End::NotConverged {
                println!("{run}: NOT CONVERGED after {round} rounds; the best middle so far:");
                show(&best.0);
                return Ok(());
            }
            // The middle at its best checkpoint, or the best of the last crowd, on all excerpts.
            let drawn = journal.next(FULL, || full(&last))?;
            if drawn[0] < best.0[0] {
                best = (drawn, last);
            }
            println!("{run}: {end:?} after {round} rounds");
            show(&best.0);
            let file = set(&base, &axes, &best.1)?.toml(&run)?;
            write_to(&out.join(format!("{run}.toml")), &file)?;
            if best.0[0] < kept.0 {
                kept = (best.0[0], best.1);
            }
        }
        base = set(&base, &axes, &kept.1)?;
    }
    write_to(&out.join(format!("{name}.toml")), base.toml(&name)?)
}

/// The full training score a simpler singer may lose in all.
const SPARE: f64 = 0.01;

/// Puts back each number to the neutral singer's, the least missed first, while the training score
/// loses less than [`SPARE`]; and says what each number is worth by itself.
fn simplify(lesson: &Lesson, patch: &str, out: &Path, work: &Work) -> Result<(), String> {
    let id = patch.rsplit(':').next().unwrap_or_default();
    let mut voice = every_control(&voice(patch)?)?;
    let axes = lesson.space(&voice)?;
    let plain = every_control(&find(SINGERS, "neutral")?)?.numbers();
    let without = |from: &Voice, axis: &Axis| {
        let known = plain.iter().find(|n| n.name == axis.name);
        let place = axis.place(known.ok_or("the neutral singer lacks a number")?.value);
        set(from, std::slice::from_ref(axis), &[place])
    };
    let score = |voice: &Voice| {
        let each = work.each(PLACES.len(), |k| {
            let heard = lesson.judge_voice(voice, "training", &[PLACES[k]]);
            heard.map_or(WORST, |x| x.1)
        });
        dsp::mean(&each)
    };
    let whole = score(&voice);
    let alone = work.each(axes.len(), |k| {
        let heard = without(&voice, &axes[k]).and_then(|v| {
            let heard = lesson.judge_voice(&v, "training", &PLACES)?;
            Ok(heard.1)
        });
        heard.unwrap_or(WORST) - whole
    });
    let mut order: Vec<usize> = (0..axes.len()).collect();
    order.sort_by(|a, b| alone[*a].total_cmp(&alone[*b]));
    let mut put_back = 0;
    for k in order {
        let simpler = without(&voice, &axes[k])?;
        let fits = alone[k] < SPARE && score(&simpler) < whole + SPARE;
        let word = if fits { "put back" } else { "" };
        println!("{:<30}{:>8.4}  {word}", axes[k].name, alone[k]);
        if fits {
            (voice, put_back) = (simpler, put_back + 1);
        }
    }
    let now = score(&voice);
    println!(
        "{put_back} of {} put back: {whole:.4} -> {now:.4}",
        axes.len()
    );
    write_to(out, &voice.toml(id)?)
}

/// How far apart the patches sound: each singing the training's songs, in the differences two real
/// takes of one singer have.
fn apart(lesson: &Lesson, patches: &[&str]) -> Result<(), String> {
    let songs: Vec<&Song> = of(&lesson.heard, "training")
        .map(|(t, _)| &t.song)
        .collect();
    let mut heard: Vec<Vec<Vec<Measure>>> = Vec::new();
    for patch in patches {
        let sung = sing::takes(&voice(patch)?, &songs, 0.0)?;
        let each = sung.iter().zip(&songs);
        heard.push(each.map(|(x, s)| lesson.judge.hear(x, s)).collect());
    }
    for (a, patch) in heard.iter().zip(patches) {
        let far = |b: &Vec<Vec<Measure>>| {
            let each = a.iter().zip(b).map(|(a, b)| lesson.judge.terms(a, b));
            format!("{:>7.2}", total(&each.collect::<Vec<_>>()).1)
        };
        println!("{}  {patch}", heard.iter().map(far).collect::<String>());
    }
    Ok(())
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

fn phrase(patch: &str, song: &str, out: &str, curves: Option<&str>) -> Result<(), String> {
    let voice = voice(patch)?;
    let of: Phrase = toml::from_str(&read(Path::new(song))?).map_err(|e| e.to_string())?;
    let song = Song {
        notes: of.notes,
        end: of.end,
        vowel: of.vowel,
        says: of.says,
        loud: of.loud,
        curves: match curves {
            Some(file) => sing::curves(&read(Path::new(file))?)?,
            None => Vec::new(),
        },
    };
    let x = sing::sing(&voice, &[&song], 0.0, 48_000, sing::TAIL)?.swap_remove(0);
    let x: Vec<f32> = x.iter().map(|x| *x as f32).collect();
    write_to(
        Path::new(out),
        crate::sfx::wav::encode_channels(&[&x], 48_000),
    )
}
