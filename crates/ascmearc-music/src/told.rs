//! What the networks are told of a breath, worked out from the piece alone: the performer its notes
//! and how loud each is ([`TimedScore::told`], [`marks`]), the voice its vowels ([`TimedScore::vowels`]) and
//! its consonants ([`TimedScore::consonants`]).
//!
//! The numbers are those the lessons measured on recordings, taken here from what is written, and
//! the constants are the lessons' own; `laid.toml` holds them to the lessons' own layout.
//!
//! All three count from the breath's own beginning, where its first sound may be. The networks want
//! some time before it: move everything later by the same whole number of frames, and hold the
//! first vowel through them.

use alloc::vec::Vec;
use core::array::from_fn;

use ascmearc_neural::curves::middle;
use ascmearc_neural::{Consonant, HOP, Held, Note, RATE, VOWELS};

use crate::networks::{Breath, Networks, Sung, Swell, Written};
use crate::timed::TimedScore;
use crate::words::Sign;

/// How many numbers say how loud a note is meant ([`marks`]).
pub const MARKS: usize = 8;
/// And how long the singer has rested, and will ([`TimedScore::rests`]).
pub const RESTS: usize = 3;
/// Seconds from which a note is long: only such a one is said to swing.
const LONG: f32 = 1.0;
/// dB that are 1 to a performer, and the most off its breath's middle that one is told of.
const DB: f32 = 8.0;
const MOST: f32 = 12.0;
/// Seconds up to which a note is as loud as its loudest moment, not its upper quarter, and the dB from which
/// a hairpin under one counts.
const BRIEF: f64 = 0.3;
const MOVES: f64 = 0.5;
/// Seconds into a note, and before its end, where its written loudness holds: between two notes it goes
/// straight from the one's to the other's.
const GLIDE: f64 = 0.12;
/// Seconds before a breath's end where the mouth begins to relax, and how long that takes.
const RELAX: [f64; 2] = [0.03, 0.2];

/// Seconds before the end of a breath's last sound with a voice where its last note ends, and into
/// its first last one where none has a voice.
const DONE: [f64; 2] = [0.02, 0.03];

/// What a performer is told that the score does not say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usual {
    /// The dB of [`Written::gain`] that count as 0: a player's usual loudness, which is the
    /// dynamics' *mf*. Its lessons counted from the usual loudness of whom they had recorded.
    pub loud: f64,
    /// Whether its lessons laid all notes equally loud: each is then told against the middle one of its
    /// breath, not against `loud`, and a draw of it should lie as they did.
    pub alike: bool,
    /// dB between a long note's loudest and softest moment, for a performer who is told of it ([`marks`]):
    /// a soloist swells more than those of a section. Such a one is told how loud a note begins; one without
    /// hears of its upper quarter, and of the hairpin under it.
    pub swing: Option<f32>,
}

/// A written note, as a performer is told of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Told {
    /// Its times in seconds from the breath's beginning, as the voice meets it: with words it
    /// begins where the voice leaves for it, the first with the first of its consonants that has a
    /// voice, and the last ends as the voice does.
    pub note: Note,
    /// How loud it begins, in dB over [`Usual::loud`].
    pub loud: f32,
    /// How loud its upper quarter is written with its hairpins, or a brief one's loudest moment.
    pub upper: f32,
    /// Whether a hairpin moves it.
    pub moves: bool,
    /// How much of the performer's own vibrato is left, 0 to 1 ([`Written::vibrato`]).
    pub vibrato: f32,
}

/// A breath's middle loudness, in dB over [`Usual::loud`]: half of the time of its notes is written
/// as loud or louder. The performer is asked for its breath at this; 0 with no note.
pub fn loud(told: &[Told]) -> f32 {
    let long = |t: &&Told| t.note.off - t.note.on;
    let mut each: Vec<&Told> = told.iter().collect();
    each.sort_by(|a, b| a.loud.total_cmp(&b.loud));
    let mut left = each.iter().map(long).sum::<f32>() / 2.0;
    let middle = each.iter().find(|t| {
        left -= long(t);
        left <= 0.0
    });
    middle.map_or(0.0, |t| t.loud)
}

/// What a performer whose lessons did so is told of the loudness of each note, dB as eighths: how far it lies
/// over [`Usual::loud`], or over the middle one of its breath ([`Usual::alike`]); 1 for a loudness that is
/// known; its rise; its swing ([`Usual::swing`]), and 1 for a long note whose swing is known or that has a
/// hairpin; and the first of the note before, the next, and the one after that, or its own where there is
/// none. The rise is always 0: what a hairpin does under a note is laid on the performance
/// ([`TimedScore::course`]), and would swell twice.
pub fn marks(told: &[Told], usual: Usual) -> Vec<[f32; MARKS]> {
    let loud = |t: &Told| usual.swing.map_or(t.upper, |_| t.loud);
    let zero = match usual.alike {
        true => middle(told.iter().map(loud).collect()),
        false => 0.0,
    };
    let over = |t: &Told| (loud(t) - zero).clamp(-MOST, MOST) / DB;
    let one = |(k, t): (usize, &Told)| {
        let near = |by: isize| {
            let near = k.checked_add_signed(by).and_then(|k| told.get(k));
            over(near.unwrap_or(t))
        };
        let long = t.note.off - t.note.on >= LONG && (usual.swing.is_some() || t.moves);
        let long = f32::from(u8::from(long));
        let swing = long * usual.swing.unwrap_or(0.0) / DB;
        [over(t), 1.0, 0.0, swing, long, near(-1), near(1), near(2)]
    };
    told.iter().enumerate().map(one).collect()
}

/// `sign` as the voice of a network takes it, its noise set beside a vowel of `beside` dB.
fn made(sign: &Sign, beside: f64) -> Consonant {
    fn some<const N: usize>(numbers: [f64; N]) -> Option<[f32; N]> {
        (numbers != [0.0; N]).then(|| numbers.map(|x| x as f32))
    }
    let phone = &sign.consonant;
    let [place, lean, db, width] = phone.noise;
    // With no width there is none.
    let db = if width > 0.0 { db - beside } else { 0.0 };
    Consonant {
        mouth: phone.mouth.map(|row| row.map(|x| x as f32)),
        into: phone.into as f32,
        out: phone.out as f32,
        shut: phone.shut as f32,
        // A nose of no width is shut.
        nose: some(phone.nose).filter(|nose| nose[2] != 0.0),
        dip: phone.dip.map(|x| x as f32),
        breath: some(phone.breath),
        noise: [place, lean, db, width].map(|x| x as f32),
        burst: phone.burst as f32,
        ends: sign.ends.map(|x| x as f32),
        follows: sign.follows.map(|x| x.map(|x| x as f32)),
        beats: some(phone.beats),
    }
}

/// The dB of `note` at the sample `at`: its own up to its first swell, then where each has come.
/// One that begins where it ends is the next note's.
fn level(note: &Written, swells: &[Swell], at: f64) -> f64 {
    let own = note.from..note.to;
    let begun = |s: &&Swell| own.contains(&s.from) && s.from as f64 <= at;
    (swells.iter().rfind(begun)).map_or(note.gain, |s| s.value(at))
}

/// The dB of `note`'s upper quarter, or a brief one's loudest, and how far they move under it.
fn upper(note: &Written, swells: &[Swell], rate: f64) -> [f64; 2] {
    const PARTS: usize = 40;
    let long = (note.to - note.from) as f64;
    let at = |k| note.from as f64 + long * k as f64 / PARTS as f64;
    let mut levels: Vec<f64> = (0..=PARTS).map(|k| level(note, swells, at(k))).collect();
    levels.sort_unstable_by(f64::total_cmp);
    let brief = long <= BRIEF * rate;
    let upper = levels[if brief { PARTS } else { 3 * PARTS / 4 }];
    [upper, levels[PARTS] - levels[0]]
}

impl<B: AsRef<[u8]>> TimedScore<B> {
    /// `breath`'s notes and how each is meant, in order. It allocates. `networks` are the piece's
    /// own.
    pub fn told(&self, networks: &Networks, breath: &Breath, usual: Usual) -> Vec<Told> {
        let written: Vec<Written> = self.written(breath).collect();
        let times = self.times(networks, breath, &written);
        let swells: Vec<Swell> = self.swells(breath).collect();
        let one = |(note, [on, off]): (&Written, [f64; 2])| {
            let [upper, moves] = upper(note, &swells, self.rate().into());
            Told {
                note: Note {
                    on: on as f32,
                    off: off as f32,
                    key: note.key as f32,
                },
                loud: (note.gain - usual.loud) as f32,
                upper: (upper - usual.loud) as f32,
                moves: moves >= MOVES,
                vibrato: note.vibrato as f32,
            }
        };
        written.iter().zip(times).map(one).collect()
    }

    /// How long the voice rests before `breath` and after it, 1 for two seconds and more, and 1 for both
    /// known: all 0 for its first and its last breath.
    pub fn rests(&self, breath: &Breath) -> [f32; RESTS] {
        let end = |b: &Breath| b.at + b.length as i64;
        let others = || {
            let all = (0..self.breaths()).filter_map(|k| self.breath(k));
            all.filter(|b| b.channel == breath.channel)
        };
        let before = others().map(|b| end(&b)).filter(|end| *end <= breath.at);
        let after = others().map(|b| b.at).filter(|at| *at >= end(breath));
        let (Some(before), Some(after)) = (before.max(), after.min()) else {
            return [0.0; RESTS];
        };
        let rest = |long: i64| (long as f64 / f64::from(self.rate())).min(2.0) as f32 / 2.0;
        [rest(breath.at - before), rest(after - end(breath)), 1.0]
    }

    /// How the written loudness goes about its middle ([`loud`]) over `breath`, whose notes are `told`:
    /// seconds from its beginning, and dB, straight from one to the next. Each note's holds, or goes as
    /// its hairpins do, but for [`GLIDE`] at either end; a short one counts in its middle alone, as loud
    /// as it begins. A performance follows it, whatever its performer was told.
    pub fn course(&self, breath: &Breath, told: &[Told], usual: Usual) -> Vec<[f32; 2]> {
        let rate = f64::from(self.rate());
        let swells: Vec<Swell> = self.swells(breath).collect();
        let middle = f64::from(loud(told)) + usual.loud;
        let mut course = Vec::new();
        for (note, told) in self.written(breath).zip(told) {
            let (on, off) = (f64::from(told.note.on), f64::from(told.note.off));
            let mut point = |at: f64, db: f64| course.push([at as f32, (db - middle) as f32]);
            if off - on <= 4.0 * GLIDE {
                point((on + off) / 2.0, note.gain);
                continue;
            }
            let (from, to) = (on + GLIDE, off - GLIDE);
            let turns = swells.iter().flat_map(|s| [s.from, s.to]);
            let turns = turns.map(|at| at as f64 / rate);
            let mut at: Vec<f64> = turns.filter(|at| (from..to).contains(at)).collect();
            at.extend([from, to]);
            at.sort_unstable_by(f64::total_cmp);
            at.dedup();
            for at in at {
                point(at, level(&note, &swells, at * rate));
            }
        }
        course
    }

    /// When the voice meets each of `written`, `breath`'s notes, and when it leaves it, in seconds.
    fn times(&self, networks: &Networks, breath: &Breath, written: &[Written]) -> Vec<[f64; 2]> {
        let rate = f64::from(self.rate());
        let mut times: Vec<[f64; 2]> = (written.iter())
            .map(|note| [note.leaves as f64 / rate, note.to as f64 / rate])
            .collect();
        let (Some(beat), true) = (written.first(), self.sounds(breath).next().is_some()) else {
            return times;
        };
        for k in 1..times.len() {
            times[k - 1][1] = times[k][0];
        }
        let beat = (beat.from as f64 / rate) as f32;
        let all = self.consonants(networks, breath);
        let held = || all.iter().map(|(held, _)| held);
        // One whose mouth is shut with no voice, or whose folds stand open, has none.
        let voiced = |made: &Consonant| made.mouth[0][2] < 40.0 && made.breath.is_none();
        let before = held().filter(|h| h.at < beat).rev();
        let first = before.take_while(|h| voiced(&h.made)).last();
        if let (Some(first), Some(time)) = (first, times.first_mut()) {
            time[0] = first.at.into();
        }
        let mut lasts = held().filter(|h| h.last.is_some());
        let end = match (lasts.clone().rfind(|h| !h.made.shuts()), lasts.next()) {
            (Some(voiced), _) => f64::from(voiced.to) - DONE[0],
            (None, Some(first)) => f64::from(first.at) + DONE[1],
            (None, None) => breath.length as f64 / rate,
        };
        if let Some(time) = times.last_mut() {
            time[1] = end;
        }
        times
    }

    /// `breath`'s consonants in their places, in seconds from its beginning, and how many semitones
    /// the pitch sags under each. It allocates. `networks` are the piece's own.
    pub fn consonants(&self, networks: &Networks, breath: &Breath) -> Vec<(Held, f32)> {
        let rate = f64::from(self.rate());
        let language = &networks.language;
        let one = |sound| {
            let Sung::Consonant {
                from,
                to,
                sign,
                pace,
                last,
                weak,
            } = sound
            else {
                return None;
            };
            let sign = networks.signs.get(usize::from(sign))?;
            // A quick one has no time for all of it.
            let short = pace.min(1.0);
            let mut held = Held {
                made: made(sign, networks.beside),
                at: (from as f64 / rate) as f32,
                to: (to as f64 / rate) as f32,
                pace: pace as f32,
                last: last.then_some(language.gone as f32),
                leak: None,
            };
            if let Some(rule) = language.weak_stop.filter(|_| weak > 0.0) {
                let own = sign.consonant.burst;
                // The voice makes the burst as short as the consonant.
                let burst = rule.burst / short.max(1e-3);
                held.made.burst = (own + weak * (burst - own)) as f32;
                held.made.noise[2] -= (weak * rule.softer) as f32;
                // A closure of 40 dB more is one that lets nothing through.
                held.leak = Some((rule.leak - 40.0 * (1.0 - weak)) as f32);
            }
            Some((held, (sign.sag * short) as f32))
        };
        self.sounds(breath).filter_map(one).collect()
    }

    /// The shares of the voice's vowels ([`Wish::vowels`](ascmearc_neural::Wish::vowels)) where
    /// each of `frames` frames begins, [`HOP`] samples at [`RATE`] apart from `breath`'s beginning
    /// on; none without words: the player's first vowel, then. Past its end the mouth relaxes. It
    /// allocates. `networks` are the piece's own.
    pub fn vowels(
        &self,
        networks: &Networks,
        breath: &Breath,
        frames: usize,
    ) -> Vec<[f32; VOWELS]> {
        let shares = |sign: u16| {
            let mix = networks.signs.get(usize::from(sign)).and_then(|s| s.vowel);
            let mix = mix.unwrap_or_default();
            // In the voice's order, which is not the table's.
            [mix.ah, mix.eh, mix.ee, mix.oh, mix.ooh]
        };
        let mut glides: Vec<_> = (self.sounds(breath))
            .filter_map(|sound| match sound {
                Sung::Vowel {
                    from,
                    to,
                    leaves,
                    comes,
                } => Some((from, to, shares(leaves), shares(comes))),
                Sung::Consonant { .. } => None,
            })
            .collect();
        let Some(&(_, done, _, last)) = glides.last() else {
            return Vec::new();
        };
        let rate = f64::from(self.rate());
        let [before, over] = RELAX.map(|seconds| (seconds * rate) as i64);
        // Not before the last vowel has come.
        let from = (breath.length as i64 - before).max(done);
        glides.push((from, from + over, last, shares(0)));
        let hop = HOP as f64 / f64::from(RATE) * rate;
        let (mut next, mut now) = (0, &glides[0]);
        let one = |k| {
            let at = k as f64 * hop;
            while let Some(glide) = glides.get(next).filter(|g| g.0 as f64 <= at) {
                (now, next) = (glide, next + 1);
            }
            let (from, to, leaves, comes) = now;
            let x = ((at - *from as f64) / (to - from).max(1) as f64).clamp(0.0, 1.0);
            // A mouth starts and stops softly.
            let x = x * x * (3.0 - 2.0 * x);
            from_fn(|k| (leaves[k] + (comes[k] - leaves[k]) * x) as f32)
        };
        (0..frames).map(one).collect()
    }
}
