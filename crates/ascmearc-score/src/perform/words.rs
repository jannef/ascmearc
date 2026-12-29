//! A voice that sings its words (`[[voice]].words`): the notes of a breath become one note, whose
//! pitch steps where a written note begins, and the syllables under them its words. One breath is
//! one note because one throat sings it: the joins, the vibrato, and the life run on through it.

use super::file::Performance;
use super::notes::{Built, breathes, overflow};
use super::{Fault, Origin};
use crate::expand::{Timeline, TimelineVoice};
use crate::fixed::Fixed;
use crate::score::{NoteParam, NoteRamp, Word};
use crate::time::Time;
use alloc::vec::Vec;

pub(crate) fn sing(
    timeline: &Timeline,
    perf: &Performance,
    built: &mut Built,
) -> Result<(), Fault> {
    for (c, voice) in timeline.voices.iter().enumerate() {
        let sung = (perf.voice.iter())
            .map(|v| v.get_ref())
            .find(|v| *v.id.get_ref() == voice.id && v.words);
        let Some(entry) = sung else { continue };
        if !voice.items.iter().any(|item| item.syllable.is_some()) {
            let message = format!("voice \"{}\" sings words, and no w: line has any", voice.id);
            return Err(Fault::at(Origin::Performance, entry.id.span(), message));
        }
        join(built, c, voice)?;
    }
    Ok(())
}

/// The notes of channel `c`, `voice`'s, joined breath by breath, and its syllables' words.
fn join(built: &mut Built, c: usize, voice: &TimelineVoice) -> Result<(), Fault> {
    let mut breaths: Vec<Time> = (voice.items.iter())
        .filter(|item| item.rest || breathes(item))
        .map(|item| item.at)
        .collect();
    breaths.sort();
    // Which breath the time `t` is in.
    let breath = |t: Time| breaths.partition_point(|&b| b <= t);
    let notes = built.notes.iter().copied().zip(built.spans.iter().copied());
    let (mut mine, mut kept): (Vec<_>, Vec<_>) =
        notes.partition(|(n, _)| usize::from(n.channel) == c);
    mine.sort_by_key(|(n, _)| n.onset);
    let written = mine.iter().map(|(n, span)| (n.channel, n.onset, *span));
    built.sung.extend(written);
    let others = kept.len();
    let mut ramps = Vec::new();
    let mixed = mine.iter().any(|(n, _)| n.mix != mine[0].0.mix);
    let mut of: Vec<u32> = (0..).take(built.notes.len()).collect();
    for (k, &(note, span)) in mine.iter().enumerate() {
        if k > 0 && note.onset < mine[k - 1].0.end() {
            let message = "a voice that sings words sings one note at a time, and this one begins \
                           under another";
            return Err(Fault::score(span, "5.1", "w: field", message.into()));
        }
        if k == 0 || breath(mine[k - 1].0.onset) != breath(note.onset) {
            kept.push((note, span));
        }
        let first = &mut kept.last_mut().expect("a breath begun").0;
        of[note.id as usize] = first.id;
        let less = |a: Fixed, b: Fixed| a.checked_sub(b).ok_or_else(|| overflow(span));
        let (pitch, gain) = (less(note.pitch, first.pitch)?, less(note.gain, first.gain)?);
        first.length = (note.end().checked_sub(first.onset)).ok_or_else(|| overflow(span))?;
        // The voice's level moves on to the next note's; its pitch steps there.
        let next = (mine.get(k + 1)).filter(|(n, _)| breath(n.onset) == breath(note.onset));
        let to = next.map_or(note.end(), |(n, _)| n.onset);
        let level = next.map_or(Ok(gain), |(n, _)| less(n.gain, first.gain))?;
        // What the mix has of it is the note's own up to the next one.
        if mixed {
            let mix = less(note.mix, first.mix)?;
            ramps.push(NoteRamp::new(
                first.id,
                NoteParam::Mix,
                (note.onset, to),
                (mix, mix),
            ));
        }
        for (param, start, end) in [
            (NoteParam::Gain, gain, level),
            (NoteParam::Pitch, pitch, pitch),
        ] {
            let own = (built.ramps.iter()).filter(|r| r.note == note.id && r.param == param);
            let (mut at, mut value, before) = (note.onset, start, ramps.len());
            let level = param == NoteParam::Gain;
            let mut lead = |at, value, to, next| {
                let mut line = NoteRamp::new(first.id, param, (at, to), (value, next));
                line.eased = level;
                ramps.push(line);
            };
            let mut swells = Vec::new();
            for r in own {
                let add = |x: Fixed| x.checked_add(start).ok_or_else(|| overflow(span));
                let ends = (add(r.start)?, add(r.end)?);
                // Up to a swell the note's level is its own.
                if level && at < r.from {
                    lead(at, value, r.from, ends.0);
                }
                swells.push(NoteRamp::new(first.id, param, (r.from, r.to), ends));
                (at, value) = (r.to, ends.1);
            }
            if swells.is_empty() || (level && at < to) {
                lead(at, value, to, end);
            }
            ramps.extend(swells);
            ramps[before..].sort_by_key(|r| r.from);
        }
    }
    for item in &voice.items {
        let Some((text, span)) = &item.syllable else {
            continue;
        };
        // A grace before the beat, or one that puts the note off, is in its breath too.
        let sung = (kept[others..].iter()).find(|(n, _)| breath(n.onset) == breath(item.at));
        let Some((note, _)) = sung else { continue };
        let word = Word::new(note.id, item.at.max(note.onset), text);
        built.words.push((word, *span));
    }
    built
        .ramps
        .retain(|r| mine.iter().all(|(n, _)| n.id != r.note));
    built.ramps.extend(ramps);
    // An id is a note's place in the list until `order` gives them anew.
    let mut place = vec![0; built.notes.len()];
    for (k, (n, _)) in kept.iter_mut().enumerate() {
        place[n.id as usize] = k as u32;
        n.id = k as u32;
    }
    built
        .ramps
        .iter_mut()
        .for_each(|r| r.note = place[r.note as usize]);
    built
        .words
        .iter_mut()
        .for_each(|(w, _)| w.note = place[w.note as usize]);
    (built.marks.iter_mut()).for_each(|m| m.note = place[of[m.note as usize] as usize]);
    (built.notes, built.spans) = kept.into_iter().unzip();
    Ok(())
}
