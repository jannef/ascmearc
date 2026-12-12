//! Temples by faith (prayer S6, #2179; `world/faith/temple.rs`): Sister Hild serves the Mynster,
//! and greets a player whose faith the dark powers answer coldly at any band, while one of any
//! church of the Light is welcome; her services are the same for everyone.

use crate::content::ContentFiles;
use crate::test_support::{run as act, texts};
use crate::world::*;
use std::sync::LazyLock;

const HILD: Pos = Pos::new(27, 25);
const GREET: &str =
    "Sister Hild says: \"Peace on you. The Mynster's door is open to all who come in peace.\"";
/// Her cold lines (`greet_evil`), either first by her own order.
const COLD: [&str; 2] = [
    "Sister Hild says: \"There is blood on you. Pray first, then come back to me.\"",
    "Sister Hild says: \"Even you may be healed, in time. Not today.\"",
];

/// Built-in content with nobody hungering.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    Arc::new(Content::load(&files).expect("builtin content"))
});

/// A run in Cēaptūn beside Sister Hild, the player of `faith` (`None`: no faith).
fn town(faith: Option<&str>) -> World {
    let mut w = World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn");
    let faith = faith.map(|f| CONTENT.faiths().id(f).expect("the faith"));
    let id = w.state.player;
    let player = w.state.actors.get_mut(&id).expect("player");
    player.pos = HILD.step(Dir::W);
    player.rare_mut().faith = faith;
    w.perceive(&mut Vec::new());
    w
}

/// What Sister Hild says to a player of `faith` chatting with her for the first time.
fn greeting(faith: Option<&str>) -> String {
    let mut w = town(faith);
    act(&mut w, "chat:E");
    texts(&w).last().expect("a line").clone()
}

#[test]
fn hild_greets_every_church_of_the_light() {
    for faith in ["mynster", "spark", "hearth", "glimmering", "elder_light"] {
        assert_eq!(greeting(Some(faith)), GREET, "{faith}");
    }
}

#[test]
fn hild_turns_a_dark_face_away_at_a_neutral_band() {
    for faith in ["dark", "howl", "weaver"] {
        let w = town(Some(faith));
        let hild = (w.state.actors.values())
            .find(|a| a.pos == HILD)
            .expect("Sister Hild");
        assert!(!w.scorns(hild), "not by the band");
        let said = greeting(Some(faith));
        assert!(COLD.contains(&said.as_str()), "{faith}: {said}");
    }
}

#[test]
fn a_faith_no_face_answers_is_greeted() {
    assert_eq!(greeting(None), GREET);
    assert_eq!(greeting(Some("big_ones")), GREET);
    assert_eq!(greeting(Some("frogs")), GREET);
}

#[test]
fn a_dark_face_is_still_served() {
    let mut w = town(Some("dark"));
    act(&mut w, "ask:E:cure");
    assert_eq!(
        texts(&w).last().expect("a line"),
        "Sister Hild says: \"Nothing ails you, child.\""
    );
}

#[test]
fn a_dialogue_naming_an_unknown_faith_is_refused() {
    let path = "campaigns/ascmearc/data/dialogue/ceaptun.toml";
    let text = include_str!("../../../../../assets/campaigns/ascmearc/data/dialogue/ceaptun.toml");
    let mut files = ContentFiles::builtin();
    files.insert(
        path,
        &text.replace("faith = \"mynster\"", "faith = \"mynstr\""),
    );
    let err = Content::load(&files)
        .expect_err("an unknown faith")
        .to_string();
    assert!(err.contains("unknown faith `mynstr`"), "{err}");
}
