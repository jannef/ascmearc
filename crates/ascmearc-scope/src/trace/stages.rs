//! What each stage of a source made in some seconds of the track.

use super::text::{between, key_name, range};
use super::{Again, Made, Row, Source, TROUBLE};
use crate::track::Track;
use crate::ui::clock;
use crate::words::{Syllable, joined};
use ascmearc_music::Struck;
use ascmearc_music::networks::{Breath, Networks, Sung};
use ascmearc_music::soundings::Reach;
use ascmearc_neural::{HOP, RATE};
use ascmearc_score::abc::ast::Span;
use ascmearc_score::score::Note;
use ascmearc_score::time::Time;
use ascmearc_synth::Hall;

/// What `all` has from `from` to `to`, at least one of them, and the numbers of the first and the last.
fn part<T>(all: &[T], from: f64, to: f64) -> (&[T], [usize; 2]) {
    let last = all.len().saturating_sub(1);
    let from = (from.max(0.0) as usize).min(last);
    let to = (to.max(0.0) as usize).clamp(from, last);
    (all.get(from..=to).unwrap_or(&[]), [from, to])
}

/// The level of some samples in dB: a mean square of 1 is 0.
fn level(sound: &[f32]) -> f64 {
    let square = |x: &f32| f64::from(*x) * f64::from(*x);
    10.0 * (sound.iter().map(square).sum::<f64>() / sound.len().max(1) as f64).log10()
}

/// The dB of a line of points at `at`, its ends held.
fn laid(points: &[[f32; 2]], at: f32) -> f32 {
    let after = points.partition_point(|[to, _]| *to <= at);
    let before = after.checked_sub(1).and_then(|k| points.get(k));
    match (before, points.get(after)) {
        (Some([from, a]), Some([to, b])) => a + (b - a) * (at - from) / (to - from),
        (Some([_, db]), None) | (None, Some([_, db])) => *db,
        (None, None) => 0.0,
    }
}

/// How long before `from` the last of the notes was over, each from where to where, if none sounds there.
fn past(notes: impl Iterator<Item = [i64; 2]>, from: i64) -> Option<i64> {
    let begun = notes.filter(|[begins, _]| *begins <= from);
    let over = begun.map(|[_, to]| to).max()?;
    (from > over).then_some(from - over)
}

fn trouble(says: &str) -> Row {
    Row {
        stage: TROUBLE,
        says: says.into(),
        made: None,
        heard: None,
    }
}

impl Made {
    /// Whether a moment of the score is so many seconds into the piece.
    fn is_at(&self, at: Time, seconds: f64) -> bool {
        let at = self.compiled.score.tempo.seconds_at(at);
        at.is_some_and(|at| (at.num() as f64 / at.den() as f64 - seconds).abs() < 0.002)
    }

    /// The written note of a voice that begins so many seconds into the piece.
    fn written(&self, channel: u16, seconds: f64, key: f64) -> Option<Span> {
        let report = &self.compiled.report;
        let mut sung = report.sung.iter();
        let sung = sung.find(|(c, at, _)| *c == channel && self.is_at(*at, seconds));
        if let Some((.., span)) = sung {
            return Some(*span);
        }
        let notes = self.compiled.score.notes.iter();
        let mine = notes.filter(|n| n.channel == channel && self.is_at(n.onset, seconds));
        // Of a chord the one of this key.
        let away = |note: &&Note| {
            let pitch = note.pitch.ratio();
            (pitch.num() as f64 / pitch.den() as f64 - key).abs()
        };
        let note = mine.min_by(|a, b| away(a).total_cmp(&away(b)))?;
        report.span(note.id)
    }

    /// The syllable that is sung on the written note that begins there, of [`Made::words`]: its own, or one that is held.
    fn syllable(&self, channel: u16, seconds: f64) -> Option<usize> {
        let before = |one: &Syllable| (one.channel, one.at) <= (channel, seconds + 0.002);
        let last = self.words.partition_point(before).checked_sub(1)?;
        (self.words[last].channel == channel).then_some(last)
    }

    /// The seconds of the piece where the written notes of a breath begin that sound in these of the track.
    fn begun(&self, again: &Again, [from, to]: [f64; 2]) -> Vec<f64> {
        let (at, breath) = (again.sounding.at, &again.sounding.breath);
        let notes = self.timed.written(breath).filter(|note| {
            let ends = [note.leaves.min(note.from), note.to];
            let ends = ends.map(|k| self.second((at + k) as f64));
            ends[0] < to && from < ends[1]
        });
        let begins = notes.map(|note| (breath.at + note.from) as f64);
        begins.map(|at| at / f64::from(self.timed.rate())).collect()
    }

    /// The score and its line where `span` begins.
    fn line(&self, span: Span) -> String {
        let before = self.abc.get(..span.start as usize).unwrap_or_default();
        format!("{}:{}", self.path, before.matches('\n').count() + 1)
    }

    /// Where in the score `span` is, and what stands there.
    fn place(&self, span: Span) -> String {
        let (from, to) = (span.start as usize, span.end as usize);
        let before = self.abc.get(..from).unwrap_or_default();
        let column = before.rsplit('\n').next().unwrap_or_default();
        let column = column.chars().count() + 1;
        let text = self.abc.get(from..to).unwrap_or_default();
        let last = column + text.chars().count().max(1) - 1;
        format!("`{text}`, {}:{column}–{last}", self.line(span))
    }

    fn channel(&self, channel: u16) -> &str {
        let channel = self.compiled.score.channels.get(usize::from(channel));
        channel.map_or("?", |channel| &channel.name)
    }

    fn patch(&self, channel: u16) -> &str {
        let id = self.compiled.score.channels.get(usize::from(channel));
        let id = id.map(|channel| &channel.id);
        let mut voices = self.playback.voice.iter().map(|voice| voice.get_ref());
        let voice = voices.find(|voice| Some(voice.id.get_ref()) == id);
        let patch = voice.and_then(|voice| voice.patch.as_ref());
        patch.map_or("?", |patch| patch.get_ref())
    }

    /// How loud a player's breath is in the mix.
    pub(super) fn loud(&self, again: &Again, [from, to]: [f64; 2]) -> f64 {
        let [begins, _] = self.sounds(again);
        let sample = |at: f64| (at - begins) * f64::from(RATE);
        let Ok(made) = &again.made else {
            return f64::NEG_INFINITY;
        };
        let (sound, _) = part(&made.sound, sample(from), sample(to));
        let middle = self.sample((from + to) / 2.0) as i64;
        let seats = again.sounding.seats(&self.timed, middle);
        let power: f64 = seats.iter().map(|[l, r, _]| l * l + r * r).sum();
        level(sound) + 10.0 * power.log10()
    }

    /// A breath, by all who sing or play it.
    pub(super) fn breath(
        &self,
        networks: &Networks,
        loud: f64,
        all: &[Again],
        ends: [f64; 2],
    ) -> Source {
        let sounding = &all[0].sounding;
        let mut rows = self.asked(networks, &all[0], ends);
        for (k, again) in all.iter().enumerate() {
            let (artist, which) = &again.sounding.artist;
            if all.len() > 1 {
                rows.push(Row {
                    stage: "player",
                    says: format!("{} of {}: {artist} {}", k + 1, all.len(), which + 1),
                    made: None,
                    heard: None,
                });
            }
            rows.extend(self.stages(networks, again, ends));
        }
        let (artist, which) = &sounding.artist;
        let who = match all.len() {
            1 => format!("{artist} {}", which + 1),
            n => format!("{n} of {artist}"),
        };
        let channel = sounding.breath.channel;
        let words = self.begun(&all[0], ends).into_iter();
        let words: Vec<_> = words.filter_map(|at| self.syllable(channel, at)).collect();
        let sung = match (words.first(), words.last()) {
            (Some(from), Some(to)) => format!(", »{}«", joined(&self.words, [*from, *to])),
            _ => String::new(),
        };
        let name = self.channel(channel);
        let loud = match loud.is_finite() {
            true => format!(", {loud:.1} dB in the mix"),
            false => String::new(),
        };
        Source {
            title: format!("{name}{sung}, a breath by {who}{loud}"),
            channel: Some(channel),
            rows,
        }
    }

    /// A breath that begins at the stream's sample `at` and that nobody could begin.
    pub(super) fn unsung(&self, at: i64, breath: &Breath) -> Source {
        let ends = [at, at + breath.length as i64].map(|at| self.second(at as f64));
        let mut row = trouble("no artist could begin it: it is silent");
        row.made = Some(ends);
        Source {
            title: format!("{}, a breath", self.channel(breath.channel)),
            channel: Some(breath.channel),
            rows: vec![row],
        }
    }

    /// The score, the notes and the sounds of a breath: the same for all who sing it.
    fn asked(&self, networks: &Networks, again: &Again, [from, to]: [f64; 2]) -> Vec<Row> {
        let (sounding, rate) = (&again.sounding, f64::from(self.timed.rate()));
        let breath = &sounding.breath;
        let heard = |a: i64, b: i64| [a, b].map(|k| self.second((sounding.at + k) as f64));
        let within = |[a, b]: [f64; 2]| a < to && from < b;
        let row = |stage, says, made| Row {
            stage,
            says,
            made: Some(made),
            heard: None,
        };
        let notes: Vec<_> = (self.timed.written(breath))
            .filter(|note| within(heard(note.leaves.min(note.from), note.to)))
            .collect();
        let mut rows = Vec::new();
        for note in &notes {
            let made = heard(note.from, note.to);
            let seconds = (breath.at + note.from) as f64 / rate;
            let span = self.written(breath.channel, seconds, note.key);
            rows.extend(span.map(|span| row("score", self.place(span), made)));
            if let Some(k) = self.syllable(breath.channel, seconds) {
                let Syllable {
                    text,
                    ipa,
                    line,
                    at,
                    ..
                } = &self.words[k];
                let held = if (at - seconds).abs() < 0.002 {
                    ""
                } else {
                    ", held"
                };
                let says = format!("`{text}` {ipa}{held}, in {}", self.line(*line));
                rows.push(row("word", says, made));
            }
        }
        for note in &notes {
            let says = format!(
                "{} (key {:.2}), {:+.1} dB of the piece's own, vibrato {:.2}",
                key_name(note.key),
                note.key,
                note.gain,
                note.vibrato
            );
            rows.push(row("note", says, heard(note.from, note.to)));
        }
        let sign = |k: u16| {
            let sign = networks.signs.get(usize::from(k));
            sign.map_or("?", |sign| &*sign.ipa)
        };
        let begins = |sound: &Sung| match sound {
            Sung::Vowel { from, .. } | Sung::Consonant { from, .. } => *from,
        };
        let mut sounds: Vec<_> = self.timed.sounds(breath).collect();
        sounds.sort_by_key(begins);
        for (k, sound) in sounds.iter().enumerate() {
            let (says, ends) = match *sound {
                Sung::Vowel {
                    from,
                    leaves,
                    comes,
                    ..
                } => {
                    // It stays until the next leaves it.
                    let mut next = sounds[k + 1..].iter();
                    let next = next.find(|sound| matches!(sound, Sung::Vowel { .. }));
                    let to = next.map_or(breath.length as i64, begins);
                    let says = match leaves == comes {
                        true => format!("vowel {}", sign(comes)),
                        false => format!("vowel {} from {}", sign(comes), sign(leaves)),
                    };
                    (says, heard(from, to))
                }
                Sung::Consonant {
                    from,
                    to,
                    sign: which,
                    pace,
                    last,
                    ..
                } => {
                    let last = if last { ", after the last vowel" } else { "" };
                    let written = self.timed.written(breath).map(|note| [note.from, note.to]);
                    let past = past(written, from).map_or(String::new(), |past| {
                        format!(
                            ", {:.3} s past the end of the note before",
                            past as f64 / rate
                        )
                    });
                    let says = format!("consonant {}, pace {pace:.2}{last}{past}", sign(which));
                    (says, heard(from, to))
                }
            };
            if within(ends) {
                rows.push(row("sound", says, ends));
            }
        }
        rows
    }

    /// What each stage made of a breath, for one of those who sing it.
    fn stages(&self, networks: &Networks, again: &Again, [from, to]: [f64; 2]) -> Vec<Row> {
        let sounding = &again.sounding;
        let mut rows = Vec::new();
        let artist = self.cast.artist(&sounding.artist);
        let (artist, made) = match (artist, &again.made) {
            (_, Err(why)) => return vec![trouble(&format!("it could not be made again: {why}"))],
            (Some(artist), Ok(made)) if made.same == Some(true) => (artist, made),
            (_, Ok(made)) => {
                return vec![trouble(match made.same {
                    None => "not all of this breath was played yet, to hold it against; ask again",
                    _ => "MADE AGAIN IT IS NOT WHAT WAS PLAYED: nothing is shown of it",
                })];
            }
        };
        let reach = Reach::new(artist, self.timed.rate());
        let line = &sounding.line;
        // From the track's seconds to the sound's samples, and back.
        let [begins, over] = self.sounds(again);
        let beat = self.second(sounding.at as f64);
        let second = f64::from(RATE);
        let sample = |at: f64| (at - begins) * second;
        let at = |sample: usize| begins + sample as f64 / second;
        let (sound, [a, b]) = part(&made.sound, sample(from), sample(to) - 1.0);
        let ends = [at(a), at(b + 1)];
        let about = |[before, after]: [usize; 2]| {
            let last = (b + 1 + after).min(made.sound.len());
            Some([at(a.saturating_sub(before)), at(last)])
        };
        let whole = Some([begins, over]);
        let mut row = |stage, says, heard| {
            rows.push(Row {
                stage,
                says,
                made: Some(ends),
                heard,
            });
        };

        let moments = &made.performance.moments;
        let step = |at: f64| (at - beat - f64::from(made.performance.first)) * 100.0;
        let (steps, [m, n]) = part(moments, step(ends[0]), step(ends[1]));
        let says = format!(
            "steps {m}–{n} of {}: key {}, {} dB over the middle, bright {}",
            moments.len(),
            between(steps.iter().map(|m| m.key), 2),
            between(steps.iter().map(|m| m.level), 1),
            between(steps.iter().map(|m| m.bright), 1),
        );
        row("performer", says, whole);

        let frames = [a / HOP, b / HOP].map(|k| k as f64);
        let worded = !made.seen.poses.is_empty();
        if worded {
            let (poses, [m, n]) = part(&made.seen.poses, frames[0], frames[1]);
            let peak = |k: usize| between(poses.iter().map(|pose| pose.peaks[k].hertz), 0);
            let says = format!(
                "frames {m}–{n} of {}: resonances at {}, {}, {} Hz, folds open {}, tilt {} dB, {} dB",
                made.seen.poses.len(),
                peak(0),
                peak(1),
                peak(2),
                between(poses.iter().map(|pose| pose.open), 2),
                between(poses.iter().map(|pose| pose.tilt), 1),
                between(poses.iter().map(|pose| pose.gain), 1),
            );
            row("mouth", says, whole);
        }
        let (wishes, [m, n]) = part(&made.seen.wishes, frames[0], frames[1]);
        let (voice, _) = part(&made.seen.voice, a as f64, b as f64);
        let says = format!(
            "frames {m}–{n} of {}: asked {} Hz, {} dB, bright {}, voiced {}, breath {} dB; made {:.1} dB; \
             turns of the pitch counted from {}",
            made.seen.wishes.len(),
            between(wishes.iter().map(|wish| wish.hertz), 1),
            between(wishes.iter().map(|wish| wish.level), 1),
            between(wishes.iter().map(|wish| wish.bright), 1),
            between(wishes.iter().map(|wish| wish.voiced), 2),
            between(wishes.iter().map(|wish| wish.breath), 1),
            level(voice),
            clock(begins, 3),
        );
        row("voice", says, about(reach.voice));

        let (spoken, _) = part(&made.seen.spoken, a as f64, b as f64);
        if worded {
            // By where it begins, for the line has no names.
            let name = |held: f32| {
                let each = self.timed.sounds(&sounding.breath);
                let away = |from: i64| {
                    (from as f64 / f64::from(self.timed.rate()) - f64::from(held)).abs()
                };
                let near = each.filter_map(|sound| match sound {
                    Sung::Consonant { from, sign, .. } => Some((away(from), sign)),
                    Sung::Vowel { .. } => None,
                });
                let (_, sign) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
                Some(&*networks.signs.get(usize::from(sign))?.ipa)
            };
            let held = line.consonants.iter().filter_map(|(held, sag)| {
                let own = [held.at, held.to].map(|at| beat + f64::from(at));
                // A hiss goes on for a little.
                (own[0] < ends[1] && ends[0] < own[1] + 0.06).then(|| {
                    let name = name(held.at).unwrap_or("?");
                    format!("{name} at {}, the pitch sags {sag:.2}", range(own))
                })
            });
            let held: Vec<_> = held.collect();
            let what = match held.is_empty() {
                true => "none here".into(),
                false => held.join("; "),
            };
            let [before, after] = [voice, spoken].map(level);
            let says = format!("{what}; {before:.1} dB in, {after:.1} dB out with hiss and air");
            row("consonants", says, about(reach.words));
        }

        let back = |k: usize| laid(&line.back, made.first + (a + k) as f32 / RATE as f32);
        let gains = spoken.iter().zip(sound).enumerate();
        let gains = gains.filter(|(_, (spoken, _))| spoken.abs() > 1e-4);
        let gains = gains.map(|(k, (given, sound))| 20.0 * (sound / given).abs().log10() - back(k));
        let says = match gains.fold(0.0f32, f32::min) {
            down if down < -0.05 => format!("turned down by up to {:.1} dB", -down),
            _ => "let all through".into(),
        };
        let says = format!("samples {a}–{b} of {}: {says}", made.sound.len());
        row("limiter", says, about(reach.limiter));
        if !line.back.is_empty() {
            let laid = between((0..sound.len()).map(back), 1);
            row("loudness", format!("{laid} dB laid on for the piece"), None);
        }

        let stream = ends.map(|at| self.sample(at).round() as i64);
        let says = format!(
            "samples {}–{} of the stream, at {} Hz",
            stream[0],
            stream[1],
            self.timed.rate()
        );
        row("resampler", says, about(reach.resampler));
        let middle = (stream[0] + stream[1]) / 2;
        let seats = sounding.seats(&self.timed, middle);
        for (k, [left, right, late]) in seats.into_iter().enumerate() {
            let own = match k {
                0 => "itself".into(),
                k => format!("copy {k}"),
            };
            let [left, right] = [left, right].map(|side| 20.0 * side.log10() + level(sound));
            let late = late / f64::from(self.timed.rate());
            let says = format!(
                "{own}: {left:.1} dB left, {right:.1} dB right, {:.1} ms late",
                1000.0 * late
            );
            row("seat", says, (k > 0).then_some(ends.map(|at| at - late)));
        }
        rows
    }

    /// A note of the synthesiser.
    pub(super) fn struck(&self, note: &Struck) -> Source {
        let ends = |samples: u64| {
            let to = note.at + samples as i64;
            Some([note.at, to].map(|at| self.second(at as f64)))
        };
        let seconds = (note.at - note.origin) as f64 / f64::from(self.timed.rate());
        let span = self.written(note.channel, seconds, note.key);
        let place = span.map_or("?".into(), |span| self.place(span));
        let says = format!(
            "patch {}: {} (key {:.2}), {:+.1} dB, held and then to its end",
            self.patch(note.channel),
            key_name(note.key),
            note.key,
            note.gain
        );
        let row = |stage, says, made| Row {
            stage,
            says,
            made,
            heard: None,
        };
        Source {
            title: format!("{}, a note of the synthesiser", self.channel(note.channel)),
            channel: Some(note.channel),
            rows: vec![
                row("score", place, ends(note.held)),
                row("synth", says, ends(note.life)),
            ],
        }
    }

    /// What all pass, from the hall on.
    pub(super) fn shared(&self, track: &Track, [from, to]: [f64; 2]) -> Source {
        let mut rows = Vec::new();
        let rate = f64::from(track.rate);
        if let Some(hall) = self.timed.hall() {
            let tail = Hall::tail(&hall, rate) as f64 / rate;
            rows.push(Row {
                stage: "hall",
                says: format!("of all that sounded, 60 dB less after {:.1} s", hall.decay),
                made: Some([from, to]),
                heard: Some([(from - tail).max(0.0), to]),
            });
        }
        let frames = [from, to].map(|at| (at * rate).round().max(0.0) as usize);
        rows.push(Row {
            stage: "limiter",
            says: match self.told.turned_down(frames[0], frames[1]) {
                down if down < -0.05 => {
                    format!("the mix's: turned down by up to {:.1} dB", -down)
                }
                _ => "the mix's: let all through".into(),
            },
            made: Some([from, to]),
            heard: Some([
                (from - f64::from(self.release)).max(0.0),
                to + self.late as f64 / rate,
            ]),
        });
        let mix = (frames[0]..frames[1].max(frames[0] + 1)).flat_map(|at| track.frame(at as i64));
        let mix: Vec<f32> = mix.collect();
        let peak = mix.iter().fold(0.0f32, |most, x| most.max(x.abs()));
        rows.push(Row {
            stage: "mix",
            says: format!(
                "frames {}–{} at {} Hz: {:.1} dB, peak {:.1} dB",
                frames[0],
                frames[1],
                track.rate,
                level(&mix),
                20.0 * peak.log10()
            ),
            made: Some([from, to]),
            heard: None,
        });
        Source {
            title: "All together".into(),
            channel: None,
            rows,
        }
    }
}
