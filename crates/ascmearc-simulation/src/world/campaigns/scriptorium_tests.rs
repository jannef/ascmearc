//! The scriptorium (design §9.4): look mode and the messages name the room and its shelves.

use crate::test_support::{run, scene};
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

fn world() -> World {
    let hall = scene(HALL.trim_end()).legend('S', "terrain = \"shelves\"");
    hall.level("[[room]]\neffect = \"scriptorium\"\narea = [12, 0, 24, 6]")
        .world()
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
