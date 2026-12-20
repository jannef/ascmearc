//! The typed API on its own: names, refusals and their reasons, the written form, and totality.
//! The tables are checked against Wiktionary in `tests/oracle.rs`.

use crate::{Case, Harmony, Number, Possessive, Word};
use proptest::prelude::*;

fn form(name: &str, case: Case) -> String {
    (Word::name(name).inflect(case, Number::Singular, None)).expect("form")
}

#[test]
fn names_inflect_as_foreign_names() {
    assert_eq!(form("Hild", Case::Genitive), "Hildin");
    assert_eq!(form("Hild", Case::Illative), "Hildiin");
    assert_eq!(
        form("Hild", Case::Partitive),
        "Hildiä",
        "no back vowel: the front series"
    );
    assert_eq!(form("Bran", Case::Genitive), "Branin");
    assert_eq!(form("Bran", Case::Illative), "Braniin");
    assert_eq!(form("Bran", Case::Partitive), "Brania");
    assert_eq!(form("Wystan", Case::Elative), "Wystanista");
    assert_eq!(form("Grim Bite", Case::Illative), "Grim Biteen");
    assert_eq!(form("Grim Bite", Case::Genitive), "Grim Biten");
    assert_eq!(form("Lee", Case::Illative), "Leehen");
    assert_eq!(
        form("Tennessee", Case::Illative),
        "Tennesseehen",
        "a long vowel takes -hVn whatever the length"
    );
    // The Old English letters: a macron vowel is a long vowel and sets the harmony; `æ` is a
    // front vowel; `ð` a consonant.
    assert_eq!(form("Līgetdrȳ", Case::Genitive), "Līgetdrȳn");
    assert_eq!(form("Līgetdrȳ", Case::Partitive), "Līgetdrȳtä");
    assert_eq!(form("Līgetdrȳ", Case::Illative), "Līgetdrȳhyn");
    assert_eq!(
        form("Līctūn", Case::Partitive),
        "Līctūnia",
        "ū is a back vowel"
    );
    assert_eq!(
        form("Ælfhām", Case::Partitive),
        "Ælfhāmia",
        "ā is a back vowel"
    );
    assert_eq!(form("Bānfeld", Case::Inessive), "Bānfeldissa");
    assert_eq!(
        form("Lytelscræf", Case::Partitive),
        "Lytelscræfiä",
        "æ is front"
    );
    assert_eq!(form("Ælfswīð", Case::Genitive), "Ælfswīðin");
    assert_eq!(form("Āttorcoppe", Case::Partitive), "Āttorcoppea");
    assert_eq!(form("Tero", Case::Partitive), "Teroa");
    assert_eq!(form("ZUNBAR", Case::Genitive), "ZUNBARin");
    assert_eq!(form("", Case::Genitive), "");
    assert_eq!(
        form("Hild3", Case::Genitive),
        "Hild3",
        "a name ending in a digit stays"
    );
}

#[test]
fn refused_entries_say_why() {
    for (entry, says) in [
        ("karhu/9", "class 9 (kala) takes a word ending in a or ä"),
        ("karhu", "no class"),
        ("", "empty"),
        ("karhu/1*A", "gradation A (kk~k) needs kk"),
        ("miekka/9*Z", "one of A–M"),
        ("kaksi/31", "class 31 not implemented"),
        ("valo/50", "class 50 is not a Kotus class (1–49)"),
        ("|miekka/9*A", "an empty compound part"),
        ("pitkä/10 karhu/9", "`karhu/9`: class 9"),
    ] {
        let error = Word::parse(entry).expect_err(entry);
        assert!(error.to_string().contains(says), "{entry}: {error}");
    }
    assert_eq!(Word::written("pitkä|miekka/9*A"), "pitkämiekka");
    assert_eq!(Word::written("pitkä/10 miekka/9*A"), "pitkä miekka");
    assert_eq!(
        Word::written("a/b"),
        "a/b",
        "a slash before letters is text"
    );
    assert_eq!(Word::written("pitkä||miekka/9*A"), "pitkä||miekka");
}

#[test]
fn agreement_harmony_and_the_instructive() {
    let two = Word::parse("pitkä/10 miekka/9*A").expect("parses");
    let yours = Some(Possessive::SecondSingular);
    let form = |case, number, poss| two.inflect(case, number, poss);
    assert_eq!(
        form(Case::Adessive, Number::Singular, yours).as_deref(),
        Some("pitkällä miekallasi"),
        "the suffix on the last word"
    );
    assert_eq!(
        form(Case::Genitive, Number::Plural, None).as_deref(),
        Some("pitkien miekkojen")
    );
    assert_eq!(
        form(Case::Comitative, Number::Singular, Some(Possessive::Third)).as_deref(),
        Some("pitkine miekkoineen"),
        "the comitative is plural"
    );
    assert_eq!(form(Case::Instructive, Number::Plural, yours), None);
    let oil = Word::parse_with_harmony("oliivi|öljy/1", Harmony::Back).expect("parses");
    assert_eq!(
        oil.inflect(Case::Inessive, Number::Singular, None)
            .as_deref(),
        Some("oliiviöljyssa"),
        "the harmony given wins"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    /// Any string in any class with any letter: parsed or refused, never a panic; an accepted
    /// word has every form but the instructive with a suffix.
    #[test]
    fn any_entry_is_total(
        base in any::<String>(),
        class in 0u8..=60,
        letter in prop::option::of(prop::sample::select(
            "ABCDEFGHIJKLMNZ".chars().collect::<Vec<char>>()
        )),
        back in prop::option::of(any::<bool>()),
    ) {
        let entry = match letter {
            Some(l) => format!("{base}/{class}*{l}"),
            None => format!("{base}/{class}"),
        };
        let parsed = match back {
            Some(true) => Word::parse_with_harmony(&entry, Harmony::Back),
            Some(false) => Word::parse_with_harmony(&entry, Harmony::Front),
            None => Word::parse(&entry),
        };
        let _ = Word::written(&entry);
        if let Ok(word) = parsed {
            for case in Case::ALL {
                for number in [Number::Singular, Number::Plural] {
                    prop_assert!(word.inflect(case, number, None).is_some());
                    for poss in Possessive::ALL {
                        let form = word.inflect(case, number, Some(poss));
                        prop_assert_eq!(form.is_some(), case != Case::Instructive);
                    }
                }
            }
        }
    }

    #[test]
    fn any_name_in_any_case_is_total(name in any::<String>()) {
        let word = Word::name(&name);
        for case in Case::ALL {
            prop_assert!(word.inflect(case, Number::Plural, None).is_some());
        }
    }
}
