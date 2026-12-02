//! Keys (§3.1.14), pitches (§4.1, §4.2), and how far an accidental reaches (§11.3, design
//! §4.3).

use crate::abc::ast::{Accidental, Key, KeyAccidental, KeySignature, Mode, Propagate, Property};

/// The letters in the order `C D E F G A B`, and their semitones above C.
const STEPS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

/// A letter's index in `C D E F G A B`, either case.
pub(crate) fn letter_index(letter: char) -> usize {
    match letter.to_ascii_uppercase() {
        'C' => 0,
        'D' => 1,
        'E' => 2,
        'F' => 3,
        'G' => 4,
        'A' => 5,
        _ => 6,
    }
}

pub(crate) fn alteration(accidental: Accidental) -> i32 {
    match accidental {
        Accidental::DoubleFlat => -2,
        Accidental::Flat => -1,
        Accidental::Natural => 0,
        Accidental::Sharp => 1,
        Accidental::DoubleSharp => 2,
    }
}

/// What a key signature does to each letter, in every octave: semitones, by `letter_index`.
pub(crate) type Signature = [i32; 7];

/// The signature of a key field, or `None` when it writes none (`K:` with only a clef), which
/// keeps the key in force.
pub(crate) fn signature(key: &Key) -> Option<Signature> {
    match &key.signature {
        KeySignature::Empty => None,
        KeySignature::None | KeySignature::HighlandNoSignature => Some([0; 7]),
        // §3.1.14: `K:Hp` sharpens F and C and leaves G natural.
        KeySignature::Highland => {
            let mut s = [0; 7];
            s[letter_index('F')] = 1;
            s[letter_index('C')] = 1;
            Some(s)
        }
        KeySignature::Tonal {
            tonic,
            accidental,
            mode,
            explicit,
            accidentals,
        } => {
            let mut s = if *explicit {
                [0; 7]
            } else {
                // The tonic's place on the circle of fifths, and the mode's offset from major.
                let fifths = match tonic {
                    'F' => -1,
                    'C' => 0,
                    'G' => 1,
                    'D' => 2,
                    'A' => 3,
                    'E' => 4,
                    _ => 5,
                } + match accidental {
                    Some(KeyAccidental::Sharp) => 7,
                    Some(KeyAccidental::Flat) => -7,
                    None => 0,
                } + match mode.unwrap_or(Mode::Major) {
                    Mode::Lydian => 1,
                    Mode::Major | Mode::Ionian => 0,
                    Mode::Mixolydian => -1,
                    Mode::Dorian => -2,
                    Mode::Minor | Mode::Aeolian => -3,
                    Mode::Phrygian => -4,
                    Mode::Locrian => -5,
                };
                from_fifths(fifths)
            };
            // Design §4.3: a modifying accidental applies to its letter in every octave,
            // whatever the case it was written in.
            for note in accidentals {
                s[letter_index(note.letter)] = alteration(note.accidental);
            }
            Some(s)
        }
    }
}

/// The signature of `fifths` sharps (or, negative, flats). Past seven, the letters take a
/// second sharp or flat in the same order.
fn from_fifths(fifths: i32) -> Signature {
    const SHARPS: [char; 7] = ['F', 'C', 'G', 'D', 'A', 'E', 'B'];
    let mut s = [0; 7];
    for k in 0..fifths.unsigned_abs() as usize {
        if fifths > 0 {
            s[letter_index(SHARPS[k % 7])] += 1;
        } else {
            s[letter_index(SHARPS[6 - k % 7])] -= 1;
        }
    }
    s
}

/// What moves a voice's sounding pitch away from its written one (§4.6, design §4.3): they
/// add.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shift {
    pub transpose: i32,
    pub octave: i32,
    /// A clef's `+8` or `-8`.
    pub clef: i32,
}

impl Shift {
    /// Applies the properties of a `K:` or `V:` field. Each is in force until it is written
    /// again; a clef written without `+8`/`-8` sets the clef's octave back to 0.
    pub fn apply(&mut self, properties: &[Property]) {
        for property in properties {
            match property {
                Property::Clef(clef) => self.clef = i32::from(clef.octave),
                Property::Transpose(n) => self.transpose = *n,
                Property::Octave(n) => self.octave = *n,
                _ => {}
            }
        }
    }

    pub fn semitones(self) -> i64 {
        i64::from(self.transpose) + 12 * (i64::from(self.octave) + i64::from(self.clef))
    }
}

/// The accidentals written so far in a bar, for the notes after them (§4.2, §11.3).
#[derive(Clone, Debug, Default)]
pub(crate) struct BarAccidentals {
    /// Letter index, written octave (`None` under `pitch`: every octave), alteration.
    written: Vec<(usize, Option<i32>, i32)>,
}

impl BarAccidentals {
    pub fn clear(&mut self) {
        self.written.clear();
    }

    pub fn get(&self, letter: usize, octave: i32) -> Option<i32> {
        self.written
            .iter()
            .rev()
            .find(|(l, o, _)| *l == letter && o.is_none_or(|o| o == octave))
            .map(|(_, _, a)| *a)
    }

    pub fn set(&mut self, propagate: Propagate, letter: usize, octave: i32, alter: i32) {
        match propagate {
            Propagate::Not => {}
            Propagate::Octave => self.written.push((letter, Some(octave), alter)),
            Propagate::Pitch => self.written.push((letter, None, alter)),
        }
    }
}

/// The written octave of a note: `C` is 4 (middle C's octave), `c` 5, each `'` up one and
/// each `,` down one.
pub(crate) fn written_octave(letter: char, marks: i32) -> i64 {
    let base = if letter.is_ascii_lowercase() { 5 } else { 4 };
    base + i64::from(marks)
}

/// The MIDI number of a letter in an octave with an alteration.
pub(crate) fn midi(letter: usize, octave: i64, alter: i32) -> i64 {
    (octave + 1) * 12 + i64::from(STEPS[letter]) + i64::from(alter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abc::ast::KeyNote;

    fn tonal(tonic: char, accidental: Option<KeyAccidental>, mode: Option<Mode>) -> Key {
        Key {
            signature: KeySignature::Tonal {
                tonic,
                accidental,
                mode,
                explicit: false,
                accidentals: Vec::new(),
            },
            properties: Vec::new(),
        }
    }

    /// The signature as the letters it alters, `C D E F G A B` order: `"F+ C+"`.
    fn spelled(s: Signature) -> String {
        let mut out = Vec::new();
        for (i, a) in s.iter().enumerate() {
            let letter = ['C', 'D', 'E', 'F', 'G', 'A', 'B'][i];
            match a {
                0 => {}
                1 => out.push(format!("{letter}#")),
                -1 => out.push(format!("{letter}b")),
                n => out.push(format!("{letter}{n}")),
            }
        }
        out.join(" ")
    }

    #[test]
    fn the_standards_keys() {
        // §3.1.14's examples.
        let sig = |k: Key| spelled(signature(&k).expect("a signature"));
        assert_eq!(sig(tonal('C', None, None)), "");
        assert_eq!(sig(tonal('G', None, None)), "F#");
        assert_eq!(sig(tonal('E', Some(KeyAccidental::Flat), None)), "Eb Ab Bb");
        assert_eq!(sig(tonal('A', None, Some(Mode::Minor))), "");
        assert_eq!(sig(tonal('E', None, Some(Mode::Dorian))), "C# F#");
        assert_eq!(sig(tonal('G', None, Some(Mode::Mixolydian))), "");
        assert_eq!(sig(tonal('F', None, Some(Mode::Lydian))), "");
        assert_eq!(sig(tonal('E', None, Some(Mode::Phrygian))), "");
        assert_eq!(sig(tonal('B', None, Some(Mode::Locrian))), "");
        assert_eq!(
            sig(tonal('C', Some(KeyAccidental::Sharp), None)),
            "C# D# E# F# G# A# B#"
        );
        assert_eq!(
            sig(tonal('C', Some(KeyAccidental::Flat), None)),
            "Cb Db Eb Fb Gb Ab Bb"
        );
        // Past seven: G sharp major has F double sharp.
        assert_eq!(
            sig(tonal('G', Some(KeyAccidental::Sharp), None)),
            "C# D# E# F2 G# A# B#"
        );
        // Modifying accidentals, and exp.
        let mut d = tonal('D', None, None);
        if let KeySignature::Tonal { accidentals, .. } = &mut d.signature {
            accidentals.push(KeyNote {
                accidental: Accidental::Natural,
                letter: 'c',
            });
        }
        assert_eq!(sig(d.clone()), "F#");
        if let KeySignature::Tonal { explicit, .. } = &mut d.signature {
            *explicit = true;
        }
        assert_eq!(sig(d), "");
        let hp = Key {
            signature: KeySignature::Highland,
            properties: Vec::new(),
        };
        assert_eq!(sig(hp), "C# F#");
        assert_eq!(signature(&Key::default()), None);
    }

    #[test]
    fn midi_numbers() {
        assert_eq!(midi(letter_index('C'), written_octave('C', 0), 0), 60);
        assert_eq!(midi(letter_index('c'), written_octave('c', 0), 0), 72);
        assert_eq!(midi(letter_index('A'), written_octave('A', -1), 0), 57);
        assert_eq!(midi(letter_index('B'), written_octave('B', 0), 1), 72);
        assert_eq!(midi(letter_index('C'), written_octave('C', 0), -1), 59);
    }
}
