//! Martial stances (#3012): `data/stances.toml` rows beyond the five fixed ids, held as
//! [`CombatStance::Martial`], made known by a talent's `stance` effect. Built on a fixture stance
//! (no shipped content has one yet).

use crate::character::CharacterSpec;
use crate::content::CombatStance::{self, *};
use crate::content::{Content, ContentFiles};
use crate::test_support::{last, run};
use crate::world::*;
use std::sync::{Arc, LazyLock};

/// A martial stance, and the talent that teaches it.
const STANCE: &str = "\n[[stance]]\nid = \"zephyr\"\nname = \"Zephyr stance\"\nto_hit = 3\n\
                      damage = -1\ndodge = 2\n";
const TALENT: &str = "[[talent]]\nid = \"zephyr_stance\"\nname = \"Zephyr stance\"\ntree = \"finesse\"\n\
                      description = \"You know the zephyr stance.\"\n\
                      effects = [{ kind = \"stance\", stance = \"zephyr\" }]\n\
                      systems = [\"stances\"]\n";

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.edit_table("stances", |text| format!("{text}{STANCE}"));
    files.insert("data/talents/zephyr_stance.toml", TALENT);
    Arc::new(Content::load(&files).expect("test content is valid"))
});

/// The fixture's martial stance.
fn zephyr() -> CombatStance {
    CONTENT.stances().find("zephyr").expect("the zephyr stance")
}

/// A human `class` in the showcase.
fn world(class: &str) -> World {
    let spec: CharacterSpec = format!("human,male,{class}").parse().expect("a character");
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "pious".into()]);
    World::start_run(
        CONTENT.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world")
}

/// A human `class` who knows the zephyr stance.
fn knowing(class: &str) -> World {
    let mut w = world(class);
    w.player_mut()
        .rare_mut()
        .talents
        .take("zephyr_stance", None);
    w
}

fn stance(w: &World) -> CombatStance {
    w.perception().own_stance()
}

#[test]
fn a_martial_stance_applies_its_trade() {
    let mut w = knowing("warrior");
    let content = w.content().clone();
    let neutral = w.state().player().melee(&content);
    let dv = w.perception().own_defence();
    run(&mut w, "stance:zephyr");
    assert_eq!(stance(&w), zephyr());
    // The fixture's row, as written (not as `stance_def` resolves it).
    let def = (content.stances().all().iter())
        .find(|s| s.id == "zephyr")
        .expect("the row");
    let profile = w.state().player().melee(&content);
    assert_eq!(profile.to_hit - neutral.to_hit, def.to_hit);
    assert_eq!(profile.bonus - neutral.bonus, def.damage);
    assert_eq!(w.perception().own_defence() - dv, def.dodge);
}

#[test]
fn taking_a_martial_stance_names_it() {
    let mut w = knowing("warrior");
    run(&mut w, "stance:zephyr");
    assert_eq!(last(&w), "You take the zephyr stance.");
}

#[test]
fn a_step_from_a_martial_stance_is_a_step_from_neutral() {
    let mut w = knowing("warrior");
    run(&mut w, "stance:zephyr");
    let now = stance(&w);
    assert_eq!(
        (now.more_aggressive(), now.more_defensive()),
        (Aggressive, Defensive)
    );
}

#[test]
fn the_end_of_a_rage_taken_from_a_martial_stance_is_aggressive() {
    let mut w = knowing("berserker");
    run(&mut w, "stance:zephyr use:rage");
    assert_eq!(stance(&w), Frenzy);
    run(&mut w, "wait*30");
    assert_eq!(stance(&w), Aggressive);
}

#[test]
fn only_the_stance_talent_makes_a_martial_stance_known() {
    let mut w = world("warrior");
    let out = run(&mut w, "stance:zephyr").remove(0);
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(last(&w), "You do not know the zephyr stance.");
    assert_eq!(stance(&w), Neutral);
    w.player_mut()
        .rare_mut()
        .talents
        .take("zephyr_stance", None);
    run(&mut w, "stance:zephyr");
    assert_eq!(stance(&w), zephyr());
}

#[test]
fn a_martial_stance_comes_back_from_a_save() {
    let mut w = knowing("warrior");
    run(&mut w, "stance:zephyr");
    let back = crate::save::decode(&crate::save::encode(&w), CONTENT.clone()).expect("loads");
    assert_eq!(back.perception().own_stance(), zephyr());
}

#[test]
fn a_stance_by_no_id_is_refused_by_name() {
    let mut w = world("warrior");
    run(&mut w, "stance:sideways");
    assert_eq!(last(&w), "There is no stance `sideways`.");
    assert_eq!(stance(&w), Neutral);
}
