//! `rooms`' placement by walking distance (#2683, docs/design/level-generators.md §2.4), checked
//! on the canvas, where the rooms are still known.

use super::*;
use crate::content::Generator;
use crate::mapgen::Palette;
use crate::mapgen::connect::{longest, walks};
use crate::test_support::CONTENT;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The `>` stands in a room other than the arrival's (not a vault), at least two thirds as
    /// far to walk from the `<` as the farthest spot such a room offers.
    #[test]
    fn the_way_down_is_among_the_farthest_third_to_walk(seed: u64) {
        let depths = CONTENT.dungeon("depths").expect("depths");
        let plan = depths.plan(1).expect("a floor");
        let Generator::Rooms(p) = &plan.generator else {
            panic!("depths:1 is a rooms floor");
        };
        let pal = Palette::resolve(&CONTENT).expect("palette");
        let odds = depths.room_odds(1).expect("odds");
        let size = (plan.width, plan.height);
        let mut canvas = Canvas::new(&CONTENT, pal, (odds, None), Vec::new(), size);
        let needs = Needs { down: true, creatures: &[], key: None, vaults: &[], seals: [0, 0] };
        let mut rng = crate::rng::Rng::map(seed, "depths:1", 0);
        // A layout that fails is made again from the next stream: nothing to check.
        let Some(rooms) = lay_out(&mut canvas, &mut rng, needs, p) else {
            return Ok(());
        };
        let Some(up_room) = place_stairs(&mut canvas, &mut rng, &rooms, needs) else {
            return Ok(());
        };
        let (up, down) = (canvas.up.expect("a <"), canvas.down.expect("a >"));
        let walk = walks(size.0, size.1, up, |q| canvas.is_passable(q));
        let others = (rooms.iter().enumerate()).filter(|(i, r)| *i != up_room && !r.vault);
        let mut reach = Grid::new(size.0, size.1, u32::MAX);
        for (_, room) in others.clone() {
            for q in spots(&canvas, room).chain([down]) {
                reach[q] = walk[q];
            }
        }
        let most = longest(&reach).expect("a spot");
        prop_assert!(others.clone().any(|(_, r)| r.contains(down)), "the > at {} in no other room", down);
        prop_assert!(
            walk[down] * 3 >= most * 2,
            "seed {}: the > {} steps from the <, the farthest spot {}",
            seed, walk[down], most
        );
    }
}
