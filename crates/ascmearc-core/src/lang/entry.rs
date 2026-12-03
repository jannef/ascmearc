//! One line of the message log as core composed it ([`Entry`]), and the line rendered with its
//! repeats in the language that renders it ([`render_entry`]).

use super::layer::{DEFAULT_REPEAT, REPEAT, REPEAT_ROLE, literal_text};
use super::{Arg, Keys, Language, Lexicon, MessageId, Msg, Role};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One line of the log, as core composed it. Repeats in a row fold on equal `(id, args)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub turn: u64,
    pub id: MessageId,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<Role, Arg>,
    /// Repeats in a row, 1 for a line said once (and then not written).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub count: u32,
    /// Noted while a long action went on and did not stop it (#1789): the message line passes
    /// over it. Presentation only: not saved, not hashed.
    #[serde(skip)]
    pub passing: bool,
}

fn one() -> u32 {
    1
}

fn is_one(n: &u32) -> bool {
    *n == 1
}

impl Entry {
    pub fn new(turn: u64, msg: Msg) -> Self {
        Self {
            turn,
            id: msg.id,
            args: msg.args,
            count: 1,
            passing: false,
        }
    }

    /// Whether `msg` would fold into this entry: the same id and the same arguments.
    pub fn repeats(&self, msg: &Msg) -> bool {
        self.id == msg.id && self.args == msg.args
    }

    /// The argument in `role`.
    pub fn arg(&self, role: &str) -> Option<&Arg> {
        self.args.get(role)
    }

    /// The text of a literal line ([`super::literal`]); `None` for a template's message.
    pub fn literal_text(&self) -> Option<&str> {
        literal_text(&self.id, &self.args)
    }
}

/// The entry in the first language of `chain` that renders it, its repeats marked as that
/// language marks them (`lang.toml`'s `repeat`), else `[id]` with the first language's mark. The
/// chain is the language, its fallback, and so on to English.
pub fn render_entry(
    chain: &[&Language],
    entry: &Entry,
    lex: &dyn Lexicon,
    keys: Keys<'_>,
) -> String {
    for language in chain {
        if let Ok(mut text) = language.try_render(&entry.id, &entry.args, lex, keys) {
            text.push_str(&repeat_mark(Some(language), entry.count, lex));
            return text;
        }
    }
    let mut text = format!("[{}]", entry.id.as_str());
    text.push_str(&repeat_mark(chain.first().copied(), entry.count, lex));
    text
}

/// What follows a line said `count` times in a row: nothing for one, else `language`'s repeat
/// mark, or the default mark where it has none.
fn repeat_mark(language: Option<&Language>, count: u32, lex: &dyn Lexicon) -> String {
    if count <= 1 {
        return String::new();
    }
    let n = count.to_string();
    // lang: label the count in digits, as every repeat mark writes it
    let args = BTreeMap::from([(Role::new(REPEAT_ROLE), Arg::Text(n.clone()))]);
    language
        .and_then(|l| l.try_render(&REPEAT, &args, lex, &super::written_key).ok())
        .unwrap_or_else(|| DEFAULT_REPEAT.replace("{n}", &n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::{NoLexicon, Phrase, from_toml, literal, written_key};

    const HIT: MessageId = MessageId::new("combat.hit");

    fn english() -> Language {
        crate::lang::english(crate::lang::en::Plurals::default())
    }

    #[test]
    fn an_entry_folds_equal_messages_and_knows_its_args() {
        let msg = Msg::new(HIT)
            .role("count", 3)
            .role("who", Arg::text("Hild"));
        let entry = Entry::new(7, msg.clone());
        assert!(entry.repeats(&msg));
        assert!(
            !entry.repeats(
                &Msg::new(HIT)
                    .role("count", 4)
                    .role("who", Arg::text("Hild"))
            )
        );
        assert_eq!(entry.arg("who"), Some(&Arg::Text("Hild".into())));
        let said = Entry::new(3, literal("You open the door."));
        assert_eq!(said.literal_text(), Some("You open the door."));
        assert!(said.repeats(&literal("You open the door.")));
        assert!(!said.repeats(&literal("You close the door.")));
        assert_eq!(entry.literal_text(), None);
    }

    #[test]
    fn a_line_said_once_with_no_roles_writes_neither() {
        let entry = Entry::new(2, Msg::new(HIT));
        let text = toml::to_string(&entry).expect("serializes");
        assert!(!text.contains("count") && !text.contains("args"), "{text}");
        let back: Entry = toml::from_str(&text).expect("parses");
        assert_eq!(back, entry);
    }

    #[test]
    fn ids_and_roles_serialize_as_plain_strings_and_round_trip() {
        let mut entry = Entry::new(1, Msg::new(HIT).role("what", Arg::Key("help".into())));
        entry.passing = true;
        let text = toml::to_string(&entry).expect("serializes");
        assert!(text.contains("id = \"combat.hit\""), "{text}");
        assert!(text.contains("[args.what]\nkey = \"help\""), "{text}");
        assert!(!text.contains("passing"), "skipped: {text}");
        let back: Entry = toml::from_str(&text).expect("parses");
        assert_eq!(back.id, MessageId::owned("combat.hit"));
        assert!(!back.passing);
        entry.passing = false;
        assert_eq!(back, entry);
        // A nested message and a said line keep their fields' names.
        let said = Arg::said("dialogue:a.b.lines.0").spoken_by(None, Some("goblin".into()));
        let nested = Msg::new(HIT).role("line", said).role(
            "what",
            Msg::new(HIT).role("who", Phrase::id("creature:rat")),
        );
        let entry = Entry::new(3, nested);
        let text = toml::to_string(&entry).expect("serializes");
        assert!(text.contains("race = \"goblin\""), "{text}");
        assert_eq!(toml::from_str::<Entry>(&text).expect("parses"), entry);
    }

    #[test]
    fn a_literal_line_reads_as_written_in_any_language_with_its_repeats() {
        let generic = from_toml(
            "name = \"x\"\ncode = \"x\"\nmorphology = \"generic\"\nrepeat = \" x{n}\"\n[generic]\nforms = [\"nom\"]\n",
            crate::lang::en::Plurals::default(),
        )
        .expect("generic");
        let mut entry = Entry::new(1, literal("Press {key:help} {sic}."));
        for language in [&english(), &generic] {
            assert_eq!(
                render_entry(&[language], &entry, &NoLexicon, &|_| "?".into()),
                "Press {key:help} {sic}."
            );
        }
        entry.count = 3;
        assert_eq!(
            render_entry(&[&english()], &entry, &NoLexicon, &written_key),
            "Press {key:help} {sic}. (×3)"
        );
        assert_eq!(
            render_entry(&[&generic], &entry, &NoLexicon, &written_key),
            "Press {key:help} {sic}. x3"
        );
        // A template's message English lacks reads as its id, its repeats marked by the first
        // language of the chain; one the second renders, by the second's.
        let mut hit = Entry::new(1, Msg::new(HIT));
        hit.count = 2;
        assert_eq!(
            render_entry(&[&generic, &english()], &hit, &NoLexicon, &written_key),
            "[combat.hit] x2"
        );
        assert_eq!(
            render_entry(&[], &hit, &NoLexicon, &written_key),
            "[combat.hit] (×2)"
        );
        let mut en = english();
        en.add_templates("combat", "hit = \"A hit.\"\n")
            .expect("templates");
        assert_eq!(
            render_entry(&[&generic, &en], &hit, &NoLexicon, &written_key),
            "A hit. (×2)"
        );
        // A language the game did not load has the default mark.
        let plain = Language::english(crate::lang::en::Plurals::default());
        let mut said = Entry::new(1, literal("x"));
        said.count = 4;
        assert_eq!(
            render_entry(&[&plain, &english()], &said, &NoLexicon, &written_key),
            "x (×4)"
        );
    }
}
