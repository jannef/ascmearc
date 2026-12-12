//! The floods and scans of a world-sized level keep to their bounds (`world/turn/focus.rs`,
//! `docs/design/continuous-world.md` §5.2, §6.1, §13 S1b), on the chunked fixture
//! ([`crate::test_support::chunked_world`]) with the anchor given: a teleport, a fall's landing,
//! and a blink land only within the anchor's square widened by H, and a spawn's cell is drawn in
//! the anchor's chunk.
//!
//! Two chunks are loaded, the anchor and the one east of it. In [`walled`], the anchor is wall
//! but for the cell the player stands on, and a row of closed doors leads from there east, out
//! of the margin, to grass: a flood that passes doors reaches the grass, so a landing found by a
//! flood or scan not kept to the margin lands there.

use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::test_support::{builtin, chunked_world, world};
use crate::world::turn::focus::MARGIN;
use crate::world::*;

/// The chunk focus is around.
const ANCHOR: Chunk = Chunk::new(14, 27);
/// The chunk east of it: in focus, its first `MARGIN` columns in the margin.
const EAST: Chunk = Chunk::new(15, 27);

/// The cell `(x, y)` from the anchor's top-left (`x` past `CHUNK` is in [`EAST`]).
fn at(x: i32, y: i32) -> Pos {
    let o = ANCHOR.origin();
    Pos::new(o.x + x, o.y + y)
}

/// Whether `p` is in the margin: the anchor's square widened by `MARGIN`.
fn in_margin(p: Pos) -> bool {
    let (o, far) = (
        at(-MARGIN, -MARGIN),
        at(CHUNK - 1 + MARGIN, CHUNK - 1 + MARGIN),
    );
    (o.x..=far.x).contains(&p.x) && (o.y..=far.y).contains(&p.y)
}

/// A run of the arena with the player moved onto the fixture, as level `id`, on `here`.
fn on_world(id: &str, here: Pos, shape: impl FnOnce(&mut LevelState)) -> World {
    let mut w = world("arena");
    let mut level = chunked_world(&[ANCHOR, EAST]);
    level.anchor = Some(ANCHOR);
    level.record.id = crate::ident::Ident::new(id);
    shape(&mut level);
    w.state.levels.insert(id.to_owned(), level);
    w.state.current_level = id.to_owned();
    let player = w.state.player;
    w.state.actors.set_level(player, id);
    w.player_mut().pos = here;
    w
}

/// Where the player stands in [`walled`]: the anchor's one open cell.
fn cell() -> Pos {
    at(60, 60)
}

/// The anchor walled but for [`cell`], closed doors from it east to the first column past the
/// margin, and grass beyond (module docs); the level's way in on [`cell`].
fn walled(level: &mut LevelState) {
    let content = builtin();
    let wall = content.terrain_id("wall").expect("wall");
    let door = content.terrain_id("door_closed").expect("door");
    for y in 0..CHUNK {
        for x in 0..CHUNK + MARGIN + 1 {
            level.put_terrain(&content, at(x, y), wall);
        }
    }
    let grass = content.terrain_id("grass").expect("grass");
    level.put_terrain(&content, cell(), grass);
    for x in 61..=CHUNK + MARGIN {
        level.put_terrain(&content, at(x, 60), door);
    }
    level.start = Some(cell());
}

#[test]
fn a_teleport_lands_only_within_the_margin() {
    let mut w = on_world("world:0", cell(), walled);
    let (player, here) = (w.state.player, w.player_pos());
    assert!(
        !in_margin(at(CHUNK + MARGIN + 1, 60)),
        "the grass is out of it"
    );
    w.teleport(player, here, &mut Vec::new());
    assert_eq!(w.player_pos(), cell(), "nowhere to land in the margin");
}

#[test]
fn a_fall_lands_only_within_the_margin() {
    let w = on_world("world:0", cell(), walled);
    let cells = super::collapse::landing(w.state.current(), &w.state, w.content());
    assert_eq!(cells, Vec::<Pos>::new(), "nowhere to land in the margin");
}

#[test]
fn a_blink_lands_only_within_the_margin() {
    // Three cells inside the margin's east edge: a blink of 5 reaches two past it.
    let here = at(CHUNK + MARGIN - 3, 60);
    let w = on_world("world:0", here, |_| ());
    let cells = w.blink_cells(here, 5);
    assert!(!cells.is_empty());
    let out: Vec<Pos> = cells.into_iter().filter(|&p| !in_margin(p)).collect();
    assert_eq!(out, Vec::<Pos>::new());
}

#[test]
fn a_spawn_comes_in_the_anchors_chunk() {
    // A floor with a danger rule, as the anchor's place: its chunk record holds the spawner.
    let id = "depths:5";
    let mut w = on_world(id, at(60, 60), |level| {
        let every = crate::time::Duration::seconds(600);
        let now = crate::time::GameTime::EPOCH;
        let record = level.record_at_mut(at(60, 60));
        record.id = crate::ident::Ident::new(id);
        record.spawner = Some(Box::new(creatures::spawn::Spawner::new(
            1, id, now, every, 0,
        )));
    });
    let came = w.attempt(true).expect("one came");
    assert_eq!(Chunk::of(w.state.actors[&came].pos), ANCHOR);
}

#[test]
fn only_the_worlds_edge_is_unbreakable() {
    let level = chunked_world(&[ANCHOR, EAST]);
    let line = at(CHUNK, 60);
    assert!(!level.on_edge(line), "a line between two chunks");
    assert!(level.on_edge(Pos::new(0, line.y)));
}
