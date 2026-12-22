//! Mistakes of a translator that every parser accepts (`docs/dev/localization.md` "The checker"):
//! a capital in mid-sentence and a sentence without one, in any language; in Finnish, a name the
//! owner refused and a word in the wrong Kotus class ("Finnish" there has both rules).

use super::fi_tools::split_mark;
use super::{KEY_ROLE, LangFiles, Report, lexicon_files, lower, template_lines};
use ascmearc_lang::template::{Segment, Template};
use ascmearc_lang::{Lexicon, MapLexicon};
use std::collections::BTreeMap;

pub const FINNISH: &str = "fi";

/// Parts of a refused word, each with the game's own word.
const REFUSED: &[(&str, &str)] = &[
    ("kide", "kristalli"),
    ("kitee", "kristalli"),
    ("kitei", "kristalli"),
    ("gnom", "maahinen"),
    ("kobold", "kärmäläinen"),
    ("kobolt", "kärmäläinen"),
    ("elementaal", "alkuhenki"),
];

/// Parts of right words that hold a refused one: slang's children, the orchid, and the adjective of
/// the metal cobalt in its cases.
const NOT_REFUSED: &[&str] = &["skide", "orkide", "kobolttinen", "kobolttis"];

/// The words Kotus puts outside the class rule: *suoloja*, and agent nouns of two vowel runs.
const OWN_CLASS: &[&str] = &["suola", "hioja", "saaja"];

/// The forms that show a name as it is written or, with a capital, as a label: right anywhere.
const AS_WRITTEN: &[&str] = &["bare", "name"];

/// The wrong capitals of `template` and, in Finnish, its refused words.
pub fn text_problems(code: &str, template: &Template) -> Vec<String> {
    let mut lines = Vec::new();
    template_lines(template, &mut lines);
    let mut out = Vec::new();
    for line in &lines {
        let ends = matches!(line.segments().last(), Some(Segment::Text(t)) if ends_sentence(t));
        let mut starts = true; // whether a sentence may start here
        let mut surely = true; // and nothing else: speech and "…" may go on in lower case
        for segment in line.segments() {
            match segment {
                Segment::Text(text) => {
                    if code == FINNISH {
                        out.extend(refused(text));
                    }
                    let said = !text.trim_matches(is_opening).is_empty();
                    let ended = text.trim_end().ends_with(['.', '!', '?']);
                    surely = ended || (surely && !said);
                    starts = ends_sentence(text) || (starts && !said);
                }
                Segment::Slot { role, form } if role != KEY_ROLE => {
                    let judged = !AS_WRITTEN.contains(&lower(form).as_str());
                    let capital = form.starts_with(char::is_uppercase);
                    // A spell's name keeps its capital in every case.
                    if judged && capital && !starts && role != "spell" {
                        out.push(format!("`{{{role}:{form}}}`: a capital in mid-sentence"));
                    }
                    if judged && !capital && surely && ends {
                        out.push(format!(
                            "`{{{role}:{form}}}`: the sentence starts without a capital"
                        ));
                    }
                    (starts, surely) = (false, false);
                }
                _ => (starts, surely) = (false, false),
            }
        }
    }
    out
}

/// A space, a quote, or a bracket: what may stand between a sentence's end and the next's start.
fn is_opening(c: char) -> bool {
    c.is_whitespace() || "\"'“”‘’(".contains(c)
}

fn ends_sentence(text: &str) -> bool {
    text.trim_end_matches(is_opening)
        .ends_with(['.', '!', '?', '…'])
        || text.ends_with('\n')
}

fn refused(text: &str) -> Vec<String> {
    let text = (NOT_REFUSED.iter()).fold(text.to_lowercase(), |t, right| t.replace(right, ""));
    (REFUSED.iter())
        .filter(|(part, _)| text.contains(part))
        .map(|(part, ours)| format!("\"{part}…\" is refused: the game's word is \"{ours}\""))
        .collect()
}

/// The Finnish lexicon's refused words, its words outside the class rule, and its words given two
/// classes.
pub fn check_finnish_words(files: &LangFiles, report: &mut Report) {
    let mut classes: BTreeMap<String, (String, String)> = BTreeMap::new();
    for (_, kind, text) in lexicon_files(files) {
        // A file that does not parse is `check_lexicon`'s error.
        let Ok(lexicon) = MapLexicon::parse(&format!("{kind}:"), text) else {
            continue;
        };
        for (id, word) in (lexicon.ids()).filter_map(|id| Some((id, lexicon.word(id)?))) {
            let mut problems = refused(&word.base.replace('|', ""));
            for (written, mark) in word.base.split_whitespace().map(split_mark) {
                let Some(mark) = mark else { continue };
                let class = mark.split('*').next().unwrap_or(mark);
                let last = written.rsplit(['|', '-']).next().unwrap_or(written);
                let last = last.to_lowercase();
                if let Some(right) = class_of(&last).filter(|right| *right != class) {
                    problems.push(format!(
                        "\"{last}\" is class {right}, not {class} \
                         (docs/dev/localization.md \"Finnish\", Classes)"
                    ));
                }
                let (other, whose) = (classes.entry(last.clone()))
                    .or_insert_with(|| (class.to_string(), id.to_string()));
                if other != class {
                    problems.push(format!(
                        "\"{last}\" is class {class} here and {other} in `{whose}`"
                    ));
                }
            }
            let problems = problems.into_iter();
            (report.errors).extend(problems.map(|p| format!("{FINNISH}: `{id}`: {p}")));
        }
    }
}

/// The class the rule gives `word` (lower case, a compound's last part), where it gives one:
/// checked against the Kotus list, it is wrong for about one word in a hundred.
fn class_of(word: &str) -> Option<&'static str> {
    let vowel = |c: char| "aeiouyäöāēīōūȳæǣ".contains(c);
    let runs: Vec<&str> = (word.split(|c| !vowel(c)))
        .filter(|run| !run.is_empty())
        .collect();
    let ends = |endings: &[&str]| endings.iter().any(|e| word.ends_with(e));
    match runs[..] {
        _ if OWN_CLASS.contains(&word) => None,
        [first, "a"] if word.ends_with('a') => match first.chars().next()? {
            'a' | 'e' | 'i' => Some("9"),
            'o' | 'u' => Some("10"),
            _ => None,
        },
        [_, _, _, ..] if ends(&["aja", "äjä", "oja", "uja", "yjä", "oija", "öijä"]) => {
            Some("10")
        }
        [.., "i", _] if runs.len() > 2 && ends(&["ija", "ijä"]) => Some("12"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_lang::Line;

    #[test]
    fn capitals_stand_where_sentences_start() {
        let count = |text: &str| {
            let line = Template::Line(Line::parse(text));
            text_problems("en", &line).len()
        };
        for wrong in [
            "Kirouksesi tarttuvat {who:Gen} lähellä oleviin!",
            "Karhu herää: {who:Nom} raivostuu!",
            "{colour:ine} kristallissa ei ole lainkaan {word:par}.",
            "It falls. {who:the} rises.",
        ] {
            assert_eq!(count(wrong), 1, "{wrong}");
        }
        for right in [
            "{who:The} falls. {who:They} rises. \"{who:The} is up!\"",
            "{came:bare}; you stop reading.",
            "{who:the} and more",
            "\"Halt!\" {who:the} shouts.",
            "You wait… {who:the} stirs.",
            "Equipment: {slot:Bare}",
            "Olet oppinut {spell:Acc}.",
            "Good day, {player:Name}.",
        ] {
            assert_eq!(count(right), 0, "{right}");
        }
    }

    #[test]
    fn refused_words_are_found_inside_compounds() {
        for wrong in [
            "hehkuu Kide",
            "syvägnomeista",
            "koboltille",
            "elementaaliksi",
        ] {
            assert_eq!(refused(wrong).len(), 1, "{wrong}");
        }
        for right in [
            "sen skidejä",
            "orkideoita",
            "kobolttisia",
            "kobolttinen",
            "kristalli",
        ] {
            assert_eq!(refused(right), Vec::<String>::new(), "{right}");
        }
    }

    #[test]
    fn a_word_outside_its_class_or_in_two_is_an_error() {
        let words = "a = \"pitkä|kuoppa/9*B\"\nb = \"vanha/10\"\nc = \"murtaja/12\"\n\
            d = \"kanavoija/12\"\ne = \"siru/1\"\nf = \"luun|siru/2\"\n\
            g = \"miekka/9*A ryömijä/12 suola/9 hydra/9 maahinen/38\"\n";
        let mut files = LangFiles::default();
        (files.files).insert("lexicon/word.toml".into(), words.into());
        let mut report = Report::default();
        check_finnish_words(&files, &mut report);
        let wrong: Vec<&str> = (report.errors.iter())
            .map(|e| e.split('`').nth(1).unwrap_or_default())
            .collect();
        let expected = ["word:a", "word:b", "word:c", "word:d", "word:f"];
        assert_eq!(wrong, expected, "{:?}", report.errors);
    }
}
