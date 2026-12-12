//! Gammer Wynflæd's quest, "Taken under the hill" (#1141; `campaigns/ascmearc/data/quests/
//! wynflaed.toml`): the Ascmearc's first escort. Asked, she marks Ælfhām on the map and Ælfrun
//! is made on the moss bed at its bottom (`escort_waits.rs`), or there as the floor is first made;
//! spoken with, the girl follows in the coward stance, and home in Holtwīc she says her thanks
//! and the wise-woman pays. Made once only; her death closes nothing of the chain after it
//! (#2666); the load checks of `waits`; a replay.

use crate::action::parse_actions;
use crate::content::{CombatStance, ContentFiles};
use crate::replay::Replay;
use crate::test_support::{run as act, texts};
use crate::world::combat::fight::Harm;
use crate::world::*;
use std::sync::LazyLock;

const WYNFLAED: Pos = Pos::new(54, 13);
/// The fairy mound over Ælfhām, on the overworld.
const MOUND: Pos = Pos::new(25, 13);
const QUEST: &str = "taken_under_the_hill";
const BOTTOM: &str = "aelfham:3";

/// Built-in content with nobody hungering, and nobody met on the way.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    files.remove_encounter_tables();
    Arc::new(Content::load(&files).expect("builtin content"))
});

fn village() -> World {
    World::new(CONTENT.clone(), "holtwic", None).expect("a run in Holtwīc")
}

fn heard(world: &World, start: &str) -> bool {
    texts(world).iter().any(|m| m.starts_with(start))
}

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

fn stage(world: &World) -> Option<Stage> {
    world.state.quests.record(QUEST).map(|r| r.stage)
}

/// Every Ælfrun in the run.
fn aelfruns(world: &World) -> Vec<&Actor> {
    (world.state.actors.values())
        .filter(|a| a.rare().npc.as_deref() == Some("aelfrun"))
        .collect()
}

/// The moss bed's cell on the bottom floor.
fn moss_bed(world: &World) -> Pos {
    let level = &world.state.levels[BOTTOM];
    (level.places.iter())
        .find(|(_, p)| p.name == "the moss bed")
        .map(|(&at, _)| at)
        .expect("the moss bed")
}

/// Beside Gammer Wynflæd (west of her), asked about her quest.
fn given() -> World {
    let mut w = village();
    put_player(&mut w, WYNFLAED.step(Dir::W));
    act(&mut w, &format!("ask:E:quest-{QUEST}"));
    w
}

#[test]
fn asked_she_marks_the_mound_and_the_girl_waits_at_the_bottom() {
    let mut w = given();
    assert_eq!(stage(&w), Some(Stage::Active));
    assert!(heard(&w, "Gammer Wynflæd says: \"It's Ælfrun, my dear"));
    assert!(w.state.revealed.contains("aelfham"), "the mound on the map");
    let log = &crate::test_support::quest_log(&w)[0];
    assert_eq!(log.name, "Taken under the hill");
    assert!(aelfruns(&w).is_empty(), "the floor is not made yet");
    w.travel(BOTTOM, None).expect("down");
    let girl = aelfruns(&w);
    assert_eq!(girl.len(), 1);
    assert_eq!(girl[0].level, BOTTOM);
    assert_eq!(girl[0].pos, moss_bed(&w), "on the moss bed");
    assert_eq!(CONTENT.creature(girl[0].creature).id, "cottar");
    assert!(girl[0].rare().ally.is_none());
    // Back up and down again: still one.
    w.travel("holtwic", None).expect("up");
    w.travel(BOTTOM, None).expect("down again");
    assert_eq!(aelfruns(&w).len(), 1);
}

#[test]
fn a_bottom_made_before_the_asking_gets_her_as_it_is_given() {
    let mut w = village();
    w.travel(BOTTOM, None).expect("down");
    assert!(aelfruns(&w).is_empty(), "no quest, no girl");
    w.travel("holtwic", None).expect("back");
    put_player(&mut w, WYNFLAED.step(Dir::W));
    act(&mut w, &format!("ask:E:quest-{QUEST}"));
    let girl = aelfruns(&w);
    assert_eq!(girl.len(), 1);
    assert_eq!(
        (girl[0].level.as_str(), girl[0].pos),
        (BOTTOM, moss_bed(&w))
    );
}

/// Ælfrun in the run already, the bottom's escorts placed again read no other actor: she is
/// found by her npc id (#3254), never in the whole map.
#[test]
fn the_girl_in_the_run_is_found_by_her_npc_id_alone() {
    let mut w = given();
    w.travel(BOTTOM, None).expect("down");
    let girl = aelfruns(&w)[0].id;
    let others = (w.state.actors.keys().copied()).filter(|&id| id != girl);
    crate::world::turn::actors::probe::watch(others.collect());
    crate::world::people::escort_waits::place_waiting(&mut w.state, &CONTENT, BOTTOM);
    assert_eq!(crate::world::turn::actors::probe::touched(), 0);
}

/// The quest given, and the player beside Ælfrun on her moss bed, having spoken with her.
fn spoken_with() -> World {
    let mut w = given();
    w.travel(BOTTOM, None).expect("down");
    let bed = moss_bed(&w);
    let beside = (Dir::ALL.into_iter())
        .find(|&d| {
            let p = bed.step(d);
            w.state.levels[BOTTOM].is_walkable(&w.content, p)
                && w.state.actor_at(BOTTOM, p).is_none()
        })
        .expect("room beside the bed");
    put_player(&mut w, bed.step(beside));
    act(&mut w, &format!("chat:{}", beside.opposite()));
    w
}

/// [`spoken_with`], then out by the mound (she in the retinue) and into the village beside the
/// wise-woman.
fn home() -> World {
    let mut w = spoken_with();
    w.travel("ascmearc", Some(MOUND)).expect("out");
    w.travel("holtwic", Some(WYNFLAED.step(Dir::W)))
        .expect("home");
    w
}

fn gold(w: &World) -> u32 {
    let gold = w.content.object_id("gold_coin").expect("gold");
    crate::world::people::shop::count_of(&w.state.player().inventory, gold)
}

#[test]
fn spoken_with_she_says_she_is_found() {
    let w = spoken_with();
    assert!(heard(&w, "Ælfrun says: \"You're real?"));
}

#[test]
fn spoken_with_she_follows_as_the_quests_escort() {
    let w = spoken_with();
    assert_eq!(aelfruns(&w)[0].escorting(), Some(QUEST));
}

#[test]
fn spoken_with_she_follows_in_the_coward_stance() {
    let w = spoken_with();
    assert_eq!(aelfruns(&w)[0].stance, CombatStance::Coward);
}

#[test]
fn out_on_the_map_she_comes_along_and_the_quest_goes_on() {
    let mut w = spoken_with();
    w.travel("ascmearc", Some(MOUND)).expect("out");
    assert_eq!(stage(&w), Some(Stage::Active));
    assert!(aelfruns(&w)[0].in_retinue(), "along on the map");
}

#[test]
fn home_with_her_the_quest_is_done() {
    let w = home();
    assert_eq!(stage(&w), Some(Stage::Done));
}

#[test]
fn home_she_stays_in_the_village_and_follows_no_more() {
    let w = home();
    let girl = aelfruns(&w)[0];
    assert_eq!(girl.level, "holtwic", "she came home");
    assert!(girl.rare().ally.is_none(), "no longer following");
}

#[test]
fn home_she_and_the_wise_woman_give_their_thanks() {
    let w = home();
    assert!(heard(&w, "Ælfrun says: \"Holtwīc!"));
    assert!(heard(&w, "Gammer Wynflæd says: \"Bless you"));
    assert!(heard(&w, "Quest complete: Taken under the hill."));
}

#[test]
fn home_the_wise_woman_pays_the_rewards_gold() {
    let before = spoken_with();
    let w = home();
    let reward = &CONTENT
        .quest(CONTENT.quest_id(QUEST).expect("the quest"))
        .reward;
    assert!(heard(&w, "Gammer Wynflæd gives you"));
    assert_eq!(gold(&w), gold(&before) + reward.gold);
}

/// The player's topics with whoever stands at `at` on the current level.
fn topics(world: &World, at: Pos) -> Vec<String> {
    let level = world.state.current_level.clone();
    let id = (world.state.actor_at(&level, at))
        .expect("someone there")
        .id;
    (world.topics(id).into_iter()).map(|t| t.id).collect()
}

const ROWAN: &str = "rowan_for_the_wizard";
const QUARREL: &str = "the_wizards_quarrel";
const ORDGAR: Pos = Pos::new(27, 11);

/// The quest given and Ælfrun dead at the bottom (not by the player's hand), the player home
/// beside the wise-woman.
fn failed() -> World {
    let mut w = given();
    w.travel(BOTTOM, None).expect("down");
    let girl = aelfruns(&w)[0].id;
    assert!(w.hurt(girl, 10_000, Harm::Barbs, &mut Vec::new()));
    w.travel("holtwic", Some(WYNFLAED.step(Dir::W)))
        .expect("home");
    put_player(&mut w, WYNFLAED.step(Dir::W));
    w
}

#[test]
fn her_death_fails_the_quest() {
    let mut w = given();
    w.travel(BOTTOM, None).expect("down");
    let girl = aelfruns(&w)[0].id;
    assert!(w.hurt(girl, 10_000, Harm::Barbs, &mut Vec::new()));
    assert_eq!(stage(&w), Some(Stage::Failed));
}

#[test]
fn failed_the_wise_woman_still_offers_her_rowan() {
    let w = failed();
    assert!(topics(&w, WYNFLAED).contains(&format!("quest-{ROWAN}")));
}

#[test]
fn failed_the_quest_is_not_offered_again() {
    let w = failed();
    assert!(!topics(&w, WYNFLAED).contains(&format!("quest-{QUEST}")));
}

/// [`failed`], and the rowan asked for.
fn rowan_asked() -> World {
    let mut w = failed();
    act(&mut w, &format!("ask:E:quest-{ROWAN}"));
    w
}

#[test]
fn failed_the_rowan_is_given() {
    let w = rowan_asked();
    assert_eq!(
        w.state.quests.record(ROWAN).map(|r| r.stage),
        Some(Stage::Active)
    );
    assert!(heard(&w, "Gammer Wynflæd says: \"There's a learned man"));
}

#[test]
fn failed_the_rowan_still_marks_drytorr() {
    let w = rowan_asked();
    assert!(w.state.revealed.contains("drytorr"));
}

#[test]
fn the_failed_quest_pays_nothing() {
    let before = failed();
    let w = rowan_asked();
    let gold = w.content.object_id("gold_coin").expect("gold");
    let purse = |w: &World| crate::world::people::shop::count_of(&w.state.player().inventory, gold);
    assert!(!heard(&w, "Quest complete: Taken under the hill."));
    assert_eq!(
        (purse(&w), w.state.experience),
        (purse(&before), before.state.experience)
    );
}

/// [`rowan_asked`], the rowan handed to Ordgar on his top floor.
fn rowan_handed_over() -> World {
    let mut w = rowan_asked();
    w.travel("drytorr_top", Some(ORDGAR.step(Dir::W)))
        .expect("the top");
    put_player(&mut w, ORDGAR.step(Dir::W));
    act(&mut w, &format!("ask:E:quest-{ROWAN}"));
    w
}

#[test]
fn failed_the_rowan_can_be_handed_over() {
    let w = rowan_handed_over();
    assert_eq!(
        w.state.quests.record(ROWAN).map(|r| r.stage),
        Some(Stage::Done)
    );
}

#[test]
fn failed_the_wizard_still_offers_his_quarrel() {
    let w = rowan_handed_over();
    assert_eq!(topics(&w, ORDGAR)[0], format!("quest-{QUARREL}"));
}

#[test]
fn failed_the_quarrel_still_marks_the_other_two_towers() {
    let mut w = rowan_handed_over();
    act(&mut w, &format!("levelup:auto ask:E:quest-{QUARREL}"));
    assert_eq!(
        w.state.quests.record(QUARREL).map(|r| r.stage),
        Some(Stage::Active)
    );
    for tower in ["wedertorr", "steorratorr"] {
        assert!(w.state.revealed.contains(tower), "{tower} is marked");
    }
}

#[test]
fn the_chain_going_on_leaves_the_quest_failed() {
    let mut w = rowan_handed_over();
    act(&mut w, &format!("levelup:auto ask:E:quest-{QUARREL}"));
    assert_eq!(stage(&w), Some(Stage::Failed));
}

#[test]
fn waits_is_checked_at_load() {
    let bad = |from: &str, to: &str| {
        let mut files = ContentFiles::builtin();
        files.edit_table("quests", |t| match t.contains(QUEST) {
            true => t.replace(from, to),
            false => t.to_string(),
        });
        Content::load(&files).expect_err("refused").to_string()
    };
    let at = "at = \"the moss bed\"";
    assert!(bad(at, "at = \"the hay loft\"").contains("0 places named"));
    let level = "level = \"aelfham:3\"";
    assert!(bad(level, "level = \"aelfham:2\"").contains("0 places named"));
    assert!(bad(level, "level = \"aelfham:9\"").contains("unknown level"));
    let creature = "creature = \"cottar\"";
    assert!(bad(creature, "creature = \"cotter\"").contains("unknown creature"));
}

#[test]
fn the_chain_replays_exactly() {
    let mut w = village();
    let mut replay = Replay::new(&w);
    // Walk to her (the village replay's way), ask, and go on talking.
    let actions = format!(
        "move:N*8 move:E*11 move:NE move:N*3 move:E*11 ask:SE:quest-{QUEST} \
         ask:SE:quest-{QUEST} chat:SE wait*3"
    );
    for action in parse_actions(&actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(stage(&w), Some(Stage::Active));
    assert!(heard(
        &w,
        "Gammer Wynflæd says: \"Ælfrun's under the hill still"
    ));
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
