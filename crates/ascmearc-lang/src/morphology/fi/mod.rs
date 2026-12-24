//! `fi`: Finnish as a [`Morphology`]. Nouns and adjectives inflect by their Kotus class, with
//! consonant gradation, vowel harmony, and the plural stems, into the fourteen cases, singular
//! and plural, with or without a possessive suffix. The words are inflected by the `ascmearc-fi`
//! crate when a template asks, never expanded ahead; this module puts a [`Phrase`] together from
//! them and maps each form name (`pl_ill_nsa`) to that crate's typed values. Rendering is total:
//! a word the rules refuse is said as written, and nothing here panics on any input.
//!
//! ```
//! use ascmearc_lang::{LexWord, MapLexicon, Morphology, Phrase, Register, fi::Fi};
//!
//! let words = MapLexicon::default().with("sword", LexWord::new("pitkä|miekka/9*A"));
//! let three = Phrase::id("sword").count(3);
//! let say = |form| Fi::default().phrase(&three, form, &words, &Register::default()).unwrap();
//! assert_eq!(say("ill"), "pitkämiekkoihin");
//! assert_eq!(say("counted_ill"), "kolmeen pitkämiekkaan");
//! assert_eq!(say("acc"), "pitkämiekat");
//! assert_eq!(say("counted_acc"), "kolme pitkämiekkaa");
//! assert_eq!(say("pl_ade_si"), "pitkämiekoillasi");
//! ```
//!
//! # Lexicon words
//!
//! A [`LexWord`]'s base is one or more space-separated words, each `<base>/<class>[*<letter>]`:
//! the Kotus class (1–49) and, where the word gradates, its gradation letter (A–M). Every word
//! with a class inflects and agrees (`pitkä/10 miekka/9*A`: "pitkällä miekalla"); a word without
//! one is said as written. A `|` joins the parts of a compound, of which the last inflects and
//! sets the vowel harmony (`pitkä|miekka/9*A`: "pitkämiekkaan").
//!
//! - **`forms`** overrides any generated form by its full name (`par = "hiittä"`), and `loc =
//!   "ine"` makes the word's place an interior ([`LOC`]).
//! - **`harmony`** ([`FiWord::harmony`](crate::FiWord::harmony)) fixes the vowel series of every
//!   word of the entry where the rule would misjudge a loan word (`oliivi|öljy/1` with back
//!   harmony: "oliiviöljyssa").
//! - **`proper`** with no class makes the entry a name, inflected as Finnish inflects a foreign
//!   one: the last word takes the endings by its last letter, with no gradation and no stem
//!   change ("Bran": "Braniin"); the words before it stay as written. A proper entry with classes
//!   is a name whose words agree (`Musta/10 Wystan/5`: "Mustaan Wystaniin"). A
//!   [`Word::Literal`] head is always such a name. A name is never counted.
//! - **`plural_only`** ([`FiWord::plural_only`](crate::FiWord::plural_only)) is a word with no
//!   singular (`saksi/7`: "sakset"): plural in every case, and counted with the plural numeral,
//!   numeral and noun agreeing ("kolmet sakset", "kolmissa saksissa").
//! - **`many`** ([`LexWord::many`]), a word plural in meaning, is said in the plural uncounted
//!   ("liekit") and counted as any noun ("kolme liekkiä").
//!
//! An entry the `ascmearc-fi` crate refuses (no class, a class it lacks, a letter or a shape
//! that does not fit the class) is said as written in every form, its class marks removed and
//! its compounds joined: one bad entry costs one word's grammar. [`Morphology::parse_word`] says
//! why it was refused, for a checker.
//!
//! # Form names
//!
//! A template names a form in a placeholder, `{what:ill}`; [`Fi::forms`](Morphology::forms)
//! lists them all.
//!
//! - **The cases** ([`CASES`]): `nom gen par ine ela ill ade abl all ess tra abe com ins`, the
//!   singular. With `pl_` the plural (`pl_gen`); `com` and `ins` are plural only and take no
//!   `pl_`.
//! - **A possessive suffix** ([`POSSESSIVES`]): `_ni _si _nsa _mme _nne` after a case
//!   (`ade_si`, "with your …"; `pl_ill_nsa`); `ins` takes none.
//! - **The total object**, [`ACC`]: the genitive for one thing ("tikarin"), the plural
//!   nominative for several, or for a word plural in meaning or with no singular ("nuolet",
//!   "sakset"), and `sinut` for [`Person::You`]. It takes `pl_` and a
//!   suffix like a case.
//! - **A counted case**, [`COUNTED`]`_` and a singular case or `acc` (`counted_ill`,
//!   `counted_acc_si`): see "Counts" below.
//! - **The others** ([`OTHER_FORMS`]): `bare` and `name` (the nominative, plural for a count
//!   over one, with no numeral), `counted` (`counted_nom`), [`LOC`] (a place's local case), `num`
//!   and `ord` (a number), and the `label` every language has.
//!
//! A form whose first letter is upper-case capitalizes the result (`{who:Nom}`).
//!
//! # Counts
//!
//! A count shows only where the template asks for it. A plain case of several is the plural with
//! no numeral ("nuoliin", "nuolet"), as English's "the arrows". A `counted_` case puts the
//! numeral first: after a nominative numeral the words are in the partitive ("kolme nuolta"),
//! after any other they agree with it ("kolmeen nuoleen"), as English's "three arrows". One
//! thing is the same in both. The numerals 0 to the language's `number_words` (at most 19) are
//! words that decline; beyond, digits ("13 nuoleen"). A `pl_` form ignores the count;
//! `counted_pl_` and `counted_com` do not exist.
//!
//! A phrase's `number` feature ([`Morphology::plural`]) is plural for several, for a
//! `plural_only` word, and for a `many` word, and singular for a name and for `Person::You`, so
//! a template picks the verb by it: `by = "what.number"`, "Nuolesi ruostuvat".
//!
//! # Phrase order
//!
//! [the owner] [genitive qualifiers] [adjectives and materials] head [`, jossa lukee X`]
//! [(notes)] [, base]:
//!
//! - **The owner** ([`Phrase::owned_by`]) is its genitive before the whole phrase, numeral
//!   included: "peikon kolme nuolta". The reader as owner (`Person::You`) is no word but the
//!   suffix `-si` on the head: "pitkämiekkasi", "kolme nuoltasi"; a suffix the template asks for
//!   wins.
//! - **[`Modifier::Of`]** is a genitive singular before the adjectives, not agreeing: "karhun".
//! - **[`Modifier::Adjective`] and [`Modifier::Material`]** agree with the head in case and
//!   number. **[`Modifier::Part`]** is a compound adjective, agreeing: the material's lexicon
//!   `compound` form (else its base) joined to the part's `adjective` form ("smaragdiponsinen").
//!   **[`Modifier::Made`]** is the material's word as an agreeing adjective right before the
//!   head, or, for a head whose lexicon `forms` say `made = "compound"`, the material's
//!   `compound` form joined to its front.
//! - **[`Modifier::Label`]**: a literal label is said after the head, ", jossa lukee X"
//!   (`joissa` in the plural); a label that is a lexicon word is an adjective.
//! - **[`Note`]s**: tags in one parenthesis, "(taika, kirottu)"; charges "(7 latausta)", "(1
//!   lataus)", "(tyhjä)"; a base phrase after a comma, in the same case.
//!
//! [`Person::You`] is the second-person pronoun in the case asked, whatever
//! the head ("sinuun"), through the register.
//!
//! # Numbers and lists
//!
//! `num` says 0 to `number_words` in words, digits beyond; `ord` says 1–12 in words
//! ("ensimmäinen" … "kahdestoista"), else "13.". Lists join with ", " and `ja` or `tai`, with no
//! comma before the conjunction. Number words go through the register.

#[cfg(test)]
mod tests;

use super::{Conj, FormError, Morphology, ParseError, missing, spaced};
use crate::lexicon::{LexWord, Lexicon};
use crate::phrase::{Modifier, Note, Person, Phrase, Word};
use crate::register::Register;
use alloc::collections::BTreeMap;
use ascmearc_fi::{Case, Possessive, numeral, ordinal, plural_numeral};

use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
/// The vowel series a lexicon word may fix ([`crate::FiWord::harmony`]), from `ascmearc-fi`.
pub use ascmearc_fi::Harmony;

/// A word as the `ascmearc-fi` crate inflects it.
type Entry = ascmearc_fi::Word;

/// The forms besides the cases: `bare` and `name` (the nominative, plural for a count over one),
/// `counted` (the numeral and the partitive, [`COUNTED`] alone), `loc` (a place's local case,
/// [`LOC`]), `num`, `ord`. The total object `acc` (with `pl_` and a possessive suffix like a
/// case) and the `counted_` cases are among the case forms ([`Morphology::forms`] lists all).
pub const OTHER_FORMS: &[&str] = &["bare", "counted", "loc", "name", "num", "ord"];

/// The local case a place takes, "at the …": the adessive ("alasimella",
/// "lähteellä") unless the word's `forms` say `loc = "ine"`, the inessive for an interior
/// ("vuorisolassa", "kaivoksessa"). A template says `{station:loc}` and the lexicon chooses.
pub const LOC: &str = "loc";

/// The total object's form name: the genitive for one thing ("tikarin"), the plural nominative
/// for several or for a word plural in meaning or with no singular ("nuolet", "liekit",
/// "sakset"), `sinut` for [`Person::You`]. `counted_acc` counts several
/// ("kolme nuolta").
pub const ACC: &str = "acc";

/// The prefix of a case form that says the count: `counted_ill`
/// "kolmeen nuoleen", `counted_acc` "kolme nuolta", `counted_acc_si` "kolme nuoltasi"; `counted`
/// alone is `counted_nom`. A plain case says several in the plural with no numeral, as
/// English's `the` does ("nuoliin"), so a count appears only where English shows one.
pub const COUNTED: &str = "counted";

/// The cases by their form names, in the order of [`Case::ALL`].
const CASE_NAMES: [(Case, &str); 14] = [
    (Case::Nominative, "nom"),
    (Case::Genitive, "gen"),
    (Case::Partitive, "par"),
    (Case::Inessive, "ine"),
    (Case::Elative, "ela"),
    (Case::Illative, "ill"),
    (Case::Adessive, "ade"),
    (Case::Ablative, "abl"),
    (Case::Allative, "all"),
    (Case::Essive, "ess"),
    (Case::Translative, "tra"),
    (Case::Abessive, "abe"),
    (Case::Comitative, "com"),
    (Case::Instructive, "ins"),
];

/// The possessive suffixes by their form names (`ade_si`: "with your …").
const POSSESSIVE_NAMES: [(Possessive, &str); 5] = [
    (Possessive::FirstSingular, "ni"),
    (Possessive::SecondSingular, "si"),
    (Possessive::Third, "nsa"),
    (Possessive::FirstPlural, "mme"),
    (Possessive::SecondPlural, "nne"),
];

/// The case names, in the order the tables use.
pub const CASES: &[&str] = &names(CASE_NAMES);

/// The possessive suffixes a case form takes (`ade_si`: "with your …").
pub const POSSESSIVES: &[&str] = &names(POSSESSIVE_NAMES);

/// The names of a table above, in its order.
const fn names<T: Copy, const N: usize>(table: [(T, &'static str); N]) -> [&'static str; N] {
    let mut out = [""; N];
    let mut i = 0;
    while i < N {
        out[i] = table[i].1;
        i += 1;
    }
    out
}

fn case_name(case: Case) -> &'static str {
    (CASE_NAMES.iter())
        .find(|(c, _)| *c == case)
        .map_or("", |(_, name)| name)
}

fn parse_case(name: &str) -> Option<Case> {
    (CASE_NAMES.iter())
        .find(|(_, n)| *n == name)
        .map(|(case, _)| *case)
}

fn possessive_name(poss: Possessive) -> &'static str {
    (POSSESSIVE_NAMES.iter())
        .find(|(p, _)| *p == poss)
        .map_or("", |(_, name)| name)
}

fn parse_possessive(name: &str) -> Option<Possessive> {
    (POSSESSIVE_NAMES.iter())
        .find(|(_, n)| *n == name)
        .map(|(poss, _)| *poss)
}

/// Parses a lexicon entry, in `harmony` where its `harmony` says one.
fn parse(entry: &str, harmony: Option<Harmony>) -> Option<Entry> {
    match harmony {
        Some(harmony) => Entry::parse_with_harmony(entry, harmony).ok(),
        None => Entry::parse(entry).ok(),
    }
}

/// Finnish as a [`Morphology`]: `number_words` from `lang.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fi {
    number_words: u32,
}

impl Default for Fi {
    fn default() -> Self {
        Self::new(12)
    }
}

/// What a form name asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Bare,
    Num,
    Ord,
    /// A case; `counted` says the numeral for several ("kolmeen nuoleen"), else several are
    /// the plural with no numeral ("nuoliin").
    Case {
        plural: bool,
        counted: bool,
        case: Case,
        poss: Option<Possessive>,
    },
    /// The total object ([`ACC`]): what a verb takes whole ("lyö tikarin kädestäsi", "nappaat
    /// nuolet"; `counted` "pudotat kolme nuolta").
    Acc {
        plural: bool,
        counted: bool,
        poss: Option<Possessive>,
    },
}

impl Form {
    /// `nom`, `pl_gen`, `ade_si`, `pl_ill_nsa`, `com`, `acc`, `acc_si`, `counted`,
    /// `counted_ill`, `counted_acc_si`, `bare`, …
    fn parse(form: &str) -> Option<Form> {
        match form {
            "bare" | "name" => return Some(Form::Bare),
            "num" => return Some(Form::Num),
            "ord" => return Some(Form::Ord),
            _ => {}
        }
        let form = if form == COUNTED { "counted_nom" } else { form };
        let (counted, rest) = match form.strip_prefix("counted_") {
            Some(rest) => (true, rest),
            None => (false, form),
        };
        let (plural, rest) = match rest.strip_prefix("pl_") {
            Some(rest) => (true, rest),
            None => (false, rest),
        };
        if counted && plural {
            return None;
        }
        let (case, poss) = match rest.split_once('_') {
            Some((case, poss)) => (case, Some(parse_possessive(poss)?)),
            None => (rest, None),
        };
        if case == ACC {
            return Some(Form::Acc {
                plural,
                counted,
                poss,
            });
        }
        let case = parse_case(case)?;
        if (poss.is_some() && case == Case::Instructive)
            || (plural && case.plural_only())
            || (counted && case.plural_only())
        {
            return None;
        }
        Some(Form::Case {
            plural,
            counted,
            case,
            poss,
        })
    }

    /// Every form name, for [`Morphology::forms`]: the cases and `acc`, each with `pl_` and
    /// `counted_` and the possessive suffixes.
    fn all() -> Vec<String> {
        let mut out: Vec<String> = OTHER_FORMS.iter().map(|f| (*f).to_string()).collect();
        let names = Case::ALL
            .iter()
            .map(|c| (case_name(*c), c.plural_only(), *c == Case::Instructive))
            .chain(core::iter::once((ACC, false, false)));
        for (name, plural_only, no_poss) in names {
            let poss: Vec<&str> = if no_poss {
                vec![""]
            } else {
                core::iter::once("")
                    .chain(POSSESSIVES.iter().copied())
                    .collect()
            };
            let numbers: &[&str] = if plural_only {
                &[""]
            } else {
                &["", "pl_", "counted_"]
            };
            for number in numbers {
                for p in &poss {
                    let suffix = if p.is_empty() {
                        String::new()
                    } else {
                        format!("_{p}")
                    };
                    out.push(format!("{number}{name}{suffix}"));
                }
            }
        }
        out
    }
}

/// The number a phrase's words are asked in: the plural, the singular (plural for a word
/// plural in meaning or with no singular), or after a numeral (plural only for a word with no
/// singular: "kolme liekkiä", "kolmet sakset").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Number {
    Singular,
    Plural,
    Counted,
}

/// A head or modifier word, ready to inflect.
struct Inflectable {
    entry: Option<Entry>,
    /// The entry's text where it is refused, or the missing id in brackets.
    fallback: String,
    /// Explicit forms from the lexicon, by form name.
    forms: BTreeMap<String, String>,
}

impl Inflectable {
    fn literal(text: &str) -> Self {
        Self {
            entry: Some(Entry::name(text)),
            fallback: text.to_string(),
            forms: BTreeMap::new(),
        }
    }

    fn lex(word: &LexWord) -> Self {
        let harmony = word.fi.harmony;
        let entry = if word.proper && !word.base.contains('/') {
            Some(Entry::name(&word.base))
        } else {
            parse(&word.base, harmony)
        };
        Self {
            entry,
            fallback: Entry::written(&word.base),
            forms: word.forms.clone(),
        }
    }

    /// A part's compound adjective: the material's lemma (its `compound` form, else its base)
    /// joined to the part's adjective entry (its `adjective` form, else its base), inflecting by
    /// the adjective: `smaragdi` + `ponsinen/38` is "smaragdiponsinen". Refused, it is written
    /// "material-adjective", as the words are.
    fn part(material: &Word, part: &Word, lex: &dyn Lexicon) -> Self {
        let material = match material {
            Word::Literal(text) => text.clone(),
            Word::Id(id) => match lex.word(id) {
                Some(w) => {
                    (w.forms.get("compound").cloned()).unwrap_or_else(|| Entry::written(&w.base))
                }
                None => return Self::unknown(id),
            },
        };
        let adjective = match part {
            Word::Literal(text) => text.clone(),
            Word::Id(id) => match lex.word(id) {
                Some(w) => w.forms.get("adjective").cloned().unwrap_or(w.base),
                None => return Self::unknown(id),
            },
        };
        let entry = format!("{material}|{adjective}");
        Self {
            entry: Entry::parse(&entry).ok(),
            fallback: format!("{material}-{}", Entry::written(&adjective)),
            forms: BTreeMap::new(),
        }
    }

    fn unknown(id: &str) -> Self {
        Self {
            entry: None,
            fallback: missing(id),
            forms: BTreeMap::new(),
        }
    }

    /// The word in a case: an explicit form first, else generated, else as written.
    fn form(&self, plural: bool, case: Case, poss: Option<Possessive>) -> String {
        let name = form_name(plural, case, poss);
        if let Some(explicit) = self.forms.get(&name) {
            return explicit.clone();
        }
        self.entry
            .as_ref()
            .and_then(|e| e.inflect(case, ascmearc_fi::Number::of(plural), poss))
            .unwrap_or_else(|| self.fallback.clone())
    }
}

/// The case [`LOC`] stands for with `head`: `ine` when its lexicon entry's `forms` say
/// `loc = "ine"`, else `ade`.
fn local_case(head: &Word, lex: &dyn Lexicon) -> &'static str {
    let interior = matches!(head, Word::Id(id)
        if lex.word(id).is_some_and(|w| w.forms.get(LOC).is_some_and(|c| c == "ine")));
    if interior { "ine" } else { "ade" }
}

fn form_name(plural: bool, case: Case, poss: Option<Possessive>) -> String {
    let mut name = String::new();
    if plural && !case.plural_only() {
        name.push_str("pl_");
    }
    name.push_str(case_name(case));
    if let Some(poss) = poss {
        name.push('_');
        name.push_str(possessive_name(poss));
    }
    name
}

/// The second-person pronoun by case: what a phrase in [`Person::You`] renders as.
fn you(case: Case) -> &'static str {
    match case {
        Case::Nominative | Case::Comitative | Case::Instructive => "sinä",
        Case::Genitive => "sinun",
        Case::Partitive => "sinua",
        Case::Inessive => "sinussa",
        Case::Elative => "sinusta",
        Case::Illative => "sinuun",
        Case::Adessive => "sinulla",
        Case::Ablative => "sinulta",
        Case::Allative => "sinulle",
        Case::Essive => "sinuna",
        Case::Translative => "sinuksi",
        Case::Abessive => "sinutta",
    }
}

/// The second-person pronoun as a total object ("lyö sinut").
const YOU_ACC: &str = "sinut";

impl Fi {
    /// Finnish that says counts up to `number_words` in words (at most 19), digits beyond.
    pub fn new(number_words: u32) -> Self {
        Self { number_words }
    }

    fn word(&self, word: &Word, lex: &dyn Lexicon) -> Inflectable {
        match word {
            Word::Literal(text) => Inflectable::literal(text),
            Word::Id(id) => match lex.word(id) {
                Some(w) => Inflectable::lex(&w),
                None => Inflectable::unknown(id),
            },
        }
    }

    /// The phrase's head word, with what it is made of joined to the front where its lexicon asks
    /// so (`made = "compound"`): the material's `compound` form (else its base) and the head's
    /// word, inflecting by the head: `rauta` + `malmi|kimpale/48` is "rautamalmikimpale".
    fn head(&self, phrase: &Phrase, lex: &dyn Lexicon) -> Inflectable {
        let made = phrase.mods.iter().find_map(|m| match m {
            Modifier::Made(Word::Id(id)) => lex.word(id),
            _ => None,
        });
        match (&phrase.head, made) {
            (Word::Id(id), Some(material)) => match lex.word(id) {
                Some(mut w) if w.forms.get("made").map(String::as_str) == Some("compound") => {
                    let front = (material.forms.get("compound").cloned())
                        .unwrap_or_else(|| Entry::written(&material.base));
                    w.base = format!("{front}|{}", w.base);
                    Inflectable::lex(&w)
                }
                _ => self.word(&phrase.head, lex),
            },
            _ => self.word(&phrase.head, lex),
        }
    }

    /// The count as a numeral in `case`, `plural` for a word with no singular: a word up to
    /// `number_words` (and 19), else digits.
    fn count(&self, n: u32, case: Case, plural: bool, reg: &Register) -> String {
        let word = if plural {
            plural_numeral(n, case)
        } else {
            numeral(n, case)
        };
        if n <= self.number_words
            && let Some(word) = word
        {
            return reg.word(&word).to_string();
        }
        n.to_string()
    }

    /// The phrase's words in a case and number: [genitive qualifiers] [adjectives, materials,
    /// and parts] [what it is made of] head [, jossa lukee X] [(notes)] [, base]; the possessive
    /// suffix on the head alone. A word with no singular (`plural_only`) is plural whatever the
    /// number; a word plural in meaning (`many`) is plural unless counted.
    #[allow(clippy::too_many_arguments)]
    fn assemble(
        &self,
        phrase: &Phrase,
        head: &Inflectable,
        number: Number,
        case: Case,
        poss: Option<Possessive>,
        lex: &dyn Lexicon,
        reg: &Register,
    ) -> String {
        let (many, plural_only) = self.plurality(phrase, lex);
        let plural = match number {
            Number::Plural => true,
            Number::Singular => many || plural_only,
            Number::Counted => plural_only,
        };
        let mut front: Vec<String> = Vec::new();
        let mut adjectives: Vec<String> = Vec::new();
        let mut made: Vec<String> = Vec::new();
        let mut after: Vec<String> = Vec::new();
        for modifier in &phrase.mods {
            match modifier {
                Modifier::Adjective(w) | Modifier::Material(w) => {
                    adjectives.push(self.word(w, lex).form(plural, case, None));
                }
                Modifier::Part { material, part } => {
                    let compound = Inflectable::part(material, part, lex);
                    adjectives.push(compound.form(plural, case, None));
                }
                Modifier::Made(w) => {
                    let material = self.word(w, lex);
                    // Not the material the head's word already says ("pitkämiekka" is steel), nor
                    // one joined to it ("rautamalmikimpale", `Fi::head`).
                    let compound = head.forms.get("made").map(String::as_str) == Some("compound");
                    if !compound && head.forms.get("material") != Some(&material.fallback) {
                        made.push(material.form(plural, case, None));
                    }
                }
                Modifier::Of(w) => front.push(self.word(w, lex).form(false, Case::Genitive, None)),
                // A wand's, rod's, or potion's label is a word ("tamminen", "kuohuva"): an
                // agreeing adjective, as a colour is.
                Modifier::Label(w @ Word::Id(_)) => {
                    adjectives.push(self.word(w, lex).form(plural, case, None));
                }
                Modifier::Label(w) => {
                    let which = if plural { "joissa" } else { "jossa" };
                    after.push(format!(", {which} lukee {}", self.word(w, lex).fallback));
                }
            }
        }
        for note in &phrase.notes {
            after.push(match note {
                Note::Tags(tags) => {
                    let tags: Vec<String> = (tags.iter())
                        .map(|w| self.word(w, lex).form(false, Case::Nominative, None))
                        .collect();
                    format!("({})", tags.join(", "))
                }
                Note::Stolen(from) => format!("(varastettu: {})", self.word(from, lex).fallback),
                Note::Charges(0) => "(tyhjä)".to_string(),
                Note::Charges(1) => "(1 lataus)".to_string(),
                Note::Charges(n) => format!("({n} latausta)"),
                Note::Base(base) => {
                    let form = form_name(false, case, None);
                    let base = self.phrase(base, &form, lex, reg).unwrap_or_default();
                    format!(", {base}")
                }
            });
        }
        let head = head.form(plural, case, poss);
        let mut out = spaced(
            (front.iter().chain(&adjectives).chain(&made))
                .map(String::as_str)
                .chain(core::iter::once(head.as_str())),
        );
        for part in after {
            if part.starts_with(',') {
                out.push_str(&part);
            } else {
                out.push(' ');
                out.push_str(&part);
            }
        }
        out
    }

    /// Whether the head is plural in meaning (`many`: "liekit") and whether it has no singular
    /// (`plural_only`: "sakset").
    fn plurality(&self, phrase: &Phrase, lex: &dyn Lexicon) -> (bool, bool) {
        match &phrase.head {
            Word::Id(id) => lex
                .word(id)
                .map_or((false, false), |w| (w.many, w.fi.plural_only)),
            Word::Literal(_) => (false, false),
        }
    }

    /// Whose it is: the owner's genitive before the phrase ("peikon "), or, for `You`, no
    /// word and the possessive suffix `-si` on the head ("pitkämiekkasi").
    fn owner(
        &self,
        phrase: &Phrase,
        lex: &dyn Lexicon,
        reg: &Register,
    ) -> (String, Option<Possessive>) {
        match phrase.owner.as_deref() {
            None => (String::new(), None),
            Some(owner) if owner.person == Person::You => {
                (String::new(), Some(Possessive::SecondSingular))
            }
            Some(owner) => {
                let genitive = self.phrase(owner, "gen", lex, reg).unwrap_or_default();
                (format!("{genitive} "), None)
            }
        }
    }

    /// A phrase of several in a singular case: the numeral in that case and the words in the
    /// singular partitive after a nominative numeral, else in the case (`kolme nuolta`,
    /// `kolmeen nuoleen`, `12 nuolta`, `kolme liekkiä`). A word with no singular takes the
    /// plural numeral, agreeing in every case (`kolmet sakset`, `kolmia saksia`, `13 sakset`);
    /// zero is the plain numeral and the plural partitive (`nolla saksia`).
    fn counted(
        &self,
        phrase: &Phrase,
        head: &Inflectable,
        case: Case,
        poss: Option<Possessive>,
        lex: &dyn Lexicon,
        reg: &Register,
    ) -> String {
        let plural = phrase.count != 0 && self.plurality(phrase, lex).1;
        let noun_case = if case == Case::Nominative && !plural {
            Case::Partitive
        } else {
            case
        };
        let numeral = self.count(phrase.count, case, plural, reg);
        let words = self.assemble(phrase, head, Number::Counted, noun_case, poss, lex, reg);
        format!("{numeral} {words}")
    }
}

impl Morphology for Fi {
    fn forms(&self) -> Vec<String> {
        Form::all()
    }

    fn phrase(
        &self,
        phrase: &Phrase,
        form: &str,
        lex: &dyn Lexicon,
        reg: &Register,
    ) -> Result<String, FormError> {
        let form = if form == LOC {
            local_case(&phrase.head, lex)
        } else {
            form
        };
        let form = Form::parse(form).ok_or_else(|| FormError::UnknownForm(form.to_string()))?;
        let head = self.head(phrase, lex);
        let proper = phrase.proper
            || matches!(&phrase.head, Word::Id(id) if lex.word(id).is_some_and(|w| w.proper));
        let several = phrase.count != 1 && !proper;
        if phrase.person == Person::You {
            return Ok(match form {
                Form::Num => self.number(i64::from(phrase.count), "num", reg),
                Form::Ord => self.number(i64::from(phrase.count), "ord", reg),
                Form::Case { case, .. } => reg.word(you(case)).to_string(),
                Form::Acc { .. } => reg.word(YOU_ACC).to_string(),
                Form::Bare => reg.word(you(Case::Nominative)).to_string(),
            });
        }
        let (owner, owned) = self.owner(phrase, lex, reg);
        // Several in a plain case: the plural, no numeral (English's `the`: "nuoliin").
        let number = if several {
            Number::Plural
        } else {
            Number::Singular
        };
        let words = match form {
            Form::Num => return Ok(self.number(i64::from(phrase.count), "num", reg)),
            Form::Ord => return Ok(self.number(i64::from(phrase.count), "ord", reg)),
            Form::Bare => self.assemble(phrase, &head, number, Case::Nominative, owned, lex, reg),
            // A counted case: the numeral and the words after it ("kolme nuolta", "kolmeen
            // nuoleen"); one thing as the plain case.
            Form::Case {
                counted: true,
                case,
                poss,
                ..
            } if several => self.counted(phrase, &head, case, poss.or(owned), lex, reg),
            Form::Case {
                plural, case, poss, ..
            } => {
                let number = if plural { Number::Plural } else { number };
                self.assemble(phrase, &head, number, case, poss.or(owned), lex, reg)
            }
            // The total object: several are the plural nominative ("nuolet", "sakset"), or
            // counted the numeral and the partitive ("kolme nuolta", "kolmet sakset"); one
            // thing the genitive ("tikarin", "tikarisi"), unless the word is plural ("liekit",
            // "sakset"), whose total object is the nominative.
            Form::Acc {
                counted: true,
                poss,
                ..
            } if several => self.counted(phrase, &head, Case::Nominative, poss.or(owned), lex, reg),
            Form::Acc { poss, .. } if several => self.assemble(
                phrase,
                &head,
                Number::Plural,
                Case::Nominative,
                poss.or(owned),
                lex,
                reg,
            ),
            Form::Acc {
                plural: true, poss, ..
            } => self.assemble(
                phrase,
                &head,
                Number::Plural,
                Case::Nominative,
                poss.or(owned),
                lex,
                reg,
            ),
            Form::Acc { poss, .. } => {
                let (many, plural_only) = self.plurality(phrase, lex);
                let case = if many || plural_only {
                    Case::Nominative
                } else {
                    Case::Genitive
                };
                self.assemble(
                    phrase,
                    &head,
                    Number::Singular,
                    case,
                    poss.or(owned),
                    lex,
                    reg,
                )
            }
        };
        Ok(owner + &words)
    }

    /// Plural as a plain form says it: several (not a name), a word with no singular
    /// ("sakset"), or one plural in meaning ("liekit"), so "Saappaasi kastuvat".
    fn plural(&self, phrase: &Phrase, lex: &dyn Lexicon) -> bool {
        if phrase.person == Person::You {
            return false;
        }
        let proper = phrase.proper
            || matches!(&phrase.head, Word::Id(id) if lex.word(id).is_some_and(|w| w.proper));
        let (many, plural_only) = self.plurality(phrase, lex);
        (phrase.count != 1 && !proper) || plural_only || many
    }

    fn number(&self, n: i64, form: &str, reg: &Register) -> String {
        match form {
            "num" => match u32::try_from(n) {
                Ok(small) if small <= self.number_words => match numeral(small, Case::Nominative) {
                    Some(word) => reg.word(&word).to_string(),
                    None => n.to_string(),
                },
                _ => n.to_string(),
            },
            "ord" => match u32::try_from(n) {
                Ok(small) if small <= self.number_words => match ordinal(small) {
                    Some(word) => reg.word(word).to_string(),
                    None => format!("{n}."),
                },
                _ => format!("{n}."),
            },
            _ => n.to_string(),
        }
    }

    fn list(&self, items: &[String], conj: Conj) -> String {
        let word = match conj {
            Conj::And => "ja",
            Conj::Or => "tai",
        };
        match items.split_last() {
            None => String::new(),
            Some((only, [])) => only.clone(),
            Some((last, rest)) => format!("{} {word} {last}", rest.join(", ")),
        }
    }

    fn parse_word(&self, entry: &str) -> Result<(), ParseError> {
        Entry::parse(entry).map(|_| ()).map_err(|reason| {
            let mut reason = reason.to_string();
            // A class the crate leaves out is spelled out in the lexicon instead.
            if reason.ends_with("not implemented") {
                reason.push_str(": spell its forms out with `forms`");
            }
            ParseError::new(entry, reason)
        })
    }

    /// Uninflected, its last word without its class ("lohi|käärme/8": "lohi|käärme"); a "-nen"
    /// word (class 38) by its stem ("kärmäläinen/38": "kärmäläis").
    fn first_part(&self, entry: &str) -> String {
        match entry.rfind('/') {
            Some(at) if !entry[at..].contains(' ') => {
                let (word, class) = (&entry[..at], &entry[at + 1..]);
                (word.strip_suffix("nen").filter(|_| class == "38"))
                    .map_or_else(|| word.to_string(), |stem| [stem, "s"].concat())
            }
            _ => entry.to_string(),
        }
    }
}
