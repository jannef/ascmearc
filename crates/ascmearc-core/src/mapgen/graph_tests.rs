//! The room graph (`graph.rs`) of floors of rooms: every link joins a layout room to a corridor at
//! a cell of the room's wall, every walkable cell outside the rooms is in one corridor, and the
//! graph is joined.

use super::*;
use crate::content::Generator;
use crate::mapgen::{Canvas, Needs, Palette, stairs, voronoi};
use crate::test_support::CONTENT;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn a_floor_of_rooms_is_one_joined_graph(seed: u64) {
        let depths = CONTENT.dungeon("depths").expect("depths");
        let plan = depths.plan(1).expect("a floor");
        let Generator::Voronoi(p) = &plan.generator else {
            panic!("depths:1 is a floor of rooms");
        };
        let pal = Palette::resolve(&CONTENT).expect("palette");
        let odds = depths.room_odds(1).expect("odds");
        let size = (plan.width, plan.height);
        let mut canvas = Canvas::new(&CONTENT, pal, (odds, None), Vec::new(), size);
        let needs = Needs { down: true, creatures: &[], key: None, vaults: &[], seals: [0, 0] };
        let mut rng = crate::rng::Rng::map(seed, "depths:1", 0);
        let given = stairs::of_floor(&CONTENT, seed, "depths:1").expect("its stairs");
        voronoi::build(&mut canvas, &mut rng, (needs, &given), p).expect("built");
        let graph = canvas.plan.clone().expect("a floor of rooms keeps its graph");
        prop_assert_eq!(graph.rooms.iter().filter(|r| r.role == Role::Arrival).count(), 1);
        prop_assert_eq!(graph.rooms.iter().filter(|r| r.role == Role::Down).count(), 1);
        for link in &graph.links {
            prop_assert_ne!(graph.rooms[link.room].role, Role::Corridor);
            prop_assert_eq!(graph.rooms[link.corridor].role, Role::Corridor);
            let beyond = link.at.step(link.out);
            let corridor = &graph.rooms[link.corridor].cells;
            prop_assert!(
                Dir::ALL.iter().any(|d| corridor.contains(&link.at.step(*d))),
                "link at {} beside its corridor (out {:?}, {})", link.at, link.out, beyond
            );
        }
        let mut cells = std::collections::BTreeSet::new();
        for room in &graph.rooms {
            for p in &room.cells {
                prop_assert!(cells.insert(*p), "{} in two rooms", p);
            }
        }
        let arrival = graph.find(Role::Arrival).expect("an arrival room");
        let reached = graph.reach(arrival, |_| true, |_| false);
        let lone = (0..graph.rooms.len()).find(|n| !reached[*n] && graph.rooms[*n].role != Role::Vault);
        prop_assert!(lone.is_none(), "room {:?} not joined", lone.map(|n| &graph.rooms[n]));
    }
}
