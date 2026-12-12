//! A Beast-friend's quests (#1189): Leofric sends one after the barrow's skeletal rats instead of
//! the living ones (the fallback variant), the talent read as the quest is given; and no rolled
//! kill quest of any campaign draws a creature type the talent calms, or a tag one carries.

use crate::character::CharacterSpec;
use crate::content::{ContentFiles, Goal};
use crate::test_support::run as act;
use crate::world::*;
use std::sync::LazyLock;

const LEOFRIC: Pos = Pos::new(60, 26);

/// Built-in content with nobody hungering.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    Arc::new(Content::load(&files).expect("builtin content"))
});

/// A run in Cēaptūn as a human of `class`, west of Leofric.
fn town(class: &str) -> World {
    let spec: CharacterSpec = format!("human,male,{class}").parse().expect("a character");
    let mut w = World::start_run(CONTENT.clone(), "ceaptun", Some(5), Some(&spec), None, true)
        .expect("a run in Cēaptūn");
    let id = w.state.player;
    w.state.actors.get_mut(&id).expect("player").pos = LEOFRIC.step(Dir::W);
    w.perceive(&mut Vec::new());
    w
}

fn def<'a>(world: &'a World, id: &str) -> &'a crate::content::QuestDef {
    let content = world.content();
    content.quest(content.quest_id(id).expect("a quest"))
}

fn rats_variant(world: &World) -> Option<String> {
    (world.quests().record("barrow_rats")).and_then(|r| r.roll.clone()?.variant)
}

/// Whether kill target `target` is a creature type of an animal faction, or a tag one carries.
fn animal(content: &Content, campaign: Option<&str>, target: &str) -> bool {
    let is = |c: crate::content::CreatureId| {
        (content.creature(c).faction).is_some_and(|f| content.factions().def(f).animal)
    };
    match target.strip_prefix("tag:") {
        Some(tag) => content.tagged_in(tag, campaign).any(is),
        None => is(content.creature_id(target).expect("a type")),
    }
}

#[test]
fn leofric_sends_a_druid_after_the_dead_rats() {
    let mut w = town("druid");
    act(&mut w, "ask:E:quest-barrow_rats");
    assert_eq!(rats_variant(&w).as_deref(), Some("skeletal"));
    let said: Vec<String> = w.messages().iter().map(|m| m.text.clone()).collect();
    assert!(
        said.iter()
            .any(|m| m.contains("keep faith with the beasts")),
        "{said:?}"
    );
    let given = (crate::test_support::quest_log(&w).into_iter())
        .find(|q| q.id == "barrow_rats")
        .expect("in the log");
    assert!(
        given.objective.contains("skeletal rats"),
        "{}",
        given.objective
    );
}

#[test]
fn leofric_sends_anyone_else_after_the_rats() {
    let mut w = town("warrior");
    act(&mut w, "ask:E:quest-barrow_rats");
    assert_eq!(rats_variant(&w).as_deref(), Some("rats"));
    let roll = w
        .quests()
        .record("barrow_rats")
        .and_then(|r| r.roll.clone());
    assert_eq!(roll.expect("drawn").target, "rat");
}

#[test]
fn the_talent_not_the_class_decides_and_only_as_the_quest_is_given() {
    // A warrior who is a Beast-friend is sent after the dead rats too.
    let mut w = town("warrior");
    w.player_mut().rare_mut().talents.take("beast_friend", None);
    act(&mut w, "ask:E:quest-barrow_rats");
    assert_eq!(rats_variant(&w).as_deref(), Some("skeletal"));
    // The talent taken after the giving changes nothing.
    let mut w = town("warrior");
    act(&mut w, "ask:E:quest-barrow_rats");
    w.player_mut().rare_mut().talents.take("beast_friend", None);
    assert_eq!(rats_variant(&w).as_deref(), Some("rats"));
    let json = serde_json::to_string(&w.state).expect("serializes");
    let back: WorldState = serde_json::from_str(&json).expect("loads");
    assert_eq!(back.quests, w.state.quests, "the roll is saved");
}

#[test]
fn rats_killed_before_the_giving_still_count() {
    // The variants are authored: every kill counts, as before the alternative (a pick counts
    // from the giving only).
    let mut w = town("warrior");
    w.state.quests =
        serde_json::from_str(r#"{"kills": {"cealdhlaw:1": {"rat": 5}}}"#).expect("quests");
    w.state.quests.rebuild(&w.content);
    act(&mut w, "ask:E:quest-barrow_rats ask:E:quest-barrow_rats");
    assert_eq!(
        w.quests().record("barrow_rats").map(|r| r.completed),
        Some(1)
    );
}

/// Every rolled kill quest of every campaign.
fn rolled_kill_quests() -> Vec<&'static crate::content::QuestDef> {
    let quests: Vec<_> = (CONTENT.quests().iter())
        .filter(|q| q.is_rolled() && matches!(q.goal, Goal::Kill { .. }))
        .collect();
    assert!(
        quests.len() >= 3,
        "the guild's two and Leofric's rats at least"
    );
    quests
}

#[test]
fn no_rolled_kill_quests_pool_holds_what_a_beast_friend_calms() {
    let druid = town("druid");
    for q in rolled_kill_quests() {
        let campaign = q.campaign.as_deref();
        for c in druid.quest_pool(q) {
            assert!(
                !animal(&CONTENT, campaign, &c.target),
                "{}: {}",
                q.id,
                c.target
            );
        }
    }
}

/// Each draw, of any seed, is from the pool, so never an animal: checked for every one of 200.
#[test]
fn no_draw_of_a_rolled_kill_quest_is_what_a_beast_friend_calms() {
    let mut druid = town("druid");
    for q in rolled_kill_quests() {
        let campaign = q.campaign.as_deref();
        for seed in 0..200 {
            druid.state.seed = seed;
            if let Some(roll) = druid.roll_quest(q) {
                assert!(!animal(&CONTENT, campaign, &roll.target), "{}", q.id);
            }
        }
    }
}

/// Whether `w`'s pool for quest `q` holds target `t`.
fn has(w: &World, q: &str, t: &str) -> bool {
    w.quest_pool(def(w, q)).iter().any(|c| c.target == t)
}

#[test]
fn anyone_elses_score_pool_holds_the_vermin() {
    assert!(has(&town("warrior"), "guild_score", "tag:vermin"));
}

#[test]
fn a_beast_friends_score_pool_holds_no_vermin() {
    assert!(!has(&town("druid"), "guild_score", "tag:vermin"));
}

#[test]
fn a_beast_friends_score_pool_still_holds_the_undead() {
    assert!(has(&town("druid"), "guild_score", "tag:undead"));
}

#[test]
fn a_beast_friends_quarry_pool_is_smaller_than_anyone_elses() {
    let quarry = |w: &World| w.quest_pool(def(w, "guild_quarry")).len();
    assert!(quarry(&town("druid")) < quarry(&town("warrior")));
}

/// The pool size the `progress` dump shows is the druid's.
#[test]
fn a_beast_friends_rats_pool_is_the_skeletal_rats() {
    let druid = town("druid");
    assert!(
        (druid.quest_pool(def(&druid, "barrow_rats")).iter()).all(|c| c.target == "skeletal_rat")
    );
}
