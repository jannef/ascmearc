//! Text mods (docs/dev/mods.md "Presentation and saves"): a mod whose files all lie under `lang/` is
//! told apart by its paths, merges its language files with the game's by id, and leaves the
//! fingerprint and the saved mods alone; a mod with content as well pins saves by its content.

use super::{Content, ContentFiles, ModStamp, pride_month, test_mod};

fn stamp(id: &str) -> ModStamp {
    ModStamp {
        id: id.into(),
        version: "1.0.0".into(),
    }
}

fn lay(files: &mut ContentFiles, id: &str, mod_files: &[(String, String)]) {
    files.overlay(
        stamp(id),
        mod_files.iter().map(|(p, t)| (p.as_str(), t.as_str())),
    );
}

fn load(mods: &[(&str, Vec<(String, String)>)]) -> Content {
    let mut files = ContentFiles::shipped();
    for (id, mod_files) in mods {
        lay(&mut files, id, mod_files);
    }
    Content::load(&files).expect("loads")
}

/// The English template of `id`, as written.
fn english(content: &Content, id: &str) -> String {
    (content.english().templates().get(id))
        .unwrap_or_else(|| panic!("no {id}"))
        .written()
}

/// The pride month mod with a language file of its own: content and text.
fn pride_with_text() -> Vec<(String, String)> {
    let mut files = pride_month();
    files.push((
        "lang/en/messages/doors.toml".into(),
        "open = \"You open the door, proudly.\"\n".into(),
    ));
    files
}

/// Classified by path: every file under `lang/` is a text mod; one file elsewhere is not.
#[test]
fn a_mod_is_text_by_its_paths() {
    let content = load(&[
        ("creaky_doors", test_mod("creaky_doors")),
        ("pride_month", pride_month()),
        ("both", pride_with_text()),
        ("empty", Vec::new()),
    ]);
    let ids = |mods: &[ModStamp]| mods.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
    assert_eq!(
        ids(content.mods()),
        ["creaky_doors", "pride_month", "both", "empty"]
    );
    assert_eq!(ids(content.content_mods()), ["pride_month", "both"]);
}

/// The example text mod rewords some door lines: those ids are the mod's, every other door line
/// stays the game's (a language file merges by id, not whole).
#[test]
fn a_language_file_merges_by_id() {
    let base = crate::test_support::builtin();
    let modded = load(&[("creaky_doors", test_mod("creaky_doors"))]);
    assert_eq!(
        english(&modded, "doors.open"),
        "You open the door. It creaks."
    );
    assert_ne!(english(&base, "doors.open"), english(&modded, "doors.open"));
    for id in ["doors.locked", "doors.unlock", "doors.already_open"] {
        assert_eq!(english(&base, id), english(&modded, id), "{id}");
    }
    assert_eq!(
        base.english().templates().len(),
        modded.english().templates().len()
    );
}

/// Mods laid later win an id they share; the ids only an earlier one has stay.
#[test]
fn the_last_mod_laid_wins_an_id() {
    let path = "lang/en/messages/doors.toml";
    let later = vec![(path.to_string(), "open = \"Later.\"\n".to_string())];
    let content = load(&[("creaky_doors", test_mod("creaky_doors")), ("later", later)]);
    assert_eq!(english(&content, "doors.open"), "Later.");
    assert_eq!(
        english(&content, "doors.close"),
        "You close the door. It groans shut."
    );
}

/// A file the tests put in place of a layered one replaces it whole, layers and all.
#[test]
fn inserting_a_file_drops_its_layers() {
    let mut files = ContentFiles::builtin();
    lay(&mut files, "creaky_doors", &test_mod("creaky_doors"));
    files.insert("lang/en/messages/doors.toml", "open = \"Only.\"\n");
    let content = Content::load(&files).expect("loads");
    assert_eq!(english(&content, "doors.open"), "Only.");
    assert!(content.english().templates().get("doors.close").is_none());
}

/// A text mod leaves the fingerprint as it is; a content mod's text does not move it either,
/// but its content does.
#[test]
fn text_never_moves_the_fingerprint() {
    let fp = |c: &Content| c.fingerprint_for("ascmearc");
    let base = crate::test_support::builtin();
    let text = load(&[("creaky_doors", test_mod("creaky_doors"))]);
    assert_eq!(fp(&base), fp(&text));
    let pride = load(&[("pride_month", pride_month())]);
    let both = load(&[("pride_month", pride_with_text())]);
    assert_ne!(fp(&base), fp(&pride));
    assert_eq!(fp(&pride), fp(&both), "the content pins it, not the text");
    let pride_and_text = load(&[
        ("pride_month", pride_month()),
        ("creaky_doors", test_mod("creaky_doors")),
    ]);
    assert_eq!(fp(&pride), fp(&pride_and_text));
}

/// Looks, sounds, and music pin nothing either: content mods that differ only in one share a
/// fingerprint, ones that differ in a creature do not, and a mod of them alone is no content mod.
#[test]
fn presentation_never_moves_the_fingerprint() {
    let fp = |c: &Content| c.fingerprint_for("ascmearc");
    let pride_and = |path: &str, text: &str| {
        let mut files = pride_month();
        files.push((path.to_string(), text.to_string()));
        files
    };
    let plain = load(&[("pride_month", pride_month())]);
    for path in [
        "data/looks/pace.toml",
        "data/sounds/map.toml",
        "music/tune.abc",
    ] {
        let one = pride_and(path, "a = 1");
        let mut creature = one.clone();
        creature[0].1 += "# changed\n";
        let other = load(&[("pride_month", pride_and(path, "a = 2"))]);
        let one = load(&[("pride_month", one)]);
        assert_eq!(fp(&one), fp(&other), "{path}");
        assert_eq!(fp(&one), fp(&plain), "{path}");
        let creature = load(&[("pride_month", creature)]);
        assert_ne!(fp(&one), fp(&creature), "{path}");
        let alone = load(&[("alone", vec![(path.into(), "a = 1".into())])]);
        assert!(alone.content_mods().is_empty(), "{path}");
        assert_eq!(fp(&alone), fp(&crate::test_support::builtin()), "{path}");
    }
}

/// A text mod can add a language (design §11, since L8 reads every language under `lang/`): the
/// test mod `tiny_language`'s `lang/xx/` loads on the `generic` morphology, its lines are its own,
/// the rest falls back to English, and it stays a text mod.
#[test]
fn a_text_mod_adds_a_language() {
    let base = crate::test_support::builtin();
    let content = load(&[("tiny_language", test_mod("tiny_language"))]);
    let xx = content.shown_language("xx").expect("the mod's language");
    assert_eq!(xx.name(), "Tiny");
    let written = |id: &str| xx.templates().get(id).map(|t| t.written());
    assert_eq!(written("doors.open").as_deref(), Some("Abres la puerta."));
    assert_eq!(written("doors.unlock"), None, "English renders the rest");
    let shown = content.shown_chain("xx");
    let chain: Vec<&str> = (shown.chain().into_iter()).map(|l| l.code()).collect();
    assert_eq!(chain, ["xx", "en"]);
    assert!(content.content_mods().is_empty());
    assert_eq!(
        base.fingerprint_for("ascmearc"),
        content.fingerprint_for("ascmearc")
    );
}

/// A text mod's `lang/fi/` lays over the shipped Finnish by id, as English's does: its words,
/// messages, and lines of data replace the same ids, and the rest stay the game's.
#[test]
fn a_text_mod_lays_over_the_shipped_finnish() {
    let files = |pairs: &[(&str, &str)]| {
        (pairs.iter())
            .map(|(p, t)| (p.to_string(), t.to_string()))
            .collect::<Vec<_>>()
    };
    let base = crate::test_support::builtin();
    let modded = load(&[(
        "finnish_words",
        files(&[
            ("lang/fi/lexicon/creature.toml", "rat = \"rotta/9*C\"\n"),
            (
                "lang/fi/messages/doors.toml",
                "open = \"Avaat oven narahtaen.\"\n",
            ),
            (
                "lang/fi/data/level.toml",
                "[ceaptun]\narrival = \"Tori.\"\n",
            ),
        ]),
    )]);
    let base_fi = &*base.shown_language("fi").expect("fi");
    let fi = &*modded.shown_language("fi").expect("fi");
    let rat = crate::lang::Phrase::id("creature:rat");
    let kobold = crate::lang::Phrase::id("creature:kobold");
    assert_eq!(fi.phrase(&rat, "nom", modded.lexicon()), "rotta");
    assert_eq!(
        fi.phrase(&kobold, "nom", modded.lexicon()),
        base_fi.phrase(&kobold, "nom", base.lexicon())
    );
    let written = |l: &crate::lang::Language, id: &str| l.templates().get(id).map(|t| t.written());
    assert_eq!(
        written(fi, "doors.open").as_deref(),
        Some("Avaat oven narahtaen.")
    );
    assert_eq!(
        written(fi, "doors.locked"),
        written(base_fi, "doors.locked")
    );
    let line = |l: &crate::lang::Language, key: &str| l.data_lines().get(key).map(|t| t.written());
    assert_eq!(line(fi, "level:ceaptun.arrival").as_deref(), Some("Tori."));
    assert_eq!(
        line(fi, "dungeon:lytelscraef.arrival"),
        line(base_fi, "dungeon:lytelscraef.arrival")
    );
    assert!(modded.content_mods().is_empty());
}
