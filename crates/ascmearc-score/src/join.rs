//! Two scores played as one: the first left at a bar line and the second entered at one, on the
//! same moment, as if they had been written on one page. What crosses the line is a note held over
//! it: struck once in the first, ended where the second ends it.
//!
//! The result is a [`Score`] like any other, so nothing that plays one knows of the line. The first
//! score's places stay where they are; the second's move by `leave − enter`. Three scores are the
//! first joined to what the other two make.

use crate::expand::GRID;
use crate::fixed::Fixed;
use crate::perform::lanes::{Knots, value};
use crate::score::{
    ChanParam, Channel, ChannelRamp, Loop, Marked, Marks, Note, NoteId, NoteParam, NoteRamp, Score,
    Word,
};
use crate::time::{Segment, TempoMap, Time, lcm, tempo::BASE_MAX};
use alloc::vec::Vec;
use core::fmt;

/// Where one score runs on into another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seam {
    /// The bar line of the first score it is left at: a note that begins there or later is not
    /// played, and one that sounds past it ends there.
    pub leave: Time,
    /// The bar line of the second it is entered at: a note that begins before it is not played.
    pub enter: Time,
    /// The channels that go on as one: the first score's, the second's, each named once. A channel
    /// of the second that is not here is one more in the result, after the first's, in order.
    pub same: Vec<(u16, u16)>,
    /// The first score's channels (each in `same`) whose last notes are held over the line: a note
    /// of the second's that begins on it, at the pitch of one of them, is that one going on. Its
    /// level moves from where it was to the second note's over the rest of its length.
    pub tied: Vec<u16>,
}

/// Why two scores cannot be joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum JoinError {
    /// The seam leaves the first score, or enters the second, outside its music.
    Place,
    /// No note of this channel of [`Seam::tied`] goes on over the line.
    Untied(u16),
    /// A time or a level past the exact arithmetic, or a tempo map past its limits.
    Range,
}

impl fmt::Display for JoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JoinError::Place => f.write_str("the seam is outside the music"),
            JoinError::Untied(c) => write!(
                f,
                "channel {c} is tied, and none of its notes held to the line begins again after it"
            ),
            JoinError::Range => f.write_str("the two scores together pass the exact arithmetic"),
        }
    }
}

impl core::error::Error for JoinError {}

/// A note, its ramps, its words, and its marks, before the notes are numbered.
type Held = (Note, Vec<NoteRamp>, Vec<Word>, Vec<Marked>);

use JoinError::Range;

impl Score {
    /// This score up to `seam`, and `next` from it on. It loops if `next` does: to this one's very
    /// beginning, after `next`'s rest. This one's own loop is for when it plays alone.
    pub fn join(&self, next: &Score, seam: &Seam) -> Result<Score, JoinError> {
        let (leave, enter) = (seam.leave, seam.enter);
        if !leave.is_positive() || leave > self.length || enter < Time::ZERO || enter >= next.length
        {
            return Err(JoinError::Place);
        }
        let shift = leave.checked_sub(enter).ok_or(Range)?;
        let length = add(next.length, shift)?;
        let mut channels = self.channels.clone();
        let into: Vec<u16> = (next.channels.iter().enumerate())
            .map(|(b, channel)| {
                let same = seam.same.iter().find(|s| usize::from(s.1) == b);
                same.map_or_else(|| add_channel(&mut channels, channel), |s| s.0)
            })
            .collect();

        let mut held: Vec<Held> = Vec::new();
        for note in self.notes.iter().filter(|n| n.onset < leave) {
            let (note, ramps) = cut(note, self.ramps_of(note.id), leave)?;
            let words = self.words_of(note.id).iter().filter(|w| w.at < leave);
            let marks = self.marks_of(note.id).iter().filter(|m| m.at < leave);
            held.push((
                note,
                ramps,
                words.cloned().collect(),
                marks.copied().collect(),
            ));
        }
        let own = held.len();
        let mut tones = self.tones.clone();
        let toned: Vec<u16> = (next.tones.iter())
            .map(|name| {
                let known = tones.iter().position(|tone| tone == name);
                let place = known.unwrap_or(tones.len());
                if known.is_none() {
                    tones.push(name.clone());
                }
                u16::try_from(place).map_err(|_| Range)
            })
            .collect::<Result<_, _>>()?;
        let mut unmet = seam.tied.clone();
        for note in next.notes.iter().filter(|n| n.onset >= enter) {
            let channel = into[usize::from(note.channel)];
            let from = &next.channels[usize::from(note.channel)];
            let to = &channels[usize::from(channel)];
            let mixed = |level: Fixed| {
                [(from.gain, to.gain), (next.gain, self.gain)]
                    .into_iter()
                    .try_fold(level, |g, (up, down)| g.checked_add(up)?.checked_sub(down))
                    .ok_or(Range)
            };
            let moved = Note {
                channel,
                gain: mixed(note.gain)?,
                mix: mixed(note.mix)?,
                onset: add(note.onset, shift)?,
                ..*note
            };
            let ramps = (next.ramps_of(note.id).iter())
                .map(|r| {
                    Ok(NoteRamp {
                        from: add(r.from, shift)?,
                        to: add(r.to, shift)?,
                        ..*r
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut words = next.words_of(note.id).to_vec();
            for word in &mut words {
                word.at = add(word.at, shift)?;
            }
            let mut marks = next.marks_of(note.id).to_vec();
            for mark in &mut marks {
                mark.at = add(mark.at, shift)?;
                mark.tone = mark.tone.map(|tone| toned[usize::from(tone)]);
            }
            let last = (note.onset == enter && seam.tied.contains(&channel))
                .then(|| last_at(&held[..own], channel, note.pitch, leave))
                .flatten();
            let Some(k) = last else {
                held.push((moved, ramps, words, marks));
                continue;
            };
            unmet.retain(|&c| c != channel);
            let step = value_at(&self.lane(channel, ChanParam::Gain), leave, false)?
                .checked_sub(value_at(
                    &next.lane(note.channel, ChanParam::Gain),
                    enter,
                    true,
                )?)
                .ok_or(Range)?;
            go_on(&mut held[k], (moved, ramps, words, marks), leave, step)?;
        }
        if let Some(&c) = unmet.first() {
            return Err(JoinError::Untied(c));
        }

        held.sort_by_key(|(n, ..)| (n.onset, n.channel, n.pitch));
        let mut notes = Vec::with_capacity(held.len());
        let (mut note_ramps, mut words, mut marks) = (Vec::new(), Vec::new(), Vec::new());
        for (k, (note, ramps, sung, marked)) in held.into_iter().enumerate() {
            let id = NoteId::try_from(k).map_err(|_| Range)?;
            notes.push(Note { id, ..note });
            note_ramps.extend(ramps.into_iter().map(|r| NoteRamp { note: id, ..r }));
            words.extend(sung.into_iter().map(|w| Word { note: id, ..w }));
            marks.extend(marked.into_iter().map(|m| Marked { note: id, ..m }));
        }

        let mut channel_ramps = Vec::new();
        for (c, channel) in (0..).zip(&channels) {
            let other = into.iter().position(|&i| i == c);
            for param in [ChanParam::Gain, ChanParam::Pan] {
                let before = self.lane(c, param);
                let mut after = Knots::new();
                if let Some(b) = other {
                    let base = match param {
                        ChanParam::Gain => Time::ZERO,
                        ChanParam::Pan => (next.channels[b].pan.ratio())
                            .checked_sub(channel.pan.ratio())
                            .ok_or(Range)?,
                    };
                    for (at, v) in next.lane(b as u16, param) {
                        after.push((add(at, shift)?, add(v, base)?));
                    }
                    if after.is_empty() {
                        after.push((leave, base));
                    }
                } else {
                    after.push((leave, value_at(&before, leave, false)?));
                }
                if before.is_empty() && after.iter().all(|k| k.1.is_zero()) {
                    continue;
                }
                let mut whole = lines(&before, Time::ZERO, leave)?;
                whole.extend(lines(&after, leave, length)?);
                channel_ramps.extend(whole.into_iter().map(|(from, to, start, end)| ChannelRamp {
                    channel: c,
                    param,
                    from,
                    to,
                    start,
                    end,
                }));
            }
        }

        Ok(Score {
            channels,
            notes,
            note_ramps,
            words,
            marks,
            tones,
            channel_ramps,
            tempo: tempo(&self.tempo, &next.tempo, seam)?,
            length,
            looped: next.looped.map(|l| Loop {
                from: Time::ZERO,
                rest: l.rest,
            }),
            gain: self.gain,
        })
    }

    /// The ramps of `note`, in order.
    pub fn ramps_of(&self, note: NoteId) -> &[NoteRamp] {
        let first = self.note_ramps.partition_point(|r| r.note < note);
        let last = self.note_ramps.partition_point(|r| r.note <= note);
        &self.note_ramps[first..last]
    }

    /// The words of `note`, in order.
    pub fn words_of(&self, note: NoteId) -> &[Word] {
        let first = self.words.partition_point(|w| w.note < note);
        let last = self.words.partition_point(|w| w.note <= note);
        &self.words[first..last]
    }

    /// The marks of the notes written in `note`, in order.
    pub fn marks_of(&self, note: NoteId) -> &[Marked] {
        let first = self.marks.partition_point(|m| m.note < note);
        let last = self.marks.partition_point(|m| m.note <= note);
        &self.marks[first..last]
    }

    /// The line a channel's `param` follows; empty with no lane.
    fn lane(&self, channel: u16, param: ChanParam) -> Knots {
        knots(
            (self.channel_ramps.iter())
                .filter(|r| (r.channel, r.param) == (channel, param))
                .map(|r| (r.from, r.to, r.start, r.end)),
        )
    }
}

/// The points of straight lines, each `(from, to, start, end)`.
fn knots(lines: impl Iterator<Item = (Time, Time, Fixed, Fixed)>) -> Knots {
    lines
        .flat_map(|(from, to, start, end)| [(from, start.ratio()), (to, end.ratio())])
        .collect()
}

fn add(a: Time, b: Time) -> Result<Time, JoinError> {
    a.checked_add(b).ok_or(Range)
}

/// The value of `knots` at `t`, from the left or the right; 0 with none.
fn value_at(knots: &Knots, t: Time, right: bool) -> Result<Time, JoinError> {
    if knots.is_empty() {
        return Ok(Time::ZERO);
    }
    value(knots, t, right).ok_or(Range)
}

/// `knots` from `from` to `to` as straight lines with no gap: each one's ends, and its values there.
fn lines(
    knots: &Knots,
    from: Time,
    to: Time,
) -> Result<Vec<(Time, Time, Fixed, Fixed)>, JoinError> {
    let mut cuts = vec![from, to];
    cuts.extend(knots.iter().map(|k| k.0).filter(|&t| from < t && t < to));
    cuts.sort();
    cuts.dedup();
    let fixed = |t, right| Fixed::nearest(value_at(knots, t, right)?).ok_or(Range);
    (cuts.windows(2))
        .map(|w| Ok((w[0], w[1], fixed(w[0], true)?, fixed(w[1], false)?)))
        .collect()
}

/// `channel` as one more of `channels`, under a name of its own; its index.
fn add_channel(channels: &mut Vec<Channel>, channel: &Channel) -> u16 {
    let mut channel = channel.clone();
    while channels.iter().any(|c| c.id == channel.id) {
        channel.id.push('\'');
    }
    channels.push(channel);
    (channels.len() - 1) as u16
}

/// `note` as it is up to `leave`.
fn cut(note: &Note, ramps: &[NoteRamp], leave: Time) -> Result<(Note, Vec<NoteRamp>), JoinError> {
    if note.end() <= leave {
        return Ok((*note, ramps.to_vec()));
    }
    let length = leave.checked_sub(note.onset).ok_or(Range)?;
    let ramps = (ramps.iter().filter(|r| r.from < leave))
        .map(|r| {
            if r.to <= leave {
                return Ok(*r);
            }
            let whole = knots([(r.from, r.to, r.start, r.end)].into_iter());
            let end = Fixed::nearest(value_at(&whole, leave, false)?).ok_or(Range)?;
            Ok(NoteRamp {
                to: leave,
                end,
                ..*r
            })
        })
        .collect::<Result<_, _>>()?;
    Ok((Note { length, ..*note }, ramps))
}

/// The note of `channel` at `pitch`, or a breath that has come to it, that none of its channel
/// begins after the end of, held to `leave`: what its gate leaves silent before the line is less
/// than what sounds of it.
fn last_at(held: &[Held], channel: u16, pitch: Fixed, leave: Time) -> Option<usize> {
    let of = |n: &&Held| n.0.channel == channel;
    let begun = held.iter().filter(of).map(|h| h.0.onset).max()?;
    let to_the_line = |n: &Note| (leave.checked_sub(n.end())).is_some_and(|gap| gap < n.length);
    let at_pitch = |(note, ramps, ..): &Held| {
        let step = ramps.iter().rfind(|r| r.param == NoteParam::Pitch);
        let come = step.and_then(|r| note.pitch.checked_add(r.end));
        note.pitch == pitch || come == Some(pitch)
    };
    held.iter()
        .rposition(|h| of(&h) && at_pitch(h) && h.0.end() > begun && to_the_line(&h.0))
}

/// `held` goes on over the line at `leave` as `next`, its level from where it was to `next`'s over
/// what is left of it, or of its first written note in a breath; the channel's own level falls by
/// `step` there.
fn go_on(held: &mut Held, next: Held, leave: Time, step: Time) -> Result<(), JoinError> {
    let (note, ramps, words, marks) = held;
    words.extend(next.2);
    // The written note held over the line is one, with its first part's marks, as any tied note has.
    // Where it ends is its second's: a slur goes on from there.
    let steps = ramps.iter().filter(|r| r.param == NoteParam::Pitch);
    let begun = steps.map(|r| r.from).max().unwrap_or(note.onset);
    let mut own = Marked::new(note.id, begun, Marks::default());
    marks.retain(|m| {
        let held = m.at == begun;
        if held {
            own.marks = m.marks.without(Marks::SLUR);
            (own.vibrato, own.tone) = (m.vibrato, m.tone);
        }
        !held
    });
    let mut after = next.3;
    if let Some(k) = after.iter().position(|m| m.at == leave) {
        let slurred = after.remove(k).marks.has(Marks::SLUR);
        if slurred {
            own.marks = own.marks.and(Marks::SLUR);
        }
    }
    if own.says() {
        marks.push(own);
    }
    marks.extend(after);
    let end = next.0.end();
    let less = |a: Fixed, b| Ok(a.checked_sub(b).ok_or(Range)?.ratio());
    let (louder, mix) = (less(next.0.gain, note.gain)?, less(next.0.mix, note.mix)?);
    let higher = less(next.0.pitch, note.pitch)?;
    let steps = next.1.iter().filter(|r| r.param == NoteParam::Pitch);
    let until = steps.map(|r| r.from).find(|&t| t > leave).unwrap_or(end);
    let line = |ramps: &[NoteRamp], param| {
        let of = ramps.iter().filter(|r| r.param == param);
        knots(of.map(|r| (r.from, r.to, r.start, r.end)))
    };
    for (param, louder, step) in [
        (NoteParam::Gain, louder, step),
        (NoteParam::Mix, mix, step),
        (NoteParam::Pitch, higher, Time::ZERO),
    ] {
        let (before, after) = (line(ramps, param), line(&next.1, param));
        let then = add(value_at(&after, leave, true)?, louder)?;
        let off = add(value_at(&before, leave, false)?, step)?
            .checked_sub(then)
            .ok_or(Range)?;
        if before.is_empty() && after.is_empty() && louder.is_zero() && off.is_zero() {
            continue;
        }
        if before.is_empty() && !step.is_zero() {
            // A ramp's first value holds before it too: what comes at the line must not.
            let (from, to) = (note.onset, leave);
            let mut line = NoteRamp::new(note.id, param, (from, to), (Fixed::ZERO, Fixed::ZERO));
            line.eased = true;
            ramps.push(line);
        }
        let left = until.checked_sub(leave).ok_or(Range)?;
        let swells = |from, to| {
            let mut swells = next.1.iter().filter(|r| r.param == param && !r.eased);
            swells.any(|r| r.from <= from && to <= r.to)
        };
        let mut after_it = lines(&after, leave, until)?;
        if until < end {
            after_it.extend(lines(&after, until, end)?);
        }
        for (from, to, start, stop) in after_it {
            let level = |t: Time, v: Fixed| {
                let share = until.max(t).checked_sub(t)?.checked_div(left)?;
                let v = v.ratio().checked_add(louder)?;
                Fixed::nearest(v.checked_add(off.checked_mul(share)?)?)
            };
            let line = NoteRamp {
                note: note.id,
                param,
                from,
                to,
                start: level(from, start).ok_or(Range)?,
                end: level(to, stop).ok_or(Range)?,
                eased: param != NoteParam::Pitch && !swells(from, to),
            };
            // The written note held over the line is one, and so is its pitch.
            let held = (ramps.iter_mut()).rfind(|r| r.param == param && from == leave);
            match held {
                Some(held)
                    if param == NoteParam::Pitch
                        && [held.start, held.end, line.end] == [line.start; 3] =>
                {
                    held.to = to;
                }
                _ => ramps.push(line),
            }
        }
    }
    ramps.sort_by_key(|r| r.from);
    note.length = end.checked_sub(note.onset).ok_or(Range)?;
    Ok(())
}

/// `first` up to the seam and `next` from it on, over one grid and one base.
fn tempo(first: &TempoMap, next: &TempoMap, seam: &Seam) -> Result<TempoMap, JoinError> {
    let common = |a, b, most| lcm(a, b).filter(|&x| x <= most).ok_or(Range);
    let grid = common(first.grid, next.grid, GRID)?;
    let base = common(first.base, next.base, BASE_MAX)?;
    let ticks = |map: &TempoMap, t| {
        let t = map.ticks(t).ok_or(Range)?;
        t.checked_mul(grid / map.grid).ok_or(Range)
    };
    let (leave, enter) = (ticks(first, seam.leave)?, ticks(next, seam.enter)?);
    let mut segments: Vec<Segment> = Vec::new();
    for (map, from, to, at) in [(first, 0, leave, 0), (next, enter, u64::MAX, leave)] {
        let scale = |x: u64, by: u64| x.checked_mul(by).ok_or(Range);
        for (k, s) in map.segments.iter().enumerate() {
            let begin = scale(s.from, grid / map.grid)?;
            let end = map.segments.get(k + 1).map_or(map.end, |n| n.from);
            if begin >= to || scale(end, grid / map.grid)? <= from {
                continue;
            }
            let period = scale(s.period, base / map.base)?;
            if segments.last().is_none_or(|l| l.period != period) {
                let from = at + begin.saturating_sub(from);
                segments.push(Segment { from, period });
            }
        }
    }
    let end = (next.end.checked_mul(grid / next.grid))
        .and_then(|e| (e - enter).checked_add(leave))
        .ok_or(Range)?;
    Ok(TempoMap {
        grid,
        base,
        segments,
        end,
    })
}

#[cfg(all(test, feature = "serde"))]
#[path = "join_tests.rs"]
mod tests;
