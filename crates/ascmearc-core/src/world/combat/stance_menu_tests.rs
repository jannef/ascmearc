//! The stance menu's rows (#3013, `stance_menu.rs`): every stance the player knows, each with
//! why it may not be taken now, if it may not (one test a reason), and the same check refusing
//! `stance:`. Built on a fixture martial stance fought with bare hands (no shipped content has
//! one yet). The craving's floor is `craving_rows_tests.rs`'s.

use crate::character::CharacterSpec;
use crate::content::CombatStance::{self, *};
use crate::content::{Content, ContentFiles};
use crate::test_support::{last, run};
use crate::world::*;
use std::sync::{Arc, LazyLock};

/// A martial stance fought with bare hands, and the talent that teaches it.
const STANCE: &str = "\n[[stance]]\nid = \"wind\"\nname = \"Wind stance\"\ndodge = 2\n\
                      weapons = [\"unarmed\"]\n";
const TALENT: &str = "[[talent]]\nid = \"wind_stance\"\nname = \"Wind stance\"\ntree = \"finesse\"\n\
                      description = \"You know the wind stance.\"\n\
                      effects = [{ kind = \"stance\", stance = \"wind\" }]\n\
                      systems = [\"stances\"]\n";

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.edit_table("stances", |text| format!("{text}{STANCE}"));
    files.insert("data/talents/wind_stance.toml", TALENT);
    Arc::new(Content::load(&files).expect("test content is valid"))
});

fn wind() -> CombatStance {
    CONTENT.stances().find("wind").expect("the wind stance")
}

/// A human `class` in the showcase, who knows the wind stance.
fn knowing(class: &str) -> World {
    let spec: CharacterSpec = format!("human,male,{class}").parse().expect("a character");
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "pious".into()]);
    let mut w = World::start_run(
        CONTENT.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    w.player_mut().talents.take("wind_stance", None);
    w
}

/// The menu's rows: each stance, and why it may not be taken now.
fn rows(w: &World) -> Vec<(CombatStance, Option<StanceRefusal>)> {
    (w.perception().stances().into_iter())
        .map(|row| (row.stance, row.refused))
        .collect()
}

fn refused(w: &World, stance: CombatStance) -> Option<StanceRefusal> {
    let row = (w.perception().stances().into_iter()).find(|row| row.stance == stance);
    row.expect("listed").refused
}

#[test]
fn the_menu_lists_the_chosen_stances_then_the_martial_ones_known() {
    let w = knowing("warrior");
    let listed: Vec<CombatStance> = rows(&w).into_iter().map(|(s, _)| s).collect();
    assert_eq!(listed, [Coward, Defensive, Neutral, Aggressive, wind()]);
    let held: Vec<CombatStance> = (w.perception().stances().into_iter())
        .filter(|row| row.held)
        .map(|row| row.stance)
        .collect();
    assert_eq!(held, [Neutral]);
}

#[test]
fn a_martial_stance_not_known_is_not_listed() {
    let mut w = knowing("warrior");
    w.player_mut().talents = Default::default();
    assert!(rows(&w).iter().all(|&(s, _)| s != wind()));
}

#[test]
fn rage_holds_every_stance_and_lists_the_frenzy_held() {
    let mut w = knowing("berserker");
    run(&mut w, "use:rage");
    let listed = rows(&w);
    assert_eq!(refused(&w, Defensive), Some(StanceRefusal::Raging));
    let frenzy = w
        .perception()
        .stances()
        .into_iter()
        .find(|r| r.stance == Frenzy);
    assert!(frenzy.is_some_and(|row| row.held));
    assert!(
        (listed.iter())
            .filter(|&&(s, _)| s != Frenzy)
            .all(|&(_, why)| why == Some(StanceRefusal::Raging))
    );
}

#[test]
fn the_frenzy_needs_rage_and_is_not_listed_without_it() {
    let w = knowing("berserker");
    assert!(rows(&w).iter().all(|&(s, _)| s != Frenzy));
    let actor = w.state().player();
    assert_eq!(
        actor.stance_refusal(w.content(), Frenzy),
        Some(StanceRefusal::NeedsRage)
    );
}

#[test]
fn a_martial_stance_is_refused_with_a_weapon_not_its_own_in_hand() {
    let mut w = knowing("warrior");
    assert_eq!(refused(&w, wind()), Some(StanceRefusal::NotSoHeld));
    assert_eq!(
        refused(&w, Aggressive),
        None,
        "a fixed stance any weapon may"
    );
    run(&mut w, "remove:main_hand remove:off_hand");
    assert_eq!(refused(&w, wind()), None);
}

#[test]
fn taking_a_martial_stance_with_a_weapon_not_its_own_is_refused_by_the_same_check() {
    let mut w = knowing("warrior");
    let out = run(&mut w, "stance:wind").remove(0);
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(last(&w), "You do not hold the weapons for the wind stance.");
    assert_eq!(w.perception().own_stance(), Neutral);
}

#[test]
fn the_loader_refuses_a_stance_fought_with_no_weapon_skill() {
    let mut files = ContentFiles::builtin();
    let bad = STANCE.replace("\"unarmed\"", "\"fists\"");
    files.edit_table("stances", |text| format!("{text}{bad}"));
    let e = Content::load(&files).expect_err("refused");
    assert!(
        e.message.contains("no weapon skill `fists`"),
        "{}",
        e.message
    );
}
