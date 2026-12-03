//! Registers: a dialect inside a language. A register is a table of function-word overrides from
//! `lang.toml` (`[registers.irish] the = "th'"`), applied only to the words the renderer inserts
//! (an article, a pronoun, a possessive, a number word), never to authored text and never to a
//! noun or adjective form. A speaker speaks their own register, else their group's (a map the
//! program gives, [`Registers::map_groups`]), else `standard`.

use alloc::collections::BTreeMap;
use alloc::string::String;

/// The register everyone speaks unless mapped to another: no overrides.
pub const STANDARD: &str = "standard";

/// One register's overrides.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Register {
    words: BTreeMap<String, String>,
}

impl Register {
    /// A register of these overrides, function word to the register's word.
    pub fn new(words: BTreeMap<String, String>) -> Self {
        Self { words }
    }

    /// The register's word for the function word `word` the renderer is about to emit, else
    /// `word` itself: `reg.word("the")` is "the" or "th'".
    pub fn word<'a>(&'a self, word: &'a str) -> &'a str {
        self.words.get(word).map_or(word, String::as_str)
    }

    /// Whether it overrides nothing.
    pub fn is_standard(&self) -> bool {
        self.words.is_empty()
    }
}

/// A language's registers and the group → register map.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registers {
    registers: BTreeMap<String, Register>,
    by_group: BTreeMap<String, String>,
    standard: Register,
}

impl Registers {
    /// From `lang.toml`'s `[registers.<name>]` tables. A `standard` table with overrides is kept
    /// as written (a language may give its standard register words).
    pub fn new(registers: BTreeMap<String, BTreeMap<String, String>>) -> Self {
        let mut registers: BTreeMap<String, Register> = registers
            .into_iter()
            .map(|(name, words)| (name, Register::new(words)))
            .collect();
        let standard = registers.remove(STANDARD).unwrap_or_default();
        Self {
            registers,
            by_group: BTreeMap::new(),
            standard,
        }
    }

    /// Maps groups of speakers to registers by name (group → register), over any mapped before:
    /// a speaker of a group with no register of their own speaks the group's.
    pub fn map_groups(&mut self, by_group: BTreeMap<String, String>) {
        self.by_group.extend(by_group);
    }

    /// The `standard` register.
    pub fn standard(&self) -> &Register {
        &self.standard
    }

    /// The register called `name`; `standard` is always there.
    pub fn get(&self, name: &str) -> Option<&Register> {
        if name == STANDARD {
            Some(&self.standard)
        } else {
            self.registers.get(name)
        }
    }

    /// A speaker's register: their own when it names one the language has, else their group's,
    /// else `standard`.
    pub fn for_speaker(&self, own: Option<&str>, group: Option<&str>) -> &Register {
        own.and_then(|name| self.get(name))
            .or_else(|| {
                group
                    .and_then(|group| self.by_group.get(group))
                    .and_then(|name| self.get(name))
            })
            .unwrap_or(&self.standard)
    }

    /// The register names, `standard` first.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        core::iter::once(STANDARD).chain(self.registers.keys().map(String::as_str))
    }

    /// The groups mapped and the register each speaks, by group: a name the language does not
    /// declare speaks `standard`.
    pub fn groups(&self) -> impl Iterator<Item = (&str, &str)> {
        (self.by_group.iter()).map(|(group, name)| (group.as_str(), name.as_str()))
    }
}

#[cfg(all(test, feature = "toml"))]
mod tests {
    use super::*;

    fn registers() -> Registers {
        let text = r#"
[registers.standard]
[registers.irish]
the = "th'"
you = "ye"
[registers.posh]
"#;
        let file = crate::lang::parse(&format!(
            "name = \"English\"\ncode = \"en\"\nmorphology = \"en\"\n{text}"
        ))
        .expect("parses");
        let mut registers = Registers::new(file.registers);
        registers.map_groups(BTreeMap::from([
            ("goblin".to_string(), "irish".to_string()),
            ("human".to_string(), "cockney".to_string()),
        ]));
        registers
    }

    #[test]
    fn a_register_overrides_function_words_only_where_it_says() {
        let r = registers();
        let irish = r.get("irish").expect("irish");
        assert_eq!(irish.word("the"), "th'");
        assert_eq!(irish.word("a"), "a");
        assert!(r.standard().is_standard());
        assert_eq!(r.standard().word("the"), "the");
        assert!(r.get("posh").is_some_and(Register::is_standard));
        assert_eq!(r.get("savo"), None);
        assert_eq!(r.names().collect::<Vec<_>>(), ["standard", "irish", "posh"]);
    }

    #[test]
    fn a_speaker_takes_their_own_register_else_their_group_s_else_standard() {
        let r = registers();
        assert_eq!(
            r.for_speaker(Some("posh"), Some("goblin")),
            r.get("posh").expect("posh")
        );
        assert_eq!(
            r.for_speaker(None, Some("goblin")),
            r.get("irish").expect("irish")
        );
        assert_eq!(
            r.for_speaker(Some("savo"), Some("goblin")),
            r.get("irish").expect("irish")
        );
        assert_eq!(r.for_speaker(None, Some("elf")), r.standard());
        assert_eq!(r.for_speaker(None, None), r.standard());
        assert_eq!(
            r.for_speaker(None, Some("human")),
            r.standard(),
            "a group mapped to an undeclared register speaks standard"
        );
        assert_eq!(
            r.groups().collect::<Vec<_>>(),
            [("goblin", "irish"), ("human", "cockney")]
        );
    }
}
