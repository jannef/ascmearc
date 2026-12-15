//! The snapshot's solid cells near sight (`near_solid`): a wall not seen shades the floor seen
//! within two cells of it, so it is in the snapshot; one further off, or one seen, is not.

use crate::content::{Content, ContentFiles};
use crate::geom::Pos;
use crate::world::World;
use std::sync::Arc;

/// A lit room under three rows of wall: the first is seen (wall completion), the second lies two
/// cells from the room's floor, the third three.
const LEVEL: &str = "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
#######\n#######\n#######\n#.....#\n#..@..#\n#######\n'''\n\
[legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\".\" = { terrain = \"floor\" }\n";

#[test]
fn solid_cells_not_seen_within_two_of_seen_floor_are_in_the_snapshot() {
    let mut files = ContentFiles::builtin();
    files.insert("levels/hall.toml", LEVEL);
    files.insert(
        "scenarios/hall.toml",
        "name = \"H\"\nstart_level = \"hall\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content loads"));
    let world = World::new(content, "hall", Some(1)).expect("world");
    let view = world.perception();
    let near = |x, y| view.near_solid(Pos::new(x, y));
    assert!(
        !near(2, 2),
        "a wall seen is drawn as seen, not in the field"
    );
    assert!(near(2, 1), "a wall not seen, two cells from the floor");
    assert!(
        !near(2, 0),
        "three cells from the floor: too far to shade it"
    );
    assert!(!near(2, 3), "open floor is not solid");
}
