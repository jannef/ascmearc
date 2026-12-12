//! The stance menu's rows (#3013, `stance_menu.rs`): every stance the player knows, each with
//! why it may not be taken now, if it may not (one test a reason), and the same check refusing
//! `stance:`. Built on a fixture martial stance whose style is fought with bare hands (no shipped
//! content has one yet). The craving's floor is `craving_rows_tests.rs`'s.

use crate::character::CharacterSpec;
use crate::content::CombatStance::{self, *};
use crate::content::{Content, ContentFiles};
use crate::test_support::{last, run};
use crate::world::*;
use std::sync::{Arc, LazyLock};

/// A martial stance, its style fought with bare hands, and the talent that teaches the stance.
const STANCE: &str = "\n[[stance]]\nid = \"zephyr\"\nname = \"Zephyr stance\"\ndodge = 2\n";
const STYLE: &str = "\n[[skill]]\nid = \"zephyr_style\"\nname = \"Zephyr style\"\n\
                     phrase = \"at the zephyr style\"\nrole = \"style\"\nstance = \"zephyr\"\n\
                     weapons = [\"unarmed\"]\ncurve = \"melee\"\n";
const TALENT: &str = "[[talent]]\nid = \"zephyr_stance\"\nname = \"Zephyr stance\"\ntree = \"finesse\"\n\
                      description = \"You know the zephyr stance.\"\n\
                      effects = [{ kind = \"stance\", stance = \"zephyr\" }]\n\
                      systems = [\"stances\"]\n";

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.edit_table("stances", |text| format!("{text}{STANCE}"));
    files.edit_table("weapon_skills", |text| format!("{text}{STYLE}"));
    files.insert("data/talents/zephyr_stance.toml", TALENT);
    Arc::new(Content::load(&files).expect("test content is valid"))
});

fn zephyr() -> CombatStance {
    CONTENT.stances().find("zephyr").expect("the zephyr stance")
}

/// A human `class` in the showcase, who knows the zephyr stance.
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
    w.player_mut()
        .rare_mut()
        .talents
        .take("zephyr_stance", None);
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
    assert_eq!(listed, [Coward, Defensive, Neutral, Aggressive, zephyr()]);
    let held: Vec<CombatStance> = (w.perception().stances().into_iter())
        .filter(|row| row.held)
        .map(|row| row.stance)
        .collect();
    assert_eq!(held, [Neutral]);
}

#[test]
fn a_martial_stance_not_known_is_not_listed() {
    let mut w = knowing("warrior");
    w.player_mut().rare_mut().talents = Default::default();
    assert!(rows(&w).iter().all(|&(s, _)| s != zephyr()));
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
    assert_eq!(refused(&w, zephyr()), Some(StanceRefusal::NotSoHeld));
    assert_eq!(
        refused(&w, Aggressive),
        None,
        "a fixed stance any weapon may"
    );
    run(&mut w, "remove:main_hand remove:off_hand");
    assert_eq!(refused(&w, zephyr()), None);
}

#[test]
fn taking_a_martial_stance_with_a_weapon_not_its_own_is_refused_by_the_same_check() {
    let mut w = knowing("warrior");
    let out = run(&mut w, "stance:zephyr").remove(0);
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(
        last(&w),
        "You do not hold the weapons for the zephyr stance."
    );
    assert_eq!(w.perception().own_stance(), Neutral);
}
