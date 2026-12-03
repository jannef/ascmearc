//! The lexicon: what a language knows about a word by its id. A program gives the renderer the
//! words it has (its own data, through its own [`Lexicon`]); a language adds its own words over
//! them by id ([`Layered`]), so a word the translation lacks is said as the program's data writes
//! it. [`MapLexicon`] is a lexicon in a map, built in code or read from a lexicon file.

#[cfg(feature = "toml")]
use crate::lang::LangError;
use alloc::collections::BTreeMap;
use alloc::string::String;
#[cfg(feature = "toml")]
use alloc::string::ToString;
use ascmearc_fi::Harmony;

/// What the lexicon says of one word. Its fields are public to read and to change; it is built
/// with [`LexWord::new`] and the builders, since it grows a field when a language needs one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct LexWord {
    /// The base form (lemma): `en` "long sword"; `fi` "pitkä|miekka/9*A"; `generic` the first
    /// declared form.
    pub base: String,
    /// Explicit forms by name; they override whatever the morphology would generate
    /// (`plural = "wolves"`, `par = "hiittä"`), and for `generic` are all the forms there are.
    pub forms: BTreeMap<String, String>,
    /// A name said without an article, kept as written.
    pub proper: bool,
    /// The grammatical gender for languages that have one (`generic`'s article tables).
    pub gender: Option<String>,
    /// A plural noun though it names one thing ("flames", "shards"): a verb agrees with it in the
    /// plural. English's, from the content; plural in meaning only (`fi` counts it as any noun:
    /// "kolme liekkiä").
    pub many: bool,
    /// What only the `fi` morphology reads; every other language ignores it.
    pub fi: FiWord,
}

/// What a lexicon word says for Finnish alone ([`LexWord::fi`]): kept apart from the fields every
/// language reads, so a language's own grows here, not in [`LexWord`]'s shared part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct FiWord {
    /// Front or back vowels, overriding the vowel-harmony rule where it would misjudge a loan
    /// word (`oliivi|öljy/1` with `harmony = "back"`); `None`: the rule decides.
    pub harmony: Option<Harmony>,
    /// A word with no singular (a plurale tantum: `sakset`, `housut`, `häät`): plural in every
    /// case, counted with the plural numeral ("kolmet sakset"). Independent of [`LexWord::many`].
    pub plural_only: bool,
}

impl LexWord {
    /// A word by its base form, with nothing else said of it.
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            base: base.into(),
            ..Self::default()
        }
    }

    /// This word with an explicit form by name, which the morphology then gives as written.
    pub fn form(mut self, name: impl Into<String>, form: impl Into<String>) -> Self {
        self.forms.insert(name.into(), form.into());
        self
    }

    /// This word as a name ([`LexWord::proper`]) or not.
    pub fn proper(mut self, proper: bool) -> Self {
        self.proper = proper;
        self
    }

    /// This word with a grammatical gender ([`LexWord::gender`]).
    pub fn gender(mut self, gender: impl Into<String>) -> Self {
        self.gender = Some(gender.into());
        self
    }

    /// `fi`: the vowel series every word of the entry takes ([`FiWord::harmony`]).
    pub fn harmony(mut self, harmony: Harmony) -> Self {
        self.fi.harmony = Some(harmony);
        self
    }

    /// This word as plural in meaning ([`LexWord::many`]) or not.
    pub fn many(mut self, many: bool) -> Self {
        self.many = many;
        self
    }

    /// `fi`: a word with no singular ([`FiWord::plural_only`]).
    pub fn plural_only(mut self, plural_only: bool) -> Self {
        self.fi.plural_only = plural_only;
        self
    }
}

/// Words by id: a program's data is one lexicon, a language's own words another.
pub trait Lexicon {
    /// The word for `id` (`object:long_sword`), or None for an id the lexicon lacks (the
    /// renderer then writes `[object:long_sword]`).
    fn word(&self, id: &str) -> Option<LexWord>;
}

/// A lexicon that knows no word: every id renders as `[id]`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLexicon;

impl Lexicon for NoLexicon {
    fn word(&self, _id: &str) -> Option<LexWord> {
        None
    }
}

/// Words in a map, built in code ([`MapLexicon::insert`]) or read from a lexicon file
/// (`MapLexicon::parse`, the `toml` feature).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapLexicon {
    words: BTreeMap<String, LexWord>,
}

impl MapLexicon {
    /// Adds `word` as `id`; an id it has already takes the new word.
    pub fn insert(&mut self, id: impl Into<String>, word: LexWord) {
        self.words.insert(id.into(), word);
    }

    /// This lexicon with `word` as `id` ([`MapLexicon::insert`]).
    pub fn with(mut self, id: impl Into<String>, word: LexWord) -> Self {
        self.insert(id, word);
        self
    }

    /// Reads one lexicon file. Each entry is `id = "lemma"` or a table: `word` (the lemma, or
    /// for `generic` a table of forms, the first declared being the lemma), `forms` (explicit
    /// forms), `proper`, `gender`, `many` (a plural noun), `harmony` and `plural_only` (`fi`);
    /// `of` (a translation tool's stamp) is skipped.
    /// `prefix` is put before every id (`object:`), matching the data directory the file mirrors.
    #[cfg(feature = "toml")]
    pub fn parse(prefix: &str, text: &str) -> Result<Self, LangError> {
        let table: toml::Table =
            toml::from_str(text).map_err(|e| LangError::parse("lexicon", e.to_string()))?;
        let mut lexicon = Self::default();
        for (id, value) in table {
            let word = match value {
                toml::Value::String(base) => LexWord::new(base),
                toml::Value::Table(entry) => parse_entry(&id, &entry)?,
                other => {
                    return Err(LangError::parse(
                        "lexicon",
                        format!(
                            "`{id}`: a word is a string or a table, not {}",
                            other.type_str()
                        ),
                    ));
                }
            };
            lexicon.insert(format!("{prefix}{id}"), word);
        }
        Ok(lexicon)
    }

    /// The ids, in order.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.words.keys().map(String::as_str)
    }

    /// Adds another file's words; a repeated id takes the later one.
    pub fn extend(&mut self, other: MapLexicon) {
        self.words.extend(other.words);
    }

    /// The number of words.
    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// Whether it has no word.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
}

/// A language's own words over another lexicon (the program's): the word an id has in `own`,
/// else in `base`, so a word the translation lacks is said as `base` writes it ("goblin" in a
/// Finnish sentence, uninflected).
#[derive(Clone, Copy)]
pub struct Layered<'a> {
    /// The language's own words, looked up first.
    pub own: &'a MapLexicon,
    /// The words under them.
    pub base: &'a dyn Lexicon,
}

impl core::fmt::Debug for Layered<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Layered")
            .field("own", &self.own.len())
            .finish_non_exhaustive()
    }
}

impl Lexicon for Layered<'_> {
    fn word(&self, id: &str) -> Option<LexWord> {
        self.own.word(id).or_else(|| self.base.word(id))
    }
}

#[cfg(feature = "toml")]
fn parse_entry(id: &str, entry: &toml::Table) -> Result<LexWord, LangError> {
    let err = |m: String| LangError::parse("lexicon", format!("`{id}`: {m}"));
    let mut word = LexWord::default();
    match entry.get("word") {
        Some(toml::Value::String(base)) => word.base = base.clone(),
        Some(toml::Value::Table(forms)) => {
            for (name, form) in forms {
                let form = form
                    .as_str()
                    .ok_or_else(|| err(format!("form `{name}` is not a string")))?;
                if word.base.is_empty() {
                    word.base = form.to_string();
                }
                word.forms.insert(name.clone(), form.to_string());
            }
        }
        Some(_) => return Err(err("`word` is a string or a table of forms".into())),
        None => return Err(err("no `word`".into())),
    }
    if let Some(forms) = entry.get("forms") {
        let forms = forms
            .as_table()
            .ok_or_else(|| err("`forms` is a table".into()))?;
        for (name, form) in forms {
            let form = form
                .as_str()
                .ok_or_else(|| err(format!("form `{name}` is not a string")))?;
            word.forms.insert(name.clone(), form.to_string());
        }
    }
    word.proper = entry
        .get("proper")
        .and_then(toml::Value::as_bool)
        .unwrap_or(false);
    word.many = entry
        .get("many")
        .and_then(toml::Value::as_bool)
        .unwrap_or(false);
    word.fi.plural_only = entry
        .get("plural_only")
        .and_then(toml::Value::as_bool)
        .unwrap_or(false);
    word.gender = entry
        .get("gender")
        .and_then(toml::Value::as_str)
        .map(str::to_string);
    if let Some(harmony) = entry.get("harmony") {
        match harmony.as_str() {
            Some("front") => word.fi.harmony = Some(Harmony::Front),
            Some("back") => word.fi.harmony = Some(Harmony::Back),
            _ => return Err(err("`harmony` is \"front\" or \"back\"".into())),
        }
    }
    Ok(word)
}

impl Lexicon for MapLexicon {
    fn word(&self, id: &str) -> Option<LexWord> {
        self.words.get(id).cloned()
    }
}

impl<L: Lexicon + ?Sized> Lexicon for &L {
    fn word(&self, id: &str) -> Option<LexWord> {
        (**self).word(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(feature = "toml")]
    fn a_lexicon_file_gives_lemmas_forms_and_features() {
        let lexicon = MapLexicon::parse(
            "object:",
            r#"
arrow = "arrow"
wolf = { of = "22c8d9", word = "wolf", forms = { plural = "wolves" } }
sword = { word = { nom = "espada", pl = "espadas" }, gender = "f" }
"Black Wystan" = { word = "Black Wystan", proper = true }
flames = { word = "flames", many = true }
scissors = { word = "saksi/7", plural_only = true }
"#,
        )
        .expect("parses");
        assert_eq!(lexicon.word("object:arrow"), Some(LexWord::new("arrow")));
        let wolf = lexicon.word("object:wolf").expect("wolf");
        assert_eq!(wolf.forms.get("plural").map(String::as_str), Some("wolves"));
        let sword = lexicon.word("object:sword").expect("sword");
        assert_eq!(sword.base, "espada", "the first declared form is the lemma");
        assert_eq!(sword.gender.as_deref(), Some("f"));
        assert!(
            lexicon
                .word("object:Black Wystan")
                .is_some_and(|w| w.proper)
        );
        assert!(lexicon.word("object:flames").is_some_and(|w| w.many));
        let scissors = lexicon.word("object:scissors").expect("scissors");
        assert!(scissors.fi.plural_only && !scissors.many);
        assert_eq!(lexicon.word("creature:wolf"), None);
        assert_eq!(NoLexicon.word("object:arrow"), None);
    }

    #[test]
    fn a_layered_lexicon_takes_its_own_word_first() {
        let own = MapLexicon::default().with("object:arrow", LexWord::new("nuoli/26"));
        let base = MapLexicon::default()
            .with("object:arrow", LexWord::new("arrow"))
            .with("object:bow", LexWord::new("bow"));
        let layered = Layered {
            own: &own,
            base: &base,
        };
        assert_eq!(layered.word("object:arrow"), Some(LexWord::new("nuoli/26")));
        assert_eq!(layered.word("object:bow"), Some(LexWord::new("bow")));
        assert_eq!(layered.word("object:axe"), None);
    }

    #[test]
    #[cfg(feature = "toml")]
    fn a_bad_entry_is_refused_with_its_id() {
        for (bad, says) in [
            ("x = 3", "a string or a table"),
            ("x = { proper = true }", "no `word`"),
            ("x = { word = 3 }", "a string or a table of forms"),
            (
                "x = { word = \"a\", forms = { pl = 1 } }",
                "`pl` is not a string",
            ),
            ("x = ", ""),
        ] {
            let error = MapLexicon::parse("", bad).expect_err(bad);
            assert!(error.to_string().contains(says), "{bad}: {error}");
        }
    }
}
