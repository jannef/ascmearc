//! Drȳtorr, Master Ordgar's tower (#1784; docs/design/wizard-tower.md, slice C1): its hidden cell
//! in the holly wood, the clearing whose tower is the ground floor (its `<` climbs, it is not the
//! way out), the two generated trap floors and the hand-made top with the wizard, Gammer
//! Wynflæd's word about him as she hands in her first quest, her second (a sprig of rowan,
//! carried up to him: experience), and a short replay from Holtwīc to the top and the hand-in.

use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::content::{ContentFiles, QuestKind};
use crate::replay::Replay;
use crate::test_support::{run as act, texts};
use crate::world::*;
use std::sync::LazyLock;

/// Where the player comes into the clearing: the track from the south.
const ARRIVAL: Pos = Pos::new(40, 30);
/// The clearing's `<`, inside the tower: the stair through every floor starts here.
const STAIR: Pos = Pos::new(40, 7);
/// Master Ordgar at his reading table, on the top floor.
const ORDGAR: Pos = Pos::new(27, 11);
const WYNFLAED: Pos = Pos::new(54, 13);
const ROWAN: &str = "rowan_for_the_wizard";
const BRANCH: &str = "drytorr_tower";

/// Built-in content with nobody hungering, and nobody met on the way.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    files.remove_encounter_tables();
    Arc::new(Content::load(&files).expect("builtin content"))
});

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

fn heard(world: &World, start: &str) -> bool {
    texts(world).iter().any(|m| m.starts_with(start))
}

fn stage(world: &World, quest: &str) -> Option<Stage> {
    world.state.quests.record(quest).map(|r| r.stage)
}

fn carried(world: &World, object: &str) -> u32 {
    let object = world.content().object_id(object).expect("an object");
    crate::world::people::shop::count_of(&world.state().player().inventory, object)
}

/// The player's topics with whoever stands at `at` on the current level.
fn topics(world: &World, at: Pos) -> Vec<String> {
    let level = world.state.current_level.clone();
    let id = (world.state.actor_at(&level, at))
        .expect("someone there")
        .id;
    (world.topics(id).into_iter()).map(|t| t.id).collect()
}

fn tower() -> &'static crate::content::Tower {
    let def = CONTENT.dungeon(BRANCH).expect("Drȳtorr's floors");
    def.tower.as_ref().expect("a tower")
}

/// A human warrior with her kit, in Holtwīc.
fn warrior() -> World {
    let spec: CharacterSpec = "human,female,warrior".parse().expect("a character");
    World::start_run(CONTENT.clone(), "holtwic", None, Some(&spec), None, true).expect("a run")
}

/// Drȳtorr's cell on the overworld, hidden until revealed.
fn tower_cell() -> Pos {
    let (at, _) = CONTENT
        .hidden_location("ascmearc", "drytorr")
        .expect("Drȳtorr");
    at
}

#[test]
fn unrevealed_the_towers_cell_is_seen_and_leads_nowhere() {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    put_player(&mut w, tower_cell().step(Dir::S));
    assert!(w.perception().is_visible(tower_cell()));
    assert_eq!(w.perception().leads_to(tower_cell()), None);
}

#[test]
fn revealed_the_towers_cell_leads_to_it() {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    act(&mut w, "reveal:drytorr");
    assert_eq!(
        crate::test_support::leads_to(&w, tower_cell()).as_deref(),
        Some("Drȳtorr")
    );
}

/// The cell revealed, the player on it and descending.
fn descended_on_the_cell() -> World {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    act(&mut w, "reveal:drytorr");
    put_player(&mut w, tower_cell());
    act(&mut w, "descend");
    w
}

#[test]
fn revealed_descending_on_the_cell_comes_down_in_the_clearings_square() {
    let w = descended_on_the_cell();
    let cell = tower_cell();
    assert_eq!(w.perception().level_id(), crate::content::SURFACE);
    assert_eq!(
        crate::chunk::Chunk::of(w.player_pos()),
        crate::chunk::Chunk::new(cell.x, cell.y)
    );
}

#[test]
fn arriving_in_the_clearing_says_what_it_is() {
    let w = descended_on_the_cell();
    assert!(heard(&w, "A clearing in the holly wood"));
}

/// P1 (#1788): on each wizard's top floor the rooms under the roof are a hearth room, warmer than
/// the day by its 12 degrees, and the balcony outside stands at the day's temperature.
#[test]
fn every_wizards_top_is_warm_under_the_roof_and_the_balcony_is_not() {
    let hearth = CONTENT.room_effects().id("hearth").expect("the hearth");
    let flagstones = CONTENT.terrain_id("flagstones").expect("flagstones");
    for branch in ["drytorr_tower", "wedertorr_tower", "steorratorr_tower"] {
        let t = (CONTENT.dungeon(branch).and_then(|d| d.tower.as_ref())).expect("a tower");
        let mut w = World::new(CONTENT.clone(), "holtwic", None).expect("a run");
        let stair = *t.stairs.last().expect("the top's stair");
        w.travel(&t.top, Some(stair)).expect("the top");
        put_player(&mut w, stair);
        assert_eq!(w.state.current_level, t.top);
        assert!(heard(&w, "Braziers keep these rooms warm."), "{branch}");
        let level = w.state.current();
        assert_eq!(level.rooms().len(), 1, "{branch}");
        assert_eq!(level.rooms()[0].effect, hearth, "{branch}");
        let balcony = (level.terrain.iter())
            .find_map(|(p, &t)| (t == flagstones).then_some(p))
            .expect("a balcony");
        let (inside, outside) = (w.temperature_at(stair), w.temperature_at(balcony));
        assert_eq!(inside.tenths() - outside.tenths(), 120, "{branch}");
    }
}

/// The design's §12 risk: an outdoor level with stairs. Standing on the clearing's `<`, `ascend`
/// climbs the tower; anywhere else, with no enemy about, it leaves to the overworld.
#[test]
fn on_the_clearing_the_stair_climbs_and_anywhere_else_up_leaves() {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    act(&mut w, "reveal:drytorr");
    put_player(&mut w, tower_cell());
    act(&mut w, "descend");
    let stair = crate::test_support::placed_cell(&w, "drytorr", STAIR);
    put_player(&mut w, stair);
    act(&mut w, "ascend");
    assert_eq!(
        (
            w.perception().level_id(),
            crate::test_support::level_name(&w).as_str()
        ),
        ("drytorr_tower:1", "Drȳtorr 2")
    );
    assert_eq!(w.player_pos(), STAIR);
    act(&mut w, "descend");
    assert_eq!(
        (w.perception().level_id(), w.player_pos()),
        (crate::content::SURFACE, stair)
    );
    let arrival = crate::test_support::placed_cell(&w, "drytorr", ARRIVAL);
    put_player(&mut w, arrival);
    act(&mut w, "ascend");
    assert_eq!(
        (w.perception().level_id(), w.player_pos()),
        ("ascmearc", tower_cell())
    );
}

#[test]
fn the_wise_woman_tells_of_the_wizard_and_sends_her_rowan() {
    let def = CONTENT.quest(CONTENT.quest_id(ROWAN).expect("the quest"));
    assert_eq!(def.kind(), QuestKind::Deliver);
    let first = CONTENT.quest(CONTENT.quest_id("taken_under_the_hill").expect("Q0"));
    let done = &first.texts.done;
    assert!(
        done.ends_with("a learned man in a tower. Ask me of him."),
        "{done}"
    );
    let mut w = World::new(CONTENT.clone(), "holtwic", None).expect("a run");
    put_player(&mut w, WYNFLAED.step(Dir::W));
    // Not before Ælfrun is home.
    assert!(!topics(&w, WYNFLAED).contains(&format!("quest-{ROWAN}")));
    act(&mut w, "quest_done:taken_under_the_hill");
    assert!(topics(&w, WYNFLAED).contains(&format!("quest-{ROWAN}")));
    act(&mut w, &format!("ask:E:quest-{ROWAN}"));
    assert_eq!(stage(&w, ROWAN), Some(Stage::Active));
    assert_eq!(carried(&w, "rowan_sprig"), 1);
    assert!(heard(&w, "Gammer Wynflæd says: \"There's a learned man"));
    assert!(w.state.revealed.contains("drytorr"), "the tower is marked");
}

/// The rowan given by the wise-woman, and the player beside Master Ordgar on his top floor.
fn at_ordgar_with_the_rowan() -> World {
    let mut w = World::new(CONTENT.clone(), "holtwic", None).expect("a run");
    put_player(&mut w, WYNFLAED.step(Dir::W));
    act(&mut w, "quest_done:taken_under_the_hill");
    act(&mut w, &format!("ask:E:quest-{ROWAN}"));
    w.travel("drytorr_top", Some(ORDGAR.step(Dir::W)))
        .expect("the top");
    put_player(&mut w, ORDGAR.step(Dir::W));
    w
}

/// [`at_ordgar_with_the_rowan`], the rowan handed over.
fn rowan_handed_over() -> World {
    let mut w = at_ordgar_with_the_rowan();
    act(&mut w, &format!("ask:E:quest-{ROWAN}"));
    w
}

#[test]
fn master_ordgar_keeps_his_top_floor() {
    let w = at_ordgar_with_the_rowan();
    let wizard = (w.state.actor_at("drytorr_top", ORDGAR)).expect("Ordgar");
    assert_eq!(wizard.rare().npc.as_deref(), Some("ordgar"));
}

#[test]
fn with_the_rowan_his_first_topic_is_its_hand_in() {
    let w = at_ordgar_with_the_rowan();
    assert_eq!(topics(&w, ORDGAR)[0], format!("quest-{ROWAN}"));
}

#[test]
fn master_ordgar_talks_of_his_tower() {
    let mut w = at_ordgar_with_the_rowan();
    act(&mut w, "chat:E");
    assert!(
        heard(&w, "Master Ordgar says: \"A caller, and up my stair"),
        "{:?}",
        texts(&w)
    );
}

#[test]
fn handed_over_the_rowan_is_done() {
    let w = rowan_handed_over();
    assert_eq!(stage(&w, ROWAN), Some(Stage::Done));
}

#[test]
fn handed_over_the_sprig_is_his() {
    let w = rowan_handed_over();
    assert_eq!(carried(&w, "rowan_sprig"), 0);
}

#[test]
fn handed_over_he_thanks_the_player() {
    let w = rowan_handed_over();
    assert!(heard(&w, "Master Ordgar says: \"Rowan and red thread."));
    assert!(heard(&w, "Quest complete: A sprig of rowan."));
}

#[test]
fn the_rowan_pays_its_rewards_experience() {
    let before = at_ordgar_with_the_rowan();
    let after = rowan_handed_over();
    let reward = &CONTENT
        .quest(CONTENT.quest_id(ROWAN).expect("the quest"))
        .reward;
    assert_eq!(after.state.experience, before.state.experience + reward.xp);
}

#[test]
fn his_thanks_lead_into_the_quarrel() {
    let w = rowan_handed_over();
    assert!(heard_quarrel(&w));
}

#[test]
fn the_rowan_handed_over_his_first_topic_gives_the_quarrel() {
    let w = rowan_handed_over();
    assert_eq!(topics(&w, ORDGAR)[0], "quest-the_wizards_quarrel");
}

#[test]
fn asked_he_gives_the_quarrel_with_none_killed() {
    let mut w = rowan_handed_over();
    act(&mut w, "levelup:auto ask:E:quest-the_wizards_quarrel");
    assert_eq!(stage(&w, "the_wizards_quarrel"), Some(Stage::Active));
    let log = crate::test_support::quest_log(&w);
    let quarrel = log
        .iter()
        .find(|q| q.id == "the_wizards_quarrel")
        .expect("logged");
    assert_eq!(quarrel.status, "0 / 2 killed.");
}

/// Whether Ordgar's thanks for the rowan lead into his quarrel.
fn heard_quarrel(world: &World) -> bool {
    texts(world)
        .iter()
        .any(|m| m.contains("I have a quarrel I cannot walk to"))
}

/// The replay: in Holtwīc beside the wise-woman (her first quest marked done), her rowan asked
/// for, out to the overworld and down onto the tower's cell into the clearing, and from there put
/// on the highest trap floor's `<`, up it, and beside Ordgar for the hand-in.
#[test]
fn from_holtwic_to_the_top_and_the_hand_in_replays_exactly() {
    let mut w = warrior();
    let mut replay = Replay::new(&w);
    let (_, up) = tower().stairs_at(2).expect("stairs");
    let (by_her, by_him) = (WYNFLAED.step(Dir::W), ORDGAR.step(Dir::W));
    let below = tower_cell().step(Dir::S);
    let actions = format!(
        "goto:{},{} quest_done:taken_under_the_hill ask:E:quest-{ROWAN} ascend goto:{},{} \
         move:N descend travel:{BRANCH}:2 levelup:auto goto:{},{} ascend levelup:auto \
         goto:{},{} ask:E:quest-{ROWAN}",
        by_her.x, by_her.y, below.x, below.y, up.x, up.y, by_him.x, by_him.y
    );
    for action in parse_actions(&actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(stage(&w, ROWAN), Some(Stage::Done), "{:#?}", texts(&w));
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
