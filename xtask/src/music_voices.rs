//! The networks' own goldens, a part of `cargo xtask music --check`: a few bars sung and played by the shipped
//! networks, through the game's packer and player, as [`PASSAGES`] names them. The other goldens are of the patches
//! ([`crate::music_check`]).
//!
//! `tests/music/sung.txt` holds each passage's hash, and the loudness and the brightness of each half second.
//! **On Linux**, where CI runs, the hash must be the same. Elsewhere the numbers must, within [`LOUDNESS`] and
//! [`BRIGHTNESS`]: identical bits are a rule of the simulation, and sound may one day give them up for speed (the
//! owner, 2026-12-28).
//!
//! `cargo xtask music --sung` holds this file alone, in seconds. Where the networks or how they are played change
//! on purpose, `cargo xtask music --sung --bless`, on Linux, writes it anew.

use std::fmt::Write as _;
use std::fs;

use ascmearc_assets::NETWORKS;
use ascmearc_music::{Mark, MusicStream, Part, Quality, TimedScore};
use ascmearc_sfx::files::Sounds;
use ascmearc_sfx::files::music::Pieces;
use ascmearc_synth::stats::{Stats, hash};

use crate::workspace_root;

/// What is rendered: a piece, its bars as [`crate::music_heard::seconds`] reads them, and why.
const PASSAGES: [(&str, &str); 2] = [
    // Women, and the piece from its beginning.
    ("rheingold_rhinemaidens", "1-4"),
    // A man who sings fast, over a full orchestra, and a stream that begins in the middle.
    ("rheingold_hoard", "30-34"),
];

const RATE: u32 = 48_000;
/// Frames in half a second.
const HALF: usize = RATE as usize / 2;
const LOW: Quality = Quality::Tier(0);

const HEADER: &str = "\
# cargo xtask music --check: some bars as the shipped networks sing and play them, at Low and 48 kHz, before the
# mixer (xtask/src/music_voices.rs). Of each, the hash, which Linux holds, and for each half second its loudness
# (LUFS) and its centroid (Hz), which the others do, nearly. Written by --bless, deliberately, on Linux.
";

/// Off Linux a half second may be this far from the file's, in LU and as a share of its centroid: other bits, but
/// nobody hears it.
const LOUDNESS: f64 = 0.1;
const BRIGHTNESS: f64 = 0.01;

/// Half a second of a passage: its loudness, if it is not silent, and its spectrum's centroid in Hz.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Half {
    loudness: Option<f64>,
    centroid: f64,
}

impl Half {
    fn near(self, other: Half) -> bool {
        let loud = match (self.loudness, other.loudness) {
            (Some(a), Some(b)) => (a - b).abs() <= LOUDNESS,
            (a, b) => a == b,
        };
        loud && (self.centroid - other.centroid).abs() <= BRIGHTNESS * other.centroid
    }

    /// `-20.31 1830`, or `silent 0`.
    fn read(line: &str) -> Option<Half> {
        let (loudness, centroid) = line.split_once(' ')?;
        Some(Half {
            loudness: match loudness {
                "silent" => None,
                loudness => Some(loudness.parse().ok()?),
            },
            centroid: centroid.parse().ok()?,
        })
    }

    fn line(self) -> String {
        let loudness = self
            .loudness
            .map_or("silent".to_string(), |l| format!("{l:.2}"));
        format!("{loudness} {:.0}", self.centroid)
    }
}

/// A passage as the file has it: under its name, a line of its hash, and one of each half second.
#[derive(Clone, Debug, PartialEq)]
struct Sung {
    name: String,
    hash: String,
    halves: Vec<Half>,
}

impl Sung {
    fn of(name: String, out: &[f32]) -> Sung {
        let mono: Vec<f32> = out
            .as_chunks()
            .0
            .iter()
            .map(|[l, r]| (l + r) / 2.0)
            .collect();
        let halves = mono.as_chunks::<HALF>().0.iter().map(|half| {
            let stats = Stats::of(half, RATE, 0.5);
            let (loudness, centroid) = (stats.loudness, stats.centroid);
            Half { loudness, centroid }
        });
        Sung {
            name,
            hash: format!("{:016x}", hash(out)),
            halves: halves.collect(),
        }
    }

    fn text(&self) -> String {
        let mut text = format!("\n# {}\n{}\n", self.name, self.hash);
        for half in &self.halves {
            writeln!(text, "{}", half.line()).expect("a string takes it");
        }
        text
    }

    fn read(text: &str) -> Option<Sung> {
        let mut lines = text.lines();
        Some(Sung {
            name: lines.next()?.to_string(),
            hash: lines.next()?.to_string(),
            halves: lines.map(Half::read).collect::<Option<_>>()?,
        })
    }

    /// How it differs from what the file has: by its hash, if the bits must be the same, or by its numbers.
    fn differs(&self, kept: &Sung, bits: bool) -> Option<String> {
        let pairs = self.halves.iter().zip(&kept.halves).enumerate();
        let mut far: Vec<String> = pairs
            .filter(|(_, (now, kept))| !now.near(**kept))
            .map(|(k, (now, kept))| {
                format!("{} s: {}, was {}", k as f64 / 2.0, now.line(), kept.line())
            })
            .collect();
        if self.halves.len() != kept.halves.len() {
            far.push(format!(
                "{} halves of a second, was {}",
                self.halves.len(),
                kept.halves.len()
            ));
        }
        let same = far.is_empty() && !(bits && self.hash != kept.hash);
        (!same).then(|| {
            let far = match far.is_empty() {
                true => "no half second is heard to differ".to_string(),
                false => far.join("; "),
            };
            format!("{}: {} is not {} ({far})", self.name, self.hash, kept.hash)
        })
    }
}

/// The passage of `piece` as the game's player gives it at Low, before the hall and the mixer.
fn sung(music: &Pieces, sounds: &Sounds, (id, bars): (&str, &str)) -> Result<Sung, String> {
    let name = format!("{id} {bars}");
    let packed = music.get(id).and_then(|piece| piece.sung.as_ref());
    let packed = packed.ok_or_else(|| format!("{name}: no piece that networks sing"))?;
    let path = workspace_root().join(format!("assets/music/{id}.abc"));
    let [from, to] = crate::music_heard::seconds(&crate::music::performed(&path)?, bars)?;
    let timed = TimedScore::build(packed, RATE, LOW).map_err(|e| e.to_string())?;
    if timed.rate_divisor() != 1 {
        return Err(format!("{name}: it is timed at {} Hz", timed.rate()));
    }
    let frame = |seconds: f64| (seconds * f64::from(RATE)).round() as u64;
    let mark = Mark {
        part: Part::First,
        frames: frame(from),
        rate: RATE,
    };
    let stream = MusicStream::at(timed, mark).map_err(|e| e.to_string())?;
    let stream = crate::sfx::sung(stream, crate::sfx::cast(sounds, NETWORKS, LOW)?)?;
    let frames = frame(to) - frame(from);
    let out = ascmearc_music::render_stream(stream, &[512], frames).map_err(|e| e.to_string())?;
    Ok(Sung::of(name, &out))
}

/// Holds the passages to `tests/music/sung.txt`, or writes it. What differs.
pub(crate) fn check(bless: bool, music: &Pieces, sounds: &Sounds) -> Result<Vec<String>, String> {
    let now = PASSAGES.map(|passage| sung(music, sounds, passage));
    let now = now.into_iter().collect::<Result<Vec<_>, _>>()?;
    let path = workspace_root().join("tests/music/sung.txt");
    if bless {
        let text: String = now.iter().map(Sung::text).collect();
        fs::write(&path, format!("{HEADER}{text}"))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
        return Ok(Vec::new());
    }
    let kept = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let kept = kept.split("\n\n# ").skip(1).map(Sung::read);
    let kept = kept.collect::<Option<Vec<_>>>();
    let kept = kept.ok_or_else(|| format!("{}: a line that is none of ours", path.display()))?;
    let names = |all: &[Sung]| all.iter().map(|one| one.name.clone()).collect::<Vec<_>>();
    if names(&kept) != names(&now) {
        return Ok(vec![format!(
            "{} has other passages (--bless writes them)",
            path.display()
        )]);
    }
    let bits = cfg!(target_os = "linux");
    let differ = now
        .iter()
        .zip(&kept)
        .filter_map(|(now, kept)| now.differs(kept, bits));
    Ok(differ
        .map(|why| format!("tests/music/sung.txt: {why}; if it is meant: cargo xtask music --sung --bless, on Linux"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tone of so many Hz and so loud, a second long.
    fn tone(freq: f64, level: f64) -> Vec<f32> {
        let turn = std::f64::consts::TAU * freq / f64::from(RATE);
        let one = |k: u32| (level * (f64::from(k) * turn).sin()) as f32;
        (0..RATE).flat_map(|k| [one(k); 2]).collect()
    }

    #[test]
    fn a_passage_is_held_to_the_bit_or_to_what_is_heard() {
        let kept = Sung::of("a 1-2".into(), &tone(440.0, 0.1));
        assert_eq!(kept.halves.len(), 2);
        let read = Sung::read(kept.text().trim_start_matches("\n# ")).expect("it reads");
        assert_eq!(kept.differs(&read, true), None, "as the file has it");
        let least = Sung::of("a 1-2".into(), &tone(440.0, 0.1001));
        assert!(least.differs(&read, true).is_some(), "other bits");
        assert_eq!(least.differs(&read, false), None, "nobody hears it");
        for (freq, level) in [(440.0, 0.103), (450.0, 0.1), (440.0, 0.0)] {
            let other = Sung::of("a 1-2".into(), &tone(freq, level));
            let why = other.differs(&read, false).expect("it is heard");
            assert!(why.contains("0.5 s: "), "{why}");
        }
        let short = Sung::of("a 1-2".into(), &tone(440.0, 0.1)[..RATE as usize]);
        assert!(short.differs(&read, false).is_some(), "half of it");
    }
}
