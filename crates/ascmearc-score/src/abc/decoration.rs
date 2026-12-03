//! The decorations the standard names (§4.14) and the answer each gets (design §4.4).

/// What becomes of a decoration (design §4.2: three answers and never a fourth).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// It changes what sounds, and the performance reads it.
    Played,
    /// It only typesets, or the standard does not know it (and asks that it be ignored).
    Ignored,
    /// It would change what sounds and is not played yet: the parser refuses it.
    Refused,
}

/// Every name of §4.14's list, with its answer. Sorted, for the binary search.
const NAMES: &[(&str, Answer)] = &[
    ("+", Answer::Ignored),
    ("0", Answer::Ignored),
    ("1", Answer::Ignored),
    ("2", Answer::Ignored),
    ("3", Answer::Ignored),
    ("4", Answer::Ignored),
    ("5", Answer::Ignored),
    ("<(", Answer::Played),
    ("<)", Answer::Played),
    (">", Answer::Played),
    (">(", Answer::Played),
    (">)", Answer::Played),
    ("D.C.", Answer::Refused),
    ("D.S.", Answer::Refused),
    ("accent", Answer::Played),
    ("arpeggio", Answer::Played),
    ("breath", Answer::Played),
    ("coda", Answer::Refused),
    ("crescendo(", Answer::Played),
    ("crescendo)", Answer::Played),
    ("dacapo", Answer::Refused),
    ("dacoda", Answer::Refused),
    ("diminuendo(", Answer::Played),
    ("diminuendo)", Answer::Played),
    ("downbow", Answer::Ignored),
    ("emphasis", Answer::Played),
    ("f", Answer::Played),
    ("fermata", Answer::Played),
    ("ff", Answer::Played),
    ("fff", Answer::Played),
    ("ffff", Answer::Played),
    ("fine", Answer::Refused),
    ("invertedfermata", Answer::Played),
    ("invertedturn", Answer::Played),
    ("invertedturnx", Answer::Played),
    ("longphrase", Answer::Played),
    ("lowermordent", Answer::Played),
    ("mediumphrase", Answer::Played),
    ("mf", Answer::Played),
    ("mordent", Answer::Played),
    ("mp", Answer::Played),
    ("open", Answer::Ignored),
    ("p", Answer::Played),
    ("plus", Answer::Ignored),
    ("pp", Answer::Played),
    ("ppp", Answer::Played),
    ("pppp", Answer::Played),
    ("pralltriller", Answer::Played),
    ("roll", Answer::Played),
    ("segno", Answer::Refused),
    ("sfz", Answer::Played),
    ("shortphrase", Answer::Played),
    ("slide", Answer::Played),
    ("snap", Answer::Ignored),
    ("tenuto", Answer::Played),
    ("thumb", Answer::Ignored),
    ("trill", Answer::Played),
    ("trill(", Answer::Played),
    ("trill)", Answer::Played),
    ("turn", Answer::Played),
    ("turnx", Answer::Played),
    ("upbow", Answer::Ignored),
    ("uppermordent", Answer::Played),
    ("wedge", Answer::Played),
];

/// Whether §4.14 lists the name.
pub fn is_standard(name: &str) -> bool {
    NAMES.binary_search_by(|(n, _)| (*n).cmp(name)).is_ok()
}

/// Whether §4.14 lists the name.
pub(crate) fn is_listed(name: &str) -> bool {
    NAMES.binary_search_by(|(n, _)| (*n).cmp(name)).is_ok()
}

/// The answer a decoration gets. A name the standard does not list is ignored (§4.14: an
/// unknown or unsupported symbol is passed over).
pub fn answer(name: &str) -> Answer {
    NAMES
        .binary_search_by(|(n, _)| (*n).cmp(name))
        .map_or(Answer::Ignored, |i| NAMES[i].1)
}

/// The standard's own `U:` definitions (§4.16), for the letters nobody redefined.
pub(crate) const DEFAULT_SYMBOLS: &[(char, &str)] = &[
    ('~', "roll"),
    ('H', "fermata"),
    ('L', "accent"),
    ('M', "lowermordent"),
    ('O', "coda"),
    ('P', "uppermordent"),
    ('S', "segno"),
    ('T', "trill"),
    ('u', "upbow"),
    ('v', "downbow"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_sorted_and_unique() {
        for pair in NAMES.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{} before {}", pair[0].0, pair[1].0);
        }
    }

    #[test]
    fn every_name_of_the_standards_list_is_known() {
        // §4.14's list, typed from the standard in its order.
        let listed = "trill trill( trill) lowermordent uppermordent mordent pralltriller roll \
            turn turnx invertedturn invertedturnx arpeggio > accent emphasis fermata \
            invertedfermata tenuto 0 1 2 3 4 5 + plus snap slide wedge upbow downbow open thumb \
            breath pppp ppp pp p mp mf f ff fff ffff sfz crescendo( <( crescendo) <) \
            diminuendo( >( diminuendo) >) segno coda D.S. D.C. dacoda dacapo fine shortphrase \
            mediumphrase longphrase";
        let mut count = 0;
        for name in listed.split_whitespace() {
            assert!(is_standard(name), "{name}");
            count += 1;
        }
        assert_eq!(count, NAMES.len());
        assert_eq!(answer("nosuchthing"), Answer::Ignored);
        assert_eq!(answer("D.C."), Answer::Refused);
    }

    #[test]
    fn the_default_symbols_are_standard_names() {
        for (_, name) in DEFAULT_SYMBOLS {
            assert!(is_standard(name));
        }
    }
}
