//! The languages beside English (`docs/dev/localization.md` "The language setting"): every
//! `lang/<code>/` with a `lang.toml`, its message templates (`messages/<file>.toml`), and its UI
//! text (`ui/<module>.toml`, ids `ui.<module>.<name>`), its own words (`lexicon/<kind>.toml`,
//! ids `<kind>:<key>`, said over the content's), and its lines of data (`data/<kind>.toml`,
//! `dialogue/<file>.toml`, "Lines of data"). A folder under `lang/` without a
//! `lang.toml` is read by nothing, so the load refuses it (`ContentFiles::check_all_read`). The
//! app shows the one the player chose (`language` in the settings, `--lang`); dumps take
//! `--lang` and are English by default. A language renders what it has and English the rest
//! ([`Content::shown_chain`]).
//!
//! **Only the language shown is held**: the load checks every language and keeps its
//! files ([`ContentFiles::language`], borrowed from the binary when built in), and the one asked
//! for ([`Content::shown_language`]) is loaded then, replacing the one held before. One built in
//! whole is not checked again at every start: core's tests did, from the same files.

use super::files::Kept;
use super::{Content, ContentError, ContentFiles};
use crate::lang::{Language, LexWord, Lexicon};
use std::sync::{Arc, PoisonError, RwLock};

/// The languages beside English: each one's name and files, and the one shown, loaded.
#[derive(Debug, Default)]
pub(super) struct Languages {
    /// Every language the content has, English first, then by code.
    names: Vec<LanguageName>,
    /// The files of each language but English, by code, in `names`' order.
    kept: Vec<(String, Kept)>,
    /// The language last shown, loaded; none while English is.
    held: RwLock<Option<Arc<Language>>>,
}

/// A language as the settings offer it: its code and its own name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageName {
    code: String,
    name: String,
}

impl LanguageName {
    /// `"en"`, `"fi"`.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// In the language itself: `"English"`, `"suomi"`.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// The languages a line is rendered through ([`Content::shown_chain`]): the language shown,
/// then English.
#[derive(Debug)]
pub struct Shown<'a> {
    language: Option<Arc<Language>>,
    english: &'a Language,
}

impl Shown<'_> {
    /// The chain, for `render_entry`: the language shown, then English.
    pub fn chain(&self) -> Vec<&Language> {
        (self.language.as_deref().into_iter())
            .chain([self.english])
            .collect()
    }
}

impl Content {
    /// Checks every language under `lang/` but English, by code, after English, and keeps its
    /// files to load it when it is shown. Of one whose every file is compiled into the binary, and
    /// which will not be shown, only the name is read: core's tests load the same files checked.
    pub(super) fn load_languages(&mut self, files: &ContentFiles) -> Result<(), ContentError> {
        let codes: Vec<String> = (files.paths())
            .filter_map(|p| p.strip_prefix("lang/")?.strip_suffix("/lang.toml"))
            .filter(|code| !code.contains('/') && *code != "en")
            .map(String::from)
            .collect();
        let english = LanguageName {
            code: self.english.code().to_string(),
            name: self.english.name().to_string(),
        };
        self.languages.names.push(english);
        for code in codes {
            let shown = files.shown.as_deref() == Some(code.as_str());
            let kept = files.language(&code);
            let language = if kept.built_in() && !shown {
                files.mark(kept.paths());
                self.empty_language(files, &code)?
            } else {
                self.parse_language(files, &code)?
            };
            let name = language.name().to_string();
            self.languages.names.push(LanguageName {
                code: code.clone(),
                name,
            });
            // The language the settings will show is held as checked, not parsed again.
            if shown {
                let held = self.languages.held.get_mut();
                *held.unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(language));
            }
            self.languages.kept.push((code, kept));
        }
        Ok(())
    }

    /// The language `code` with its `lang.toml` alone read.
    fn empty_language(&self, files: &ContentFiles, code: &str) -> Result<Language, ContentError> {
        let path = format!("lang/{code}/lang.toml");
        let text = files.get_optional(&path).unwrap_or_default();
        let language = crate::lang::from_toml(text, self.plurals.clone())
            .map_err(|e| ContentError::new(&path, e.message()))?;
        if language.code() != code {
            let why = format!(
                "its code is `{}`, but its folder is `lang/{code}/`",
                language.code()
            );
            return Err(ContentError::new(&path, why));
        }
        Ok(language)
    }

    /// Names the ranks and the templated creature types in `language`: each its entry's word in the
    /// pattern the language has for the rank (`lexicon/rank.toml`: `lesser = "vähäinen/38 {}"`; one
    /// named by its row has a word of its own), its base's in the template's (`lexicon/template.toml`: `zombie = "{}|zombi/5"`), the
    /// layers in order. One it lacks a word for is named as English names it.
    fn name_made(&self, language: &mut Language) {
        let word = |id: String| language.lexicon().word(&id);
        let words: Vec<_> = (self.creature_defs().iter())
            .filter_map(|def| {
                let ranked = def.ranked.as_ref().filter(|r| !r.named)?;
                let name = word(format!("creature:{}", ranked.of))?.base;
                let pattern = word(format!("rank:{}", self.ranks()[ranked.rank].id))?.base;
                let name = pattern.replace("{}", &name);
                Some((format!("creature:{}", def.id), LexWord::new(name)))
            })
            .collect();
        for (id, word) in words {
            language.add_word(id, word);
        }
        let word = |id: String| language.lexicon().word(&id);
        let words: Vec<_> = (self.layered_creatures())
            .filter_map(|(_, def)| {
                let layered = def.layered.as_ref()?;
                let mut name = word(format!("creature:{}", self.creature(layered.base).id))?.base;
                for &template in &layered.templates {
                    let id = &self.talents().get(template).id;
                    let pattern = word(format!("template:{id}"))?.base;
                    // A word before it ("hornan {}") leaves it the last part, which inflects.
                    if !pattern.ends_with("{}") {
                        name = language.morphology().first_part(&name);
                    }
                    name = pattern.replace("{}", &name);
                }
                Some((format!("creature:{}", def.id), LexWord::new(name)))
            })
            .collect();
        for (id, word) in words {
            language.add_word(id, word);
        }
    }

    /// The language `code` from its files: its `lang.toml`, messages, UI text, lexicon, lines
    /// of data, and dialogue.
    fn parse_language(&self, files: &ContentFiles, code: &str) -> Result<Language, ContentError> {
        let mut language = self.empty_language(files, code)?;
        for (path, stem, text) in files.in_dir(&format!("lang/{code}/messages")) {
            (language.add_templates(stem, text))
                .map_err(|e| ContentError::new(path, e.message()))?;
        }
        for (path, stem, text) in files.in_dir(&format!("lang/{code}/ui")) {
            (language.add_templates(&format!("ui.{stem}"), text))
                .map_err(|e| ContentError::new(path, e.message()))?;
        }
        for (path, kind, text) in files.in_dir(&format!("lang/{code}/lexicon")) {
            (language.add_lexicon(kind, text)).map_err(|e| ContentError::new(path, e.message()))?;
        }
        self.name_made(&mut language);
        for (path, kind, text) in files.in_dir(&format!("lang/{code}/data")) {
            (crate::lang::add_data_file(&mut language, path, kind, text))
                .map_err(|e| ContentError::new(path, e.message()))?;
        }
        for (path, _, text) in files.in_dir(&format!("lang/{code}/dialogue")) {
            (crate::lang::add_data_file(&mut language, path, "dialogue", text))
                .map_err(|e| ContentError::new(path, e.message()))?;
        }
        Ok(language)
    }

    /// Every language the content has, English first, then by code: what the settings offer.
    pub fn languages(&self) -> impl Iterator<Item = &LanguageName> {
        self.languages.names.iter()
    }

    /// Whether the content has the language `code` (`"en"`, `"fi"`).
    pub fn has_language(&self, code: &str) -> bool {
        self.languages().any(|l| l.code() == code)
    }

    /// The language `code` beside English, loaded if it is not the one held, which it then
    /// replaces (a few milliseconds: the player picked another in the settings). `None` for
    /// English and a code the content lacks.
    pub fn shown_language(&self, code: &str) -> Option<Arc<Language>> {
        let (_, kept) = self.languages.kept.iter().find(|(c, _)| c == code)?;
        let held = &self.languages.held;
        let current = held.read().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(language) = current.filter(|l| l.code() == code) {
            return Some(language);
        }
        // The load checked these very files, or core's tests did, so this parses as it did then.
        let language = Arc::new(self.parse_language(&kept.files(), code).ok()?);
        *held.write().unwrap_or_else(PoisonError::into_inner) = Some(language.clone());
        Some(language)
    }

    /// Shows the language `code` from now on: holds it, loaded, and no other beside English
    /// (none for English): the app, when the player picks one.
    pub fn show(&self, code: &str) {
        if self.shown_language(code).is_none() {
            *self
                .languages
                .held
                .write()
                .unwrap_or_else(PoisonError::into_inner) = None;
        }
    }

    /// The languages a line is rendered through when `code` is shown: that language
    /// ([`Content::shown_language`]), then English, which has every id. An unknown code is
    /// English alone.
    pub fn shown_chain(&self, code: &str) -> Shown<'_> {
        Shown {
            language: self.shown_language(code),
            english: &self.english,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::{Entry, MessageId, Msg, render_entry, written_key};
    use crate::msg::doors;

    const XX: &str = "name = \"Testi\"\ncode = \"xx\"\nmorphology = \"en\"\nfallback = \"en\"\n";

    /// The built-in content with a small test language, `xx`, whose `lang.toml` is `lang`.
    fn with_xx(lang: &str) -> Result<Content, ContentError> {
        let mut files = ContentFiles::shipped();
        files.insert("lang/xx/lang.toml", lang);
        files.insert("lang/xx/messages/doors.toml", "open = \"Ovi aukeaa.\"\n");
        let title = "[title]\ntext = \"Asetukset\"\n";
        files.insert("lang/xx/ui/settings_screen.toml", title);
        Content::load(&files)
    }

    #[test]
    fn a_language_folder_with_a_lang_toml_loads_and_renders() {
        let content = with_xx(XX).expect("loads");
        let names: Vec<(&str, &str)> = (content.languages())
            .map(|l| (l.code(), l.name()))
            .collect();
        assert_eq!(names, [("en", "English"), ("fi", "suomi"), ("xx", "Testi")]);
        let shown = content.shown_chain("xx");
        let line = |msg: Msg| {
            let entry = Entry::new(0, msg);
            render_entry(&shown.chain(), &entry, content.lexicon(), &written_key)
        };
        assert_eq!(line(Msg::new(doors::OPEN)), "Ovi aukeaa.");
        // What the language lacks reads in English.
        assert_eq!(line(Msg::new(doors::LOCKED)), "The door is locked.");
        let title = MessageId::new("ui.settings_screen.title");
        assert_eq!(line(Msg::new(title)), "Asetukset");
        // English and an unknown code show English alone.
        assert_eq!(content.shown_chain("en").chain().len(), 1);
        assert_eq!(content.shown_chain("zz").chain().len(), 1);
    }

    /// The codes of the languages beside English the content holds parsed.
    fn held(content: &Content) -> Vec<String> {
        let held = content.languages.held.read().expect("held");
        (held.iter()).map(|l| l.code().to_string()).collect()
    }

    /// `doors.open` as shown in `code`.
    fn door_opens(content: &Content, code: &str) -> String {
        let entry = Entry::new(0, Msg::new(doors::OPEN));
        let shown = content.shown_chain(code);
        render_entry(&shown.chain(), &entry, content.lexicon(), &written_key)
    }

    #[test]
    fn a_loaded_content_holds_no_language_but_english() {
        let content = with_xx(XX).expect("loads");
        assert_eq!(held(&content), Vec::<String>::new());
        // English is shown without one.
        assert_eq!(door_opens(&content, "en"), "You open the door.");
        assert_eq!(held(&content), Vec::<String>::new());
    }

    #[test]
    fn a_content_loaded_to_show_a_language_holds_it_parsed() {
        let mut files = ContentFiles::shipped();
        files.will_show("fi");
        let content = Content::load(&files).expect("loads");
        assert_eq!(held(&content), ["fi"]);
        // Showing it takes the one the load parsed, not a second parse.
        let loaded = content.languages.held.read().expect("held").clone();
        let shown = content.shown_language("fi").expect("fi");
        assert!(loaded.is_some_and(|l| Arc::ptr_eq(&l, &shown)));
    }

    #[test]
    fn a_language_built_in_is_checked_only_when_shown_or_modded() {
        let load = |edit: fn(&mut ContentFiles)| {
            let mut files = ContentFiles::builtin();
            files.insert_static("lang/xx/lang.toml", XX);
            files.insert_static("lang/xx/messages/doors.toml", "open = 3");
            edit(&mut files);
            Content::load(&files)
        };
        let content = load(|_| ()).expect("only its name is read");
        assert!(content.has_language("xx"));
        let shown = load(|files| files.will_show("xx")).expect_err("shown");
        assert_eq!(shown.file, "lang/xx/messages/doors.toml");
        let modded = |files: &mut ContentFiles| files.insert("lang/xx/ui/a.toml", "b = \"c\"");
        let modded = load(modded).expect_err("not built in whole");
        assert_eq!(modded.file, "lang/xx/messages/doors.toml");
    }

    #[test]
    fn showing_another_language_swaps_the_one_held() {
        let content = with_xx(XX).expect("loads");
        assert_eq!(door_opens(&content, "xx"), "Ovi aukeaa.");
        assert_eq!(held(&content), ["xx"]);
        assert_eq!(door_opens(&content, "fi"), "Avaat oven.");
        assert_eq!(held(&content), ["fi"]);
    }

    #[test]
    fn a_language_reads_its_words_lines_of_data_and_dialogue() {
        let mut files = ContentFiles::shipped();
        let fi = "name = \"suomi\"\ncode = \"zz\"\nmorphology = \"fi\"\nfallback = \"en\"\n";
        files.insert("lang/zz/lang.toml", fi);
        files.insert("lang/zz/lexicon/creature.toml", "rat = \"rotta/10\"\n");
        files.insert(
            "lang/zz/data/level.toml",
            "[ceaptun]\narrival = \"Tori.\"\n",
        );
        let place = "\"level.ceaptun\" = { word = \"Kauppala\", proper = true }\n";
        files.insert("lang/zz/lexicon/place.toml", place);
        let greet = "[ascmearc.hild]\ngreet = \"Terve, {player:address}.\"\n";
        files.insert("lang/zz/dialogue/ceaptun.toml", greet);
        let content = Content::load(&files).expect("loads");
        let zz = content.shown_language("zz").expect("zz");
        let shown = content.shown_chain("zz");
        let chain = shown.chain();
        let rat = crate::lang::Phrase::id("creature:rat");
        assert_eq!(zz.phrase(&rat, "ill", content.lexicon()), "rottaan");
        // English never reads another language's words.
        assert_eq!(
            content.english().phrase(&rat, "bare", content.lexicon()),
            "giant rat"
        );
        // A place is a word in a case; one the language lacks is English's name, which
        // inflects as a name.
        let place = crate::content::place_word::level("ceaptun");
        assert_eq!(zz.phrase(&place, "ill", content.lexicon()), "Kauppalaan");
        let lacked = crate::content::place_word::dungeon("lytelscraef");
        assert_eq!(
            zz.phrase(&lacked, "ill", content.lexicon()),
            "Lytelscræfiin"
        );
        let said = |key: &str| {
            let entry = Entry::new(0, crate::lang::data_line(crate::lang::Arg::said(key)));
            render_entry(&chain, &entry, content.lexicon(), &written_key)
        };
        assert_eq!(said("level:ceaptun.arrival"), "Tori.");
        assert!(
            zz.data_lines()
                .get("dialogue:ascmearc.hild.greet")
                .is_some()
        );
        // A line the language lacks reads in English.
        assert_eq!(
            said("dungeon:lytelscraef.arrival"),
            "The cave smells of wet stone and rats."
        );
    }

    #[test]
    fn a_language_folder_is_named_by_its_code() {
        let err = with_xx(&XX.replace("code = \"xx\"", "code = \"yy\"")).expect_err("refused");
        assert!(err.to_string().contains("lang/xx/lang.toml"), "{err}");
    }

    #[test]
    fn a_language_folder_without_a_lang_toml_is_refused() {
        let mut files = ContentFiles::shipped();
        files.insert("lang/yy/messages/doors.toml", "open = \"Ovi aukeaa.\"\n");
        let err = Content::load(&files).expect_err("refused");
        assert!(
            err.to_string().contains("lang/yy/messages/doors.toml"),
            "{err}"
        );
    }
}
