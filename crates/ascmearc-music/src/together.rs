//! Singers who sing together: none comes in, moves on, or ends at quite the same moment as another,
//! and each sings with a narrower vibrato than alone. Only the voices of networks that sing words.
//!
//! Who sings with whom is in the score, so no piece says anything of it. The moments are moved when the
//! piece is packed, before its words are laid, by a chance that hangs on the voice and the breath alone:
//! they are the same at every turn of the loop and on every machine. A whole breath is moved with all that
//! is in it, and nobody is drawn to a chord: real singers are not.

use alloc::string::String;
use alloc::vec::Vec;
use ascmearc_score::score::{NoteParam, Score};
use ascmearc_synth::phone::within;
use ascmearc_synth::slot;

use crate::timed::TimedScore;
use crate::words::{Grid, Mouth};
use crate::{Error, networks::Breath};

/// Two moments of two singers that are no further apart, in seconds, are one that they share.
const SHARED: f64 = 0.15;
/// The most a moment is moved, in standard deviations, and as a share of a note beside it.
const FAR: f64 = 2.0;
const ROOM: u64 = 4;
/// Places in a breath that are looked at for whether another sings there.
const LOOKS: i64 = 40;

/// How singers sing together. Of none, as each would alone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Together {
    /// The share of a singer's own vibrato that is taken away (0 to 1).
    pub vibrato: f64,
    /// How far from a shared moment each lies, in seconds (a standard deviation): where a breath
    /// begins, where it changes its note, and where it ends.
    pub apart: [f64; 3],
}

impl Together {
    /// Refuses numbers outside their ranges.
    pub fn check(&self) -> Result<(), String> {
        within("vibrato", self.vibrato, 0.0..=1.0)?;
        (self.apart.iter()).try_for_each(|&x| within("apart", x, 0.0..=SHARED))
    }
}

/// A breath of a singer's: where it begins, changes its note, and ends, in ticks.
struct Sings {
    note: usize,
    channel: u16,
    moments: Vec<u64>,
}

/// `score` with the moments that its networks' singers share moved apart.
pub(crate) fn spread(score: &Score, mouths: &[Mouth<'_>], rule: &Together) -> Result<Score, Error> {
    let mut out = score.clone();
    if rule.apart == [0.0; 3] {
        return Ok(out);
    }
    let grid = Grid(&score.tempo);
    let mut breaths = Vec::new();
    for (k, note) in score.notes.iter().enumerate() {
        let sings = matches!(mouths[usize::from(note.channel)], Mouth::Network);
        if !sings || score.words_of(note.id).is_empty() {
            continue;
        }
        let steps = score.ramps_of(note.id).iter();
        let steps = steps.filter(|r| r.param == NoteParam::Pitch && r.from > note.onset);
        let mut moments = vec![grid.ticks(note.onset)?];
        for step in steps {
            moments.push(grid.ticks(step.from)?);
        }
        moments.push(grid.ticks(note.end())?);
        breaths.push(Sings {
            note: k,
            channel: note.channel,
            moments,
        });
    }
    let mut all = Vec::new();
    for breath in &breaths {
        for &at in &breath.moments {
            all.push((grid.seconds(0, at)?, breath.channel));
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let turn = score.looped.map_or(Ok(0), |l| grid.ticks(l.from))?;
    let end = grid.ticks(score.length)?;
    for (k, breath) in breaths.iter().enumerate() {
        let (note, old) = (&score.notes[breath.note], &breath.moments);
        let last = old.len() - 1;
        // Half of a rest is the singer's before it, and half the one's after.
        let own = |b: &&Sings| b.channel == breath.channel;
        let begun = if old[0] >= turn { turn } else { 0 };
        let before = breaths[..k].iter().rfind(own);
        let before = before.map_or(old[0] - begun, |b| {
            old[0].saturating_sub(b.moments[b.moments.len() - 1].max(begun)) / 2
        });
        let after = breaths[k + 1..].iter().find(own);
        let after = after.map_or(end.saturating_sub(old[last]), |b| {
            b.moments[0].saturating_sub(old[last]) / 2
        });
        let id = &score.channels[usize::from(breath.channel)].id;
        let own = slot::seed(id, note.id);
        let mut new = Vec::with_capacity(old.len());
        for (i, &at) in old.iter().enumerate() {
            let seconds = grid.seconds(0, at)?;
            let first = all.partition_point(|m| m.0 <= seconds - SHARED);
            let near = all[first..].iter().take_while(|m| m.0 < seconds + SHARED);
            if !near.clone().any(|m| m.1 != breath.channel) {
                new.push(at);
                continue;
            }
            let ahead = i.checked_sub(1).map(|i| (at - old[i]) / ROOM);
            let behind = old.get(i + 1).map(|next| (next - at) / ROOM);
            let (ahead, behind, kind) = match (ahead, behind) {
                (None, Some(own)) => (own.min(before), own, 0),
                (Some(own), None) => (own, own.min(after), 2),
                (a, b) => {
                    let least = a.unwrap_or(0).min(b.unwrap_or(0));
                    (least, least, 1)
                }
            };
            let far = chance(own, i as u64) * rule.apart[kind];
            let ticks = grid.length(far.abs(), at);
            new.push(if far < 0.0 {
                at - ticks.min(ahead)
            } else {
                at + ticks.min(behind)
            });
        }
        // What lies between two moments goes with them.
        let moved = |at| {
            let at = grid.ticks(at)?;
            let k = old.partition_point(|&m| m <= at).clamp(1, last) - 1;
            let (from, long) = (old[k], (old[k + 1] - old[k]).max(1));
            let now = u128::from(at.saturating_sub(from)) * u128::from(new[k + 1] - new[k]);
            grid.time(new[k] + (now / u128::from(long)) as u64)
        };
        let onset = moved(note.onset)?;
        let length = moved(note.end())?.checked_sub(onset);
        let sung = &mut out.notes[breath.note];
        sung.onset = onset;
        sung.length = length.ok_or_else(|| Error::invalid("a breath past the arithmetic"))?;
        for r in out.note_ramps.iter_mut().filter(|r| r.note == note.id) {
            (r.from, r.to) = (moved(r.from)?, moved(r.to)?);
        }
        for w in out.words.iter_mut().filter(|w| w.note == note.id) {
            w.at = moved(w.at)?;
        }
        for m in out.marks.iter_mut().filter(|m| m.note == note.id) {
            m.at = moved(m.at)?;
        }
    }
    Ok(out)
}

/// Draw `k` of `seed`: about a normal one, of deviation 1, and cut at [`FAR`]. The sum of four even
/// draws, which needs no function that one machine rounds otherwise than another.
pub(crate) fn chance(seed: u64, k: u64) -> f64 {
    let mut x = seed ^ (k + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    let sum: u64 = (0..4).map(|part| (x >> (16 * part)) & 0xffff).sum();
    // Four even draws from 0 to 1 have a deviation of 1 over the root of 3.
    ((sum as f64 / 65_535.0 - 2.0) * 1.732_050_807_568_877_2).clamp(-FAR, FAR)
}

impl<B: AsRef<[u8]>> TimedScore<B> {
    /// The share of its singer's vibrato that `breath` is sung without: `rule`'s if another voice sings
    /// words through at least half of it, or 0. What a performer that was taught to sing with others is
    /// told.
    pub fn taken(&self, breath: &Breath, rule: &Together) -> f64 {
        let sings = |b: &Breath| self.sounds(b).next().is_some();
        if !sings(breath) {
            return 0.0;
        }
        let others: Vec<(i64, i64)> = (0..self.breaths())
            .filter_map(|k| self.breath(k))
            .filter(|b| b.channel != breath.channel && sings(b))
            .map(|b| (b.at, b.at.saturating_add_unsigned(b.length)))
            .collect();
        let long = breath.length as i64;
        let with = (0..LOOKS).filter(|look| {
            let at = breath.at + long * (2 * look + 1) / (2 * LOOKS);
            others.iter().any(|&(from, to)| (from..to).contains(&at))
        });
        if with.count() as i64 * 2 >= LOOKS {
            rule.vibrato
        } else {
            0.0
        }
    }
}
