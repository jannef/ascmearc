//! What one player of a network's voice sings or plays in one go ([`breaths`]). With words that is a
//! breath, as the score has joined it. Without, a chord is parted among as many lines, and a line goes on
//! over its short rests: whoever performs it shapes all of a **passage** together, and no bow stroke or
//! tongued note in it is a beginning.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec::Vec;
use core::cmp::Reverse;

use ascmearc_score::fixed::Fixed;
use ascmearc_score::score::{Note, NoteParam, Score};
use ascmearc_score::time::Time;
use ascmearc_score::time::tempo::Seconds;

use crate::Error;

/// A longer rest than one second in so many parts two passages.
const REST: i128 = 2;
/// One second in so many a note may still sound when its line's next one begins; it ends there.
const OVER: i128 = 50;
/// Seconds from which a passage is parted near its middle, and how near, as a share of it. It is no
/// limit: one of fewer than four notes, or where none begins near the middle, stays whole.
const LONG: f64 = 60.0;
const NEAR: f64 = 0.2;
/// What it costs to give a note to a line that has played none: as much as a leap of so many semitones.
const FRESH: u64 = 6;

/// Notes that are one breath.
pub(crate) struct Passage<'a> {
    /// The line among those of its voice.
    pub line: usize,
    /// Each with its end as it is written.
    pub notes: Vec<(&'a Note, Time)>,
    /// Where the last sound ends.
    pub end: Time,
}

/// The breaths of `notes`, those of `score` that networks sing and play, in the order they begin. A note
/// with words is written to end at `ends`, by its id.
pub(crate) fn breaths<'a>(
    score: &Score,
    notes: &[&'a Note],
    ends: &[Time],
) -> Result<Vec<Passage<'a>>, Error> {
    let mut voices: BTreeMap<u16, Vec<&Note>> = BTreeMap::new();
    for note in notes {
        voices.entry(note.channel).or_default().push(note);
    }
    let mut out = Vec::with_capacity(notes.len());
    for voice in voices.values() {
        if voice.iter().all(|n| score.words_of(n.id).is_empty()) {
            out.extend(passages(score, voice)?);
        } else {
            out.extend(voice.iter().map(|note| Passage {
                line: 0,
                notes: vec![(*note, ends[note.id as usize])],
                end: note.end(),
            }));
        }
    }
    out.sort_by_key(|passage| passage.notes[0].0.id);
    Ok(out)
}

/// A note in its line: its times in seconds too.
#[derive(Clone, Copy)]
struct Placed<'a> {
    note: &'a Note,
    end: Time,
    on: Seconds,
    off: Seconds,
}

/// Whether it is more than one second in so many from `a` to `b`: exact, so that equal rests are equal
/// wherever they stand.
fn apart(a: Seconds, b: Seconds, parts: i128) -> bool {
    (b.checked_sub(a)).is_some_and(|rest| rest.num() * parts > rest.den())
}

fn seconds(at: Seconds) -> f64 {
    at.num() as f64 / at.den() as f64
}

/// The passages of `notes`, a voice's in the order of `score`.
fn passages<'a>(score: &Score, notes: &[&'a Note]) -> Result<Vec<Passage<'a>>, Error> {
    let place = |at| {
        let at = score.tempo.seconds_at(at);
        at.ok_or_else(|| Error::invalid("a note off the tempo map's grid"))
    };
    let mut chords: Vec<Vec<Placed>> = Vec::new();
    for note in notes {
        let end = note.end();
        let (on, off) = (place(note.onset)?, place(end)?);
        let placed = Placed { note, end, on, off };
        match chords.last_mut().filter(|c| c[0].note.onset == note.onset) {
            Some(chord) => chord.push(placed),
            None => chords.push(vec![placed]),
        }
    }
    let mut lines: Vec<Vec<Placed>> = Vec::new();
    for chord in &mut chords {
        chord.sort_by_key(|placed| Reverse(placed.note.pitch));
        let holds = |last: &Placed| apart(chord[0].on, last.off, OVER);
        let free = |k: &usize| !lines[*k].last().is_some_and(holds);
        let mut free: Vec<usize> = (0..lines.len()).filter(free).collect();
        while free.len() < chord.len() {
            free.push(lines.len());
            lines.push(Vec::new());
        }
        for (k, next) in nearest(&lines, &free, chord).into_iter().zip(chord) {
            if let Some(last) = lines[k].last_mut().filter(|l| l.end > next.note.onset) {
                (last.end, last.off) = (next.note.onset, next.on);
            }
            lines[k].push(*next);
        }
    }
    let turn = score.looped.map(|l| l.from);
    let mut out = Vec::new();
    for (line, notes) in lines.iter().enumerate() {
        let parts = |a: &Placed, b: &Placed| {
            // Two breaths are heard as loud as the mix has each, and a loop's body begins with one.
            let mut lines = score.ramps_of(a.note.id).iter();
            apart(a.off, b.on, REST)
                || a.note.mix != b.note.mix
                || lines.any(|r| r.param == NoteParam::Mix)
                || turn.is_some_and(|turn| a.note.onset < turn && turn <= b.note.onset)
        };
        let mut open: VecDeque<&[Placed]> = notes.chunk_by(|a, b| !parts(a, b)).collect();
        while let Some(passage) = open.pop_front() {
            if let Some(cut) = halves(passage) {
                let (one, two) = passage.split_at(cut);
                open.push_front(two);
                open.push_front(one);
            } else {
                let notes = passage.iter().map(|p| (p.note, p.end)).collect();
                let end = passage[passage.len() - 1].end;
                out.push(Passage { line, notes, end });
            }
        }
    }
    Ok(out)
}

/// Which of the lines that are `free` plays each note of `chord`: in the lines' order, so that they move
/// the least, a higher line by a hair before a lower one.
fn nearest(lines: &[Vec<Placed>], free: &[usize], chord: &[Placed]) -> Vec<usize> {
    let one = u64::from(Fixed::ONE.raw().unsigned_abs());
    let far = |line: usize, next: &Placed| match lines[line].last() {
        Some(last) => {
            let leap = last.note.pitch.raw().abs_diff(next.note.pitch.raw());
            10 * u64::from(leap) + line as u64 * one
        }
        None => 10 * FRESH * one,
    };
    // The least for the notes from `j` on among the free lines from `i` on.
    let (width, many) = (chord.len() + 1, free.len());
    let mut least = vec![u64::MAX / 2; (many + 1) * width];
    let takes = |least: &[u64], i: usize, j: usize| {
        far(free[i], &chord[j]) + least[(i + 1) * width + j + 1]
    };
    for i in (0..=many).rev() {
        least[i * width + chord.len()] = 0;
        for j in (0..chord.len()).filter(|_| i < many) {
            least[i * width + j] = takes(&least, i, j).min(least[(i + 1) * width + j]);
        }
    }
    let mut out = Vec::with_capacity(chord.len());
    for i in 0..many {
        let j = out.len();
        if j < chord.len() && takes(&least, i, j) <= least[(i + 1) * width + j] {
            out.push(free[i]);
        }
    }
    out
}

/// Where a passage that is too long is parted: near its middle, at the longest rest, else behind the
/// longest note, and of several the one nearest to the middle.
fn halves(passage: &[Placed]) -> Option<usize> {
    let (first, last) = (passage.first()?, passage.last()?);
    let (from, to) = (seconds(first.on), seconds(last.off));
    let (long, middle) = (to - from, (from + to) / 2.0);
    if long <= LONG || passage.len() < 4 {
        return None;
    }
    let hundredths = |seconds: f64| (100.0 * seconds + 0.5) as u32;
    let worth = |k: &usize| {
        let (before, next) = (passage[*k - 1], passage[*k]);
        let (on, off, next) = (seconds(before.on), seconds(before.off), seconds(next.on));
        let away = hundredths((next - middle).abs());
        (hundredths(next - off), hundredths(off - on), Reverse(away))
    };
    (1..passage.len())
        .filter(|k| (seconds(passage[*k].on) - middle).abs() < NEAR * long)
        .max_by_key(worth)
}
