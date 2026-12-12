//! A noun phrase as the reader is to hear it: a head word (a lexicon id or a literal), tagged
//! modifiers, a count, and features. Built where the message is said and kept by value, so it
//! reads the same later (after it is stored and loaded, in another language); each language's
//! [`crate::Morphology`] orders and inflects it.

use crate::plural::PluralRules;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// A thing or a creature, as the reader is to hear of it.
///
/// Its fields are public to read and to change, but it is built with its constructors
/// ([`Phrase::id`], [`Phrase::literal`], [`Phrase::definite`]) and builders, never as a struct
/// literal: it grows a field when a language needs one, without a breaking change.
///
/// ```
/// use ascmearc_lang::{Language, LexWord, MapLexicon, Modifier, Person, Phrase, Word};
///
/// let words = MapLexicon::default()
///     .with("sword", LexWord::new("long sword"))
///     .with("sharp", LexWord::new("sharp"))
///     .with("troll", LexWord::new("troll"));
/// let english = Language::default();
/// let sword = Phrase::id("sword").with(Modifier::Adjective(Word::id("sharp")));
/// assert_eq!(english.phrase(&sword, "a", &words), "a sharp long sword");
/// assert_eq!(english.phrase(&sword.clone().count(3), "the", &words), "the sharp long swords");
///
/// let trolls = sword.clone().owned_by(Phrase::id("troll"));
/// assert_eq!(english.phrase(&trolls, "the", &words), "the troll's sharp long sword");
/// let yours = sword.owned_by(Phrase::literal("Hild").person(Person::You));
/// assert_eq!(english.phrase(&yours, "The", &words), "Your sharp long sword");
/// ```
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Phrase {
    /// The word it is about: a lexicon id (`object:long_sword`) or a literal name (`Hild`).
    pub head: Word,
    /// In English order; each language reorders.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub mods: Vec<Modifier>,
    /// 1 for one; the language says "12", "twelve", or a plural.
    #[cfg_attr(feature = "serde", serde(default = "one"))]
    pub count: u32,
    /// Said without an article, capitalized as written.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "core::ops::Not::not")
    )]
    pub proper: bool,
    /// A proper name of one thing that takes the definite article where a sentence needs an
    /// article (`the` and `a`), and none in a list (`bare` and `counted`): "Grim Bite" ("You pick
    /// up the Grim Bite", a list's "Grim Bite"), as English says "the Hague". A language without
    /// articles says it as any proper name.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "core::ops::Not::not")
    )]
    pub definite: bool,
    /// The reader ("you") or anyone else: pronouns and verb agreement follow it.
    #[cfg_attr(feature = "serde", serde(default))]
    pub person: Person,
    /// The natural gender of what it speaks of, for pronouns and gendered variants.
    #[cfg_attr(feature = "serde", serde(default))]
    pub gender: Gender,
    /// What the language says after the head: "(magic, cursed)", "(7 charges)", what a named
    /// thing is (", a long sword").
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub notes: Vec<Note>,
    /// Whose it is, said in place of the article: "your wolf" (the reader's), "the goblin's long
    /// sword", "Snel's spear".
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub owner: Option<Box<Phrase>>,
}

#[cfg(feature = "serde")]
fn one() -> u32 {
    1
}

impl Phrase {
    /// One thing by its lexicon id, in the third person.
    pub fn id(id: impl Into<String>) -> Self {
        Self::of(Word::Id(id.into()))
    }

    /// A proper name by value: a person's, a named thing's.
    pub fn literal(name: impl Into<String>) -> Self {
        Self {
            proper: true,
            ..Self::of(Word::Literal(name.into()))
        }
    }

    /// A proper name said with "the" in a sentence and bare in a list (the `definite` field).
    pub fn definite(name: impl Into<String>) -> Self {
        Self {
            definite: true,
            ..Self::literal(name)
        }
    }

    fn of(head: Word) -> Self {
        Self {
            head,
            mods: Vec::new(),
            count: 1,
            proper: false,
            definite: false,
            person: Person::Third,
            gender: Gender::Neuter,
            notes: Vec::new(),
            owner: None,
        }
    }

    /// This phrase counting `count` things.
    pub fn count(mut self, count: u32) -> Self {
        self.count = count;
        self
    }

    /// This phrase in `person`.
    pub fn person(mut self, person: Person) -> Self {
        self.person = person;
        self
    }

    /// This phrase of `gender`.
    pub fn gender(mut self, gender: Gender) -> Self {
        self.gender = gender;
        self
    }

    /// This phrase as a proper name ([`Phrase::proper`]) or not.
    pub fn proper(mut self, proper: bool) -> Self {
        self.proper = proper;
        self
    }

    /// This phrase with one more modifier, after the ones it has.
    pub fn with(mut self, modifier: Modifier) -> Self {
        self.mods.push(modifier);
        self
    }

    /// A note of one tag, a lexicon word: "(magic)", "(lit)".
    pub fn note(mut self, tag: Word) -> Self {
        self.notes.push(Note::Tags(vec![tag]));
        self
    }

    /// This phrase with one more note, after the ones it has.
    pub fn with_note(mut self, note: Note) -> Self {
        self.notes.push(note);
        self
    }

    /// Whose it is: `owner` said in its possessive in place of the article.
    pub fn owned_by(mut self, owner: Phrase) -> Self {
        self.owner = Some(Box::new(owner));
        self
    }

    /// The same without its notes: what a thing is called in a title ("Grim Bite", "long
    /// sword"), where what follows its name is not said.
    pub fn without_notes(mut self) -> Self {
        self.notes.clear();
        self
    }

    /// The value of a feature a template's variants select on: `person` (`you`/`other`),
    /// `number` (the count's plural category under `plurals`: `one`, `few`, `other`, …),
    /// `gender` (`male`/`female`/`other`/`neuter`).
    pub fn feature(&self, feature: &str, plurals: &PluralRules) -> Option<&'static str> {
        match feature {
            "person" => Some(match self.person {
                Person::You => "you",
                Person::Third => "other",
            }),
            "number" => Some(plurals.category(i64::from(self.count)).name()),
            "gender" => Some(self.gender.name()),
            _ => None,
        }
    }
}

/// A head word or a modifier's word.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Word {
    /// A lexicon id: `object:long_sword`, `creature:goblin`, `affix:flaming`, `colour:red`.
    Id(String),
    /// A name by value: "Hild", "Grim Bite", "ZUNBAR".
    Literal(String),
}

impl Word {
    /// A word by its lexicon id.
    pub fn id(id: impl Into<String>) -> Self {
        Self::Id(id.into())
    }

    /// A word by value, said as written.
    pub fn literal(text: impl Into<String>) -> Self {
        Self::Literal(text.into())
    }
}

/// A tagged modifier of the head.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Modifier {
    /// "Sharp", "flaming", "Fine".
    Adjective(Word),
    /// A genitive-like qualifier: "of the Bear" (en, after the head) / "karhun" (fi, first).
    Of(Word),
    /// A label the thing bears, "labelled ZUNBAR": the language's label pattern around the
    /// word.
    Label(Word),
    /// A material said before the head: "iron scrap", "steel ingot"; with [`Modifier::Made`],
    /// a notable material the thing is made with ("gold and ruby amulet").
    Material(Word),
    /// A notable part, by its material and its part: "emerald-pommelled" (`en` writes the
    /// material and the part's adjective), a compound adjective in `fi`.
    Part {
        /// What the part is made of: "emerald".
        material: Word,
        /// The part: "pommel".
        part: Word,
    },
    /// What a thing is made of, its main material: the language names it from the head word's
    /// written name and the material that name is written for (the lexicon's `written` and
    /// `material` forms: "bronze long sword", "bronze helm" for "iron helm"), joining its notable
    /// materials ([`Modifier::Material`], [`Modifier::Part`]) as it does.
    Made(Word),
}

/// Who a phrase speaks of: the reader ("you") or anyone else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Person {
    /// The reader: "you", "your".
    You,
    /// Anyone or anything else.
    #[default]
    Third,
}

/// Who the phrase speaks of is, for pronouns and gendered variants: the referent's natural gender,
/// `Neuter` for things. Not a word's grammatical gender, which each language declares for itself
/// (a lexicon word's [`crate::LexWord::gender`], an open set of names: `generic`'s `m` and `f`); a
/// language that finds no grammatical gender for a word uses this one's name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Gender {
    /// "He".
    Male,
    /// "She".
    Female,
    /// A person of neither: "they".
    Other,
    /// A thing: "it".
    #[default]
    Neuter,
}

impl Gender {
    /// The feature value and the lexicon key: `male`, `female`, `other`, `neuter`.
    pub fn name(self) -> &'static str {
        match self {
            Gender::Male => "male",
            Gender::Female => "female",
            Gender::Other => "other",
            Gender::Neuter => "neuter",
        }
    }
}

/// What is said after the head.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Note {
    /// Short words said together, in parentheses in `en`: `tag:magic` and `tag:cursed`
    /// "(magic, cursed)", `tag:lit` "(lit)". Each a lexicon word (or a literal, as written) the
    /// language says in its base form.
    Tags(Vec<Word>),
    /// The charges (uses) a thing has left: "(7 charges)", "(1 charge)", "(empty)".
    Charges(u32),
    /// What a named thing is, counted (", a long sword").
    Base(Box<Phrase>),
}

#[cfg(all(test, feature = "toml"))]
mod tests {
    use super::*;

    #[test]
    fn a_phrase_knows_its_features() {
        let rules = PluralRules::default();
        let goblins = Phrase::id("creature:goblin").count(3).gender(Gender::Male);
        assert_eq!(goblins.feature("number", &rules), Some("other"));
        assert_eq!(goblins.feature("person", &rules), Some("other"));
        assert_eq!(goblins.feature("gender", &rules), Some("male"));
        assert_eq!(goblins.feature("case", &rules), None);
        let you = Phrase::literal("Hild").person(Person::You);
        assert!(you.proper);
        assert_eq!(you.feature("person", &rules), Some("you"));
        assert_eq!(you.feature("number", &rules), Some("one"));
        let few = PluralRules::default()
            .with(crate::Category::Few, "n = 2..4")
            .expect("parses");
        assert_eq!(goblins.feature("number", &few), Some("few"));
    }

    #[test]
    fn a_phrase_serializes_without_its_defaults() {
        let plain = Phrase::id("object:arrow");
        let text = toml::to_string(&plain).expect("serializes");
        assert!(!text.contains("mods"), "{text}");
        assert!(!text.contains("proper"), "{text}");
        let back: Phrase = toml::from_str(&text).expect("parses");
        assert_eq!(back, plain);
        let dressed = Phrase::id("object:long_sword")
            .with(Modifier::Adjective(Word::id("affix:flaming")))
            .with(Modifier::Of(Word::id("affix:of_the_bear")))
            .note(Word::literal("cursed"))
            .with_note(Note::Charges(3))
            .with_note(Note::Base(Box::new(Phrase::id("object:dagger"))))
            .owned_by(Phrase::literal("Hild").person(Person::You))
            .count(2);
        let text = toml::to_string(&dressed).expect("serializes");
        let back: Phrase = toml::from_str(&text).expect("parses");
        assert_eq!(back, dressed);
    }
}
