//! A language's `lang.toml`: its name, its morphology module, its fallback, the number-word limit,
//! its registers, and for `generic` the declared grammar. The reader (`parse`, the `toml`
//! feature) takes `&str`: where the file comes from (embedded, read from disk) is the program's.
//! Keys the reader does not know are left to the program, which may read the same file for its
//! own. Without the reader, a program builds a [`LangFile`] itself ([`LangFile::new`]) or reads
//! one in a format of its own (the `serde` feature).

use crate::morphology::generic::GenericSpec;
use crate::plural::PluralRules;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::string::ToString;
use core::fmt;

/// A language file or a template file that cannot be read, or a language that cannot be made from
/// one.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LangError {
    /// A file that is not well-formed: not TOML, or an entry of the wrong shape. `file` is the
    /// file or part at fault (`lang.toml`, a template file's prefix, `lexicon`); `message` says
    /// why, as the reader found it.
    Parse {
        /// The file or part at fault.
        file: String,
        /// Why, as the reader found it.
        message: String,
    },
    /// `lang.toml`'s `morphology` names a module the loader has none for
    /// ([`crate::Morphologies`]).
    UnknownMorphology(String),
    /// `morphology = "generic"` without the `[generic]` table that declares its forms.
    NoGenericTable,
}

impl LangError {
    /// A file that does not parse: the file or part at fault, and why.
    pub fn parse(file: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Parse {
            file: file.into(),
            message: message.into(),
        }
    }

    /// The file or part at fault: `lang.toml` for the language's own errors.
    pub fn file(&self) -> &str {
        match self {
            LangError::Parse { file, .. } => file,
            LangError::UnknownMorphology(_) | LangError::NoGenericTable => "lang.toml",
        }
    }

    /// What is wrong, without the file ([`LangError::file`]): a loader that knows the file's
    /// path says it with that instead.
    pub fn message(&self) -> String {
        match self {
            LangError::Parse { message, .. } => message.clone(),
            LangError::UnknownMorphology(name) => format!("morphology `{name}` has no module"),
            LangError::NoGenericTable => {
                "morphology = \"generic\" needs a [generic] table declaring the forms".to_string()
            }
        }
    }
}

impl fmt::Display for LangError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file(), self.message())
    }
}

impl core::error::Error for LangError {}

/// `lang.toml`, as read. Its fields are public to read and to set; it grows a field when the file
/// grows a key, so it is built with [`LangFile::new`] (or read), never written out whole.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[non_exhaustive]
pub struct LangFile {
    /// The language's name in its own language ("suomi"), for a program to show.
    pub name: String,
    /// The language's code (`fi`), by which a fallback names it.
    pub code: String,
    /// The morphology module by name: `en`, `fi`, or `generic` (then `[generic]` below), or one
    /// a program registers ([`crate::Morphologies`]).
    pub morphology: String,
    /// The language whose template is used where this one has none or fails; the chain ends at
    /// English.
    #[cfg_attr(feature = "serde", serde(default))]
    pub fallback: Option<String>,
    /// Counts said in words up to this; digits beyond.
    #[cfg_attr(feature = "serde", serde(default = "default_number_words"))]
    pub number_words: u32,
    /// `[plurals]`: the condition of each plural category but `other`, in CLDR's syntax
    /// (`two = "n = 2"`; [`crate::plural`]); without the table,
    /// `one` for 1 and `other` for every other count.
    #[cfg_attr(feature = "serde", serde(default))]
    pub plurals: PluralRules,
    /// `[registers.<name>]`: function-word overrides per register ([`crate::register`]).
    #[cfg_attr(feature = "serde", serde(default))]
    pub registers: BTreeMap<String, BTreeMap<String, String>>,
    /// The declared grammar of a `generic` language.
    #[cfg_attr(feature = "serde", serde(default))]
    pub generic: Option<GenericSpec>,
}

impl LangFile {
    /// A file of its three required keys, every other at its default: no fallback, the default
    /// number-word limit, the default plural rules (`one` and `other`), no registers, no
    /// `[generic]` table.
    pub fn new(
        name: impl Into<String>,
        code: impl Into<String>,
        morphology: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            code: code.into(),
            morphology: morphology.into(),
            fallback: None,
            number_words: default_number_words(),
            plurals: PluralRules::default(),
            registers: BTreeMap::new(),
            generic: None,
        }
    }
}

pub(crate) fn default_number_words() -> u32 {
    12
}

/// Reads a `lang.toml`.
#[cfg(feature = "toml")]
pub fn parse(text: &str) -> Result<LangFile, LangError> {
    let file: LangFile =
        toml::from_str(text).map_err(|e| LangError::parse("lang.toml", e.message()))?;
    if file.morphology == "generic" && file.generic.is_none() {
        return Err(LangError::NoGenericTable);
    }
    Ok(file)
}

#[cfg(all(test, feature = "toml"))]
mod tests {
    use super::*;

    #[test]
    fn a_minimal_file_takes_the_defaults() {
        let file = parse("name = \"English\"\ncode = \"en\"\nmorphology = \"en\"\n").expect("ok");
        assert_eq!(file, LangFile::new("English", "en", "en"));
        assert_eq!(file.fallback, None);
        assert_eq!(file.number_words, 12);
        assert!(file.registers.is_empty());
        assert!(file.generic.is_none());
        assert_eq!(file.plurals, crate::PluralRules::default());
    }

    #[test]
    fn the_plural_rules_are_the_table_and_a_bad_one_is_refused() {
        use crate::Category;
        let file = parse(
            "name = \"x\"\ncode = \"x\"\nmorphology = \"en\"\n\
             [plurals]\none = \"n = 1\"\nfew = \"n % 10 = 2..4\"\n",
        )
        .expect("ok");
        assert_eq!(
            file.plurals.categories(),
            [Category::One, Category::Few, Category::Other]
        );
        assert_eq!(file.plurals.category(23), Category::Few);
        let error = parse(
            "name = \"x\"\ncode = \"x\"\nmorphology = \"en\"\n[plurals]\nfew = \"n = 2..\"\n",
        )
        .expect_err("malformed");
        assert_eq!(error.file(), "lang.toml");
        assert!(error.to_string().contains("n = 2.."), "{error}");
    }

    #[test]
    fn a_full_file_reads_every_table() {
        let file = parse(
            r#"
name = "suomi"
code = "fi"
morphology = "fi"
fallback = "en"
repeat = " (x{n})"      # a key the reader does not know is the program's
number_words = 10

[registers.standard]
[registers.savo]
"minä" = "mie"          # a key with a letter outside ASCII is quoted (TOML)
"#,
        )
        .expect("ok");
        assert_eq!(file.fallback.as_deref(), Some("en"));
        assert_eq!(file.number_words, 10);
        assert_eq!(file.registers.len(), 2);
        assert_eq!(file.registers["savo"]["minä"], "mie");
    }

    #[test]
    fn a_generic_language_must_declare_its_forms() {
        let error =
            parse("name = \"x\"\ncode = \"x\"\nmorphology = \"generic\"\n").expect_err("no table");
        assert_eq!(error, LangError::NoGenericTable);
        assert!(error.to_string().contains("[generic]"), "{error}");
        let error = parse("name = \"x\"\n").expect_err("missing fields");
        assert_eq!(error.file(), "lang.toml");
        assert!(error.to_string().contains("code"), "{error}");
    }
}
