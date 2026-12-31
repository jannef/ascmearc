//! Cēaptūn's quests: the three chains of Reeve Leofric,
//! Sister Hild, and Factor Wulfrun, each offered one at a time; the two reveals (Fennmynster as
//! the fen minster is accepted, Fyrdelf as the lost shaft is, which waits for the barrow's
//! heart); the chalice handed in; and the branches' arrival lines. Taking up the chalice is
//! replayed in `hild_welcome_tests.rs`.

use crate::dump::{self, Layer};
use crate::test_support::{
    QUIET as CONTENT, ask, carried, gives, last_text, plain_marks, quest_log, quests, quests_done,
    quiet, refused, run, texts, times_said, times_said_part, topics,
};
use crate::world::*;

/// The first thing `npc` offers with `done` handed in.
fn first(npc: &str, done: &[&str]) -> String {
    let mut w = quiet("ceaptun");
    quests_done(&mut w, done);
    topics(&w, npc)[0].clone()
}

#[test]
fn each_giver_offers_the_first_quest_of_their_chain_not_done() {
    let w = quiet("ceaptun");
    let hild = ["mynster", "fen", "cure", "mend", "decurse"];
    assert_eq!(topics(&w, "hild")[0], "quest-grave_goods");
    assert_eq!(topics(&w, "hild")[1..], hild);
    let leofric = ["quest-barrow_rats", "town", "barrow", "duke"];
    assert_eq!(topics(&w, "leofric"), leofric);
    // Godgifu gives none.
    let godgifu = ["barrows", "marsh", "mines", "volcano", "pass", "seat"];
    assert_eq!(topics(&w, "godgifu"), godgifu);
    let hearts = ["barrow_rats", "barrow_heart"];
    for (npc, done, next) in [
        ("hild", &["grave_goods"][..], "quest-fen_minster"),
        ("hild", &["grave_goods", "fen_minster"], "quest-water_keeps"),
        ("leofric", &["barrow_rats"], "quest-barrow_heart"),
        ("leofric", &hearts, "quest-wight"),
        // Wulfrun's chain waits for the barrow's heart.
        ("wulfrun", &[], "diggings"),
        ("wulfrun", &["barrow_rats"], "diggings"),
        ("wulfrun", &hearts, "quest-lost_shaft"),
    ] {
        assert_eq!(first(npc, done), next, "{npc} after {done:?}");
    }
}

/// The barrow's heart done, the player `short` of the level the lost shaft waits for, asking
/// Wulfrun for it.
fn asked_for_the_shaft(short: u8) -> World {
    let mut w = quiet("ceaptun");
    quests_done(&mut w, &["barrow_rats", "barrow_heart"]);
    let def = CONTENT.quest(CONTENT.quest_id("lost_shaft").expect("the quest"));
    let level = def.min_level.as_ref().expect("a level it waits for").0;
    crate::test_support::level_to_spent(&mut w, level - short);
    ask(&mut w, "wulfrun", "quest-lost_shaft");
    w
}

#[test]
fn asked_too_early_wulfrun_gives_and_marks_nothing() {
    let w = asked_for_the_shaft(1);
    let not_yet = "Factor Wulfrun says: \"The old diggings? Oh, I think not, not yet.";
    assert!(last_text(&w).starts_with(not_yet), "{}", last_text(&w));
    assert!(quest_log(&w).iter().all(|q| q.id != "lost_shaft"));
    assert!(w.state.revealed.is_empty());
    assert_eq!(topics(&w, "wulfrun")[0], "quest-lost_shaft", "still asked");
}

#[test]
fn asked_at_its_level_wulfrun_marks_fyrdelf_on_the_map() {
    let mut w = asked_for_the_shaft(0);
    assert!(w.state.revealed.contains("fyrdelf"));
    let marks = "Factor Wulfrun marks Fyrdelf on your map.";
    assert_eq!(last_text(&w), marks);
    assert_eq!(
        quest_log(&w)[0].objective,
        "Factor Wulfrun wants you to reach Fyrdelf 2. The shaft lies in Ascdūn, in the hills under Fyrbeorg, east of Rīn and south of the fen."
    );
    // The overworld made after the reveal shows the marked way in alone.
    run(&mut w, "ascend"); // the quick leave: nobody in town is hostile
    assert_eq!(w.perception().level_id(), "ascmearc");
    let known = dump::layer_rows(&w, Layer::Locations).join("\n");
    assert!(known.contains("(41, 80) Fyrdelf"), "{known}");
    assert!(!known.contains("Fennmynster"), "{known}");
}

/// Fyrdelf found and its second level reached before Wulfrun tells of it: she has nothing to mark,
/// and the quest is done as it is given.
#[test]
fn the_shaft_found_first_is_done_as_it_is_given() {
    let mut w = quiet("ceaptun");
    quests_done(&mut w, &["barrow_rats", "barrow_heart"]);
    run(&mut w, "reveal:fyrdelf");
    w.travel("fyrdelf:2", None).expect("down");
    w.travel("ceaptun", None).expect("back to town");
    crate::test_support::level_to_spent(&mut w, 5);
    ask(&mut w, "wulfrun", "quest-lost_shaft");
    assert_eq!(
        times_said(&w, "Factor Wulfrun marks Fyrdelf on your map."),
        0
    );
    assert_eq!(times_said_part(&w, "I shall mark it"), 0);
    assert_eq!(times_said_part(&w, "You have found the place already"), 1);
    ask(&mut w, "wulfrun", "quest-lost_shaft");
    let quest = w.state.quests.record("lost_shaft").expect("given");
    assert_eq!(quest.completed, 1);
}

/// Grave goods asked for, and the chalice handed in for it.
fn hand_in_the_chalice(w: &mut World) {
    ask(w, "hild", "quest-grave_goods");
    gives(w, "silver_chalice", 1);
    ask(w, "hild", "quest-grave_goods");
}

#[test]
fn the_chalice_handed_in_is_taken_and_paid_for() {
    let mut w = quiet("ceaptun");
    hand_in_the_chalice(&mut w);
    assert_eq!(carried(&w, "silver_chalice"), 0);
    let quest = CONTENT.quest(CONTENT.quest_id("grave_goods").expect("the quest"));
    assert_eq!(carried(&w, "gold_coin"), quest.reward.gold);
    assert!(w.state.revealed.is_empty());
}

#[test]
fn the_fen_minster_is_marked_as_sister_hild_sends_the_player() {
    let mut w = quiet("ceaptun");
    quests_done(&mut w, &["grave_goods"]);
    ask(&mut w, "hild", "quest-fen_minster");
    assert!(w.state.revealed.contains("fennmynster"));
    let lines = texts(&w);
    let marks = "Sister Hild marks Fennmynster on your map.";
    let at = lines.iter().position(|l| l == marks).expect("she marks it");
    assert!(lines[at - 1].contains("Here, let me show you"));
    let log = quest_log(&w);
    let minster = log.iter().find(|q| q.name == "The fen minster");
    assert_eq!(
        minster.expect("in the log").objective,
        "Sister Hild wants you to reach Fennmynster 3. The minster lies in Micelfenn, east of Fennhām."
    );
    // Asked again she reminds, and marks nothing twice.
    ask(&mut w, "hild", "quest-fen_minster");
    assert!(!last_text(&w).contains("marks"));
}

#[test]
fn grave_goods_trains_heal_in_one_untrained() {
    let mut w = quiet("ceaptun");
    let heal = CONTENT.skill_id("heal").expect("heal");
    assert_eq!(w.state.player().skills.get(heal), None);
    let levels = w.state.levels_rng.clone();
    hand_in_the_chalice(&mut w);
    let trained = w.state.player().skills.get(heal).expect("trained now");
    assert!((1..=4).contains(&trained.value), "1d4: {}", trained.value);
    assert_eq!(trained.marks, 0);
    assert_ne!(w.state.levels_rng, levels, "rolled on the levels stream");
    let log = texts(&w);
    let taught = "Sister Hild shows you how to dress a wound.";
    assert!(log.iter().any(|m| m == taught), "{log:?}");
    assert!(!log.iter().any(|m| m.contains("more of healing")));
}

#[test]
fn grave_goods_gives_a_trained_healer_a_hundred_marks() {
    let mut w = quiet("ceaptun");
    let heal = CONTENT.skill_id("heal").expect("heal");
    plain_marks(&mut w);
    w.edit_player().add_skill(heal, 30);
    w.edit_player().skills.mark(heal);
    hand_in_the_chalice(&mut w);
    // The hundred marks gather for Heal's next level-up roll; nothing rolls by itself.
    let trained = w.state.player().skills.get(heal).expect("heal");
    assert_eq!((trained.value, trained.marks), (30, 101));
    let log = texts(&w);
    let more = "You learn more of healing.";
    assert!(log.iter().any(|m| m == more), "{log:?}");
    assert!(!log.iter().any(|m| m == "Your heal improves."), "{log:?}");
    assert!(!log.iter().any(|m| m.contains("dress a wound")));
}

#[test]
fn a_reward_with_a_bad_skill_is_refused() {
    let hild = "campaigns/ascmearc/data/quests/hild.toml";
    refused(&[
        (
            hild,
            "skills = { heal = ",
            "skills = { healing = ",
            "unknown skill `healing`",
        ),
        (
            hild,
            "skills = { heal = ",
            "skills = { heal = { taught = \"T.\" }, stealth = ",
            "reward: skill `heal` needs `start` or `marks`",
        ),
        (
            hild,
            "heal = { start = \"1d4\"",
            "heal = { start = \"1d4+97\"",
            "reward: `heal` starts at 101, above the most",
        ),
    ]);
}

#[test]
fn kills_on_any_floor_of_cealdhlaw_count_for_the_reeve() {
    let mut w = quiet("ceaptun");
    w.state.quests = quests(r#"{"kills": {"cealdhlaw:1": {"rat": 3}, "cealdhlaw:3": {"rat": 2}}}"#);
    w.state.quests.rebuild(&w.content);
    ask(&mut w, "leofric", "quest-barrow_rats");
    ask(&mut w, "leofric", "quest-barrow_rats");
    assert_eq!(carried(&w, "gold_coin"), 25, "paid for five rats");
    assert_eq!(topics(&w, "leofric")[0], "quest-barrow_heart");
}

#[test]
fn a_branch_says_its_arrival_line_on_its_first_floor_alone() {
    for branch in ["cealdhlaw", "fennmynster"] {
        let def = CONTENT.dungeons().find(|d| d.id == branch);
        let def = def.expect("a branch");
        let first = def.first_id();
        let line = CONTENT.arrival(&first).expect("a line");
        let mut w = quiet("ceaptun");
        w.travel(&first, None).expect("travels");
        assert!(texts(&w).iter().any(|t| t == line), "{branch}: {line}");
        let next = def.level_id(def.first() + 1);
        assert_eq!(CONTENT.arrival(&next), None, "{branch}");
    }
}
