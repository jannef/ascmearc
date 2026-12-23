//! The UI's words (`docs/dev/localization.md` "UI text"): `assets/lang/en/ui/<module>.toml`, an
//! entry per piece of text a screen shows. `build.rs` makes an id per entry
//! (`text::abilities_screen::TITLE`, generated into `OUT_DIR/ui_text_ids.rs`), and a screen asks
//! [`ui`] for the text, or [`ui_with`] with its slots filled: rendered through the current
//! language ([`use_language`]: the setting, `--lang`; English for what it lacks), with the same
//! templates and renderer as the message log ([`message`]). The text has no width: the screen
//! fits it where it places it (`Console::print_in`, a panel's footer), and the screen snapshots
//! check that it fits in every language.
//!
//! The text comes from the content the game loaded ([`use_content`]: with `--content-dir` and the
//! mods), set before the client starts (`Prepared::start`). Before then the built-in content
//! speaks: what a file command prints (`--paths`, `--export-keys`), and the settings file's
//! warnings, rendered before the game's content can load (it needs the settings' mods). The
//! tests, which set none, read the built-in too.

use ascmearc_simulation::content::Content;
use ascmearc_simulation::lang::{Arg, Entry, Keys, MessageId, Msg, written_key};
use ascmearc_simulation::world::Speech;
use std::sync::{Arc, LazyLock, RwLock};

include!(concat!(env!("OUT_DIR"), "/ui_text_ids.rs"));

/// A UI text id: what a screen names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiText {
    pub id: &'static str,
}

impl UiText {
    pub const fn new(id: &'static str) -> Self {
        Self { id }
    }
}

/// A UI text said in the message log (`save.welcome_back`): its id, rendered as the log's lines
/// are, in the language shown.
impl From<UiText> for Msg {
    fn from(text: UiText) -> Self {
        Msg::new(MessageId::new(text.id))
    }
}

/// The content the UI text comes from, once the game has loaded it.
static CONTENT: RwLock<Option<Arc<Content>>> = RwLock::new(None);

/// Makes `content` the source of the UI text (startup, `main.rs`; the Mods screen's Apply),
/// holding the language shown once one is chosen (at startup, [`use_language`] then shows it:
/// the load holds the settings' language already, `ContentFiles::will_show`).
pub fn use_content(content: Arc<Content>) {
    if let Some(code) = chosen_language() {
        content.show(&code);
    }
    if let Ok(mut current) = CONTENT.write() {
        *current = Some(content);
    }
}

/// The content in use: the game's, else (before the client starts, and in the tests) the
/// built-in, loaded once and only when asked for.
fn content() -> Arc<Content> {
    let set = CONTENT.read().ok().and_then(|c| c.clone());
    set.unwrap_or_else(|| BUILTIN.clone())
}

/// The built-in content, loaded once: the tests' too (`test_support`).
pub(crate) static BUILTIN: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(ascmearc_assets::content().expect("the built-in content loads")));

/// The code of the language the game is shown in (`language` in the settings, `--lang`); empty
/// until one is chosen.
#[cfg(not(test))]
static LANGUAGE: RwLock<String> = RwLock::new(String::new());

#[cfg(test)]
thread_local! {
    /// Each test thread's own, so a test that switches languages switches no other test's.
    static LANGUAGE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Shows the game in the language `code` from now on: the UI text, the message log, what is
/// said in a conversation. Every screen and the log render each frame, so the switch is live.
/// A code the content lacks shows English. The content loads the language now and lets go of
/// the one shown before (`Content::show`); in the tests, whose language is the
/// thread's own, it loads when first rendered.
pub fn use_language(code: &str) {
    #[cfg(not(test))]
    if let Ok(mut current) = LANGUAGE.write()
        && *current != code
    {
        *current = code.to_string();
        drop(current);
        content().show(code);
    }
    #[cfg(test)]
    LANGUAGE.with(|l| *l.borrow_mut() = code.to_string());
}

/// The code of the language shown: English until one is chosen.
pub fn language_code() -> String {
    chosen_language().unwrap_or_else(|| crate::settings::DEFAULT_LANGUAGE.to_string())
}

/// The code of the language chosen ([`use_language`]), if one is.
fn chosen_language() -> Option<String> {
    #[cfg(not(test))]
    let code = LANGUAGE.read().map(|c| c.clone()).unwrap_or_default();
    #[cfg(test)]
    let code = LANGUAGE.with(|l| l.borrow().clone());
    (!code.is_empty()).then_some(code)
}

/// The languages the content has, `(code, its own name)`, English first: what the settings
/// offer.
pub fn languages() -> Vec<(String, String)> {
    (content().languages())
        .map(|l| (l.code().to_string(), l.name().to_string()))
        .collect()
}

/// `text` in the current language.
pub fn ui(text: UiText) -> String {
    ui_with(text, &[])
}

/// `text` in the current language with its slots filled: `("cost", Arg::Number(26))` for
/// `{cost:bare}`. A key the text names (`{key:help}`) shows as the command's id: a screen that
/// names a key passes it as text, as it is bound.
pub fn ui_with(text: UiText, args: &[(&'static str, Arg)]) -> String {
    let msg = (args.iter()).fold(Msg::new(MessageId::new(text.id)), |msg, (role, arg)| {
        msg.role(*role, arg.clone())
    });
    ui_msg(msg)
}

/// A message core made (why an ability cannot be used now, `Unavailable::reason`) in the current
/// language, as [`ui_with`] renders its own.
pub fn ui_msg(msg: Msg) -> String {
    ui_msg_in(&content(), msg)
}

/// [`ui_msg`] rendered with the run's `content`, whose lines of data it may nest (the look line:
/// a level's or a place's name, which a mod's or a test's content may add).
pub fn ui_msg_in(content: &Content, msg: Msg) -> String {
    let entry = Entry::new(0, msg);
    #[cfg(test)]
    if let Some(shown) = SHOWN_IN.with(|l| l.borrow().clone()) {
        let chain = [&*shown, content.english()];
        return ascmearc_simulation::lang::render_entry(
            &chain,
            &entry,
            content.lexicon(),
            &written_key,
        );
    }
    message(content, &entry, &written_key)
}

/// A logged message in the current language, English for what it lacks, each key it names by
/// `keys` (the message line, the history, `--more--`).
pub fn message(content: &Content, entry: &Entry, keys: Keys<'_>) -> String {
    ascmearc_simulation::messages::render_in(content, &language_code(), entry, keys)
}

/// What a creature said in the current language (the dialogue screen).
pub fn speech(content: &Content, speech: &Speech) -> String {
    ascmearc_simulation::messages::speech_in(content, &language_code(), speech)
}

/// A line of data by its key (`ascmearc_simulation::content::data_line`) alone, in the current
/// language: a race's or a talent's `description`, a status's `death`.
pub fn data_line(key: String) -> String {
    ui_msg(ascmearc_simulation::lang::data_line(Arg::said(key)))
}

/// A word core picks (a message id: `Stat::name`, `Hunger::name`) or a message (a span of time,
/// `Duration::spoken`) alone in the current language, in `form`: `bare`, or `Bare` for a
/// label's capital ("Strength", "Not hungry").
pub fn word(word: impl Into<Arg>, form: &str) -> String {
    word_in(&content(), word, form)
}

/// [`word`] rendered with the run's `content`, whose lines of data it may be (a level's name).
pub fn word_in(content: &Content, word: impl Into<Arg>, form: &str) -> String {
    let word = word.into();
    #[cfg(test)]
    if let Some(shown) = SHOWN_IN.with(|l| l.borrow().clone())
        && let Ok(text) = shown.try_arg(&word, form, content.lexicon(), &written_key)
    {
        return text;
    }
    ascmearc_simulation::messages::arg_in(content, &language_code(), &word, form)
}

/// A data name shown alone, as a label (a list row, a heading, a status bar segment), in the
/// current language: its lexicon id (a `Phrase` from `Content::status_phrase` and its kin) in
/// the `label` form, the name as the data writes it ("Twin Blades", "Hasted") where a sentence
/// says it in lower case.
pub fn label(name: impl Into<Arg>) -> String {
    word(name, ascmearc_simulation::lang::LABEL_FORM)
}

/// [`label`] rendered with the run's `content`, whose lines of data it may be: a level's name
/// (`PerceptionView::level_name`) in the status bar, the death screen, a save's summary.
pub fn label_in(content: &Content, name: impl Into<Arg>) -> String {
    word_in(content, name, ascmearc_simulation::lang::LABEL_FORM)
}

/// The description of `id` of a `kind` of data ("talent", "race") in the current language.
pub fn description(kind: &str, id: &str) -> String {
    data_line(ascmearc_simulation::content::data_line::description(
        kind, id,
    ))
}

/// `parts` joined with ` · ` into lines of at most `width` characters, a new line where the next
/// part would not fit: `Age 27 · born 3 Seedtide 1417 · year of the Fire Manticore`.
pub fn fit_parts(parts: &[String], width: i32) -> Vec<String> {
    fit_joined(parts, " · ", width)
}

/// `parts` joined with `sep` into lines of at most `width` characters, a new line where the next
/// part would not fit.
pub fn fit_joined<S: AsRef<str>>(
    parts: impl IntoIterator<Item = S>,
    sep: &str,
    width: i32,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for part in parts {
        let part = part.as_ref();
        let len = |s: &str| s.chars().count() as i32;
        match lines.last_mut() {
            Some(line) if len(line) + len(sep) + len(part) <= width => {
                line.push_str(sep);
                line.push_str(part);
            }
            _ => lines.push(part.to_string()),
        }
    }
    lines
}

#[cfg(test)]
thread_local! {
    /// The language this thread's UI text is shown in, English as its fallback: the screen
    /// snapshots' check in each language (`screen_snapshots/languages.rs`).
    static SHOWN_IN: std::cell::RefCell<Option<Arc<ascmearc_simulation::lang::Language>>> =
        const { std::cell::RefCell::new(None) };
}

/// Runs `f` with this thread's UI text in `language` (what it lacks in English).
#[cfg(test)]
pub(crate) fn shown_in<R>(
    language: Arc<ascmearc_simulation::lang::Language>,
    f: impl FnOnce() -> R,
) -> R {
    let before = SHOWN_IN.with(|l| l.replace(Some(language)));
    let out = f();
    SHOWN_IN.with(|l| *l.borrow_mut() = before);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The build script's scan finds what the runtime parser finds in the content: the same ids,
    /// the same roles.
    #[test]
    fn the_generated_ids_and_roles_are_the_english_ui_text() {
        let content = content();
        let templates = content.english().templates();
        let mut parsed: Vec<(String, Vec<String>)> = Vec::new();
        for id in templates.ids().filter(|id| id.starts_with("ui.")) {
            let mut roles = templates.get(id).expect("listed").roles();
            roles.retain(|r| r != "key");
            parsed.push((id.to_string(), roles));
        }
        let mut generated: Vec<(String, Vec<String>)> = (ALL.iter())
            .map(|(id, roles)| {
                (
                    id.to_string(),
                    roles.iter().map(|r| r.to_string()).collect(),
                )
            })
            .collect();
        parsed.iter_mut().for_each(|(_, r)| r.sort());
        generated.iter_mut().for_each(|(_, r)| r.sort());
        parsed.sort();
        generated.sort();
        assert!(!generated.is_empty());
        assert_eq!(generated, parsed);
        assert_eq!(abilities_screen::TITLE.id, "ui.abilities_screen.title");
    }

    #[test]
    fn renders_in_english_with_its_slots() {
        assert_eq!(ui(abilities_screen::TITLE), "Abilities");
        let head = ui_with(abilities_screen::MANA, &[("cost", Arg::Number(26))]);
        assert_eq!(head, "26 mana");
        let reach = ui_with(abilities_screen::REACH, &[("reach", Arg::text("range 11"))]);
        assert_eq!(reach, "Range 11.");
    }
}
