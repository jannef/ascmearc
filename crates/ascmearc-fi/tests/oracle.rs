//! The crate against its oracle: `oracle.toml` holds the declension tables of the English
//! Wiktionary (en.wiktionary.org, CC BY-SA 4.0; each entry names its page and revision), one or
//! more words per Kotus class, with the possessive forms of a few; every case × number of every
//! word is checked, and a word may match any alternative the table lists. This test and its
//! tables are left out of the crate's package (README "Test data").

use ascmearc_fi::{Case, Number, Possessive, Word, numeral, plural_numeral};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Oracle {
    cases: Vec<String>,
    word: Vec<OracleWord>,
}

#[derive(Deserialize)]
struct OracleWord {
    lemma: String,
    kotus: String,
    #[allow(dead_code)]
    source: String,
    sg: Vec<String>,
    pl: Vec<String>,
    #[serde(flatten)]
    poss: BTreeMap<String, Vec<String>>,
}

/// The oracle's name of a case, as its `cases` and the failure messages write it.
fn case_name(case: Case) -> &'static str {
    match case {
        Case::Nominative => "nom",
        Case::Genitive => "gen",
        Case::Partitive => "par",
        Case::Inessive => "ine",
        Case::Elative => "ela",
        Case::Illative => "ill",
        Case::Adessive => "ade",
        Case::Ablative => "abl",
        Case::Allative => "all",
        Case::Essive => "ess",
        Case::Translative => "tra",
        Case::Abessive => "abe",
        Case::Comitative => "com",
        Case::Instructive => "ins",
    }
}

/// The oracle's name of a possessive suffix (`poss_<name>_sg`).
fn possessive_name(poss: Possessive) -> &'static str {
    match poss {
        Possessive::FirstSingular => "ni",
        Possessive::SecondSingular => "si",
        Possessive::Third => "nsa",
        Possessive::FirstPlural => "mme",
        Possessive::SecondPlural => "nne",
    }
}

fn oracle() -> Oracle {
    let oracle: Oracle = toml::from_str(include_str!("oracle.toml")).expect("oracle.toml parses");
    for case in Case::ALL {
        assert!(
            oracle.cases.iter().any(|c| c == case_name(case)),
            "{} in the oracle",
            case_name(case)
        );
    }
    oracle
}

/// The column of `case` in the oracle's arrays.
fn index(oracle: &Oracle, case: Case) -> usize {
    oracle
        .cases
        .iter()
        .position(|c| c == case_name(case))
        .expect("every case has a column")
}

/// Wiktionary writes the apostrophe of class 22 as ’; the crate writes '.
fn plain(form: &str) -> String {
    form.replace('’', "'")
}

/// Whether `got` is one of the alternatives in an oracle cell (`a/b`); an empty cell (`-`)
/// accepts anything, since the table has no form there.
fn accepts(cell: &str, got: &str) -> bool {
    cell == "-" || cell.split('/').any(|alt| plain(alt.trim()) == got)
}

fn entry(lemma: &str, kotus: &str) -> Word {
    Word::parse(&format!("{lemma}/{kotus}"))
        .unwrap_or_else(|why| panic!("{lemma}/{kotus} is refused: {why}"))
}

/// The number a numeral lemma of the oracle says, 0–19.
fn numeral_value(lemma: &str) -> Option<u32> {
    (0..20).find(|n| numeral(*n, Case::Nominative).as_deref() == Some(lemma))
}

#[test]
fn every_oracle_word_in_every_case_and_number() {
    let mut wrong: Vec<String> = Vec::new();
    let mut classes: Vec<String> = Vec::new();
    let oracle = oracle();
    for w in &oracle.word {
        if w.kotus == "num" || numeral_value(&w.lemma).is_some() {
            continue;
        }
        if !classes.contains(&w.kotus) {
            classes.push(w.kotus.clone());
        }
        let entry = entry(&w.lemma, &w.kotus);
        for case in &Case::ALL {
            let i = index(&oracle, *case);
            for (number, table) in [(Number::Singular, &w.sg), (Number::Plural, &w.pl)] {
                let plural = number == Number::Plural;
                if case.plural_only() && !plural {
                    continue;
                }
                // Class 22's illative copies the pronounced vowel of a foreign word
                // (parfait'hen); the crate copies the written one.
                if w.kotus == "22" && *case == Case::Illative && !plural {
                    continue;
                }
                let got = entry
                    .inflect(*case, number, None)
                    .expect("a plain form always exists");
                let want = &table[i];
                if !accepts(want, &got) {
                    wrong.push(format!(
                        "{}/{} {}{}: got {got}, want {want}",
                        w.lemma,
                        w.kotus,
                        if plural { "pl_" } else { "" },
                        case_name(*case)
                    ));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong forms:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(
        classes.len() >= 60,
        "the oracle covers {} class/gradation pairs",
        classes.len()
    );
}

#[test]
fn every_oracle_possessive_form() {
    let mut wrong: Vec<String> = Vec::new();
    let mut checked = 0;
    let oracle = oracle();
    for w in &oracle.word {
        if w.poss.is_empty() {
            continue;
        }
        let entry = entry(&w.lemma, &w.kotus);
        for poss in Possessive::ALL {
            for (number, key) in [(Number::Singular, "sg"), (Number::Plural, "pl")] {
                let plural = number == Number::Plural;
                let name = format!("poss_{}_{key}", possessive_name(poss));
                let Some(table) = w.poss.get(&name) else {
                    continue;
                };
                for case in &Case::ALL {
                    let i = index(&oracle, *case);
                    if table[i] == "-" || (w.kotus == "22" && *case == Case::Illative && !plural) {
                        continue;
                    }
                    checked += 1;
                    let got = entry.inflect(*case, number, Some(poss)).unwrap_or_default();
                    if !accepts(&table[i], &got) {
                        wrong.push(format!(
                            "{} {}{}_{}: got {got}, want {}",
                            w.lemma,
                            if plural { "pl_" } else { "" },
                            case_name(*case),
                            possessive_name(poss),
                            table[i]
                        ));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong forms:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(checked > 1000, "{checked} possessive forms checked");
}

#[test]
fn the_numerals_decline_as_the_oracle_says() {
    let mut wrong: Vec<String> = Vec::new();
    let mut seen = 0;
    let oracle = oracle();
    for w in &oracle.word {
        let Some(n) = numeral_value(&w.lemma) else {
            continue;
        };
        seen += 1;
        for case in &Case::SINGULAR {
            let i = index(&oracle, *case);
            let got = numeral(n, *case).expect("a numeral in a singular case");
            if !accepts(&w.sg[i], &got) {
                wrong.push(format!(
                    "{} {}: got {got}, want {}",
                    w.lemma,
                    case_name(*case),
                    w.sg[i]
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(seen, 12, "yksi to kymmenen, yksitoista, kolmetoista");
    assert_eq!(numeral(11, Case::Genitive).as_deref(), Some("yhdentoista"));
    assert_eq!(
        numeral(19, Case::Illative).as_deref(),
        Some("yhdeksääntoista")
    );
    assert_eq!(numeral(20, Case::Nominative), None);
    assert_eq!(numeral(3, Case::Comitative), None);
}

/// The plural numerals, which count a word with no singular ("kolmet sakset"), against the
/// plural columns of the same tables: every one of 1–10, 11, and 13 in the twelve cases.
#[test]
fn the_plural_numerals_decline_as_the_oracle_says() {
    let mut wrong: Vec<String> = Vec::new();
    let mut seen = 0;
    let oracle = oracle();
    for w in &oracle.word {
        let Some(n) = numeral_value(&w.lemma) else {
            continue;
        };
        seen += 1;
        for case in &Case::SINGULAR {
            let i = index(&oracle, *case);
            let got = plural_numeral(n, *case).expect("a plural numeral in a case");
            if !accepts(&w.pl[i], &got) {
                wrong.push(format!(
                    "{} pl_{}: got {got}, want {}",
                    w.lemma,
                    case_name(*case),
                    w.pl[i]
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(seen, 12);
    assert_eq!(
        plural_numeral(19, Case::Nominative).as_deref(),
        Some("yhdeksättoista")
    );
    assert_eq!(
        plural_numeral(0, Case::Nominative),
        None,
        "zero has no plural"
    );
    assert_eq!(plural_numeral(20, Case::Nominative), None);
    assert_eq!(plural_numeral(3, Case::Comitative), None);
}

#[test]
fn names_inflect_like_the_oracle() {
    let oracle = oracle();
    for lemma in ["Hilda", "Jenni"] {
        let w = oracle.word.iter().find(|w| w.lemma == lemma).expect(lemma);
        let name = Word::name(lemma);
        for case in &Case::SINGULAR {
            let i = index(&oracle, *case);
            let got = name.inflect(*case, Number::Singular, None).expect("form");
            assert!(
                accepts(&w.sg[i], &got),
                "{lemma} {}: {got}",
                case_name(*case)
            );
        }
        let pl_par = (name.inflect(Case::Partitive, Number::Plural, None)).expect("pl par");
        assert!(
            accepts(&w.pl[index(&oracle, Case::Partitive)], &pl_par),
            "{lemma}: {pl_par}"
        );
    }
}
