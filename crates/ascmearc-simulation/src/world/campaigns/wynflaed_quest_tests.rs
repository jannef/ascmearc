//! Gammer Wynflæd's quest, "Taken under the hill" (`campaigns/ascmearc/data/quests/
//! wynflaed.toml`): the Ascmearc's first escort. Asked, she marks Ælfhām on the map and Ælfrun
//! is made on the moss bed at its bottom (`escort_waits.rs`), or there as the floor is first made;
//! spoken with, the girl follows in the coward stance, and home in Holtwīc she says her thanks
//! and the wise-woman pays. Made once only; her death closes nothing of the chain after
//! it; the load checks of `waits`; a replay.

use crate::content::CombatStance;
use crate::test_support::{
    QUIET as CONTENT, ask, beside_person, carried, heard, quest_log, quiet, refused,
    replays_and_saves, run, stage, texts, topics,
};
use crate::world::combat::fight::Harm;
use crate::world::*;

const QUEST: &str = "taken_under_the_hill";
const HAND_IN: &str = "quest-taken_under_the_hill";
const BOTTOM: &str = "aelfham:3";

/// Beside Gammer Wynflæd, asked about her quest.
fn given() -> World {
    let mut w = quiet("holtwic");
    ask(&mut w, "wynflaed", HAND_IN);
    w
}

/// Every Ælfrun in the run.
fn aelfruns(w: &World) -> Vec<&Actor> {
    let named = |a: &&Actor| a.rare().npc.as_deref() == Some("aelfrun");
    w.state.actors.values().filter(named).collect()
}

fn aelfrun(w: &World) -> &Actor {
    w.state.actors.named("aelfrun").expect("Ælfrun")
}

/// Ælfrun, one alone, waits on the moss bed at the bottom.
fn waits_on_the_moss_bed(w: &World) {
    let girl = aelfruns(w);
    assert_eq!(girl.len(), 1);
    let places = &crate::test_support::level_of(w, BOTTOM).places;
    let bed = places.iter().find(|(_, p)| p.name == "the moss bed");
    let (&bed, _) = bed.expect("the moss bed");
    assert_eq!(
        (crate::test_support::place_of(w, girl[0]), girl[0].pos),
        (BOTTOM, bed)
    );
}

#[test]
fn asked_she_marks_the_mound_and_the_girl_waits_at_the_bottom() {
    let mut w = given();
    assert_eq!(stage(&w, QUEST), Some(Stage::Active));
    assert!(heard(&w, "Gammer Wynflæd says: \"It's Ælfrun, my dear"));
    assert!(w.state.revealed.contains("aelfham"), "the mound on the map");
    assert_eq!(quest_log(&w)[0].name, "Taken under the hill");
    assert!(aelfruns(&w).is_empty(), "the floor is not made yet");
    w.travel(BOTTOM, None).expect("down");
    waits_on_the_moss_bed(&w);
    let girl = aelfrun(&w);
    assert_eq!(CONTENT.creature(girl.creature).id, "cottar");
    assert!(girl.rare().ally.is_none());
    // Back up and down again: still one.
    w.travel("holtwic", None).expect("up");
    w.travel(BOTTOM, None).expect("down again");
    waits_on_the_moss_bed(&w);
}

#[test]
fn a_bottom_made_before_the_asking_has_her_when_it_is_come_to_again() {
    let mut w = quiet("holtwic");
    w.travel(BOTTOM, None).expect("down");
    assert!(aelfruns(&w).is_empty(), "no quest, no girl");
    w.travel("holtwic", None).expect("back");
    ask(&mut w, "wynflaed", HAND_IN);
    w.travel(BOTTOM, None).expect("down again");
    waits_on_the_moss_bed(&w);
}

/// Ælfrun in the run already, the bottom's escorts placed again read no other actor: she is
/// found by her npc id, never in the whole map.
#[test]
fn the_girl_in_the_run_is_found_by_her_npc_id_alone() {
    let mut w = given();
    w.travel(BOTTOM, None).expect("down");
    let girl = aelfrun(&w).id;
    let others = (w.state.actors.keys().copied()).filter(|&id| id != girl);
    crate::world::turn::actors::probe::watch(others.collect());
    crate::world::people::escort_waits::place_waiting(&mut w.state, &CONTENT);
    assert_eq!(crate::world::turn::actors::probe::touched(), 0);
}

/// The quest given, and the player beside Ælfrun on her moss bed, having spoken with her.
fn spoken_with() -> World {
    let mut w = given();
    w.travel(BOTTOM, None).expect("down");
    let to = beside_person(&mut w, "aelfrun");
    run(&mut w, &format!("chat:{to}"));
    w
}

#[test]
fn spoken_with_she_follows_as_the_quests_escort_a_coward() {
    let w = spoken_with();
    assert!(heard(&w, "Ælfrun says: \"You're real?"));
    let girl = aelfrun(&w);
    assert_eq!(girl.escorting(), Some(QUEST));
    assert_eq!(girl.stance, CombatStance::Coward);
}

#[test]
fn brought_home_over_the_map_she_stays_and_the_wise_woman_pays() {
    let mut w = spoken_with();
    let gold = carried(&w, "gold_coin");
    let (mound, _) = CONTENT
        .hidden_location("ascmearc", "aelfham")
        .expect("Ælfhām");
    w.travel("ascmearc", Some(mound)).expect("out");
    assert_eq!(stage(&w, QUEST), Some(Stage::Active));
    assert!(aelfrun(&w).in_retinue(), "along on the map");
    w.travel("holtwic", None).expect("home");
    assert_eq!(stage(&w, QUEST), Some(Stage::Done));
    let girl = aelfrun(&w);
    assert_eq!(girl.level, "holtwic");
    assert!(girl.rare().ally.is_none(), "no longer following");
    assert!(heard(&w, "Ælfrun says: \"Holtwīc!"));
    assert!(heard(&w, "Gammer Wynflæd says: \"Bless you"));
    assert!(heard(&w, "Quest complete: Taken under the hill."));
    assert!(heard(&w, "Gammer Wynflæd gives you"));
    let reward = &CONTENT.quest(CONTENT.quest_id(QUEST).expect(QUEST)).reward;
    assert_eq!(carried(&w, "gold_coin"), gold + reward.gold);
}

/// The quest given and Ælfrun dead at the bottom (not by the player's hand), the player home.
fn failed() -> World {
    let mut w = given();
    w.travel(BOTTOM, None).expect("down");
    let girl = aelfrun(&w).id;
    assert!(w.hurt(girl, 10_000, Harm::Barbs(w.state.player), &mut Vec::new()));
    assert_eq!(stage(&w, QUEST), Some(Stage::Failed));
    w.travel("holtwic", None).expect("home");
    w
}

#[test]
fn failed_the_quest_pays_nothing_and_is_not_offered_again() {
    let (before, w) = (given(), failed());
    assert!(!topics(&w, "wynflaed").iter().any(|t| t == HAND_IN));
    assert!(!heard(&w, "Quest complete: Taken under the hill."));
    assert_eq!(carried(&w, "gold_coin"), carried(&before, "gold_coin"));
}

#[test]
fn failed_the_chain_after_it_goes_on() {
    let mut w = failed();
    let xp = w.state.experience;
    ask(&mut w, "wynflaed", "quest-rowan_for_the_wizard");
    assert_eq!(w.state.experience, xp, "nothing for the girl");
    assert_eq!(stage(&w, "rowan_for_the_wizard"), Some(Stage::Active));
    assert!(heard(&w, "Gammer Wynflæd says: \"There's a learned man"));
    assert!(w.state.revealed.contains("drytorr"));
    w.travel("drytorr_top", None).expect("the top");
    ask(&mut w, "ordgar", "quest-rowan_for_the_wizard");
    assert_eq!(stage(&w, "rowan_for_the_wizard"), Some(Stage::Done));
    assert_eq!(topics(&w, "ordgar")[0], "quest-the_wizards_quarrel");
    run(&mut w, "levelup:auto");
    ask(&mut w, "ordgar", "quest-the_wizards_quarrel");
    assert_eq!(stage(&w, "the_wizards_quarrel"), Some(Stage::Active));
    for tower in ["wedertorr", "steorratorr"] {
        assert!(w.state.revealed.contains(tower), "{tower} is marked");
    }
    assert_eq!(stage(&w, QUEST), Some(Stage::Failed), "still");
}

#[test]
fn waits_is_checked_at_load() {
    let quests = "campaigns/ascmearc/data/quests/wynflaed.toml";
    let (at, level) = ("at = \"the moss bed\"", "level = \"aelfham:3\"");
    let creature = "creature = \"cottar\"";
    refused(&[
        (quests, at, "at = \"the hay loft\"", "0 places named"),
        (quests, level, "level = \"aelfham:2\"", "0 places named"),
        (quests, level, "level = \"aelfham:9\"", "unknown level"),
        (
            quests,
            creature,
            "creature = \"cotter\"",
            "unknown creature",
        ),
    ]);
}

#[test]
fn the_asking_replays_and_saves() {
    // Walk to her, between the star boys, ask, and go on talking.
    let actions = format!(
        "move:NW move:W*5 move:SW move:W*12 move:NW move:W*3 ask:NW:{HAND_IN} ask:NW:{HAND_IN} \
         chat:NW wait*3"
    );
    let (w, _) = replays_and_saves(quiet("holtwic"), &actions);
    assert_eq!(stage(&w, QUEST), Some(Stage::Active));
    let reminder = "Gammer Wynflæd says: \"Ælfrun's under the hill still";
    assert!(heard(&w, reminder), "{:?}", texts(&w));
}
