//! The numerals 0–19 as words: the cardinals in every singular case (`kolmeen`), the plural
//! cardinals that count a word with no singular (`kolmet sakset`), and the ordinals' nominative.

use crate::case::{Case, Number};
use crate::word::Word;
use alloc::string::String;
use alloc::string::ToString;

/// `yksi` and `kaksi` (Kotus 31, not generated) in the twelve singular cases.
const YKSI: [&str; 12] = [
    "yksi", "yhden", "yhtä", "yhdessä", "yhdestä", "yhteen", "yhdellä", "yhdeltä", "yhdelle",
    "yhtenä", "yhdeksi", "yhdettä",
];
const KAKSI: [&str; 12] = [
    "kaksi", "kahden", "kahta", "kahdessa", "kahdesta", "kahteen", "kahdella", "kahdelta",
    "kahdelle", "kahtena", "kahdeksi", "kahdetta",
];

/// `yksi` and `kaksi` in the plural (`yhdet sakset`), the twelve cases.
const YKSI_PL: [&str; 12] = [
    "yhdet", "yksien", "yksiä", "yksissä", "yksistä", "yksiin", "yksillä", "yksiltä", "yksille",
    "yksinä", "yksiksi", "yksittä",
];
const KAKSI_PL: [&str; 12] = [
    "kahdet", "kaksien", "kaksia", "kaksissa", "kaksista", "kaksiin", "kaksilla", "kaksilta",
    "kaksille", "kaksina", "kaksiksi", "kaksitta",
];

const ORDINALS: [&str; 13] = [
    "nollas",
    "ensimmäinen",
    "toinen",
    "kolmas",
    "neljäs",
    "viides",
    "kuudes",
    "seitsemäs",
    "kahdeksas",
    "yhdeksäs",
    "kymmenes",
    "yhdestoista",
    "kahdestoista",
];

/// A cardinal 0–19 in a singular case, as a word: the cardinal's own declension (`kolme`,
/// `kolmeen`, `yhdentoista`). `None` from 20 up and in the comitative and the instructive.
///
/// ```
/// use ascmearc_fi::{Case, numeral};
///
/// assert_eq!(numeral(3, Case::Illative).as_deref(), Some("kolmeen"));
/// assert_eq!(numeral(11, Case::Genitive).as_deref(), Some("yhdentoista"));
/// ```
pub fn numeral(n: u32, case: Case) -> Option<String> {
    let index = Case::SINGULAR.iter().position(|c| *c == case)?;
    if n >= 20 {
        return None;
    }
    if n >= 11 {
        return numeral(n - 10, case).map(|w| format!("{w}toista"));
    }
    let (stem, nom): (&str, &str) = match n {
        0 => ("nolla/10", "nolla"),
        1 => return YKSI.get(index).map(|s| (*s).to_string()),
        2 => return KAKSI.get(index).map(|s| (*s).to_string()),
        3 => ("kolme/8", "kolme"),
        4 => ("neljä/10", "neljä"),
        5 => ("viisi/27", "viisi"),
        6 => ("kuusi/27", "kuusi"),
        7 => ("seitsemä/10", "seitsemän"),
        8 => ("kahdeksa/10", "kahdeksan"),
        9 => ("yhdeksä/10", "yhdeksän"),
        _ => ("kymmen/32", "kymmenen"),
    };
    if case == Case::Nominative {
        return Some(nom.to_string());
    }
    Word::parse(stem)
        .ok()?
        .inflect(case, Number::Singular, None)
}

/// A plural cardinal 1–19 in a singular case's column, as a word: what counts a word with no
/// singular, agreeing with it (`kolmet sakset`, `kolmissa housuissa`, `yhdettoista sakset`).
/// `None` for zero, from 20 up, and in the comitative and the instructive.
pub fn plural_numeral(n: u32, case: Case) -> Option<String> {
    let index = Case::SINGULAR.iter().position(|c| *c == case)?;
    if n == 0 || n >= 20 {
        return None;
    }
    if n >= 11 {
        return plural_numeral(n - 10, case).map(|w| format!("{w}toista"));
    }
    let stem = match n {
        1 => return YKSI_PL.get(index).map(|s| (*s).to_string()),
        2 => return KAKSI_PL.get(index).map(|s| (*s).to_string()),
        // The plural of `kolme` is class 7's (`kolmet`, `kolmien`, `kolmia`), as `ovi`'s.
        3 => "kolmi/7",
        4 => "neljä/10",
        5 => "viisi/27",
        6 => "kuusi/27",
        7 => "seitsemä/10",
        8 => "kahdeksa/10",
        9 => "yhdeksä/10",
        _ => "kymmen/32",
    };
    Word::parse(stem).ok()?.inflect(case, Number::Plural, None)
}

/// An ordinal 0–12 in the nominative (`ensimmäinen`, `kahdestoista`); `None` above twelve.
pub fn ordinal(n: u32) -> Option<&'static str> {
    ORDINALS.get(usize::try_from(n).ok()?).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nominative_cardinals_and_the_ordinals() {
        let words = [
            "nolla",
            "yksi",
            "kaksi",
            "kolme",
            "neljä",
            "viisi",
            "kuusi",
            "seitsemän",
            "kahdeksan",
            "yhdeksän",
            "kymmenen",
            "yksitoista",
            "kaksitoista",
            "kolmetoista",
            "neljätoista",
            "viisitoista",
            "kuusitoista",
            "seitsemäntoista",
            "kahdeksantoista",
            "yhdeksäntoista",
        ];
        for (n, word) in (0..).zip(words) {
            assert_eq!(numeral(n, Case::Nominative).as_deref(), Some(word));
        }
        assert_eq!(numeral(20, Case::Nominative), None);
        assert_eq!(ordinal(1), Some("ensimmäinen"));
        assert_eq!(ordinal(12), Some("kahdestoista"));
        assert_eq!(ordinal(13), None);
    }
}
