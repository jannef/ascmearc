//! The game's own scores (`assets/music/*.abc`), read by the score crate's parser: each parses
//! with no error and no warning (design §4.1: a built-in piece is written in 2.1's recommended
//! forms), is read strictly, and states what a built-in piece must. The score crate's own tests
//! read fixtures of their own; the shipped pieces are held here.

use std::collections::{BTreeMap, BTreeSet};

use ascmearc_score::abc::ast::{
    BodyLine, DirectiveArgs, Element, FieldValue, HeaderLine, Reading, Section, Tune,
};
use ascmearc_score::abc::parse;

/// Every piece of the game is read strictly, with no warning (§2.1: the loose reading is for
/// other people's files, `docs/dev/music.md`), is one tune whose declared voices all have music,
/// as many bars each, gives its provenance once in each of `C:`, `S:`, and `Z:` (§3.3; one of our
/// own has no source, `S:`), and says how far an accidental reaches (§4.3).
#[test]
fn every_piece_is_written_as_a_built_in_piece_must_be() {
    let music = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/music");
    let mut pieces = 0;
    for entry in std::fs::read_dir(&music).expect("assets/music") {
        let path = entry.expect("an entry").path();
        if path.extension().is_none_or(|e| e != "abc") {
            continue;
        }
        pieces += 1;
        let at = path.display();
        let text = std::fs::read_to_string(&path).expect("a piece");
        let parsed = parse(&text).unwrap_or_else(|e| panic!("{at}:\n{e}"));
        assert!(parsed.warnings.is_empty(), "{at}: {:?}", parsed.warnings);
        assert_eq!(parsed.file.reading, Reading::Strict, "{at}");
        let tunes = parsed.file.sections.iter().filter_map(|s| match s {
            Section::Tune(tune) => Some(tune),
            _ => None,
        });
        let [tune] = tunes.collect::<Vec<_>>()[..] else {
            panic!("{at}: one tune");
        };
        assert_eq!(tune.reading, Reading::Strict, "{at}");
        let bars = bars_per_voice(tune);
        let played: BTreeSet<_> = bars.keys().cloned().collect();
        assert_eq!(played, declared_voices(tune), "{at}: each voice has music");
        let counts: BTreeSet<_> = bars.values().collect();
        assert_eq!(counts.len(), 1, "{at}: as many bars each: {bars:?}");
        let [composer] = &header_texts(tune, 'C')[..] else {
            panic!("{at}: one C:");
        };
        let sources = usize::from(!composer.starts_with("Ascmearc"));
        assert_eq!(header_texts(tune, 'S').len(), sources, "{at}: S:");
        assert_eq!(header_texts(tune, 'Z').len(), 1, "{at}: Z:");
        assert!(states_propagate_accidentals(tune), "{at}");
    }
    assert!(pieces > 0, "the pieces were found");
}

/// The voices declared by `V:` field lines.
fn declared_voices(tune: &Tune) -> BTreeSet<String> {
    tune.body
        .iter()
        .filter_map(|line| match line {
            BodyLine::Field(field) => match &field.value {
                FieldValue::Voice(voice) => Some(voice.id.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The text of each header field with this letter.
fn header_texts(tune: &Tune, letter: char) -> Vec<String> {
    tune.header
        .iter()
        .filter_map(|line| match line {
            HeaderLine::Field(field) if field.letter == letter => match &field.value {
                FieldValue::Text(text) => Some(text.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The bars in each voice of the body (each bar of a built-in piece ends in a bar line).
fn bars_per_voice(tune: &Tune) -> BTreeMap<String, usize> {
    let mut bars = BTreeMap::new();
    let mut voice: Option<String> = None;
    for line in &tune.body {
        match line {
            BodyLine::Field(field) => {
                if let FieldValue::Voice(v) = &field.value {
                    voice = Some(v.id.clone());
                }
            }
            BodyLine::Music(music) => {
                for element in &music.elements {
                    match element {
                        Element::InlineField(field) => {
                            if let FieldValue::Voice(v) = &field.value {
                                voice = Some(v.id.clone());
                            }
                        }
                        Element::Bar(_) => {
                            let id = voice.clone().expect("music is in a voice");
                            *bars.entry(id).or_insert(0) += 1;
                        }
                        // `Z4` stands for four bars, and the last one's line is written.
                        Element::BarRest(rest) => {
                            let id = voice.clone().expect("music is in a voice");
                            *bars.entry(id).or_insert(0) += rest.bars.unwrap_or(1) as usize - 1;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    bars
}

/// Whether the tune says how far an accidental reaches, by `%%propagate-accidentals` or the same
/// `I:` field.
fn states_propagate_accidentals(tune: &Tune) -> bool {
    let propagates = |args: &DirectiveArgs| matches!(args, DirectiveArgs::PropagateAccidentals(_));
    tune.header.iter().any(|line| match line {
        HeaderLine::Directive(directive) => propagates(&directive.value.args),
        HeaderLine::Field(field) => match &field.value {
            FieldValue::Instruction(value) => propagates(&value.args),
            _ => false,
        },
        _ => false,
    })
}
