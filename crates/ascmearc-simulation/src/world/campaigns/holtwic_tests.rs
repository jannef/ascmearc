//! Holtwīc, the village at the end of the Ascmearc's west road, and Ælfhām, the hidden fey
//! hall in the wood beside it: the way in from Cēaptūn by road and out by the edge, everyone at
//! peace, the wise-woman's name and topics (no reveal), the mound hidden until revealed and the
//! way down, the branch's three fey floors with the moss bed on the last, the dev scenarios, the
//! village at the start (a snapshot), and a replay.

use crate::dump::{self, Layer};
use crate::test_support::{
    QUIET as CONTENT, ask, beside_person, leads_to, quiet, replays_and_saves, run as act,
    stand_and_look, texts, topics,
};
use crate::world::*;

/// Holtwīc's cell on the overworld.
const VILLAGE_CELL: Pos = Pos::new(12, 24);
/// The fairy mound over Ælfhām, hidden in the wood.
const MOUND: Pos = Pos::new(12, 38);
/// A cell of the lane from the north.
const LANE: Pos = Pos::new(41, 1);
/// The moss bed's name: the place on Ælfhām's bottom floor where the quest puts the
/// villager.
const MOSS_BED: &str = "the moss bed";

#[test]
fn stepping_onto_the_villages_cell_says_the_way_in_is_here() {
    let mut w = quiet("ascmearc");
    let north = VILLAGE_CELL.step(Dir::N);
    act(&mut w, &format!("goto:{},{} move:S", north.x, north.y));
    assert_eq!(texts(&w).last().unwrap(), "The way into Holtwīc is here.");
}

/// A run of the Ascmearc put on the village's cell, descending.
fn entered() -> World {
    let mut w = quiet("ascmearc");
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
    let lane = crate::test_support::placed_cell(&w, "holtwic", LANE);
    stand_and_look(&mut w, lane);
    act(&mut w, "ascend");
    assert_eq!(
        (w.state.current_level.as_str(), w.player_pos()),
        ("ascmearc", VILLAGE_CELL)
    );
}

/// The chicken pen: behind a fence, its gate shut.
fn in_the_pen(p: Pos) -> bool {
    (16..=20).contains(&p.x) && (5..=7).contains(&p.y)
}
const PEN_GATE: Pos = Pos::new(18, 4);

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
    let mut w = quiet("holtwic");
    assert!(!hens(&w).is_empty(), "hens in the village");
    act(&mut w, "wait*200");
    assert!(hens(&w).into_iter().all(in_the_pen), "{:?}", hens(&w));
}

#[test]
fn the_player_opens_the_pens_gate_like_a_door() {
    let mut w = quiet("holtwic");
    assert_eq!(terrain_here(&w, PEN_GATE), "gate_closed", "the premise");
    stand_and_look(&mut w, PEN_GATE.step(Dir::S));
    act(&mut w, "open:N");
    assert_eq!(terrain_here(&w, PEN_GATE), "gate_open");
}

#[test]
fn gammer_wynflaed_talks_of_the_village_the_wood_and_the_fair_folk() {
    let mut w = quiet("holtwic");
    let topics = topics(&w, "wynflaed");
    // Her quest is `wynflaed_quest_tests.rs`'s.
    assert_eq!(topics[1..], ["holtwic", "wood", "fair_folk"]);
    let to = beside_person(&mut w, "wynflaed");
    // What she says first (a mutter of hers may follow it in the same turn).
    let hers = |w: &World, before: usize| texts(w)[before].starts_with("Gammer Wynflæd says: \"");
    let before = texts(&w).len();
    act(&mut w, &format!("chat:{to}"));
    assert!(hers(&w, before), "{:?}", texts(&w));
    for topic in &topics[1..] {
        let before = texts(&w).len();
        ask(&mut w, "wynflaed", topic);
        assert!(hers(&w, before), "{topic}: {:?}", texts(&w));
    }
    assert!(
        w.state.revealed.is_empty(),
        "her quest reveals the mound, not her talk"
    );
}

/// The actors on the village's level whose type performs without an instrument, in their order.
fn singers(w: &World) -> Vec<(ActorId, Pos)> {
    let here = w.state.actors.values().filter(|a| a.level == "holtwic");
    let sings = |a: &&Actor| {
        (w.content().creature(a.creature).performs).is_some_and(|p| p.instrument.is_none())
    };
    here.filter(sings).map(|a| (a.id, a.pos)).collect()
}

#[test]
fn the_star_boys_are_each_heard_from_where_they_stand_and_one_silenced_or_gone_is_not() {
    let mut w = quiet("holtwic");
    let boys = singers(&w);
    assert_eq!(boys.len(), 4);
    let beside = boys[0].1.step(Dir::E);
    stand_and_look(&mut w, beside);
    let heard = |w: &World| {
        let played = w.perception().played().iter();
        let mut at: Vec<Pos> = played.filter(|p| p.seen).map(|p| p.at).collect();
        at.sort();
        at
    };
    let mut places: Vec<Pos> = boys.iter().map(|b| b.1).collect();
    places.sort();
    assert_eq!(heard(&w), places);
    let content = w.content().clone();
    let silenced = content.status_id("silenced").expect("silenced");
    let boy = w.state.actors.get_mut(&boys[1].0).expect("the boy");
    let status = content.status(silenced);
    boy.edit(&content).effects.add(silenced, status, 3, None);
    w.state.actors.remove(&boys[0].0);
    w.perceive(&mut Vec::new());
    places.retain(|p| *p != boys[0].1 && *p != boys[1].1);
    assert_eq!(heard(&w), places, "the others go on");
}

/// Holtwīc's square of the land is made on the run's first day, stored and loaded while the boys are
/// home, and seen again in their next season.
#[test]
fn on_the_land_the_star_boys_are_there_in_their_season_alone_and_the_slain_no_more() {
    let mut w = entered();
    let boys = |w: &World| -> Vec<Pos> {
        let sings = |a: &&Actor| w.content().creature(a.creature).season.is_some();
        (w.state.actors.values().filter(sings).map(|a| a.pos)).collect()
    };
    let first = boys(&w);
    assert_eq!(first.len(), 4);
    let slain = w
        .state
        .actor_at(&w.state.current_level, first[0])
        .expect("a boy")
        .id;
    w.state.actors.remove(&slain);
    let comes_after = |w: &mut World, days: u32| {
        act(
            w,
            &format!("goto:{},{}", VILLAGE_CELL.x, VILLAGE_CELL.y - 4),
        );
        act(w, &format!("skip:{}h", days * 24));
        act(
            w,
            &format!("goto:{},{} descend", VILLAGE_CELL.x, VILLAGE_CELL.y),
        );
    };
    // One is led off into a cave, and let go there.
    let led = w
        .state
        .actor_at(&w.state.current_level, first[1])
        .expect("a boy")
        .id;
    act(&mut w, "travel:lytelscraef:1");
    let cave = w.state.current_level.clone();
    let beside = w.free_cell_near(&cave, w.player_pos());
    w.cross_to(led, &cave, beside);
    act(&mut w, "skip:1440h");
    assert!(
        !w.state.actors.contains_key(&led),
        "he went home from there"
    );
    act(&mut w, "travel:ascmearc");
    comes_after(&mut w, 1);
    assert_eq!(boys(&w), [], "Frostmere");
    act(&mut w, "ascend");
    comes_after(&mut w, 300);
    assert_eq!(boys(&w), first[1..], "Darkening again, each at his place");
}

#[test]
fn the_mound_is_hidden_in_the_wood_until_revealed() {
    let mut w = quiet("ascmearc");
    stand_and_look(&mut w, MOUND.step(Dir::S));
    assert!(w.perception().is_visible(MOUND));
    assert_eq!(leads_to(&w, MOUND), None);
    let json = dump::json(&w, &[Layer::View, Layer::Memory, Layer::Locations], false).to_string();
    assert!(!json.contains("lfhām"), "the mound in the JSON dump");
    // The dev reveal marks it (as the quest will), and it leads down into the branch.
    act(&mut w, "reveal:aelfham");
    assert_eq!(leads_to(&w, MOUND).as_deref(), Some("Ælfhām"));
    stand_and_look(&mut w, MOUND);
    act(&mut w, "descend");
    assert_eq!(w.state.here().id, "aelfham:1");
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
    assert!(!bottom.creatures.is_empty(), "someone is there");
    for creature in &bottom.creatures {
        let id = &CONTENT.creature(creature.creature).id;
        assert!(CONTENT.kind_is(creature.creature, "fey"), "{id}");
    }
}

#[test]
fn aelfhams_floors_above_the_bottom_hold_no_named_place() {
    for depth in 1..aelfham().depth {
        assert!(aelfham_floor(depth).places.is_empty(), "depth {depth}");
    }
}

#[test]
fn the_village_at_the_start() {
    let w = quiet("holtwic");
    let rows = dump::layer_rows(&w, Layer::View).join("\n");
    insta::with_settings!({ snapshot_path => "../../snapshots" }, {
        insta::assert_snapshot!("holtwic_start", rows);
    });
}

#[test]
fn a_run_in_the_village_replays_and_saves() {
    let actions = "move:W*19 move:NW move:W*3 chat:NW ask:NW:fair_folk wait*3";
    replays_and_saves(quiet("holtwic"), actions);
}
