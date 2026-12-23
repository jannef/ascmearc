//! Temples by faith (`world/faith/temple.rs`): Sister Hild serves the Mynster,
//! and greets a player whose faith the dark powers answer coldly at any band, while one of any
//! church of the Light is welcome; her services are the same for everyone.

use crate::test_support::{ask, beside_person, last_text, person, quiet, refused, run};
use crate::world::*;

const GREET: &str =
    "Sister Hild says: \"Peace on you. The Mynster's door is open to all who come in peace.\"";
/// Her cold lines (`greet_evil`), either first by her own order.
const COLD: [&str; 2] = [
    "Sister Hild says: \"There is blood on you. Pray first, then come back to me.\"",
    "Sister Hild says: \"Even you may be healed, in time. Not today.\"",
];

/// A run in Cēaptūn, the player of `faith` (`None`: no faith).
fn town(faith: Option<&str>) -> World {
    let mut w = quiet("ceaptun");
    let faith = faith.map(|f| w.content.faiths().id(f).expect("the faith"));
    w.player_mut().rare_mut().faith = faith;
    w
}

/// What Sister Hild says to a player of `faith` chatting with her for the first time.
fn greeting(faith: Option<&str>) -> String {
    let mut w = town(faith);
    let to = beside_person(&mut w, "hild");
    run(&mut w, &format!("chat:{to}"));
    last_text(&w)
}

#[test]
fn hild_greets_every_church_of_the_light_and_a_faith_no_face_answers() {
    let light = ["mynster", "spark", "hearth", "glimmering", "elder_light"];
    let others = ["big_ones", "frogs"];
    for faith in light.into_iter().chain(others) {
        assert_eq!(greeting(Some(faith)), GREET, "{faith}");
    }
    assert_eq!(greeting(None), GREET);
}

#[test]
fn hild_turns_a_dark_face_away_at_a_neutral_band() {
    for faith in ["dark", "howl", "weaver"] {
        let w = town(Some(faith));
        assert!(
            !w.scorns(&w.state.actors[&person(&w, "hild")]),
            "not by the band"
        );
        let said = greeting(Some(faith));
        assert!(COLD.contains(&said.as_str()), "{faith}: {said}");
    }
}

#[test]
fn a_dark_face_is_still_served() {
    let mut w = town(Some("dark"));
    ask(&mut w, "hild", "cure");
    let served = "Sister Hild says: \"Nothing ails you, child.\"";
    assert_eq!(last_text(&w), served);
}

#[test]
fn a_dialogue_naming_an_unknown_faith_is_refused() {
    refused(&[(
        "campaigns/ascmearc/data/dialogue/ceaptun.toml",
        "faith = \"mynster\"",
        "faith = \"mynstr\"",
        "unknown faith `mynstr`",
    )]);
}
