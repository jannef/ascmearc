//! Gammer Wynflæd's second quest, a sprig of rowan carried up to Master Ordgar on Drȳtorr's top:
//! her word of him as her first quest is done, the hand-in and its experience, and his thanks,
//! which lead into his quarrel. The tower itself is `wizard_towers_tests.rs`'s.

use crate::character::CharacterSpec;
use crate::content::QuestKind;
use crate::test_support::{
    QUIET as CONTENT, ask, beside_person, carried, heard, placed_cell, quest_log, quiet,
    replays_and_saves, run, stage, texts, topics,
};
use crate::world::*;

const FIRST: &str = "taken_under_the_hill";
const ROWAN: &str = "rowan_for_the_wizard";
const HAND_IN: &str = "quest-rowan_for_the_wizard";

#[test]
fn the_wise_woman_tells_of_the_wizard_and_sends_her_rowan() {
    let quest = |id: &str| CONTENT.quest(CONTENT.quest_id(id).expect(id));
    assert_eq!(quest(ROWAN).kind(), QuestKind::Deliver);
    let done = &quest(FIRST).texts.done;
    let of_him = "a learned man in a tower. Ask me of him.";
    assert!(done.ends_with(of_him), "{done}");
    let mut w = quiet("holtwic");
    // Not before Ælfrun is home.
    assert!(!topics(&w, "wynflaed").iter().any(|t| t == HAND_IN));
    run(&mut w, &format!("quest_done:{FIRST}"));
    ask(&mut w, "wynflaed", HAND_IN);
    assert_eq!(stage(&w, ROWAN), Some(Stage::Active));
    assert_eq!(carried(&w, "rowan_sprig"), 1);
    assert!(heard(&w, "Gammer Wynflæd says: \"There's a learned man"));
    assert!(w.state.revealed.contains("drytorr"), "the tower is marked");
}

/// The rowan given by the wise-woman, and the player beside Master Ordgar on his top floor.
fn at_ordgar_with_the_rowan() -> World {
    let mut w = quiet("holtwic");
    run(&mut w, &format!("quest_done:{FIRST}"));
    ask(&mut w, "wynflaed", HAND_IN);
    w.travel("drytorr_top", None).expect("the top");
    beside_person(&mut w, "ordgar");
    w
}

#[test]
fn master_ordgar_talks_of_his_tower() {
    let mut w = at_ordgar_with_the_rowan();
    let to = beside_person(&mut w, "ordgar");
    run(&mut w, &format!("chat:{to}"));
    let line = "Master Ordgar says: \"A caller, and up my stair";
    assert!(heard(&w, line), "{:?}", texts(&w));
}

#[test]
fn handed_over_the_rowan_is_paid_in_experience() {
    let before = at_ordgar_with_the_rowan();
    assert_eq!(topics(&before, "ordgar")[0], HAND_IN);
    let mut w = before.clone();
    ask(&mut w, "ordgar", HAND_IN);
    assert_eq!(stage(&w, ROWAN), Some(Stage::Done));
    assert_eq!(carried(&w, "rowan_sprig"), 0);
    assert!(heard(&w, "Master Ordgar says: \"Rowan and red thread."));
    assert!(heard(&w, "Quest complete: A sprig of rowan."));
    let reward = &CONTENT.quest(CONTENT.quest_id(ROWAN).expect(ROWAN)).reward;
    assert_eq!(w.state.experience - before.state.experience, reward.xp);
}

#[test]
fn his_thanks_lead_into_the_quarrel_with_none_killed_yet() {
    let mut w = at_ordgar_with_the_rowan();
    ask(&mut w, "ordgar", HAND_IN);
    let lead = "I have a quarrel I cannot walk to";
    assert!(texts(&w).iter().any(|m| m.contains(lead)));
    assert_eq!(topics(&w, "ordgar")[0], "quest-the_wizards_quarrel");
    run(&mut w, "levelup:auto");
    ask(&mut w, "ordgar", "quest-the_wizards_quarrel");
    let log = quest_log(&w);
    let quarrel = log.iter().find(|q| q.id == "the_wizards_quarrel");
    assert_eq!(quarrel.expect("logged").status, "0 / 2 killed.");
}

/// In Holtwīc beside the wise-woman, her rowan asked for, out to the overworld and down onto the
/// tower's cell, and from there put on the highest trap floor's `<`, up it, and beside Ordgar for
/// the hand-in.
#[test]
fn from_holtwic_to_the_top_and_the_hand_in_replays_and_saves() {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let start = World::start_run(CONTENT.clone(), "holtwic", None, Some(&spec), None, true);
    let start = start.expect("a run");
    let mut there = start.clone();
    let to_her = beside_person(&mut there, "wynflaed");
    let by_her = there.player_pos();
    there.travel("drytorr_top", None).expect("the top");
    let to_him = beside_person(&mut there, "ordgar");
    let by_him = there.player_pos();
    let (cell, _) = (CONTENT.hidden_location("ascmearc", "drytorr")).expect("Drȳtorr");
    let below = cell.step(Dir::S);
    let tower = CONTENT.dungeon("drytorr_tower").expect("its floors");
    let up = tower.tower.as_ref().expect("a tower").stairs[tower.depth as usize];
    let up = placed_cell(&there, "drytorr_top", up);
    let actions = format!(
        "goto:{},{} quest_done:{FIRST} ask:{to_her}:{HAND_IN} ascend goto:{},{} move:N descend \
         travel:{} levelup:auto goto:{},{} ascend levelup:auto goto:{},{} ask:{to_him}:{HAND_IN}",
        by_her.x,
        by_her.y,
        below.x,
        below.y,
        tower.level_id(tower.depth),
        up.x,
        up.y,
        by_him.x,
        by_him.y
    );
    let (w, _) = replays_and_saves(start, &actions);
    assert_eq!(stage(&w, ROWAN), Some(Stage::Done), "{:?}", texts(&w));
}

/// The wizards' towers found first, whoever would mark one says that there is nothing to mark.
#[test]
fn a_tower_found_already_is_not_marked() {
    let mut w = quiet("holtwic");
    run(&mut w, "reveal:drytorr reveal:wedertorr reveal:steorratorr");
    run(&mut w, &format!("quest_done:{FIRST}"));
    ask(&mut w, "wynflaed", HAND_IN);
    w.travel("drytorr_top", None).expect("the top");
    ask(&mut w, "ordgar", HAND_IN);
    run(&mut w, "levelup:auto");
    ask(&mut w, "ordgar", "quest-the_wizards_quarrel");
    let count = |part: &str| texts(&w).iter().filter(|t| t.contains(part)).count();
    assert_eq!(count("I've nothing to mark"), 1);
    assert_eq!(count("I have nothing to mark"), 1);
    for marks in [
        "I'll mark the tower",
        "I have marked them both",
        "on your map.",
    ] {
        // The dev action's own word of the three marks nothing by anybody.
        let by_them = |t: &&String| t.contains(marks) && !t.contains("(dev)");
        assert_eq!(texts(&w).iter().filter(by_them).count(), 0, "{marks}");
    }
}
