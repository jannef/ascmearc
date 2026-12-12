//! The room index (`room_index.rs`): every cell's room, read through it, is the room a scan of
//! the level's rooms finds, on generated levels and after rooms are added, removed, and stamped.

use super::level::LevelState;
use crate::chunk::{CHUNK, Chunk};
use crate::content::{Content, ContentFiles, SpecialRoom};
use crate::geom::Pos;
use crate::test_support::CONTENT;
use crate::time::GameTime;

/// The room a scan of the level's rooms finds at `p`, as `room_at` found it before the index.
fn scanned(level: &LevelState, p: Pos) -> Option<&SpecialRoom> {
    level.rooms().iter().find(|r| r.contains(p))
}

/// Asserts that every cell of `cells` reads, through the index, the room a scan finds.
fn as_scanned(level: &LevelState, cells: impl IntoIterator<Item = Pos>) {
    for p in cells {
        let (indexed, scan) = (level.room_at(p), scanned(level, p));
        assert!(
            indexed.map(std::ptr::from_ref) == scan.map(std::ptr::from_ref),
            "{}: at {p:?} the index has {indexed:?}, a scan {scan:?}",
            level.id()
        );
    }
}

/// Every cell of a dense level, and those just off it.
fn every_cell(level: &LevelState) -> Vec<Pos> {
    (-1..=level.height())
        .flat_map(|y| (-1..=level.width()).map(move |x| Pos::new(x, y)))
        .collect()
}

/// Generated floors of the main dungeon: rooms levels (rectangles) and caves levels (blobs).
fn generated() -> Vec<LevelState> {
    let floors = ["deopgang:1", "deopgang:3", "deopgang:6", "deopgang:9"];
    (0..3u64)
        .flat_map(|seed| floors.map(|id| (seed, id)))
        .map(|(seed, id)| {
            let template =
                crate::mapgen::generate(&CONTENT, ("ascmearc", seed), id, None).expect("generates");
            LevelState::from_template(&template, &CONTENT, ("ascmearc", GameTime::EPOCH))
        })
        .filter(|level| !level.rooms().is_empty())
        .collect()
}

#[test]
fn the_index_finds_each_cells_room_as_a_scan_does() {
    let levels = generated();
    assert!(levels.len() >= 3, "levels with rooms to check");
    for level in &levels {
        as_scanned(level, every_cell(level));
    }
}

#[test]
fn rooms_added_and_removed_are_indexed() {
    let mut level = generated().into_iter().next().expect("a level with rooms");
    let room = level.remove_room(0);
    as_scanned(&level, every_cell(&level));
    let effect = room.effect;
    level.add_room(room);
    as_scanned(&level, every_cell(&level));
    // A blob of cells clear of every room (the curse Defile ground lays).
    let free: Vec<Pos> = (every_cell(&level).into_iter())
        .filter(|p| level.terrain.in_bounds(*p) && scanned(&level, *p).is_none())
        .take(5)
        .collect();
    level.add_room(SpecialRoom::blob(effect, free));
    as_scanned(&level, every_cell(&level));
    let last = level.rooms().len() - 1;
    level.remove_room(last);
    as_scanned(&level, every_cell(&level));
}

/// A level of [`CHUNK`] × [`CHUNK`] floor cells with a cursed room from (10, 10) to (20, 15).
fn square() -> LevelState {
    let mut files = ContentFiles::builtin();
    let row = ".".repeat(CHUNK as usize);
    let map: String = (0..CHUNK).map(|_| format!("{row}\n")).collect();
    files.insert(
        "levels/test_square.toml",
        &format!(
            "name = \"T\"\nmap = '''\n{map}'''\n\
             [[room]]\neffect = \"cursed\"\narea = [10, 10, 20, 15]\n\
             [legend]\n\".\" = {{ terrain = \"floor\" }}\n"
        ),
    );
    let loaded = Content::load(&files).expect("fixture content is valid");
    let template = loaded.level("test_square").expect("the level");
    LevelState::from_template(template, &loaded, ("", GameTime::EPOCH))
}

#[test]
fn a_stamped_chunks_rooms_are_indexed() {
    let part = square();
    let record = part.record.clone();
    let mut world = LevelState::world(record.clone(), 3 * CHUNK, 3 * CHUNK);
    world.stamp(Chunk::new(1, 2), part, record);
    assert_eq!(world.rooms().len(), 1, "the room is stamped");
    let room = world.rooms()[0].clone();
    let around = (room.min.y - 2..=room.max.y + 2)
        .flat_map(|y| (room.min.x - 2..=room.max.x + 2).map(move |x| Pos::new(x, y)));
    as_scanned(&world, around);
    assert!(world.room_at(room.min).is_some(), "the room is found");
}
