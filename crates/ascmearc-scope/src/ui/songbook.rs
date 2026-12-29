//! The voice in focus as a song book has it: its notes on a staff over the wave, and under it its words, and each of its
//! sounds as long as it is laid. All on the wave's time, so nothing needs a stem or a beam: a line after a note's head
//! is as long as the note is held.

use super::timeline::Scale;
use super::{App, look};
use crate::trace::Made;
use crate::voices::{Note, Voice, loudest};
use eframe::egui::{Align2, Color32, FontId, Painter, Rect, Stroke, pos2, vec2};

/// How high the staff is with the room about it, and a line of words.
pub const STAFF: f32 = 92.0;
pub const LINE: f32 = 20.0;
/// Points that a second has at least where the staff and the sounds are drawn, and where the words are.
const CLOSE: f32 = 45.0;
const LEGIBLE: f32 = 18.0;

/// Where the signs of a key stand over the treble staff's lowest line: the sharps F to B, and the flats B to F, by their
/// letters from C on.
const SHARPS: [(usize, i32); 7] = [(3, 8), (0, 5), (4, 9), (1, 6), (5, 3), (2, 7), (6, 4)];
const FLATS: [(usize, i32); 7] = [(6, 4), (2, 7), (5, 3), (1, 6), (4, 2), (0, 5), (3, 1)];

/// What there is room for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Room {
    pub staff: bool,
    pub words: bool,
}

impl Room {
    /// For whole words alone.
    pub const WORDS: Room = Room {
        staff: false,
        words: true,
    };

    /// How high it is under the wave.
    pub fn under(self) -> f32 {
        LINE * f32::from(u8::from(self.words) + u8::from(self.words && self.staff))
    }
}

fn sign(semitones: i32) -> &'static str {
    match semitones {
        ..=-2 => "♭♭",
        -1 => "♭",
        0 => "♮",
        1 => "♯",
        2.. => "♯♯",
    }
}

impl App {
    /// What there is room for of `voice`, over so many points.
    pub(super) fn legible(&self, voice: &Voice, wide: f32) -> Room {
        let second = wide / (self.view[1] - self.view[0]) as f32;
        Room {
            staff: second >= CLOSE,
            words: voice.sings && second >= LEGIBLE,
        }
    }

    /// The notes of a voice on their staff, and its name before them.
    pub(super) fn staff(&self, painter: &Painter, voice: &Voice, scale: Scale, now: f64) {
        let rect = scale.rect;
        let gutter = self.gutter();
        painter.rect_filled(rect.with_min_x(rect.left() - gutter), 0.0, look::LANE);
        let left = pos2(rect.left() - gutter + 10.0, rect.top() + 6.0);
        let name = FontId::proportional(13.0);
        let name = painter.layout(voice.name.clone(), name, look::WAVE, gutter - 100.0);
        painter.galley(left, name, look::WAVE);

        // As high as its notes allow.
        let (lowest, clef) = voice.clef;
        let steps = voice.notes.iter().map(|note| note.head.step - lowest);
        let [under, over] = steps.fold([0, 8], |[a, b], step| [a.min(step), b.max(step)]);
        let half = ((rect.height() - 14.0) / (over - under) as f32).clamp(1.6, 4.6);
        let spare = rect.height() - half * (over - under) as f32;
        let y = |step: i32| rect.bottom() - spare / 2.0 - half * (step - lowest - under) as f32;
        let begins = rect.left() - 78.0;
        for line in 0..5 {
            let across = begins..=rect.right();
            painter.hline(across, y(lowest + 2 * line), Stroke::new(1.0, look::LINE));
        }
        // The clef, on the line that it names.
        let line = match clef {
            "𝄢" => 6,
            "𝄡" => 28 - lowest,
            _ => 2,
        };
        let write = |painter: &Painter, at, text: &str, size, colour| {
            let font = FontId::proportional(size);
            painter.text(at, Align2::CENTER_CENTER, text, font, colour);
        };
        let at = pos2(begins + 7.0, y(lowest + line));
        write(
            painter,
            at,
            clef.trim_end_matches('8'),
            8.0 * half,
            look::TEXT,
        );
        if clef.ends_with('8') {
            write(painter, at + vec2(9.0, 5.0 * half), "8", 9.0, look::TEXT);
        }
        // From the treble staff to this one: the same letters, as near as can be.
        let moved = (30 - lowest + 3).rem_euclid(7) - 3;
        let key = |note: &Note| {
            let signs = SHARPS.iter().filter(|(k, _)| note.signature[*k] > 0);
            let signs = signs.chain(FLATS.iter().filter(|(k, _)| note.signature[*k] < 0));
            let signs = signs.map(|(k, step)| (sign(note.signature[*k]), lowest + step + moved));
            signs.collect::<Vec<_>>()
        };

        let [from, to] = [scale.from, scale.to];
        let first = voice.notes.partition_point(|note| note.ends[1] <= from);
        let first = voice.notes.get(first).or(voice.notes.last());
        for (k, (text, step)) in first.map(key).into_iter().flatten().enumerate() {
            let at = pos2(begins + 20.0 + 7.0 * k as f32, y(step));
            write(painter, at, text, 13.0, look::TEXT);
        }
        let inside = painter.with_clip_rect(rect);
        let mut before = first.map(|note| note.signature);
        for note in voice.within([from, to]) {
            let heard = note.ends[0] <= now && now < note.ends[1];
            let colour = if heard { look::CURSOR } else { look::WAVE };
            let [x, end] = note.ends.map(|at| scale.x(at));
            let (high, step) = (y(note.head.step), note.head.step - lowest);
            // Lines of its own over and under the staff.
            let own = (step..0).chain(9..=step).filter(|line| line % 2 == 0);
            for line in own {
                let across = x - 2.0..=x + 2.0 * half + 5.0;
                inside.hline(across, y(lowest + line), Stroke::new(1.0, look::DIM));
            }
            let bar = Rect::from_x_y_ranges(
                x + half..=(end - 1.0).max(x + half),
                high - 1.5..=high + 1.5,
            );
            inside.rect_filled(bar, 0.0, colour.gamma_multiply(0.6));
            inside.circle_filled(pos2(x + half + 0.5, high), half + 0.5, colour);
            // The signs stand on a held note before them.
            let write = |painter: &Painter, at, text: &str, size, colour| {
                painter.rect_filled(Rect::from_center_size(at, vec2(9.0, 7.0)), 0.0, look::LANE);
                write(painter, at, text, size, colour);
            };
            let mut free = x - 6.0;
            if let Some(own) = note.head.sign {
                write(&inside, pos2(free, high), sign(own), 13.0, colour);
                free -= 8.0;
            }
            // A new key, before the first note under it.
            if before.replace(note.signature) != Some(note.signature) {
                let signs = key(note);
                for (text, step) in signs.iter().rev() {
                    write(&inside, pos2(free, y(*step)), text, 13.0, look::ASK);
                    free -= 7.0;
                }
                if signs.is_empty() {
                    write(&inside, pos2(free, y(lowest + 10)), "♮", 13.0, look::ASK);
                }
            }
        }
        self.at_bars(&inside, scale, look::LINE);
    }

    fn at_bars(&self, painter: &Painter, scale: Scale, colour: Color32) {
        let bars = self.session.as_ref().map(|open| &open.entries[0].bars);
        let bars = bars.into_iter().flatten().map(|bar| bar.at);
        for at in bars.filter(|at| (scale.from..scale.to).contains(at)) {
            painter.vline(scale.x(at), scale.rect.y_range(), Stroke::new(1.0, colour));
        }
    }

    /// The words of a file that is cut out of a piece from its second `from` on: those of who sings loudest there. They are
    /// dim, for they are where the score has them, and not where they are heard to be.
    pub(super) fn of_cut(
        &self,
        painter: &Painter,
        (made, from): (&Made, f64),
        mut scale: Scale,
        now: f64,
    ) {
        painter.rect_filled(scale.rect, 0.0, look::LANE);
        let left = scale.rect.left_center() - vec2(6.0, 0.0);
        let (font, whose) = (FontId::proportional(10.0), "words, by the score");
        painter.text(left, Align2::RIGHT_CENTER, whose, font, look::DIM);
        (scale.from, scale.to) = (scale.from + from, scale.to + from);
        let singers = made.voices.iter().filter(|voice| voice.sings);
        let Some(voice) = loudest(singers, [scale.from, scale.to]) else {
            return;
        };
        let mut dim = painter.clone();
        dim.set_opacity(0.6);
        self.lyrics(&dim, made, voice, scale, now + from, Room::WORDS);
    }

    /// The words of a singer as they are printed, each under its note, and with `room` for it each sound where it is laid.
    pub(super) fn lyrics(
        &self,
        painter: &Painter,
        made: &Made,
        voice: &Voice,
        scale: Scale,
        now: f64,
        room: Room,
    ) {
        let rect = scale.rect;
        painter.rect_filled(rect, 0.0, look::LANE);
        let painter = &painter.with_clip_rect(rect);
        self.at_bars(painter, scale, look::LINE.gamma_multiply(0.6));
        let middle = rect.top() + LINE / 2.0;
        let notes = &voice.notes;
        let text = |note: &Note| {
            let sung = &made.words[note.word?];
            let printed = !sung.text.is_empty();
            Some(if printed { &*sung.text } else { &*sung.ipa })
        };
        let font = FontId::proportional(if room.staff { 13.0 } else { 11.0 });
        let write = |x, align, text: &str, colour| {
            painter.text(pos2(x, middle), align, text, font.clone(), colour)
        };
        // Where there is room again, and whether what stands there goes on.
        let (mut free, mut leads, mut dotted) = (rect.left() + 2.0, false, false);
        for (k, note) in notes.iter().enumerate() {
            let Some(own) = text(note) else { continue };
            let inside = std::mem::replace(&mut leads, own.ends_with('-'));
            let mut last = k;
            let mut shown = own.trim_end_matches('-').to_string();
            if !room.staff {
                // Far off a word is one, from its first syllable.
                if inside {
                    continue;
                }
                let mut goes_on = leads;
                while goes_on && last + 1 < notes.len() {
                    last += 1;
                    if let Some(more) = text(&notes[last]) {
                        shown += more.trim_end_matches('-');
                        goes_on = more.ends_with('-');
                    }
                }
            }
            // It is held over the notes after it that have none and follow at once.
            let held = notes[last..].windows(2).take_while(|pair| {
                pair[1].word.is_none() && pair[1].ends[0] < pair[0].ends[1] + 0.02
            });
            let end = last + held.count();
            let ends = [note.ends[0], notes[end].ends[1]];
            if ends[1] < scale.from || scale.to < ends[0] {
                continue;
            }
            let next = notes.get(end + 1).map(|note| scale.x(note.ends[0]));
            let [x, stops] = ends.map(|at| scale.x(at));
            // A little late rather than not at all; what has no room leaves dots.
            if free - x > 12.0 && ends[0] > scale.from {
                if !std::mem::replace(&mut dotted, true) {
                    let dots = write(free - 3.0, Align2::LEFT_CENTER, "…", look::DIM);
                    free = dots.right() + 3.0;
                }
                continue;
            }
            dotted = false;
            let heard = ends[0] <= now && now < ends[1];
            let colour = if heard { look::CURSOR } else { look::TEXT };
            let right = write(x.max(free), Align2::LEFT_CENTER, &shown, colour).right();
            free = right + 4.0;
            if leads && room.staff {
                let at = f32::midpoint(right, next.unwrap_or(stops)).max(right + 4.0);
                write(at, Align2::CENTER_CENTER, "-", look::DIM);
                free = free.max(at + 5.0);
            } else if end > last && stops > right + 6.0 {
                let line = Stroke::new(1.0, look::DIM);
                painter.hline(right + 3.0..=stops, middle + 5.0, line);
            }
        }
        if !room.staff {
            return;
        }

        let row = rect
            .with_min_y(rect.bottom() - LINE)
            .shrink2(vec2(0.0, 1.5));
        let shown = |ends: [f64; 2]| ends[0] < scale.to && scale.from < ends[1];
        let consonants = voice.sounds.iter().filter(|sound| !sound.vowel);
        for sound in voice
            .sounds
            .iter()
            .filter(|sound| sound.vowel)
            .chain(consonants.clone())
        {
            if !shown(sound.ends) {
                continue;
            }
            let mut ends = sound.ends;
            let ground = if sound.vowel { look::QUIET } else { look::WAVE };
            let rect = |ends: [f64; 2]| {
                Rect::from_x_y_ranges(scale.x(ends[0])..=scale.x(ends[1]), row.y_range())
            };
            let box_of = rect(ends);
            painter.rect_filled(
                box_of.with_max_x(box_of.right() - 1.0),
                1.0,
                ground.gamma_multiply(0.45),
            );
            if sound.vowel {
                // Its name stands where no consonant is over it.
                let over = consonants.clone().map(|one| one.ends);
                let over = over.filter(|one| one[0] < ends[1] && ends[0] < one[1]);
                let (mut at, mut widest) = (ends[0], [ends[0]; 2]);
                for [a, b] in over.chain([[ends[1]; 2]]) {
                    if a - at > widest[1] - widest[0] {
                        widest = [at, a];
                    }
                    at = at.max(b);
                }
                ends = widest;
            }
            let heard = sound.ends[0] <= now && now < sound.ends[1];
            let covered = |one: &crate::voices::Sound| one.ends[0] <= now && now < one.ends[1];
            let heard = heard && (!sound.vowel || !consonants.clone().any(covered));
            let colour = if heard { look::CURSOR } else { look::TEXT };
            let name =
                painter.layout_no_wrap(sound.name.clone(), FontId::proportional(12.0), colour);
            let place = rect(ends);
            if name.size().x + 1.0 <= place.width() {
                painter.galley(place.center() - name.size() / 2.0, name, colour);
            } else if heard {
                painter.rect_filled(place, 1.0, look::CURSOR);
            }
        }
        // Where the written notes end, down to the sounds.
        for note in voice.within([scale.from, scale.to]) {
            let line = Stroke::new(1.0, look::ASK.gamma_multiply(0.7));
            painter.vline(
                scale.x(note.ends[1]),
                rect.top() + LINE..=rect.bottom(),
                line,
            );
        }
    }
}
