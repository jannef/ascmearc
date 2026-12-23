//! The solid cells near sight (`near_solid`): a wall not seen shades the floor seen within two
//! cells of it; one further off, or one seen, does not. So too the air a fire not seen sends
//! into sight (`hidden_air`).

use crate::content::{Content, ContentFiles};
use crate::geom::Pos;
use crate::test_support::scene;
use crate::world::World;
use std::sync::Arc;

/// A lit room under three rows of wall: the first is seen (wall completion), the second lies two
/// cells from the room's floor, the third three.
const LEVEL: &str = "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
#######\n#######\n#######\n#.....#\n#..@..#\n#######\n'''\n\
[legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\".\" = { terrain = \"floor\" }\n";

/// The hall's world, with `legend` lines after its own.
fn hall(legend: &str) -> World {
    let mut files = ContentFiles::builtin();
    files.insert("levels/hall.toml", &format!("{LEVEL}{legend}"));
    files.insert(
        "scenarios/hall.toml",
        "name = \"H\"\nstart_level = \"hall\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content loads"));
    World::new(content, "hall", Some(1)).expect("world")
}

#[test]
fn solid_cells_not_seen_within_two_of_seen_floor_shade_it() {
    let world = hall("");
    let view = world.perception();
    let near_solid = view.near_solid();
    let near = |x, y| near_solid.contains(&Pos::new(x, y));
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

#[test]
fn a_tree_not_seen_shades_no_more_than_one_seen() {
    // The rows over the room are trees, each solid and opaque, each standing on its ground: an
    // object in the open shades nothing in sight, so it shades nothing out of sight either, or the
    // shade under a tree would go as the tree comes into view.
    let world = hall("\"#\" = \"tree\"\n");
    let view = world.perception();
    assert!(!view.is_visible(Pos::new(2, 1)), "the second row is unseen");
    assert!(!view.near_solid().contains(&Pos::new(2, 1)));
}

#[test]
fn a_fire_not_seen_within_its_airs_reach_of_floor_seen_sends_its_air() {
    // A fire round the bend of a passage, and one shut away further off.
    let world = scene("##########\n#@..######\n###.######\n##F.######\n##########\n#########F")
        .legend('F', "terrain = \"burning_wood\"")
        .world();
    let view = world.perception();
    let (corner, far) = (Pos::new(2, 3), Pos::new(9, 5));
    assert!(!view.is_visible(corner) && view.is_visible(Pos::new(3, 2)));
    let fire = world.content().terrain_id("burning_wood");
    let air = view.hidden_air(2, |t| Some(t) == fire);
    let air: Vec<Pos> = air.iter().map(|a| a.pos).collect();
    assert!(air.contains(&corner) && !air.contains(&far), "{air:?}");
}
