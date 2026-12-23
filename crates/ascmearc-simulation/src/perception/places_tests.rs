//! The places the player knows (`places.rs`): what is one, what is none, and their order.

use crate::geom::Pos;
use crate::test_support::{scene, shop};
use crate::world::World;

/// The places known, in order; an edge marked.
fn places(w: &World) -> Vec<((i32, i32), bool)> {
    let places = w.perception().places();
    places.iter().map(|p| ((p.at.x, p.at.y), p.edge)).collect()
}

#[test]
fn places_come_nearest_first_by_the_walk_and_those_with_no_way_last() {
    // A dagger behind a fence, known but with no way to it; a kobold, bare floor, a
    // hidden trap and door, and the door out of sight are no places.
    let w = scene(
        "\
############
#@.>.g.Fd..#
#...k..F...#
#.A.._.F...#
#..C...F...#
#+###S######
#.........+#
############
",
    )
    .legend('d', "objects = [\"dagger\"]")
    .legend('g', "creature = \"gardener\"")
    .legend('k', "creature = \"kobold\"")
    .legend('F', "terrain = \"fence\"")
    .legend('>', "terrain = \"stairs_down\", to = \"scene\"")
    .legend('A', "terrain = \"spring\"")
    .legend('_', "trap = \"alarm\"")
    .legend('C', "terrain = \"chest\"")
    .legend('S', "terrain = \"door_closed\", secret = true")
    .legend('+', "terrain = \"door_closed\"")
    .world();
    assert_eq!(
        places(&w),
        [(3, 1), (2, 3), (3, 4), (5, 1), (1, 5), (8, 1)].map(|at| (at, false))
    );
}

#[test]
fn a_shop_is_one_place_and_its_goods_are_none() {
    let mut w = shop().world();
    let goods = Pos::new(4, 2);
    crate::test_support::run(&mut w, "goto:0,2");
    let found = places(&w);
    let on_floor = |at: (i32, i32)| (3..=5).contains(&at.0) && (1..=2).contains(&at.1);
    let floor: Vec<_> = found.iter().filter(|(at, _)| on_floor(*at)).collect();
    assert!(
        !w.perception().objects(goods).is_empty(),
        "seen from the street"
    );
    assert!(!found.contains(&((goods.x, goods.y), false)), "{found:?}");
    assert!(
        floor.contains(&&((3, 2), false)),
        "just inside the door: {found:?}"
    );
}

#[test]
fn each_unbroken_edge_of_the_known_is_one_place_at_its_nearest_cell() {
    // Dark but for two lit alcoves: the player knows the floor by the lights.
    let w = scene(
        "\
###############
#@....#########
#####.....#####
#####.###.#####
###...###...###
###.#######.###
###.#######.###
###############
",
    )
    .world();
    let found = places(&w);
    let edges = found.iter().filter(|(_, edge)| *edge).count();
    assert_eq!((edges, found.len()), (1, 1), "{found:?}");
    let view = w.perception();
    let ((x, y), _) = found[0];
    let beside = crate::geom::Dir::ALL.map(|d| Pos::new(x, y).step(d));
    assert!(
        beside
            .iter()
            .any(|&p| crate::world::terrain_at(&view, p).is_none())
    );
}
