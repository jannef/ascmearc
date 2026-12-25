//! `cargo xtask voice`: fits a singer's numbers to recordings of real singers
//! (`docs/dev/voice-training.md`: the plan, the material, the score, the results). MATERIAL is the
//! folder with the unpacked collections; a CONFIG is `xtask/voices/<id>.toml`, its manifest the
//! `.csv` beside it; a PATCH is `FILE.toml:ID`.
//!
//! - `test MATERIAL`: whether the score puts what we know in its order.
//! - `score CONFIG PART MATERIAL PATCH...`: how near each patch is to the real takes of a part.
//! - `why CONFIG PART MATERIAL PATCH`: the measures in which it is furthest from them, and which way.
//! - `train CONFIG PATCH SEED MATERIAL OUT [--threads N] [--wait FILE]`: one seed's search, a run
//!   for each crowd of the config, from PATCH; every round goes to `OUT/<id>-<seed>.csv`, each run's
//!   patch to `OUT/<id>-<seed>-<crowd>.toml`. It rests while FILE is there.
//! - `numbers CONFIG BEFORE AFTER`: the trained numbers of two patches side by side.
//! - `phrase PATCH SONG OUT.wav`: PATCH sings a phrase (`xtask/voices/songs/`), 48 kHz.

mod cma;
mod dsp;
mod ear;
mod score;
mod sing;

use crate::workspace_root;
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
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// `xtask/voices/<id>.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    kind: Kind,
    crowds: Vec<usize>,
    /// The first step, a share of each range.
    step: f64,
    /// The least and the most of each number searched; the others stay as the patch has them.
    range: BTreeMap<String, (f64, f64)>,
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

type Heard<'a> = Vec<(&'a Take, Vec<Measure>)>;

const USAGE: &str = "usage: cargo xtask voice <test | score | why | train | numbers | phrase> ... (xtask/src/voice/mod.rs)";

pub fn run(args: &[String]) -> Result<(), String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["test", material] => test(Path::new(material)),
        ["score", config, part, material, ref patches @ ..] => {
            let lesson = Lesson::load(config, Path::new(material), &[part])?;
            println!("{:<34}{}", "", heads());
            for patch in patches {
                let (terms, score) = lesson.judge_voice(&voice(patch)?, part, &PLACES)?;
                println!("{patch:<34}{}", line(&terms, score));
            }
            let (terms, score) = lesson.judge_real(part);
            println!("{:<34}{}", "the real takes", line(&terms, score));
            Ok(())
        }
        ["why", config, part, material, patch] => {
            let lesson = Lesson::load(config, Path::new(material), &[part])?;
            lesson.why(&voice(patch)?, part)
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
        _ => Err(USAGE.into()),
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn voice(patch: &str) -> Result<Voice, String> {
    let (path, id) = patch.rsplit_once(':').ok_or("a patch is FILE.toml:ID")?;
    let form = |e: toml::de::Error| e.to_string();
    let rows = read(&workspace_root().join("assets/data/sounds/vowels.toml"))?;
    let rows = toml::from_str::<File>(&rows).map_err(form)?.vowels;
    let file: File = toml::from_str(&read(Path::new(path))?).map_err(form)?;
    let sound = file.sounds.into_iter().find(|s| s.id == id);
    let sound = sound.ok_or(format!("no `{id}` in {path}"))?;
    Voice::of(sound, rows)
}

/// The stretches of the singer's slow curves (seconds into the player) a patch is judged at.
const PLACES: [f64; 4] = [0.0, 11.3, 23.7, 41.9];

/// A voice's config, and the real takes of its manifest as they are heard.
struct Lesson {
    id: String,
    config: Config,
    judge: Judge,
    /// The takes of each part that was asked for, and of the training always.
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
        let mut heard = Vec::new();
        for take in score::manifest(&read(&path.with_extension("csv"))?)? {
            if take.part == "training" || parts.contains(&take.part.as_str()) {
                let x = take.samples(material)?;
                let measures = ear::hear(&x, &take.song.notes, config.kind);
                heard.push((take, measures));
            }
        }
        let training: Heard = of(&heard, "training")
            .map(|(t, m)| (t, m.clone()))
            .collect();
        let judge = Judge::new(config.kind, &training)?;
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
        let takes: Vec<&(Take, Vec<Measure>)> = of(&self.heard, part).collect();
        let songs: Vec<&Song> = takes.iter().map(|(take, _)| &take.song).collect();
        let mut all = Vec::new();
        for from in places {
            for (x, (take, real)) in sing::takes(voice, &songs, *from)?.iter().zip(&takes) {
                all.push(self.judge.terms(&self.judge.hear(x, &take.song), real));
            }
        }
        Ok(total(&all))
    }

    /// Prints the measures the voice misses most, by the mean of their differences over the takes:
    /// above 0 ours has more.
    fn why(&self, voice: &Voice, part: &str) -> Result<(), String> {
        let takes: Vec<&(Take, Vec<Measure>)> = of(&self.heard, part).collect();
        let songs: Vec<&Song> = takes.iter().map(|(take, _)| &take.song).collect();
        let mut off = vec![Vec::new(); takes.first().map_or(0, |(_, m)| m.len())];
        for (x, (take, real)) in sing::takes(voice, &songs, 0.0)?.iter().zip(&takes) {
            let ours = self.judge.hear(x, &take.song);
            for (all, off) in off.iter_mut().zip(self.judge.off(&ours, real)) {
                all.extend(off);
            }
        }
        let means = off.iter().map(|all| dsp::mean(all));
        let mut list: Vec<(f64, &Measure)> = means.zip(&takes[0].1).collect();
        list.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        for (off, measure) in list.iter().take(40) {
            println!("{off:>7.2}  {:<10} {}", TERMS[measure.term], measure.name);
        }
        Ok(())
    }

    /// The real takes of `part`, each against the training take most like it (not itself).
    fn judge_real(&self, part: &str) -> (Terms, f64) {
        let all: Vec<Terms> = of(&self.heard, part)
            .filter_map(|(take, heard)| Some(self.judge.terms(heard, self.partner(take)?)))
            .collect();
        total(&all)
    }

    fn partner(&self, take: &Take) -> Option<&Vec<Measure>> {
        let key = |take: &Take| {
            let keys: Vec<f64> = take.song.notes.iter().map(|(_, k)| *k).collect();
            dsp::mean(&keys)
        };
        let like = of(&self.heard, "training").filter(|(other, _)| {
            other.file != take.file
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
    fn judge_other(&self, part: &str, sound: impl Fn(&Song) -> Vec<f64>) -> (Terms, f64) {
        let all: Vec<Terms> = of(&self.heard, part)
            .map(|(take, real)| {
                let heard = self.judge.hear(&sound(&take.song), &take.song);
                self.judge.terms(&heard, real)
            })
            .collect();
        total(&all)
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

/// The score's test: every line is to be over the next of its voice.
fn test(material: &Path) -> Result<(), String> {
    let root = workspace_root();
    let ours = |id: &str| {
        let singers = root.join("crates/ascmearc-synth/tests/singers.toml");
        let more = root.join("xtask/voices/heard.toml");
        let path = if id == "woglinde_b" { more } else { singers };
        voice(&format!("{}:{id}", path.display()))
    };
    let mut scores = BTreeMap::new();
    for (config, ids) in [
        ("wellgunde", &["wellgunde"][..]),
        ("woglinde", &["woglinde", "woglinde_b"]),
        ("growl", &["growl_a", "growl_b"]),
    ] {
        let config = root.join(format!("xtask/voices/{config}.toml"));
        let part = "validation";
        let lesson = Lesson::load(&config.display().to_string(), material, &[part])?;
        println!(
            "{} ({} pairs of real takes)\n{:<14}{}",
            lesson.id,
            lesson.judge.pairs,
            "",
            heads()
        );
        let mut row = |name: &str, (terms, score): (Terms, f64)| {
            println!("{name:<14}{}", line(&terms, score));
            scores.insert(format!("{} {name}", lesson.id), score);
        };
        row("real", lesson.judge_real(part));
        for id in ids {
            row(id, lesson.judge_voice(&ours(id)?, part, &PLACES)?);
        }
        row("organ", lesson.judge_other(part, organ));
        row("sandpaper", lesson.judge_other(part, sandpaper));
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
        let holds = scores[near] < scores[far];
        failed += usize::from(!holds);
        println!("{} {near} under {far}", if holds { "ok  " } else { "FAIL" });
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
    let base = voice(patch)?;
    let id = patch.rsplit(':').next().unwrap_or_default();
    let name = format!("{id}-{seed}");
    let axes = lesson.space(&base)?;
    let start: Vec<f64> = {
        let list = base.numbers();
        let of = |axis: &Axis| {
            list.iter()
                .find(|n| n.name == axis.name)
                .map(|n| axis.place(n.value))
        };
        axes.iter().filter_map(of).collect()
    };
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let score = |at: &[f64], part: &str, places: &[f64]| {
        let sung = set(&base, &axes, at);
        sung.and_then(|v| lesson.judge_voice(&v, part, places))
            .unwrap_or(([None; 7], WORST))
    };
    let all = Vec::from(PLACES);
    let mut log = String::from("crowd,round,tries,best,median,step,middle,validation");
    TERMS.iter().for_each(|t| _ = write!(log, ",{t}"));
    log.push('\n');
    let (terms, before) = score(&start, "training", &all);
    println!(
        "{name}: {} numbers\n{}\n{}",
        axes.len(),
        heads(),
        line(&terms, before)
    );
    let mut rng = Rng::stream(seed, &format!("voice/{id}"));
    for crowd in &lesson.config.crowds {
        let mut cma = Cma::new(
            start
                .iter()
                .map(|x| (x + 0.15 * (2.0 * unit(&mut rng) - 1.0)).clamp(0.02, 0.98))
                .collect(),
            lesson.config.step,
            *crowd,
        );
        let mut past: Vec<(f64, f64)> = Vec::new();
        let last = loop {
            let place = [60.0 * unit(&mut rng)];
            let tried = cma.ask(&mut rng);
            let scores = work.each(tried.len(), |k| score(&tried[k], "training", &place));
            let bare: Vec<f64> = scores.iter().map(|(_, s)| *s).collect();
            let best = (0..bare.len())
                .min_by(|a, b| bare[*a].total_cmp(&bare[*b]))
                .unwrap_or(0);
            cma.tell(&tried, &bare);
            past.push((bare[best], median(&bare)));
            let _ = write!(
                log,
                "{crowd},{},{},{:.4},{:.4},{:.5}",
                past.len(),
                past.len() * crowd,
                bare[best],
                median(&bare),
                cma.step()
            );
            let stop =
                stagnant(&past, axes.len(), *crowd) || cma.step() < 1e-3 * lesson.config.step;
            if past.len().is_multiple_of(20) || stop {
                let both = work.each(2, |k| score(&cma.mean, ["training", "validation"][k], &all));
                let _ = write!(log, ",{:.4},{:.4}", both[0].1, both[1].1);
                both[0]
                    .0
                    .iter()
                    .for_each(|t| _ = write!(log, ",{:.3}", t.unwrap_or(0.0)));
            }
            log.push('\n');
            if past.len().is_multiple_of(20) || stop {
                write_to(&out.join(format!("{name}.csv")), &log)?;
            }
            if stop {
                break tried[best].clone();
            }
        };
        // The middle of the crowd, or the best of the last, whichever holds elsewhere.
        let ends = [cma.mean.clone(), last];
        let held = work.each(2, |k| score(&ends[k], "training", &all));
        let end = &ends[usize::from(held[1].1 < held[0].1)];
        let (terms, train) = score(end, "training", &all);
        let (_, other) = score(end, "validation", &all);
        println!(
            "{name}-{crowd}: {} rounds\n{}   validation {other:.3}",
            past.len(),
            line(&terms, train)
        );
        let sung = set(&base, &axes, end)?;
        let file = sung.toml(&format!("{name}-{crowd}"))?;
        write_to(&out.join(format!("{name}-{crowd}.toml")), &file)?;
    }
    Ok(())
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
    let x = sing::sing(&voice, &[&song], 0.0, 48_000)?.swap_remove(0);
    let x: Vec<f32> = x.iter().map(|x| *x as f32).collect();
    write_to(
        Path::new(out),
        crate::sfx::wav::encode_channels(&[&x], 48_000),
    )
}
