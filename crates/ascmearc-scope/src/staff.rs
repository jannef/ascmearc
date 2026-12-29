//! What a score's text says of its notes, for a staff: where each is written and with which sign before it, under which
//! key, and on which clef.

use ascmearc_score::abc::ast::{
    BodyLine, Clef, ClefName, Element, FieldValue, HeaderLine, Property, Section, Span, Tune,
};
use ascmearc_score::abc::parse;
use ascmearc_score::expand::{Signature, signature};
use ascmearc_score::report::Compiled;
use std::collections::BTreeMap;

/// Semitones over C of `C` to `B`.
const STEPS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

#[derive(Clone, Copy, Debug)]
struct Written {
    channel: u16,
    /// Seconds into the piece.
    at: f64,
    /// Its key, where another may begin with it.
    key: Option<f64>,
    span: Span,
}

/// The text of a score, by its voices.
#[derive(Clone, Debug, Default)]
pub struct Text {
    /// By voice and time.
    notes: Vec<Written>,
    /// Each voice's keys by where they stand; the first is the piece's.
    keys: BTreeMap<u16, Vec<(u32, Signature)>>,
    clefs: BTreeMap<u16, Clef>,
}

impl Text {
    pub fn new(abc: &str, compiled: &Compiled) -> Text {
        let (score, report) = (&compiled.score, &compiled.report);
        let seconds = |at| {
            let at = score.tempo.seconds_at(at)?;
            Some(at.num() as f64 / at.den() as f64)
        };
        let mut notes = Vec::new();
        let mut sings = vec![false; score.channels.len()];
        for (channel, at, span) in &report.sung {
            sings[usize::from(*channel)] = true;
            notes.extend(seconds(*at).map(|at| Written {
                channel: *channel,
                at,
                key: None,
                span: *span,
            }));
        }
        for note in &score.notes {
            // A breath is written as its notes are.
            if sings[usize::from(note.channel)] {
                continue;
            }
            let key = note.pitch.ratio();
            let place = seconds(note.onset).zip(report.span(note.id));
            notes.extend(place.map(|(at, span)| Written {
                channel: note.channel,
                at,
                key: Some(key.num() as f64 / key.den() as f64),
                span,
            }));
        }
        notes.sort_by(|a, b| a.channel.cmp(&b.channel).then(a.at.total_cmp(&b.at)));
        let mut text = Text {
            notes,
            ..Text::default()
        };
        let file = parse(abc).map(|parsed| parsed.file).unwrap_or_default();
        let ids: Vec<_> = score.channels.iter().map(|channel| &*channel.id).collect();
        for section in &file.sections {
            if let Section::Tune(tune) = section {
                text.read(tune, &ids);
            }
        }
        text
    }

    /// The keys and clefs of a tune's voices, called `ids`.
    fn read(&mut self, tune: &Tune, ids: &[&str]) {
        let header = tune.header.iter().filter_map(|line| match line {
            HeaderLine::Field(field) => Some(field),
            _ => None,
        });
        let body = tune.body.iter().flat_map(|line| {
            let (own, elements) = match line {
                BodyLine::Field(field) => (Some(field), &[][..]),
                BodyLine::Music(line) => (None, &line.elements[..]),
                _ => (None, &[][..]),
            };
            let inside = elements.iter().filter_map(|element| match element {
                Element::InlineField(field) => Some(field),
                _ => None,
            });
            own.into_iter().chain(inside)
        });
        // Before a voice is named it is of all; in every score of the game the header's `K:` comes before the `V:` lines.
        let mut own = 0..ids.len();
        for field in header.chain(body) {
            let properties = match &field.value {
                FieldValue::Voice(voice) => {
                    let named = ids.iter().position(|id| *id == voice.id);
                    own = named.map_or(0..0, |k| k..k + 1);
                    &voice.properties
                }
                FieldValue::Key(key) => {
                    if let Some(signature) = signature(key) {
                        for one in own.clone() {
                            let keys = self.keys.entry(one as u16).or_default();
                            keys.push((field.span.start, signature));
                        }
                    }
                    &key.properties
                }
                _ => continue,
            };
            for property in properties {
                if let Property::Clef(clef) = property {
                    let own = own.clone().map(|one| (one as u16, clef.clone()));
                    self.clefs.extend(own);
                }
            }
        }
    }

    /// The note of a voice that begins so many seconds into the piece; of a chord the one nearest to `key`.
    pub fn note(&self, channel: u16, seconds: f64, key: f64) -> Option<Span> {
        let early = (channel, seconds - 0.002);
        let first = (self.notes).partition_point(|note| (note.channel, note.at) < early);
        let near = self.notes[first..].iter();
        let near = near.take_while(|note| note.channel == channel && note.at < seconds + 0.002);
        let away = |note: &&Written| note.key.map_or(0.0, |own| (own - key).abs());
        let note = near.min_by(|a, b| away(a).total_cmp(&away(b)))?;
        Some(note.span)
    }

    /// The key that is in force where `span` stands.
    pub fn signature(&self, channel: u16, span: Span) -> Signature {
        let keys = self.keys.get(&channel).into_iter().flatten();
        let before = keys.take_while(|(at, _)| *at <= span.start);
        before.last().map_or([0; 7], |(_, signature)| *signature)
    }

    /// The step of the lowest line of a voice's staff, as [`Head::step`] counts, and its clef's sign: as it is
    /// written, else what fits its middle key.
    pub fn clef(&self, channel: u16, middle: f64) -> (i32, &'static str) {
        let written = self.clefs.get(&channel);
        let octave = written.map_or(0, |clef| 7 * i32::from(clef.octave));
        match written.map(|clef| &clef.name) {
            Some(ClefName::Treble) if octave < 0 => (30 + octave, "𝄞8"),
            Some(ClefName::Treble) => (30 + octave, "𝄞"),
            Some(ClefName::Alto) => (24 + octave, "𝄡"),
            Some(ClefName::Tenor) => (22 + octave, "𝄡"),
            Some(ClefName::Bass) => (18 + octave, "𝄢"),
            _ if middle >= 64.0 => (30, "𝄞"),
            _ if middle >= 53.0 => (23, "𝄞8"),
            _ => (18, "𝄢"),
        }
    }
}

/// How a note stands on a staff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    /// Seven to an octave: C4, the middle C, is 28.
    pub step: i32,
    /// The sign before it, in semitones.
    pub sign: Option<i32>,
}

impl Head {
    /// Of the note that is written as `text` under `signature` and sounds as `key`. One that is written at another pitch
    /// stands where it sounds, with a sharp if it needs one.
    pub fn new(text: &str, signature: Signature, key: f64) -> Head {
        let at = text.find(|c: char| matches!(c, 'A'..='G' | 'a'..='g'));
        if let Some(at) = at {
            // From C on.
            let letter = usize::from(text.as_bytes()[at].to_ascii_uppercase() - b'A' + 5) % 7;
            let before = &text[..at];
            let count = |sign| before.matches(sign).count() as i32;
            let sign = before.ends_with(['^', '_', '=']);
            let sign = sign.then(|| count('^') - count('_'));
            let own = STEPS[letter] + sign.unwrap_or(signature[letter]);
            let octave = ((key - f64::from(own)) / 12.0).round() as i32;
            // A sign from before in its bar moves it by one or two.
            if (key - f64::from(own + 12 * octave)).abs() < 2.5 {
                let step = 7 * (octave - 1) + letter as i32;
                return Head { step, sign };
            }
        }
        let whole = key.round() as i32;
        let (octave, rest) = (whole.div_euclid(12) - 1, whole.rem_euclid(12));
        let under = STEPS.iter().rposition(|step| *step <= rest).unwrap_or(0);
        Head {
            step: 7 * octave + under as i32,
            sign: (STEPS[under] != rest).then_some(1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece;

    #[test]
    fn a_note_stands_where_it_is_written() {
        let (plain, sharp) = ([0; 7], [0, 0, 0, 1, 0, 0, 0]);
        let head = |step, sign| Head { step, sign };
        assert_eq!(Head::new("C2", plain, 60.0), head(28, None));
        assert_eq!(Head::new("^c'/", plain, 85.0), head(42, Some(1)));
        assert_eq!(Head::new("_B,", plain, 58.0), head(27, Some(-1)));
        assert_eq!(Head::new("=F", sharp, 65.0), head(31, Some(0)));
        // Sharp by its key, or by a sign before it in its bar.
        assert_eq!(Head::new("F", sharp, 66.0), head(31, None));
        assert_eq!(Head::new("F", plain, 66.0), head(31, None));
        // C flat stands on C, and what sounds elsewhere stands there.
        assert_eq!(Head::new("_C", plain, 59.0), head(28, Some(-1)));
        assert_eq!(Head::new("C", plain, 54.0), head(24, Some(1)));
    }

    /// "besorgt" comes after the three sharps are gone.
    #[test]
    fn a_key_is_in_force_from_where_it_is_written() {
        let made = piece::open("rheingold_loge", None).expect("it opens").made;
        let loge = made.voices.iter().find(|voice| voice.name == "Loge");
        let channel = loge.expect("he sings").channel;
        let sorgt = made.words.iter().find(|one| one.ipa == "ˈzɔrkt");
        let sorgt = sorgt.expect("it is sung");
        let span = (made.text.note(channel, sorgt.at, 63.0)).expect("its note");
        assert_eq!(made.text.signature(channel, span), [0; 7]);
        let start = made.text.keys[&channel][0].0;
        let early = made.text.signature(channel, Span { start, ..span });
        assert_eq!(early, [1, 0, 0, 1, 1, 0, 0]);
        assert_eq!(made.text.clef(channel, 60.0), (23, "𝄞8"));
    }
}
