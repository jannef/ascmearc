//! The folk of the Ascmearc's steadings (#3391): entering a steading finds its household at home,
//! at peace; they keep to the farm through a day; and they speak their own words.

use crate::content::{ContentFiles, Stance};
use crate::test_support::{run as act, texts};
use crate::world::*;
use std::sync::LazyLock;

/// Hwætestede's cell on the overworld, and its household's npcs.
const HWAETESTEDE: Pos = Pos::new(12, 19);
const HOUSEHOLD: [&str; 3] = ["eadwine", "eadgyth", "cola"];

/// Built-in content with nobody hungering, and nobody met on the way.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    files.remove_encounter_tables();
    Arc::new(Content::load(&files).expect("builtin content"))
});

/// A run of the Ascmearc gone down into Hwætestede's square.
fn at_the_farm() -> World {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    let at = HWAETESTEDE;
    act(&mut w, &format!("goto:{},{} descend", at.x, at.y));
    w
}

/// Where npc `npc` is: its level and cell.
fn whereabouts(w: &World, npc: &str) -> (String, Pos) {
    let a = (w.state.actors.named(npc)).unwrap_or_else(|| panic!("{npc} is somewhere"));
    (a.level.to_string(), a.pos)
}

#[test]
fn the_household_is_at_home_and_at_peace() {
    let w = at_the_farm();
    let here = w.state.current_level.to_string();
    for npc in HOUSEHOLD {
        let (level, _) = whereabouts(&w, npc);
        assert_eq!(level, here, "{npc} is at the farm");
        let id = w.state.actors.named(npc).expect(npc).id;
        assert_ne!(w.stance(id, w.state.player), Stance::Hostile, "{npc}");
    }
}

#[test]
fn the_household_keeps_to_the_farm_through_a_day() {
    let mut w = at_the_farm();
    let before: Vec<_> = HOUSEHOLD.iter().map(|n| whereabouts(&w, n)).collect();
    let start = w.state.time;
    // A rest stops when something comes into view; rest on until the day is over.
    for _ in 0..20 {
        if w.state.time.seconds() - start.seconds() >= 24 * 3600 {
            break;
        }
        act(&mut w, "rest:24h");
    }
    assert!(
        w.state.time.seconds() - start.seconds() >= 24 * 3600,
        "a day"
    );
    let after: Vec<_> = HOUSEHOLD.iter().map(|n| whereabouts(&w, n)).collect();
    assert_eq!(after, before);
}

#[test]
fn talking_to_the_farmer_gives_his_words() {
    let mut w = at_the_farm();
    let (_, at) = whereabouts(&w, "eadwine");
    let beside = (Dir::ALL.iter())
        .map(|d| (*d, at.step(d.opposite())))
        .find(|(_, p)| {
            let here = w.state.current_level.to_string();
            w.state.current().is_walkable(&CONTENT, *p) && w.state.actor_at(&here, *p).is_none()
        })
        .expect("a free cell beside the farmer");
    act(&mut w, &format!("goto:{},{}", beside.1.x, beside.1.y));
    act(&mut w, &format!("chat:{}", beside.0));
    let line = texts(&w).last().cloned().unwrap_or_default();
    assert!(line.starts_with("Ēadwine says: \""), "{line}");
}
