//! Holtwīc, the village at the end of the Ascmearc's north road (#1140), and Ælfhām, the hidden fey
//! hall in the wood beside it: the way in from Cēaptūn by road and out by the edge, everyone at
//! peace, the wise-woman's name and topics (no reveal), the mound hidden until revealed and the
//! way down, the branch's three fey floors with the moss bed on the last, the dev scenarios, the
//! village at the start (a snapshot), and a replay.

use crate::action::parse_actions;
use crate::content::{ContentFiles, Stance};
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::test_support::{run as act, texts};
use crate::world::*;
use std::sync::LazyLock;

/// Holtwīc's cell on the overworld.
const VILLAGE_CELL: Pos = Pos::new(18, 17);
/// The fairy mound over Ælfhām, hidden in the wood.
const MOUND: Pos = Pos::new(25, 13);
/// Where the player arrives in the village: the lane from the south.
const START: Pos = Pos::new(30, 24);
const WYNFLAED: Pos = Pos::new(54, 13);
/// The moss bed's name: the place on Ælfhām's bottom floor where the quest (#1141) puts the
/// villager.
const MOSS_BED: &str = "the moss bed";

/// Built-in content with nobody hungering, and nobody met on the way (the walks test the ways in;
/// `ascmearc_encounter_tests` meets parties).
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    files.remove_encounter_tables();
    Arc::new(Content::load(&files).expect("builtin content"))
});

fn village() -> World {
    World::new(CONTENT.clone(), "holtwic", None).expect("a run in Holtwīc")
}

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

fn terrain_at(at: Pos) -> &'static str {
    let map = CONTENT.overworld_of("ascmearc").expect("the overworld");
    CONTENT.terrain(map.terrain[at]).id.as_str()
}

#[test]
fn stepping_onto_the_villages_cell_says_the_way_in_is_here() {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    let south = VILLAGE_CELL.step(Dir::S);
    act(&mut w, &format!("goto:{},{} move:N", south.x, south.y));
    assert_eq!(texts(&w).last().unwrap(), "The way into Holtwīc is here.");
}

/// A run of the Ascmearc put on the village's cell, descending.
fn entered() -> World {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    act(
        &mut w,
        &format!("goto:{},{} descend", VILLAGE_CELL.x, VILLAGE_CELL.y),
    );
    w
}

#[test]
fn descending_on_the_villages_cell_comes_down_in_its_square() {
    let w = entered();
    assert_eq!(w.state.current_level, crate::content::SURFACE);
    assert_eq!(
        crate::chunk::Chunk::of(w.player_pos()),
        crate::chunk::Chunk::new(VILLAGE_CELL.x, VILLAGE_CELL.y)
    );
}

#[test]
fn entering_the_village_says_what_it_is() {
    let w = entered();
    let words = texts(&w);
    assert!(
        words
            .iter()
            .any(|l| l.starts_with("Holtwīc: thatch, woodsmoke"))
    );
    assert!(words.contains(&"You enter Holtwīc.".to_string()));
}

#[test]
fn up_from_the_lane_is_the_villages_cell() {
    let mut w = entered();
    let lane = crate::test_support::placed_cell(&w, "holtwic", START);
    put_player(&mut w, lane);
    act(&mut w, "ascend");
    assert_eq!(
        (w.state.current_level.as_str(), w.player_pos()),
        ("ascmearc", VILLAGE_CELL)
    );
}

#[test]
fn everyone_in_the_village_is_at_peace_with_the_player() {
    let w = village();
    assert_eq!(w.campaign(), "ascmearc");
    let player = w.state.player;
    let others: Vec<&Actor> = (w.state.actors.values())
        .filter(|a| a.level == "holtwic" && a.id != player)
        .collect();
    // Five cottars, the wise-woman, a dog, a cat, and three hens (#1248).
    assert_eq!(others.len(), 11);
    for actor in others {
        assert_ne!(w.stance(actor.id, player), Stance::Hostile);
    }
    assert_eq!(w.danger("holtwic"), 0, "nothing comes to the village");
    assert!(w.state.current().shops.is_empty(), "no shop");
}

/// The chicken pen (#1248): behind a fence, its gate shut.
fn in_the_pen(p: Pos) -> bool {
    (51..=55).contains(&p.x) && (18..=20).contains(&p.y)
}
const PEN_GATE: Pos = Pos::new(53, 21);

fn hens(w: &World) -> Vec<Pos> {
    (w.state.actors.values())
        .filter(|a| a.level == "holtwic" && w.content().creature(a.creature).id == "chicken")
        .map(|a| a.pos)
        .collect()
}

fn terrain_here(w: &World, p: Pos) -> String {
    w.content().terrain(w.state.current().terrain[p]).id.clone()
}

/// The hens stay in their pen while the day goes by (the passing of time is the subject).
#[test]
fn the_hens_keep_to_their_pen() {
    let mut w = village();
    assert!(!hens(&w).is_empty(), "hens in the village");
    act(&mut w, "wait*200");
    assert!(hens(&w).into_iter().all(in_the_pen), "{:?}", hens(&w));
}

#[test]
fn the_player_opens_the_pens_gate_like_a_door() {
    let mut w = village();
    assert_eq!(terrain_here(&w, PEN_GATE), "gate_closed", "the premise");
    put_player(&mut w, PEN_GATE.step(Dir::S));
    act(&mut w, "open:N");
    assert_eq!(terrain_here(&w, PEN_GATE), "gate_open");
}

#[test]
fn gammer_wynflaed_talks_of_the_village_the_wood_and_the_fair_folk() {
    let mut w = village();
    let id = (w.state.actor_at("holtwic", WYNFLAED))
        .expect("the wise-woman")
        .id;
    assert_eq!(w.state.actors[&id].rare().npc.as_deref(), Some("wynflaed"));
    let topics: Vec<String> = (w.topics(id).into_iter()).map(|t| t.id).collect();
    assert_eq!(
        topics,
        ["quest-taken_under_the_hill", "holtwic", "wood", "fair_folk"]
    );
    put_player(&mut w, WYNFLAED.step(Dir::W));
    let before = texts(&w).len();
    act(&mut w, "chat:E");
    // What she says first (a mutter of hers may follow it in the same turn).
    assert!(texts(&w)[before].starts_with("Gammer Wynflæd says: \""));
    // Her quest is `wynflaed_quest_tests.rs`'s.
    for topic in &topics[1..] {
        let before = texts(&w).len();
        act(&mut w, &format!("ask:E:{topic}"));
        assert!(texts(&w)[before].starts_with("Gammer Wynflæd says: \""));
    }
    assert!(
        w.state.revealed.is_empty(),
        "her quest reveals the mound, not her talk"
    );
}

#[test]
fn the_mound_is_hidden_in_the_wood_until_revealed() {
    let (at, mound) = CONTENT
        .hidden_location("ascmearc", "aelfham")
        .expect("Ælfhām");
    assert_eq!((at, terrain_at(at)), (MOUND, "forest"));
    assert_eq!(
        (
            CONTENT.terrain(mound.terrain).id.as_str(),
            mound.name.as_str()
        ),
        ("barrow", "Ælfhām")
    );
    assert_eq!(MOUND.chebyshev(VILLAGE_CELL), 7, "near the village");
    let map = CONTENT.overworld_of("ascmearc").expect("the overworld");
    assert_eq!(map.region_at(MOUND), Some("Holegnwudu"));
    for stairs in &map.stairs {
        assert!(stairs.pos.chebyshev(MOUND) >= 6, "{} too close", stairs.pos);
    }
    for d in Dir::ALL {
        assert_ne!(terrain_at(MOUND.step(d)), "road", "no road leads to it");
    }
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    put_player(&mut w, MOUND.step(Dir::S));
    assert!(w.perception().is_visible(MOUND));
    assert_eq!(w.perception().leads_to(MOUND), None);
    let json = dump::json(&w, &[Layer::View, Layer::Memory, Layer::Locations], false).to_string();
    assert!(!json.contains("lfhām"), "the mound in the JSON dump");
    // The dev reveal marks it (as the quest will), and it leads down into the branch.
    act(&mut w, "reveal:aelfham");
    assert_eq!(
        crate::test_support::leads_to(&w, MOUND).as_deref(),
        Some("Ælfhām")
    );
    put_player(&mut w, MOUND);
    act(&mut w, "descend");
    assert_eq!(w.perception().level_id(), "aelfham:1");
    assert!(texts(&w).iter().any(|l| l.contains("pipes are playing")));
}

fn aelfham() -> &'static crate::content::DungeonDef {
    CONTENT.dungeon("aelfham").expect("Ælfhām")
}

/// Ælfhām's floor `depth`, made for seed 1.
fn aelfham_floor(depth: u32) -> crate::content::LevelTemplate {
    let id = aelfham().level_id(depth);
    crate::mapgen::generate(&CONTENT, ("ascmearc", 1), &id, None).expect("generates")
}

#[test]
fn every_floor_of_aelfham_draws_only_the_fey() {
    for depth in 1..=aelfham().depth {
        let (_, _, spawning) = (CONTENT.spawning(&aelfham().level_id(depth))).expect("a danger");
        for c in &spawning.population {
            assert!(CONTENT.has_tag(*c, "fey"), "{}", CONTENT.creature(*c).id);
        }
    }
}

#[test]
fn aelfhams_bottom_floor_holds_one_moss_bed() {
    let bottom = aelfham_floor(aelfham().depth);
    let beds = (bottom.places.values())
        .filter(|p| p.name == MOSS_BED)
        .count();
    assert_eq!(beds, 1);
}

#[test]
fn aelfhams_bottom_floor_holds_only_the_fey() {
    let bottom = aelfham_floor(aelfham().depth);
    for creature in &bottom.creatures {
        assert!(CONTENT.has_tag(creature.creature, "fey"));
    }
}

#[test]
fn aelfhams_floors_above_the_bottom_hold_no_named_place() {
    for depth in 1..aelfham().depth {
        assert!(aelfham_floor(depth).places.is_empty(), "depth {depth}");
    }
}

#[test]
fn the_fey_hall_scenario_starts_on_its_first_floor() {
    let w = World::new(CONTENT.clone(), "aelfham", None).expect("a run in Ælfhām");
    assert_eq!(w.state.current_level, "aelfham:1");
    assert_eq!(w.campaign(), "ascmearc");
}

#[test]
fn the_village_at_the_start() {
    let w = village();
    let rows = dump::layer_rows(&w, Layer::View).join("\n");
    insta::with_settings!({ snapshot_path => "../../snapshots" }, {
        insta::assert_snapshot!("holtwic_start", rows);
    });
}

#[test]
fn a_run_in_the_village_replays_exactly() {
    let mut w = village();
    let mut replay = Replay::new(&w);
    let actions = "move:N*8 move:E*11 move:NE move:N*3 move:E*11 chat:SE ask:SE:fair_folk wait*3";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
