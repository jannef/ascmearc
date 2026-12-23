use super::*;
use crate::chunk::chunks_of;
use crate::content::MARGIN;
use crate::test_support::{CONTENT, scene};

/// Whatever the seed, every stair of the Ascmearc stands in both places it joins, an entrance's
/// clear of its square's edge, and every passage crosses from the one place's chunk into the other's.
#[test]
fn a_runs_stairs_and_passages_join_their_places() {
    let world = CONTENT.world_of("ascmearc").expect("a world");
    for seed in 0..8 {
        let plan = Plan::of_run(&CONTENT, "ascmearc", seed).expect("a world");
        assert!(plan.stairs.len() > world.places().stairs.len());
        for stair in &plan.stairs {
            let c = Chunk::of(stair.cell);
            for z in [stair.z.0, stair.z.1] {
                let place = world.places().at(c, z).and_then(|id| world.place(id));
                match place {
                    Some(place) => assert!(place.cells.contains(stair.cell), "{stair:?}"),
                    None => {
                        assert_eq!(z, 0, "seed {seed}: {stair:?}");
                        assert!(c.cells().grown(-MARGIN).contains(stair.cell), "{stair:?}");
                    }
                }
            }
            for z in (stair.z.0 + 2..stair.z.1).step_by(2) {
                assert_eq!(world.places().at(c, z), None, "{stair:?}");
                assert_eq!(plan.stairs_at(c, z).collect::<Vec<_>>(), [stair]);
            }
        }
        for ((a, b), passage) in world.places().passages.iter().zip(&plan.passages) {
            let (from, to) = passage.cells;
            assert_eq!(from.chebyshev(to), 1, "{a} to {b}");
            for (id, cell) in [(a, from), (b, to)] {
                let place = world.place(id).expect("placed");
                assert_eq!(place.z, passage.z);
                assert!(chunks_of(place.cells).any(|c| c == Chunk::of(cell)), "{id}");
            }
        }
        assert_eq!(plan.passages.len(), 2);
    }
}

/// Dēopgang's last way down stands over Gimmwīc's `<`.
#[test]
fn a_floor_over_a_hand_made_level_has_its_stair_there() {
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let town = world.place("gimmwic").expect("placed");
    let up = CONTENT.level("gimmwic").expect("a town").stairs[0].pos;
    let up = Pos::new(town.cells.x + up.x, town.cells.y + up.y);
    let floor = world.place("deopgang:11").expect("placed");
    for seed in 0..8 {
        let given = stairs::of_floor(&CONTENT, seed, "deopgang:11").expect("its stairs");
        let down = given.down[0];
        assert_eq!(Pos::new(floor.cells.x + down.x, floor.cells.y + down.y), up);
    }
}

/// A dungeon goes on down in another column from a floor of several chunks: one stair joins it to
/// the floor above in the entrance's column, one to the floor below in the new one.
#[test]
fn a_floor_of_several_chunks_leads_on_down_in_another_column() {
    let path = "campaigns/ascmearc/data/dungeons/lytelscraef.toml";
    for (size, chunk) in [
        ("[200, 60]", [1, 0]),
        ("[300, 60]", [2, 0]),
        ("[200, 160]", [1, 1]),
    ] {
        let content = scene("")
            .edit(path, "from = 2", &format!("from = 2\nsize = {size}"))
            .edit(path, "from = 3", &format!("from = 3\nchunk = {chunk:?}"))
            .content();
        let world = content.world_of("ascmearc").expect("a world");
        let [first, wide, on] =
            [1, 2, 3].map(|d| *world.place(&format!("lytelscraef:{d}")).expect("placed"));
        let column = first.chunk();
        let next = Chunk::new(column.x + chunk[0], column.y + chunk[1]);
        assert_eq!((wide.chunk(), on.chunk()), (column, next), "{size}");
        for seed in 0..8 {
            let plan = Plan::of_run(&content, "ascmearc", seed).expect("a world");
            for (above, below, c) in [(first, wide, column), (wide, on, next)] {
                let joins = |s: &&Stair| {
                    s.z == (above.z, below.z)
                        && chunks_of(wide.cells).any(|c| c == Chunk::of(s.cell))
                };
                let stairs: Vec<&Stair> = plan.stairs.iter().filter(joins).collect();
                assert_eq!(stairs.len(), 1, "{size} seed {seed}");
                assert_eq!(Chunk::of(stairs[0].cell), c, "{size} seed {seed}");
            }
        }
    }
}
