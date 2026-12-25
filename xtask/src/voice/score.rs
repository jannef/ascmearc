//! How near a voice is to real ones: takes of the same notes and vowels, compared measure by
//! measure, each difference over the one two real takes of a singer have.

use super::dsp::{RATE, in_booth, mean, read_wav};
use super::ear::{Measure, Notes, SECOND, TERMS, THINGS, hear};
use super::hearing::Pool;
use super::sing::{Song, VOWELS};
use std::path::Path;

/// One excerpt of the manifest.
#[derive(Clone, Debug)]
pub(super) struct Take {
    pub(super) file: String,
    pub(super) sum: String,
    pub(super) singer: String,
    /// How it is sung.
    pub(super) manner: String,
    pub(super) part: String,
    pub(super) from: f64,
    pub(super) song: Song,
}

/// Its columns: file, checksum, singer, technique, vowel, from, to, notes, part; the notes
/// `seconds:key` from the excerpt's start, a space between them.
pub(super) fn manifest(text: &str) -> Result<Vec<Take>, String> {
    let rows = text.lines().filter(|l| !l.starts_with('#')).skip(1);
    rows.map(|row| {
        let bad = |what: &str| format!("the manifest: {what} in `{row}`");
        let [file, sum, singer, manner, vowel, from, to, notes, part] =
            row.split(',').collect::<Vec<_>>()[..]
        else {
            return Err(bad("not nine columns"));
        };
        let number = |x: &str| x.parse::<f64>().map_err(|_| bad("no number"));
        let known = VOWELS.iter().find(|(name, _)| *name == vowel);
        let mut sung = Notes::new();
        for note in notes.split(' ') {
            let (at, key) = note.split_once(':').ok_or(bad("no note"))?;
            sung.push((number(at)?, number(key)?));
        }
        Ok(Take {
            file: file.into(),
            sum: sum.into(),
            singer: singer.into(),
            // VocalSet's slow exercises, sung loud, have the vibrato of those named for it.
            manner: manner.replace("slow_forte", "vibrato"),
            part: part.into(),
            from: number(from)?,
            song: Song {
                notes: sung,
                end: number(to)? - number(from)?,
                vowel: known.ok_or(bad("no vowel"))?.1,
                says: Vec::new(),
                loud: Vec::new(),
                curves: Vec::new(),
            },
        })
    })
    .collect()
}

/// A file's samples, at `RATE`.
pub(super) fn sound(path: &Path) -> Result<Vec<f64>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (rate, x) = read_wav(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(if rate == RATE { x } else { at_rate(&x, rate) })
}

impl Take {
    /// Its samples in the folder of the collections.
    pub(super) fn samples(&self, material: &Path) -> Result<Vec<f64>, String> {
        let bytes =
            std::fs::read(material.join(&self.file)).map_err(|e| format!("{}: {e}", self.file))?;
        if checksum(&bytes) != self.sum {
            return Err(format!("{}: not the manifest's file", self.file));
        }
        self.cut(&bytes)
    }

    /// Its seconds of a file's bytes, whatever that holds in the recording's place.
    pub(super) fn cut(&self, bytes: &[u8]) -> Result<Vec<f64>, String> {
        let (rate, x) = read_wav(bytes).map_err(|e| format!("{}: {e}", self.file))?;
        let at = |seconds: f64| ((seconds * f64::from(rate)) as usize).min(x.len());
        let part = x.get(at(self.from)..at(self.from + self.song.end));
        let x = part.ok_or(format!("{}: no such seconds", self.file))?;
        if rate == RATE {
            return Ok(x.to_vec());
        }
        Ok(at_rate(x, rate))
    }
}

/// FNV-1a over the file's bytes, as the manifest writes it.
fn checksum(bytes: &[u8]) -> String {
    let step = |h: u64, b: &u8| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    format!("{:016x}", bytes.iter().fold(0xcbf2_9ce4_8422_2325, step))
}

/// `x` from `rate` to `RATE`, a little lower, by a windowed sinc.
fn at_rate(x: &[f64], rate: u32) -> Vec<f64> {
    const HALF: f64 = 32.0;
    let step = f64::from(rate) / f64::from(RATE);
    let pass = (1.0 / step).min(1.0) * 0.97;
    let count = (x.len() as f64 / step) as usize;
    let one = |k: usize| {
        let at = k as f64 * step;
        let near = (at - HALF).ceil().max(0.0) as usize..=((at + HALF) as usize).min(x.len() - 1);
        let each = near.map(|j| {
            let t = j as f64 - at;
            let turn = std::f64::consts::PI * t;
            let sinc = if t.abs() < 1e-9 {
                pass
            } else {
                (turn * pass).sin() / turn
            };
            x[j] * sinc * (0.5 + 0.5 * (turn / (HALF + 1.0)).cos())
        });
        each.sum()
    };
    (0..count).map(one).collect()
}

/// A distance in each term, none where nothing could be compared.
pub(super) type Terms = [Option<f64>; TERMS.len()];

/// What a measure costs that the real take has and ours has not, in usual differences.
const MISSED: f64 = 3.0;

/// The second score's terms that are no difference between two takes: the colour, already a
/// distance from real moments, over the one real takes have.
fn is_colour(term: usize) -> bool {
    ["hollow", "glare"].contains(&TERMS[term])
}

/// Those whose measures add up, being shares of one loudness.
fn is_sum(term: usize) -> bool {
    is_colour(term) || TERMS[term] == "breath"
}

pub(super) struct Judge {
    /// What two real takes of one singer differ by, for each measure.
    usual: Vec<f64>,
    /// The same for the terms that are sums.
    whole: [f64; TERMS.len()],
    pub(super) pool: Pool,
    /// How many pairs of takes that comes from.
    pub(super) pairs: usize,
}

impl Judge {
    /// A judge who has heard `takes`, real ones: what two of them, of one singer in one manner, on one
    /// vowel, near in pitch but not of one recording, differ by.
    pub(super) fn new(takes: &[(&Take, Vec<Measure>)], pool: Pool) -> Result<Judge, String> {
        let key = |take: &Take| {
            mean(
                &take
                    .song
                    .notes
                    .iter()
                    .map(|(_, key)| *key)
                    .collect::<Vec<_>>(),
            )
        };
        let mut pairs = Vec::new();
        for (k, (a, heard)) in takes.iter().enumerate() {
            for (b, other) in &takes[..k] {
                let same =
                    a.singer == b.singer && a.song.vowel == b.song.vowel && a.manner == b.manner;
                let shape = (a.song.notes.len() > 1) == (b.song.notes.len() > 1);
                if same && shape && a.file != b.file && (key(a) - key(b)).abs() <= 2.0 {
                    pairs.push((heard, other));
                }
            }
        }
        if pairs.len() < 6 {
            return Err(format!("only {} pairs of like takes", pairs.len()));
        }
        let usual = |k: usize| {
            let off = pairs
                .iter()
                .filter_map(|(a, b)| Some(a[k].value? - b[k].value?));
            let off: Vec<f64> = off.map(|d| d * d).collect();
            mean(&off).sqrt().max(takes[0].1[k].floor)
        };
        let whole = |term: usize| {
            let each = pairs
                .iter()
                .flat_map(|(a, b)| [added(a, b, term), added(b, a, term)]);
            let each: Vec<f64> = each.flatten().map(|d| d * d).collect();
            mean(&each).sqrt().max(1e-6)
        };
        Ok(Judge {
            pool,
            whole: std::array::from_fn(whole),
            usual: (0..takes[0].1.len()).map(usual).collect(),
            pairs: pairs.len(),
        })
    }

    /// What is heard in `x`, sung by ours: in a booth as the real ones were.
    pub(super) fn hear(&self, x: &[f64], song: &Song) -> Vec<Measure> {
        // A real take is cut there; ours goes on into its release.
        let end = (song.end * f64::from(RATE)) as usize;
        let x = &x[..end.min(x.len())];
        hear(&in_booth(x), &song.notes, (&self.pool, None))
    }

    /// Each measure's difference over the usual one.
    pub(super) fn off(&self, ours: &[Measure], real: &[Measure]) -> Vec<Option<f64>> {
        let each = ours.iter().zip(real).zip(&self.usual);
        each.map(|((ours, real), usual)| {
            let b = real.value?;
            // What a real voice has and ours has not at all is a miss, not a gap in the list; nor
            // is chance's likeness to it one.
            let off = |a: f64| (a - b) / usual;
            Some(match ours.value {
                None => -MISSED,
                Some(a) if ours.unfounded && !real.unfounded => {
                    off(a).signum() * off(a).abs().max(MISSED)
                }
                Some(a) => off(a),
            })
        })
        .collect()
    }

    pub(super) fn terms(&self, ours: &[Measure], real: &[Measure]) -> Terms {
        let mut sums = [(0.0, 0.0); TERMS.len()];
        for (off, measure) in self.off(ours, real).iter().zip(real) {
            if let Some(off) = off {
                let off = off.abs();
                // Past 3 a difference counts linearly.
                let cost = if off < 3.0 {
                    off * off
                } else {
                    6.0 * off - 9.0
                };
                let sum = &mut sums[measure.term];
                (sum.0, sum.1) = (sum.0 + cost, sum.1 + 1.0);
            }
        }
        let mut terms = sums.map(|(sum, count)| (count > 0.0).then(|| (sum / count).sqrt()));
        for (k, term) in terms.iter_mut().enumerate().filter(|(k, _)| is_sum(*k)) {
            *term = added(ours, real, k).map(|off| off / self.whole[k]);
        }
        terms
    }
}

/// A term that is a sum over its measures, none where one of the two has none.
fn added(ours: &[Measure], real: &[Measure], term: usize) -> Option<f64> {
    let own = ours.iter().zip(real).filter(|(m, _)| m.term == term);
    own.map(|(a, b)| match is_colour(term) {
        true => a.value,
        false => Some((a.value? - b.value?).abs()),
    })
    .sum()
}

/// The takes' terms, each the mean of those that have it; and the score, the plain mean of the second
/// score's terms.
pub(super) fn total(takes: &[Terms]) -> (Terms, f64) {
    let mut whole: Terms = [None; TERMS.len()];
    for (k, term) in whole.iter_mut().enumerate() {
        let all: Vec<f64> = takes.iter().filter_map(|t| t[k]).collect();
        *term = (!all.is_empty()).then(|| mean(&all));
    }
    let known: Vec<f64> = whole[SECOND..TERMS.len() - 1]
        .iter()
        .flatten()
        .copied()
        .collect();
    (whole, mean(&known))
}

/// The first score, of the same terms: the mean of its five things heard.
pub(super) fn first(whole: &Terms) -> f64 {
    let things = THINGS.iter().filter_map(|of| {
        let terms: Vec<f64> = whole[of.clone()].iter().flatten().copied().collect();
        (!terms.is_empty()).then(|| mean(&terms))
    });
    mean(&things.collect::<Vec<_>>())
}
