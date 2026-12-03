//! A Finnish word, parsed: `"pitkä/10 miekka/9*A"`, `"kirja|käärö/1"`, `"Musta Wystan"`. Every
//! word with a class inflects and agrees; a `|` joins the parts of a compound, of which the last
//! inflects and sets the harmony (every part non-empty: a `|` with nothing on one side refuses
//! the entry); a word without a class stays as written. A proper name without any class
//! ([`Word::name`]) inflects by the rules for foreign names: a class chosen by its last letter,
//! no gradation, and the link vowel `i` after a consonant (`Bran` → `Branin`).

use crate::case::{Case, Number, Possessive};
use crate::classes::{fits, is_kotus_class, spec_of, stems};
use crate::inflect::{Grad, Harmony, Stems, ends_in_long_vowel, is_vowel};
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::fmt;

/// A word ready to inflect: one or more space-separated words, each with its Kotus class or
/// written as is, parsed from an entry such as `"pitkä|miekka/9*A"` ([`Word::parse`]) or made
/// from a proper name ([`Word::name`]).
///
/// ```
/// use ascmearc_fi::{Case, Number, Possessive, Word};
///
/// let sword = Word::parse("pitkä|miekka/9*A").unwrap();
/// let into = sword.inflect(Case::Illative, Number::Singular, None);
/// assert_eq!(into.as_deref(), Some("pitkämiekkaan"));
/// let yours = sword.inflect(Case::Adessive, Number::Plural, Some(Possessive::SecondSingular));
/// assert_eq!(yours.as_deref(), Some("pitkämiekoillasi"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    tokens: Vec<Token>,
}

/// One space-separated word of an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    /// Written as is in every form.
    Fixed(String),
    /// Inflected: the compound's uninflected front (`pitkä` of `pitkä|miekka`) and the stems of
    /// its last part.
    Inflected { prefix: String, stems: Stems },
}

impl Token {
    fn form(&self, plural: bool, case: Case, poss: Option<Possessive>) -> Option<String> {
        match self {
            Token::Fixed(text) => Some(text.clone()),
            Token::Inflected { prefix, stems } => {
                let form = match poss {
                    Some(poss) => stems.possessive(plural, case, poss)?,
                    None => stems.form(plural, case),
                };
                Some(format!("{prefix}{form}"))
            }
        }
    }
}

/// Why an entry is refused: no word has a class, or a word's class, gradation letter, or shape
/// is wrong ("class 9 (kala) takes a word ending in a or ä").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    reason: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

impl core::error::Error for ParseError {}

impl Word {
    /// Parses an entry: one or more space-separated words, each `<base>/<class>[*<letter>]` (the
    /// Kotus class, 1–49, and its gradation letter, A–M) or written as is; at least one has a
    /// class. A `|` joins the parts of a compound (`pitkä|miekka/9*A`), of which the last
    /// inflects. Each word's vowel harmony is its own.
    pub fn parse(entry: &str) -> Result<Word, ParseError> {
        parse(entry, None).map_err(|reason| ParseError { reason })
    }

    /// [`Word::parse`] with `harmony` for every word in place of the vowel rule (`oliivi|öljy/1`
    /// in the back series: `oliiviöljyssa`).
    pub fn parse_with_harmony(entry: &str, harmony: Harmony) -> Result<Word, ParseError> {
        parse(entry, Some(harmony)).map_err(|reason| ParseError { reason })
    }

    /// The word in a case and number, with an optional possessive suffix: every inflecting word
    /// agrees, and the suffix goes on the last word only. `None` for a form that does not exist:
    /// the instructive with a possessive suffix. The comitative and the instructive are plural
    /// whatever `number` says.
    ///
    /// ```
    /// use ascmearc_fi::{Case, Number, Possessive, Word};
    ///
    /// let hand = Word::parse("käsi/27").unwrap();
    /// let form = |case, number, suffix| hand.inflect(case, number, suffix);
    /// assert_eq!(form(Case::Genitive, Number::Singular, None).as_deref(), Some("käden"));
    /// assert_eq!(form(Case::Inessive, Number::Plural, None).as_deref(), Some("käsissä"));
    /// let mine = form(Case::Elative, Number::Singular, Some(Possessive::FirstSingular));
    /// assert_eq!(mine.as_deref(), Some("kädestäni"));
    /// // The comitative is plural only, and said with a suffix.
    /// let theirs = form(Case::Comitative, Number::Singular, Some(Possessive::Third));
    /// assert_eq!(theirs.as_deref(), Some("käsineen"));
    /// // The instructive takes no suffix.
    /// assert_eq!(form(Case::Instructive, Number::Plural, Some(Possessive::Third)), None);
    /// ```
    pub fn inflect(
        &self,
        case: Case,
        number: Number,
        possessive: Option<Possessive>,
    ) -> Option<String> {
        let plural = number.is_plural();
        let last = self.tokens.len().saturating_sub(1);
        let mut out = String::new();
        for (i, token) in self.tokens.iter().enumerate() {
            let own = if i == last { possessive } else { None };
            let word = token.form(plural, case, own)?;
            if !out.is_empty() && !word.is_empty() {
                out.push(' ');
            }
            out.push_str(&word);
        }
        Some(out)
    }

    /// An entry with every class mark removed and the compounds joined (`pitkä|miekka/9*A` →
    /// `pitkämiekka`): how to write an entry [`Word::parse`] refuses. A word with an empty
    /// compound part stays as written, bars and all.
    pub fn written(entry: &str) -> String {
        entry
            .split_whitespace()
            .map(|token| joined(strip_class(token)))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// A proper name with no class, as Finnish inflects a foreign one: the last word takes the
    /// endings, with no gradation and no stem change, by a class its last letter picks (`Hilda`
    /// 9, `Jenni` 5, `Bite` 8, `Tero` 1, `Lee` and `Līgetdrȳ` 18); after a consonant the link
    /// vowel `i` (`Bran` → `Branin`, class 5). The words before the last stay as written: they
    /// are titles (`kersantti Herrick`); a name whose words agree (`Mustaan Wystaniin`) is
    /// parsed with classes instead, `"Musta/10 Wystan/5"`. Total: every string gives a word.
    pub fn name(name: &str) -> Word {
        let words: Vec<&str> = name.split_whitespace().collect();
        let Some((last, front)) = words.split_last() else {
            return Word {
                tokens: vec![Token::Fixed(String::new())],
            };
        };
        let mut tokens: Vec<Token> = front
            .iter()
            .map(|w| Token::Fixed((*w).to_string()))
            .collect();
        let chars: Vec<char> = last.chars().collect();
        let class = name_class(&chars);
        let harmony = Harmony::of(&chars);
        // Class 18's shape is one syllable (`maa`); a name of several ending in a long vowel
        // takes its endings all the same (`Līgetdrȳhyn`, as `Tennesseehen`), and its stems are
        // total.
        let shaped = class == 18 || fits(class, &chars);
        match stems(class, &chars, None, harmony) {
            Ok(stems) if shaped => tokens.push(Token::Inflected {
                prefix: String::new(),
                stems,
            }),
            _ => tokens.push(Token::Fixed((*last).to_string())),
        }
        Word { tokens }
    }
}

/// `word`'s compound parts joined (`kirja|käärö` → `kirjakäärö`); a word with an empty part
/// (`|`, `a|`, `|a`, `a||b`) is no compound and stays as written, bars and all.
fn joined(word: &str) -> String {
    if has_empty_part(word) {
        word.to_string()
    } else {
        word.replace('|', "")
    }
}

/// Whether `word` has a `|` with nothing on one side of it.
fn has_empty_part(word: &str) -> bool {
    word.contains('|') && word.split('|').any(str::is_empty)
}

const EMPTY_PART: &str = "an empty compound part: `|` joins two parts, `kirja|käärö`";

/// `word` without its `/class[*letter]` mark.
fn strip_class(word: &str) -> &str {
    match word.rfind('/') {
        Some(slash)
            if word[slash + 1..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit()) =>
        {
            &word[..slash]
        }
        _ => word,
    }
}

/// Parses an entry: refused with a reason when no word has a class, or any word's class,
/// gradation letter, or shape is wrong. `harmony` overrides the vowel rule for every word.
fn parse(entry: &str, harmony: Option<Harmony>) -> Result<Word, String> {
    if entry.trim().is_empty() {
        return Err("an empty word".to_string());
    }
    let mut tokens = Vec::new();
    let mut classed = false;
    let several = entry.split_whitespace().nth(1).is_some();
    for word in entry.split_whitespace() {
        // In an entry of several words the reason names the word it is about.
        let token = parse_token(word, harmony).map_err(|why| {
            if several {
                format!("`{word}`: {why}")
            } else {
                why
            }
        })?;
        classed |= matches!(token, Token::Inflected { .. });
        tokens.push(token);
    }
    if !classed {
        return Err("no class: write the Kotus class after a slash, `karhu/1`".to_string());
    }
    Ok(Word { tokens })
}

fn parse_token(word: &str, harmony: Option<Harmony>) -> Result<Token, String> {
    let Some(slash) = word.rfind('/') else {
        if has_empty_part(word) {
            return Err(EMPTY_PART.to_string());
        }
        return Ok(Token::Fixed(word.replace('|', "")));
    };
    let (base, mark) = (&word[..slash], &word[slash + 1..]);
    if has_empty_part(base) {
        return Err(EMPTY_PART.to_string());
    }
    if mark.is_empty() {
        return Err("nothing after the slash; a class is `/9` or `/9*A`".to_string());
    }
    let (class_text, letter) = match mark.split_once('*') {
        Some((c, l)) => (c, Some(l)),
        None => (mark, None),
    };
    let class: u8 = class_text
        .parse()
        .map_err(|_| format!("`{class_text}` is not a class number"))?;
    if !is_kotus_class(class) {
        return Err(format!("class {class} is not a Kotus class (1–49)"));
    }
    let grad = match letter {
        None => None,
        Some(l) => {
            let mut chars = l.chars();
            match (chars.next().and_then(Grad::parse), chars.next()) {
                (Some(g), None) => Some(g),
                _ => return Err(format!("the gradation letter is one of A–M, not `{l}`")),
            }
        }
    };
    let (prefix, part) = match base.rfind('|') {
        Some(bar) => (base[..bar].replace('|', ""), &base[bar + 1..]),
        None => (String::new(), base),
    };
    let part: Vec<char> = part.chars().collect();
    if part.is_empty() {
        return Err("no word before the slash".to_string());
    }
    let Some(spec) = spec_of(class) else {
        return Err(if is_kotus_class(class) {
            format!("class {class} not implemented")
        } else {
            format!("class {class} is not a Kotus class")
        });
    };
    if !fits(class, &part) {
        return Err(format!(
            "class {class} ({}) takes {}",
            spec.example, spec.shape
        ));
    }
    let harmony = harmony.unwrap_or_else(|| Harmony::of(&part));
    let stems = stems(class, &part, grad, harmony)?;
    Ok(Token::Inflected { prefix, stems })
}

/// The class a foreign name's last letter picks. A name ending in a long vowel, doubled (`Lee`)
/// or one letter with a macron (`Līgetdrȳ`), is class 18 whatever its length: Finnish gives
/// such a name the `-hVn` illative (`Leehen`, `Līgetdrȳhyn`), never a link vowel.
fn name_class(chars: &[char]) -> u8 {
    let last = chars.last().copied().unwrap_or(' ');
    if !last.is_alphabetic() {
        return 0;
    }
    if !is_vowel(last) {
        return 5;
    }
    if ends_in_long_vowel(chars) {
        return 18;
    }
    match last.to_lowercase().next().unwrap_or(last) {
        'a' => 9,
        'ä' => 10,
        'i' => 5,
        'e' => 8,
        'o' | 'ö' | 'u' | 'y' => 1,
        _ => 21,
    }
}
