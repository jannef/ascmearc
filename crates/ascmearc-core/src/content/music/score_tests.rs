//! The game's own scores (`assets/music/*.abc`), read by the score crate's parser: each parses
//! with no error and no warning (design §4.1: a built-in piece is written in 2.1's recommended
//! forms), is read strictly, and has the voices and bars its transcription states. The score
//! crate's own tests read fixtures of their own (#2444); the shipped pieces are held here.

use std::collections::BTreeMap;

use ascmearc_score::abc::ast::{
    BodyLine, DirectiveArgs, Element, FieldValue, HeaderLine, Reading, Section, Tune,
};
use ascmearc_score::abc::parse;

const VORSPIEL: &str = include_str!("../../../../../assets/music/rheingold_vorspiel.abc");
const DEATH: &str = include_str!("../../../../../assets/music/wagner_death.abc");
const TAVERN: &str = include_str!("../../../../../assets/music/tavern_set.abc");

fn the_tune(text: &str) -> Tune {
    let parsed = match parse(text) {
        Ok(parsed) => parsed,
        Err(errors) => panic!("the score does not parse:\n{errors}"),
    };
    let warnings: Vec<String> = parsed.warnings.iter().map(ToString::to_string).collect();
    assert!(
        warnings.is_empty(),
        "the score warns:\n{}",
        warnings.join("\n")
    );
    let mut tunes = parsed.file.sections.into_iter().filter_map(|s| match s {
        Section::Tune(tune) => Some(tune),
        _ => None,
    });
    let tune = tunes.next().expect("the file holds a tune");
    assert!(tunes.next().is_none(), "the file holds one tune");
    tune
}

/// Every piece of the game is read strictly (§2.1): the loose reading is for other people's
/// files (`docs/dev/music.md` "The loose reading").
#[test]
fn every_piece_is_read_strictly() {
    let music = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/music");
    let mut pieces = 0;
    for entry in std::fs::read_dir(&music).expect("assets/music") {
        let path = entry.expect("an entry").path();
        if path.extension().is_none_or(|e| e != "abc") {
            continue;
        }
        pieces += 1;
        let text = std::fs::read_to_string(&path).expect("a piece");
        let parsed = parse(&text).unwrap_or_else(|e| panic!("{}:\n{e}", path.display()));
        assert_eq!(parsed.file.reading, Reading::Strict, "{}", path.display());
        for section in &parsed.file.sections {
            if let Section::Tune(tune) = section {
                assert_eq!(tune.reading, Reading::Strict, "{}", path.display());
            }
        }
    }
    assert!(pieces >= 3, "the pieces were found: {pieces}");
}

/// The voices declared by `V:` field lines (here all between `K:` and the first music).
fn declared_voices(tune: &Tune) -> Vec<String> {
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

/// The bar lines written in each voice of the body (each bar of this score ends in one).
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
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    bars
}

#[test]
fn the_vorspiel_parses_with_37_voices_of_136_bars() {
    let tune = the_tune(VORSPIEL);
    let voices = declared_voices(&tune);
    assert_eq!(voices.len(), 37, "voices: {voices:?}");
    let bars = bars_per_voice(&tune);
    assert_eq!(
        bars.keys().cloned().collect::<Vec<_>>(),
        {
            let mut sorted = voices.clone();
            sorted.sort();
            sorted
        },
        "every declared voice has music, and no other voice does"
    );
    for (voice, count) in &bars {
        assert_eq!(*count, 136, "voice {voice} has {count} bars");
    }
}

/// Design §3.3: the provenance is in the score's own `C:`, `S:`, and `Z:` fields.
#[test]
fn the_vorspiel_states_its_provenance() {
    let tune = the_tune(VORSPIEL);
    for letter in ['C', 'S', 'Z'] {
        let texts = header_texts(&tune, letter);
        assert_eq!(texts.len(), 1, "one {letter}: field, got {texts:?}");
    }
    assert!(header_texts(&tune, 'C')[0].contains("1883"));
}

/// Design §4.3: a built-in piece states how far an accidental reaches.
#[test]
fn the_vorspiel_states_propagate_accidentals() {
    assert!(states_propagate_accidentals(&the_tune(VORSPIEL)));
}

fn states_propagate_accidentals(tune: &Tune) -> bool {
    tune.header.iter().any(|line| match line {
        HeaderLine::Field(field) => matches!(
            &field.value,
            FieldValue::Instruction(value)
                if matches!(value.args, DirectiveArgs::PropagateAccidentals(_))
        ),
        _ => false,
    })
}

/// The death scene's music (#2392): the opening of the Walkuere's Todesverkuendigung, our
/// bridge, and the close of Goetterdaemmerung, in one tune.
#[test]
fn the_death_music_parses_with_30_voices_of_23_bars() {
    let tune = the_tune(DEATH);
    let voices = declared_voices(&tune);
    assert_eq!(voices.len(), 30, "voices: {voices:?}");
    let bars = bars_per_voice(&tune);
    let mut sorted = voices.clone();
    sorted.sort();
    assert_eq!(
        bars.keys().cloned().collect::<Vec<_>>(),
        sorted,
        "every declared voice has music, and no other voice does"
    );
    for (voice, count) in &bars {
        assert_eq!(*count, 23, "voice {voice} has {count} bars");
    }
}

/// Design §3.3 and §4.3, as for the *Vorspiel*.
#[test]
fn the_death_music_states_its_provenance_and_accidentals() {
    let tune = the_tune(DEATH);
    for letter in ['C', 'S', 'Z'] {
        let texts = header_texts(&tune, letter);
        assert_eq!(texts.len(), 1, "one {letter}: field, got {texts:?}");
    }
    assert!(header_texts(&tune, 'C')[0].contains("1883"));
    assert!(states_propagate_accidentals(&tune));
}

/// The tavern's set (#2457): the Robertsbridge estampie, the saltarello of Add. 29987, and
/// "Sumer is icumen in", one tune on three voices, each source named.
#[test]
fn the_tavern_set_parses_with_3_voices_and_states_its_provenance() {
    let tune = the_tune(TAVERN);
    // Each voice is declared in the header's list, then named again where its music starts.
    let mut voices = declared_voices(&tune);
    voices.sort();
    voices.dedup();
    assert_eq!(voices, ["Hi", "Lo", "Pes"]);
    let bars = bars_per_voice(&tune);
    assert_eq!(
        bars.keys().cloned().collect::<Vec<_>>(),
        ["Hi", "Lo", "Pes"]
    );
    for letter in ['C', 'S', 'Z'] {
        let texts = header_texts(&tune, letter);
        assert_eq!(texts.len(), 1, "one {letter}: field, got {texts:?}");
    }
    let source = &header_texts(&tune, 'S')[0];
    for edition in ["1919", "1918-19", "1883"] {
        assert!(
            source.contains(edition),
            "S: names the edition of {edition}"
        );
    }
    assert!(states_propagate_accidentals(&tune));
}
