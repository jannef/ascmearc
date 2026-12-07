//! The faiths (`content/faith.rs`): every race professes one, and the loader refuses what does
//! not hold together.

use super::{Content, ContentFiles};
use crate::alignment::Alignment;
use crate::test_support::builtin;

#[test]
fn every_race_professes_a_faith() {
    let content = builtin();
    for race in &content.races().list {
        assert!(race.faith.is_some(), "{}", race.id);
    }
}

/// The built-in content with `path` replaced by (or added as) `text`, loaded: the error.
fn refused(edits: &[(&str, &str)]) -> String {
    let mut files = ContentFiles::builtin();
    for (path, text) in edits {
        files.insert(path, text);
    }
    Content::load(&files).expect_err("refused").to_string()
}

#[test]
fn the_faiths_are_checked_when_content_loads() {
    let faith = |rest: &str| {
        format!("[[faith]]\nid = \"zz\"\nname = \"the Test\"\ndescription = \"\"\n{rest}\n")
    };
    let cases = [
        (faith("face = \"grey\""), "unknown variant `grey`"),
        (
            faith("face = \"none\""),
            "a faith with no face answers nothing",
        ),
        (
            faith("face = \"holy\"\nshared = [\"mynster\"]"),
            "unknown field `shared`",
        ),
        (
            faith("face = \"holy\"\nglow = \"no_such_light\""),
            "unknown light `no_such_light`",
        ),
        (
            faith("face = \"holy\"\nside = \"grey\""),
            "unknown variant `grey`",
        ),
        (
            "[[faith]]\nid = \"mynster\"\nname = \"x\"\ndescription = \"\"\nface = \"holy\"\n"
                .to_string(),
            "duplicate faith id `mynster`",
        ),
    ];
    for (text, expected) in cases {
        let err = refused(&[("data/faiths/999-zz.toml", &text)]);
        assert!(err.contains(expected), "{text}: {err}");
    }
    // A side of its own overrides the face's.
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/faiths/999-zz.toml",
        &faith("face = \"dark\"\nside = \"unaligned\""),
    );
    let content = Content::load(&files).expect("loads");
    let zz = content.faith(content.faiths().id("zz").expect("zz"));
    assert_eq!(zz.side, Some(Alignment::Neutral));
    // A faith with no face that listens only at altars, or answers nothing, loads.
    for rest in ["listens = \"altar\"", "answers = false"] {
        let mut files = ContentFiles::builtin();
        let text = faith(&format!("face = \"none\"\n{rest}"));
        files.insert("data/faiths/999-zz.toml", &text);
        assert!(Content::load(&files).is_ok(), "{rest}");
    }
}

#[test]
fn the_races_name_faiths() {
    let races = include_str!("../../../../assets/data/races.toml");
    let cases = [
        (
            races.replace("faith = \"spark\"\n", ""),
            "race `dwarf`: a race professes a faith",
        ),
        (
            races.replace("faith = \"spark\"", "faith = \"lamp\""),
            "race `dwarf`: unknown faith `lamp`",
        ),
        (
            races.replace(
                "faiths = [\"glimmering\", \"howl\"]",
                "faiths = [\"spark\", \"howl\"]",
            ),
            "race `dwarf`: `faiths` names its own `spark`",
        ),
        (
            races.replace(
                "faiths = [\"glimmering\", \"howl\"]",
                "faiths = [\"glimmering\", \"glimmering\", \"howl\"]",
            ),
            "`faiths` names `glimmering` twice",
        ),
    ];
    for (text, expected) in cases {
        let err = refused(&[("data/races.toml", &text)]);
        assert!(err.contains(expected), "{expected}: {err}");
    }
    // Without faiths no race may name one.
    let mut files = ContentFiles::builtin();
    files.remove("data/faiths");
    let err = Content::load(&files).expect_err("refused").to_string();
    assert!(err.contains("there is no data/faiths/"), "{err}");
}

#[test]
fn a_gift_names_a_granted_talent() {
    let faith = |talent: &str| {
        format!(
            "[[faith]]\nid = \"zz\"\nname = \"the Test\"\ndescription = \"\"\nface = \"holy\"\n\
             gifts = [{{ standing = \"blessed\", talent = \"{talent}\" }}]\n"
        )
    };
    for (talent, expected) in [
        (
            "no_such_talent",
            "gift at `blessed`: no talent `no_such_talent`",
        ),
        ("alert", "gift at `blessed`: `alert` is no granted talent"),
    ] {
        let err = refused(&[("data/faiths/999-zz.toml", &faith(talent))]);
        assert!(err.contains(expected), "{talent}: {err}");
    }
}
