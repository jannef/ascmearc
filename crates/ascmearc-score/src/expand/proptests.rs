//! The expander's properties (design §15.3), over tunes generated so that they are valid by
//! construction (bars that add up, ties to their own pitch, repeats that close), and over the
//! parser's generated noise.

use proptest::prelude::*;

use super::{Limits, Timeline, parse_and_expand};
use crate::abc::{parse, print};
use crate::dump;
use crate::time::Time;

/// One thing in a bar, as written: its sixteenths, and its text for a given scale of
/// lengths.
#[derive(Clone, Debug)]
pub(crate) enum Token {
    /// A note (or a rest when `pitch` is `None`): accidental, letter, length in sixteenths.
    Note {
        accidental: &'static str,
        letter: char,
        length: u32,
    },
    Rest(u32),
    /// A chord of two or three notes, the first `length` long (the advance), the others
    /// their own lengths.
    Chord(Vec<(char, u32)>),
    /// `c2-c2`: a note tied to itself.
    Tied(char, u32),
    /// `(3abc`: three notes of `length` each in the time of two.
    Triplet(char, u32),
}

impl Token {
    fn sixteenths(&self) -> u32 {
        match self {
            Token::Note { length, .. } | Token::Rest(length) => *length,
            Token::Chord(notes) => notes[0].1,
            Token::Tied(_, length) => 2 * length,
            Token::Triplet(_, length) => 2 * length,
        }
    }

    /// The text, with lengths written in units of `16 / unit` (L:1/16 is `unit` 16, L:1/8
    /// is 8: a length of 3 sixteenths is then `3/2`).
    fn text(&self, unit: u32) -> String {
        let len = |l: u32| {
            if unit == 16 {
                l.to_string()
            } else {
                format!("{l}/{}", 16 / unit)
            }
        };
        match self {
            Token::Note {
                accidental,
                letter,
                length,
            } => format!("{accidental}{letter}{}", len(*length)),
            Token::Rest(length) => format!("z{}", len(*length)),
            Token::Chord(notes) => {
                let inner: Vec<String> = notes
                    .iter()
                    .map(|(n, l)| format!("{n}{}", len(*l)))
                    .collect();
                format!("[{}]", inner.join(""))
            }
            Token::Tied(letter, length) => {
                format!("{letter}{}-{letter}{}", len(*length), len(*length))
            }
            Token::Triplet(letter, length) => {
                format!("(3{letter}{0}{letter}{0}{letter}{0}", len(*length))
            }
        }
    }
}

const LETTERS: &[char] = &[
    'C', 'D', 'E', 'F', 'G', 'A', 'B', 'c', 'd', 'e', 'f', 'g', 'a', 'b',
];

fn token(room: u32) -> impl Strategy<Value = Token> {
    let length = proptest::sample::select(vec![1_u32, 2, 3, 4, 6, 8]);
    let letter = proptest::sample::select(LETTERS.to_vec());
    let accidental = proptest::sample::select(vec!["", "", "^", "_", "="]);
    prop_oneof![
        4 => (accidental, letter.clone(), length.clone())
            .prop_map(|(accidental, letter, length)| Token::Note { accidental, letter, length }),
        1 => length.clone().prop_map(Token::Rest),
        // The other notes no longer than the first, so none outlasts the piece.
        1 => proptest::collection::vec((letter.clone(), length.clone()), 2..4).prop_map(|mut notes| {
            let first = notes[0].1;
            for n in &mut notes {
                n.1 = n.1.min(first);
            }
            Token::Chord(notes)
        }),
        1 => (letter.clone(), proptest::sample::select(vec![1_u32, 2, 4])).prop_map(|(l, n)| Token::Tied(l, n)),
        1 => (letter, proptest::sample::select(vec![1_u32, 2, 4])).prop_map(|(l, n)| Token::Triplet(l, n)),
    ]
    .prop_filter("fits", move |t| t.sixteenths() <= room)
}

/// A bar of `size` sixteenths: tokens drawn while they fit, then single sixteenths to fill.
fn bar(size: u32) -> impl Strategy<Value = Vec<Token>> {
    proptest::collection::vec(token(size), 0..8).prop_map(move |tokens| {
        let mut out = Vec::new();
        let mut room = size;
        for t in tokens {
            if t.sixteenths() <= room {
                room -= t.sixteenths();
                out.push(t);
            }
        }
        for _ in 0..room {
            out.push(Token::Note {
                accidental: "",
                letter: 'G',
                length: 1,
            });
        }
        out
    })
}

#[derive(Clone, Debug)]
pub(crate) struct Tune {
    meter: (u32, u32),
    key: &'static str,
    /// Each voice's bars.
    pub(crate) voices: Vec<Vec<Vec<Token>>>,
    /// A repeated section: the bars from..to (exclusive), the same in every voice.
    repeat: Option<(usize, usize)>,
}

impl Tune {
    pub(crate) fn text(&self, unit: u32, transpose: i32) -> String {
        let mut s = format!(
            "%abc-2.1\nX:1\nT:generated\nM:{}/{}\nL:1/{unit}\nK:{}",
            self.meter.0, self.meter.1, self.key
        );
        if transpose != 0 {
            s.push_str(&format!(" transpose={transpose}"));
        }
        s.push('\n');
        for (v, bars) in self.voices.iter().enumerate() {
            s.push_str(&format!("[V:{}] ", v + 1));
            for (b, tokens) in bars.iter().enumerate() {
                if self.repeat.is_some_and(|(from, _)| from == b) {
                    s.push_str("|: ");
                }
                let words: Vec<String> = tokens.iter().map(|t| t.text(unit)).collect();
                s.push_str(&words.join(" "));
                if self.repeat.is_some_and(|(_, to)| to == b + 1) {
                    s.push_str(" :| ");
                } else {
                    s.push_str(" | ");
                }
            }
            s.push('\n');
        }
        s
    }
}

pub(crate) fn tune() -> impl Strategy<Value = Tune> {
    let meters = proptest::sample::select(vec![(2_u32, 4_u32), (3, 4), (4, 4), (6, 8), (3, 8)]);
    let keys = proptest::sample::select(vec!["C", "G", "Eb", "F#m", "Bb", "Ddor"]);
    (meters, keys, 1_usize..4, 1_usize..6).prop_flat_map(|(meter, key, voices, bars)| {
        let size = 16 * meter.0 / meter.1;
        (
            proptest::collection::vec(proptest::collection::vec(bar(size), bars), voices),
            proptest::option::of((0..bars, 1..=bars)),
        )
            .prop_map(move |(voices, repeat)| Tune {
                meter,
                key,
                voices,
                repeat: repeat.filter(|(a, b)| a < b),
            })
    })
}

fn expand(text: &str) -> Result<Timeline, TestCaseError> {
    parse_and_expand(text, None, &Limits::DEFAULT)
        .map_err(|e| TestCaseError::fail(format!("{}\n{text}", e.first())))
}

/// The Timeline's own invariants: items sorted and inside the piece, every length above zero,
/// and every bar of layer 0 adding up to its meter. (The generator writes no chord note longer
/// than its chord, so no note rings past the piece either.)
fn check_invariants(t: &Timeline) -> Result<(), TestCaseError> {
    for v in &t.voices {
        for pair in v.items.windows(2) {
            let [a, b] = [&pair[0], &pair[1]].map(|i| (i.layer, i.at));
            prop_assert!(a <= b, "sorted");
        }
        for item in &v.items {
            prop_assert!(item.at >= Time::ZERO && item.length.is_positive());
            prop_assert!(
                item.at
                    .checked_add(item.length)
                    .is_some_and(|e| e <= t.length)
            );
            for n in &item.notes {
                prop_assert!(n.length.is_positive());
                prop_assert!(item.at.checked_add(n.length).is_some_and(|e| e <= t.length));
            }
        }
        // In every bar, the voice's advances sum to the bar's meter (design §15.3).
        for (k, bar) in t.bars.iter().enumerate() {
            let end = t.bars.get(k + 1).map_or(t.length, |b| b.start);
            let mut sum = Time::ZERO;
            for item in v
                .items
                .iter()
                .filter(|i| i.layer == 0 && i.at >= bar.start && i.at < end)
            {
                sum = sum.checked_add(item.length).expect("a sum");
            }
            prop_assert_eq!(Some(sum), bar.meter, "bar {} of voice {}", k, v.id);
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// A valid tune expands, and its Timeline keeps its invariants.
    #[test]
    fn generated_tunes_expand_and_add_up(tune in tune()) {
        let t = expand(&tune.text(16, 0))?;
        check_invariants(&t)?;
    }

    /// Transposing every note by `n` moves every pitch by `n` and changes nothing else (design
    /// §15.3: key and accidental logic has no hidden state).
    #[test]
    fn transposition_moves_only_pitches(tune in tune(), n in -12_i32..=12) {
        let base = expand(&tune.text(16, 0))?;
        let moved = expand(&tune.text(16, n))?;
        let mut shifted = base.clone();
        for v in &mut shifted.voices {
            for item in &mut v.items {
                for note in &mut item.notes {
                    note.pitch.0 += n;
                    note.lower.0 += n;
                    note.upper.0 += n;
                }
                for g in &mut item.graces {
                    for gn in &mut g.notes {
                        for p in &mut gn.pitches {
                            p.0 += n;
                        }
                    }
                }
            }
        }
        // Spans move with the text (the K: line is longer); everything else must agree.
        prop_assert_eq!(dump::timeline(&shifted), dump::timeline(&moved));
    }

    /// Doubling `L:` and halving every written length changes nothing.
    #[test]
    fn doubling_the_unit_and_halving_the_lengths_changes_nothing(tune in tune()) {
        let sixteenths = expand(&tune.text(16, 0))?;
        let eighths = expand(&tune.text(8, 0))?;
        prop_assert_eq!(dump::timeline(&sixteenths), dump::timeline(&eighths));
    }

    /// parse_and_expand(print(ast)) = parse_and_expand(ast): the printer and the expander agree.
    #[test]
    fn the_printed_tree_expands_the_same(tune in tune()) {
        let text = tune.text(16, 0);
        let parsed = parse(&text).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let printed = print(&parsed.file);
        let a = expand(&text)?;
        let b = expand(&printed)?;
        prop_assert_eq!(dump::timeline(&a), dump::timeline(&b));
    }

    /// Whatever the parser accepts, the expander returns: a Timeline or one error placed in
    /// the text, never a panic.
    #[test]
    fn the_parsers_generated_files_expand_or_fail_in_place(text in crate::abc::generate::file()) {
        if let Ok(parsed) = parse(&text) {
            for number in super::tunes(&parsed.file) {
                match super::expand(&text, &parsed.file, Some(number), &Limits::DEFAULT) {
                    Ok(t) => check_sorted(&t)?,
                    Err(e) => {
                        let d = e.first();
                        prop_assert!(d.span.end as usize <= text.len());
                        prop_assert!(d.line >= 1 && d.column >= 1);
                    }
                }
            }
        }
    }
}

fn check_sorted(t: &Timeline) -> Result<(), TestCaseError> {
    for v in &t.voices {
        for item in &v.items {
            prop_assert!(item.length.is_positive());
        }
    }
    Ok(())
}

/// The printer round trip over the corpus too.
#[test]
fn the_corpus_expands_the_same_after_the_printer() {
    for case in crate::abc::corpus_tests::parsing_cases() {
        let text = crate::abc::corpus_tests::read(&case);
        let Ok(parsed) = parse(&text) else { continue };
        let printed = print(&parsed.file);
        // Errors and warnings carry places, which the printer moves; what plays must be the
        // same, with as many warnings.
        let played = |mut t: Timeline| {
            let warnings = t.warnings.len();
            t.warnings.clear();
            (dump::timeline(&t), warnings)
        };
        let a = parse_and_expand(&text, None, &Limits::DEFAULT).map(played);
        let b = parse_and_expand(&printed, None, &Limits::DEFAULT).map(played);
        assert_eq!(a.is_ok(), b.is_ok(), "{}", case.display());
        if let (Ok(a), Ok(b)) = (a, b) {
            assert_eq!(a, b, "{}", case.display());
        }
    }
}
