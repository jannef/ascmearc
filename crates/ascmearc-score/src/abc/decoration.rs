//! The decorations the standard names (§4.14) and the answer each gets: played, ignored, or
//! refused.

/// What becomes of a decoration: one of three answers, and never a fourth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Support {
    /// It changes what sounds, and the performance reads it.
    Played,
    /// It only typesets, or the standard does not know it (and asks that it be ignored).
    Ignored,
    /// It would change what sounds and is not played yet: the parser refuses it.
    Refused,
}

/// Every name of §4.14's list, with its answer. Sorted, for the binary search.
const NAMES: &[(&str, Support)] = &[
    ("+", Support::Ignored),
    ("0", Support::Ignored),
    ("1", Support::Ignored),
    ("2", Support::Ignored),
    ("3", Support::Ignored),
    ("4", Support::Ignored),
    ("5", Support::Ignored),
    ("<(", Support::Played),
    ("<)", Support::Played),
    (">", Support::Played),
    (">(", Support::Played),
    (">)", Support::Played),
    ("D.C.", Support::Refused),
    ("D.S.", Support::Refused),
    ("accent", Support::Played),
    ("arpeggio", Support::Played),
    ("breath", Support::Played),
    ("coda", Support::Refused),
    ("crescendo(", Support::Played),
    ("crescendo)", Support::Played),
    ("dacapo", Support::Refused),
    ("dacoda", Support::Refused),
    ("diminuendo(", Support::Played),
    ("diminuendo)", Support::Played),
    ("downbow", Support::Ignored),
    ("emphasis", Support::Played),
    ("f", Support::Played),
    ("fermata", Support::Played),
    ("ff", Support::Played),
    ("fff", Support::Played),
    ("ffff", Support::Played),
    ("fine", Support::Refused),
    ("invertedfermata", Support::Played),
    ("invertedturn", Support::Played),
    ("invertedturnx", Support::Played),
    ("longphrase", Support::Played),
    ("lowermordent", Support::Played),
    ("mediumphrase", Support::Played),
    ("mf", Support::Played),
    ("mordent", Support::Played),
    ("mp", Support::Played),
    ("open", Support::Ignored),
    ("p", Support::Played),
    ("plus", Support::Ignored),
    ("pp", Support::Played),
    ("ppp", Support::Played),
    ("pppp", Support::Played),
    ("pralltriller", Support::Played),
    ("roll", Support::Played),
    ("segno", Support::Refused),
    ("sfz", Support::Played),
    ("shortphrase", Support::Played),
    ("slide", Support::Played),
    ("snap", Support::Ignored),
    ("tenuto", Support::Played),
    ("thumb", Support::Ignored),
    ("trill", Support::Played),
    ("trill(", Support::Played),
    ("trill)", Support::Played),
    ("turn", Support::Played),
    ("turnx", Support::Played),
    ("upbow", Support::Ignored),
    ("uppermordent", Support::Played),
    ("wedge", Support::Played),
];

/// Whether §4.14 lists the decoration `name` (written without its `!`s).
pub fn is_standard(name: &str) -> bool {
    NAMES.binary_search_by(|(n, _)| (*n).cmp(name)).is_ok()
}

/// The answer a decoration gets. A name the standard does not list is ignored (§4.14: an
/// unknown or unsupported symbol is passed over).
pub(crate) fn answer(name: &str) -> Support {
    NAMES
        .binary_search_by(|(n, _)| (*n).cmp(name))
        .map_or(Support::Ignored, |i| NAMES[i].1)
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
        assert_eq!(answer("nosuchthing"), Support::Ignored);
        assert_eq!(answer("D.C."), Support::Refused);
    }

    #[test]
    fn the_default_symbols_are_standard_names() {
        for (_, name) in DEFAULT_SYMBOLS {
            assert!(is_standard(name));
        }
    }
}
