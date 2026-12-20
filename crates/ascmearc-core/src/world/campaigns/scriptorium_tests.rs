//! The scriptorium (design §9.4): look mode and the messages name the room and its shelves.

use crate::content::ContentFiles;
use crate::test_support::run;
use crate::world::*;

/// A lit hall, 25 wide: the west part plain, the east part (x 12 on) a scriptorium with its
/// shelves at `S`.
const HALL: &str = "\
#########################
#.......................#
#.......................#
#...@.............S.....#
#.......................#
#.......................#
#########################
";

/// The built-in content with [`HALL`].
fn world() -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/hall.toml",
        &format!(
            "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n{HALL}'''\n\
             [[room]]\neffect = \"scriptorium\"\narea = [12, 0, 24, 6]\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"S\" = {{ terrain = \"shelves\" }}\n"
        ),
    );
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    World::new(content, "hall", None).expect("world")
}

#[test]
fn the_room_and_its_shelves_are_told() {
    let mut w = world();
    // Seen from outside first: the hint, not the room's name.
    let said = |w: &World, text: &str| w.messages().iter().any(|m| m.text == text);
    run(&mut w, "wait");
    assert!(said(&w, "You smell dust and old vellum."));
    assert!(!said(&w, "Shelves of rotting scrolls line the walls."));
    run(&mut w, "move:E*10");
    assert!(said(&w, "Shelves of rotting scrolls line the walls."));
    let view = w.perception();
    let shelves = Pos::new(18, 3);
    let crate::perception::CellView::Visible(terrain) = view.cell(shelves) else {
        panic!("the shelves are in view");
    };
    assert_eq!(w.content().terrain(terrain).name, "shelves");
    assert_eq!(
        view.room(shelves.step(crate::geom::Dir::W))
            .map(|r| r.name.as_str()),
        Some("scriptorium")
    );
}
