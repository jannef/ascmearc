//! The game's lines without a template of their own, and a language as the game loads it: the
//! core's [`Language`] with what the game reads from the same `lang.toml` (the repeat mark,
//! `[race_registers]`) and the templates every language defines for the game ([`define`]).

use super::en::{En, Plurals};
use super::{
    Arg, LangError, LangFile, Language, Line, MessageId, Morphologies, Msg, Role, Template,
};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The id of a literal line: finished text core still says as a string. Transitional, until the
/// L4 slices have converted every `say` site to a template (`docs/dev/localization.md`, "Literal
/// lines"); it has no dot, so no generated `<file>.<entry>` id can be it.
pub const LITERAL: MessageId = MessageId::new("literal");

/// The role holding a literal line's text.
const LITERAL_ROLE: &str = "text";

/// The id of a line of data said alone (a status's start line, a creature's `touch`): its text is
/// the [`Arg::Said`] in its `line` role, the line's key in the data and its args, which the
/// language renders from its own lines of data, else English's (`docs/dev/localization.md`
/// "Lines of data"). No dot, so no generated id can be it.
pub const DATA_LINE: MessageId = MessageId::new("data_line");

/// The role holding a [`DATA_LINE`]'s line.
pub const DATA_LINE_ROLE: &str = "line";

/// The id of a language's repeat mark, `lang.toml`'s `repeat`: appended to a line of the log said
/// `n` times in a row, `{n}` the count ([`super::render_entry`]). No dot, as the two above.
pub(super) const REPEAT: MessageId = MessageId::new("repeat");

/// The role holding the count in the repeat mark.
pub(super) const REPEAT_ROLE: &str = "n";

/// The repeat mark of a language whose `lang.toml` gives none.
pub(super) const DEFAULT_REPEAT: &str = " (×{n})";

/// A literal line ([`LITERAL`]): `text` as written, in every language.
pub fn literal(text: impl Into<String>) -> Msg {
    // lang: record the text as written; each caller says why it is (`lang::literal(`)
    Msg::new(LITERAL).role(LITERAL_ROLE, Arg::Text(text.into()))
}

/// A line of data said alone ([`DATA_LINE`]): `line` is its [`Arg::Said`], args filled.
pub fn data_line(line: Arg) -> Msg {
    Msg::new(DATA_LINE).role(DATA_LINE_ROLE, line)
}

/// The text of a literal line; `None` for a template's message.
pub fn literal_text<'a>(id: &MessageId, args: &'a BTreeMap<Role, Arg>) -> Option<&'a str> {
    match args.get(LITERAL_ROLE) {
        // lang: record a literal line read back, not said
        Some(Arg::Text(text)) if *id == LITERAL => Some(text),
        _ => None,
    }
}

/// What the game reads from a `lang.toml` beside the core's fields ([`super::LangFile`]).
#[derive(Deserialize)]
struct GameFile {
    /// Appended to a line said `n` times in a row, `{n}` the count.
    #[serde(default = "default_repeat")]
    repeat: String,
    /// `[race_registers]`: race id → register name, the register a speaker of the race speaks
    /// unless they have their own (a speaker's group, to the core: `Registers::map_groups`).
    #[serde(default)]
    race_registers: BTreeMap<String, String>,
}

fn default_repeat() -> String {
    DEFAULT_REPEAT.to_string()
}

/// A language from the text of its `lang.toml`, as the game loads it: the core's
/// [`Language::from_toml`] (the module its `morphology` names, `en` given `plurals`: [`Morphologies`]), its races'
/// registers, and the game's own templates ([`define`]).
pub fn from_toml(text: &str, plurals: Plurals) -> Result<Language, LangError> {
    let modules = Morphologies::default().with("en", move |file: &LangFile| {
        Ok(Box::new(En::new(plurals.clone(), file.number_words)))
    });
    let mut language = Language::from_toml(text, &modules)?;
    let file: GameFile =
        toml::from_str(text).map_err(|e| LangError::parse("lang.toml", e.message()))?;
    language.map_groups(file.race_registers);
    define(&mut language, &file.repeat);
    Ok(language)
}

/// English with no templates yet, as the game has it ([`Language::english`] and [`define`]): what
/// content without `lang/en/lang.toml` renders with (a test's own files), its literal lines read
/// as written, a template's message as its `[id]`.
pub fn english(plurals: Plurals) -> Language {
    let mut language = Language::english(plurals);
    define(&mut language, DEFAULT_REPEAT);
    language
}

/// The templates every language has for the game ([`Language::define`]): a literal line as
/// written, a line of data said alone in its `bare` form, and the repeat mark `repeat`.
fn define(language: &mut Language, repeat: &str) {
    let line = |text: &str| Template::Line(Line::parse(text));
    language.define(LITERAL.as_str(), line(&format!("{{{LITERAL_ROLE}}}")));
    language.define(DATA_LINE.as_str(), line(&format!("{{{DATA_LINE_ROLE}}}")));
    language.define(REPEAT.as_str(), line(repeat));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::{NoLexicon, written_key};

    #[test]
    fn a_literal_line_is_its_text_and_folds_on_it() {
        let msg = literal("You open the door.");
        assert_eq!(msg.id, LITERAL);
        assert_eq!(literal_text(&msg.id, &msg.args), Some("You open the door."));
        assert_eq!(literal(String::from("You open the door.")), msg);
        let hit = MessageId::new("combat.hit");
        assert_eq!(literal_text(&hit, &BTreeMap::new()), None);
        // Not literal: another id with a `text` role.
        let other = Msg::new(hit).role("text", Arg::text("x"));
        assert_eq!(literal_text(&other.id, &other.args), None);
    }

    #[test]
    fn a_game_language_reads_its_races_registers_and_defines_its_lines() {
        let language = from_toml(
            "name = \"English\"\ncode = \"en\"\nmorphology = \"en\"\n\
             [registers.irish]\nthe = \"th'\"\n[race_registers]\ngoblin = \"irish\"\n",
            Plurals::default(),
        )
        .expect("lang.toml");
        let registers = language.registers();
        assert_eq!(
            registers.for_speaker(None, Some("goblin")),
            registers.get("irish").expect("irish")
        );
        assert_eq!(
            registers.groups().collect::<Vec<_>>(),
            [("goblin", "irish")]
        );
        // What the game defines is no template file's.
        assert!(language.templates().is_empty());
        let text = "Press {key:help} {sic}.";
        assert_eq!(
            language.render(&literal(text), &NoLexicon, &|_| "?".into()),
            text
        );
        let error = from_toml(
            "name = \"x\"\ncode = \"x\"\nmorphology = \"en\"\nrepeat = 3\n",
            Plurals::default(),
        )
        .expect_err("a number");
        assert_eq!(error.file(), "lang.toml");
        assert_eq!(
            english(Plurals::default()).render(&literal(text), &NoLexicon, &written_key),
            text
        );
    }
}
