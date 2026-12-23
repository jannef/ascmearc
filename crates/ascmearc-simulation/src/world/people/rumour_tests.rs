//! Rumoured ways (`world/people/rumour.rs`): asking Godgifu of
//! Cēaptūn about a place marks the way there on the player's overworld map, the cells about a
//! route and not the whole region, idempotently, in no time; the hidden locations along the ways
//! stay hidden; the memory layer shows the marks once the player is back on the map; a replay.

use crate::content::{Dialogue, Speaker, TerrainId};
use crate::dump::{self, Layer};
use crate::test_support::{beside_person, replays_and_saves, run as act, scene, texts};
use crate::world::*;
use std::sync::LazyLock;

const OVERWORLD: &str = "ascmearc";
/// The way to Godgifu from where [`at_the_inn`] puts the player.
const ASKED: Dir = Dir::S;
/// Cealdhlāw, the barrow beside the end of the way to the barrows: a visible location.
const CEALDHLAW: Pos = Pos::new(34, 25);

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| scene("").without_hunger().content());

/// A run in Cēaptūn with the player beside Godgifu.
fn at_the_inn() -> World {
    let mut w = World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn");
    assert_eq!(beside_person(&mut w, "godgifu"), ASKED);
    w
}

/// Godgifu's ways: each topic with the cells of its route.
fn ways() -> Vec<(String, Vec<Pos>)> {
    let speaker = |d: &&Dialogue| matches!(&d.speaker, Speaker::Npc(n) if n == "godgifu");
    let hers = CONTENT.dialogues().iter().find(speaker).expect("her words");
    let ways = hers.topics.iter().map(|t| (t.id.clone(), t.route_cells()));
    ways.filter(|(_, route)| !route.is_empty()).collect()
}

/// What the player remembers of overworld cell `p`, if the overworld has been made.
fn remembered(world: &World, p: Pos) -> Option<TerrainId> {
    let level = world.state.levels.get(OVERWORLD)?;
    level.terrain.remembered(p)
}

fn remembered_count(world: &World) -> usize {
    (world.state.levels.get(OVERWORLD)).map_or(0, |l| l.terrain.remembered_cells())
}

#[test]
fn asking_marks_the_way_and_nothing_else() {
    let ways = ways();
    assert!(ways.len() > 1);
    for (topic, route) in ways {
        let end = *route.last().expect("its end");
        let mut w = at_the_inn();
        assert_eq!(remembered(&w, end), None, "{topic}: unknown before");
        let time = w.state.time;
        act(&mut w, &format!("ask:S:{topic}"));
        assert_eq!(w.state.time, time, "{topic}: asking takes no time");
        let lines = texts(&w);
        assert!(lines[lines.len() - 2].starts_with("Godgifu says: \""));
        assert_eq!(lines[lines.len() - 1], "You mark the way on your map.");
        // The whole way, and nothing out of a day's sight of it.
        let level = &w.state.levels[OVERWORLD];
        for &at in &route {
            assert_eq!(remembered(&w, at), Some(level.terrain[at]), "{topic}: {at}");
        }
        let far = |p: Pos| {
            let sight = crate::fov::radius2(crate::daylight::SIGHT_DAY);
            route.iter().all(|q| q.dist2(p) > sight)
        };
        let cells = (0..level.height()).flat_map(|y| (0..level.width()).map(move |x| (x, y)));
        let mut unseen = cells.map(|(x, y)| Pos::new(x, y)).filter(|&p| far(p));
        assert!(unseen.all(|p| remembered(&w, p).is_none()), "{topic}");

        // Asking again marks nothing new and says only her reply.
        let count = remembered_count(&w);
        act(&mut w, &format!("ask:S:{topic}"));
        assert_eq!(remembered_count(&w), count, "{topic}: idempotent");
        assert!(texts(&w).last().unwrap().starts_with("Godgifu says: \""));
    }
}

#[test]
fn hidden_locations_stay_hidden_and_visible_ones_show() {
    let mut w = at_the_inn();
    for (topic, _) in ways() {
        act(&mut w, &format!("ask:S:{topic}"));
    }
    assert!(w.state.revealed.is_empty(), "rumours are never a reveal");
    let template = CONTENT.level(OVERWORLD).expect("the overworld");
    let level = &w.state.levels[OVERWORLD];
    assert_eq!(
        level.hidden.len(),
        template.hidden.len(),
        "all still hidden"
    );
    let mut along_the_ways = 0;
    for (pos, hidden) in &template.hidden {
        assert!(level.hidden.contains_key(pos), "{} hidden", hidden.id);
        assert!(
            level.stairs().all(|s| s.pos != *pos),
            "{} leads nowhere",
            hidden.id
        );
        if let Some(seen) = remembered(&w, *pos) {
            along_the_ways += 1;
            assert_eq!(
                seen, template.terrain[*pos],
                "{}: its plain terrain",
                hidden.id
            );
            assert_ne!(seen, hidden.terrain, "{}: not its entrance", hidden.id);
        }
    }
    // Fennmynster, Fyrdelf, and Bānfeld lie beside the ways, remembered as swamp and hills.
    assert!(
        along_the_ways >= 3,
        "{along_the_ways} hidden cells along the ways"
    );
    assert_eq!(remembered(&w, CEALDHLAW), Some(level.terrain[CEALDHLAW]));

    // Back on the map: the barrow is a known location, the hidden ones are not.
    act(&mut w, "travel:ascmearc");
    assert_eq!(w.state.current_level, OVERWORLD);
    let locations = dump::layer_rows(&w, Layer::Locations).join("\n");
    assert!(locations.contains("(34, 25) Cealdhlāw"), "{locations}");
    for hidden in template.hidden.values() {
        assert!(
            !locations.contains(&hidden.name),
            "{} listed: {locations}",
            hidden.name
        );
    }
}

#[test]
fn a_rumour_replays_and_saves() {
    let start = World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn");
    let at = at_the_inn().player_pos();
    let (topic, route) = ways().swap_remove(0);
    let asked = format!("ask:S:{topic} ask:S:{topic} travel:{OVERWORLD} wait");
    let (_, loaded) = replays_and_saves(start, &format!("goto:{},{} {asked}", at.x, at.y));
    // The marks are the overworld's memory, which the save keeps.
    assert!(remembered(&loaded, route[route.len() - 1]).is_some());
}

#[test]
fn routes_are_validated() {
    // Only a campaign's dialogue has an overworld to mark.
    let err = scene("")
        .file(
            "data/dialogue/rmp_wanderer.toml",
            "[[dialogue]]\nnpc = \"wanderer\"\nlines = [\"x\"]\n\
         [[dialogue.topic]]\nid = \"road\"\nname = \"The road\"\nreply = \"r\"\n\
         route = [[0, 0], [1, 0]]\n",
        )
        .load()
        .expect_err("no overworld")
        .message;
    assert!(err.contains("needs its campaign's overworld"), "{err}");
}
