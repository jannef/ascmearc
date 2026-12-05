//! Shrines of a side in generated levels (`special.rs`): one stone a room, its side drawn good
//! or evil one to one (never neutral), shown by its light. A shrine is placed on a canvas with
//! its side draw rigged.

use super::*;
use crate::alignment::Alignment;
use crate::content::{ContentFiles, SpecialRoom};
use crate::test_support::rigged_stream;

/// The built-in content with every room of a generated level special and shrines drawn often.
fn content() -> Content {
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |text| {
        let text = text.replace("chance = 12\n", "chance = 100\n");
        text.replace(
            "weight = 4\nmin_cells = 9\nfeature = \"shrine_stone\"",
            "weight = 100\nmin_cells = 9\nfeature = \"shrine_stone\"",
        )
    });
    Content::load(&files).expect("fixture content")
}

/// A shrine room on a canvas of `content` from (3, 3) to (12, 8) of plain floor, placed with
/// a stream whose side draw (one to one) is `side`; `odds` are the shared ones.
fn shrine<'c>(content: &'c Content, odds: &'c RoomOdds, side: u32) -> (Canvas<'c>, SpecialRoom) {
    let pal = Palette::resolve(content).expect("palette");
    let mut canvas = Canvas::new(content, pal, (odds, None), Vec::new(), (16, 12));
    for y in 3..=8 {
        for x in 3..=12 {
            canvas.set(Pos::new(x, y), pal.floor);
        }
    }
    let effect = content.room_effects().id("shrine").expect("shrine");
    let room = SpecialRoom::rect(effect, Pos::new(3, 3), Pos::new(12, 8));
    let mut rng = rigged_stream("shrine_tests", |r| r.below(2) == side);
    assert!(special::place(&mut canvas, &mut rng, room, false));
    let room = canvas.rooms.last().expect("the shrine").clone();
    (canvas, room)
}

#[test]
fn a_shrines_side_is_good_on_a_draw_of_nought_and_evil_on_one() {
    let content = content();
    let odds = RoomOdds::shared(content.room_effects());
    assert_eq!(shrine(&content, &odds, 0).1.side, Some(Alignment::Good));
    assert_eq!(shrine(&content, &odds, 1).1.side, Some(Alignment::Evil));
}

#[test]
fn a_shrine_room_stands_one_stone_lit_by_its_sides_light() {
    let content = content();
    let odds = RoomOdds::shared(content.room_effects());
    let stone = content.terrain_id("shrine_stone").expect("stone");
    let def = content.room_effect(content.room_effects().id("shrine").expect("shrine"));
    for (draw, side) in [(0, Alignment::Good), (1, Alignment::Evil)] {
        let (canvas, room) = shrine(&content, &odds, draw);
        let at: Vec<Pos> = (room.cells().into_iter())
            .filter(|&p| canvas.get(p) == stone)
            .collect();
        assert_eq!(at.len(), 1, "one stone a room");
        let light = def.side_light(side);
        assert!(light.is_some(), "a light of its side");
        assert_eq!(canvas.lights.get(&at[0]).copied(), light);
    }
}
