//! The room graph (`graph.rs`) floors of rooms keep: every link joins a room to a corridor at a
//! cell beside it, no cell is in two rooms, and all but the vaults are joined.

use super::*;
use crate::content::GeneratorKind;
use crate::mapgen::floors_tests::{Made, swept};

/// The Depths' floors of rooms, each with its graph.
fn graphs() -> impl Iterator<Item = (&'static Made, &'static Plan)> {
    swept("depths")
        .filter(|f| f.plan.generator.kind() == GeneratorKind::Voronoi)
        .map(|f| {
            (
                f,
                f.effort
                    .plan
                    .as_ref()
                    .expect("a floor of rooms keeps its graph"),
            )
        })
}

#[test]
fn a_link_joins_a_room_to_a_corridor_beside_it() {
    for (f, graph) in graphs() {
        for link in &graph.links {
            let (room, corridor) = (&graph.rooms[link.room], &graph.rooms[link.corridor]);
            let roles = room.role != Role::Corridor && corridor.role == Role::Corridor;
            let beside = Dir::ALL
                .iter()
                .any(|d| corridor.cells.contains(&link.at.step(*d)));
            assert!(roles && beside, "{} seed {}: {link:?}", f.level.id, f.seed);
        }
    }
}

#[test]
fn no_cell_is_in_two_rooms() {
    for (f, graph) in graphs() {
        let mut seen = std::collections::BTreeSet::new();
        let mut cells = graph.rooms.iter().flat_map(|r| &r.cells);
        let twice = cells.find(|p| !seen.insert(**p));
        assert_eq!(twice, None, "{} seed {}", f.level.id, f.seed);
    }
}

#[test]
fn every_room_but_a_vault_is_joined_to_the_one_arrival() {
    for (f, graph) in graphs() {
        let count = |role| graph.rooms.iter().filter(|r| r.role == role).count();
        assert_eq!(count(Role::Arrival), 1, "{} seed {}", f.level.id, f.seed);
        let arrival = graph.find(Role::Arrival).expect("an arrival room");
        let reached = graph.reach(arrival, |_| true, |_| false);
        let lone =
            (graph.rooms.iter().zip(reached)).find(|(r, seen)| !seen && r.role != Role::Vault);
        assert!(lone.is_none(), "{} seed {}: {lone:?}", f.level.id, f.seed);
    }
}
