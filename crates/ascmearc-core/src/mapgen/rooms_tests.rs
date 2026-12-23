//! `rooms`' placement by walking distance and its
//! loops, checked on the canvas, where the rooms are still known.

use super::*;
use crate::content::Generator;
use crate::mapgen::Palette;
use crate::mapgen::connect::{longest, walks};
use crate::test_support::CONTENT;
use proptest::prelude::*;

/// A floor laid out to its `<`: the canvas, the map stream, the rooms, the `<`'s room and spot,
/// and the parameters.
type LaidOut = (
    Canvas<'static>,
    crate::rng::Rng,
    Vec<Room>,
    (usize, Pos),
    RoomsParams,
);

/// A showcase depths:1 floor laid out from `seed`'s first stream up to its `<` (step 3), with the
/// rooms, the `<`'s room and spot, and the parameters; `None` where that layout fails (it is made
/// again from the next stream).
fn laid_out(seed: u64, key: Option<ObjectId>) -> Option<LaidOut> {
    let depths = CONTENT.dungeon("depths").expect("depths");
    let plan = depths.plan(1).expect("a floor");
    let Generator::Rooms(p) = &plan.generator else {
        panic!("depths:1 is a rooms floor");
    };
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let odds = depths.room_odds(1).expect("odds");
    let size = (plan.width, plan.height);
    let mut canvas = Canvas::new(&CONTENT, pal, (odds, None), Vec::new(), size);
    let needs = Needs {
        down: true,
        creatures: &[],
        key,
        vaults: &[],
        seals: [0, 0],
    };
    let mut rng = crate::rng::Rng::map(seed, "depths:1", 0);
    let rooms = lay_out(&mut canvas, &mut rng, needs, p)?;
    let up = place_up(&mut canvas, &mut rng, &rooms)?;
    Some((canvas, rng, rooms, up, p.clone()))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The `>` stands in a room other than the arrival's (not a vault), at least two thirds as
    /// far to walk from the `<` as the farthest spot such a room offers, on the looped floor.
    #[test]
    fn the_way_down_is_among_the_farthest_third_to_walk(seed: u64) {
        let Some((mut canvas, mut rng, mut rooms, (up_room, up), p)) = laid_out(seed, None) else {
            return Ok(());
        };
        cut_loops(&mut canvas, &mut rng, &mut rooms, up, &p.loops);
        if place_down(&mut canvas, &mut rng, &rooms, (up_room, up)).is_none() {
            return Ok(());
        }
        let down = canvas.down.expect("a >");
        let size = (canvas.width(), canvas.height());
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

    /// Every loop cut its sides' walk by `min_detour` percent of the floor's longest walk at
    /// least, by a true walk on the floor as it was before it; its door, where it crosses a
    /// room's wall, is one of that room's doors; and a room a loop opened is never locked.
    #[test]
    fn loops_cut_long_detours_and_open_rooms_for_good(seed: u64) {
        let key = CONTENT.object_id("rusty_key").expect("rusty key");
        let Some((mut canvas, mut rng, mut rooms, (up_room, up), p)) = laid_out(seed, Some(key)) else {
            return Ok(());
        };
        let before = canvas.clone();
        let opened = cut_loops(&mut canvas, &mut rng, &mut rooms, up, &p.loops);
        let held = crate::mapgen::loops::tests::detours_hold(before, up, &opened, &p.loops);
        prop_assert!(held.is_ok(), "seed {}: {:?}", seed, held);
        let looped: Vec<usize> = (0..rooms.len())
            .filter(|&i| opened.iter().any(|o| o.cells.iter().any(|q| rooms[i].contains(*q))))
            .collect();
        for &i in &looped {
            let doors: Vec<Pos> = rooms[i].doors.iter().map(|(d, _)| *d).collect();
            prop_assert!(doors.len() >= 2, "seed {}: room {} has {:?}", seed, i, doors);
            for o in &opened {
                for q in o.cells.iter().filter(|q| rooms[i].contains(**q)) {
                    prop_assert!(doors.contains(q), "seed {}: loop door {} not counted", seed, q);
                }
            }
        }
        if place_down(&mut canvas, &mut rng, &rooms, (up_room, up)).is_none() {
            return Ok(());
        }
        lock_rooms(&mut canvas, &mut rng, &rooms, up_room, (key, 8));
        for &i in &looped {
            for (d, _) in &rooms[i].doors {
                prop_assert!(!canvas.locks.contains_key(d), "seed {}: a looped room locked at {}", seed, d);
            }
        }
    }
}

/// A rooms floor of the showcase depths is the same twice from one seed (that it is joined: the
/// generator validates every floor; what its loops do: the proptest above).
#[test]
fn a_rooms_floor_is_the_same_twice_from_one_seed() {
    for depth in [1, 2, 6] {
        let id = format!("depths:{depth}");
        let make = || crate::mapgen::generate(&CONTENT, ("showcase", 0), &id, Some("vast"));
        assert_eq!(
            make().expect("generates"),
            make().expect("generates"),
            "{id}"
        );
    }
}

/// Every door of a rooms floor opens onto ground, a vault's entrances too: a vault
/// stamped on each floor (its chance made certain), laid out with its loops, from showcase
/// depths:1 to depths:8, each on the first seed that stamps one. With only the spanning tree's corridor joining the
/// vault, its other entrances opened onto solid rock.
#[test]
fn every_door_opens_onto_ground_a_vaults_entrances_too() {
    let depths = CONTENT.dungeon("depths").expect("depths");
    let pal = Palette::resolve(&CONTENT).expect("palette");
    for depth in 1..=8 {
        let plan = depths.plan(depth).expect("a floor");
        let Generator::Rooms(p) = &plan.generator else {
            continue;
        };
        let p = RoomsParams {
            vault_chance: 100,
            ..p.clone()
        };
        let id = format!("depths:{depth}");
        let odds = depths.room_odds(depth).expect("odds");
        let vaults: Vec<&Vault> = (CONTENT.vaults().iter())
            .filter(|v| !v.pinned && v.stamps_on(depths, depth))
            .collect();
        // The first seed whose floor is laid out with a vault stamped.
        let laid = (0..200).find_map(|seed| {
            let size = (plan.width, plan.height);
            let mut canvas = Canvas::new(&CONTENT, pal, (odds, None), vaults.clone(), size);
            let needs = Needs {
                down: true,
                creatures: &[],
                key: None,
                vaults: &[],
                seals: [0, 0],
            };
            let mut rng = crate::rng::Rng::map(seed, &id, 0);
            let mut rooms = lay_out(&mut canvas, &mut rng, needs, &p)?;
            let (_, up) = place_up(&mut canvas, &mut rng, &rooms)?;
            cut_loops(&mut canvas, &mut rng, &mut rooms, up, &p.loops);
            rooms.iter().any(|r| r.vault).then_some((canvas, rooms))
        });
        let (canvas, rooms) = laid.expect("a floor with a vault");
        for (i, room) in rooms.iter().enumerate() {
            for &(door, out) in &room.doors {
                let beyond = door.step(out);
                assert!(
                    canvas.is_passable(beyond),
                    "{id}: room {i} (vault: {}) has a door at {door} onto rock at {beyond}",
                    room.vault
                );
            }
        }
    }
}

/// An empty canvas of 40 by 21.
fn canvas() -> Canvas<'static> {
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let depths = CONTENT.dungeon("depths").expect("depths");
    let odds = depths.room_odds(1).expect("odds");
    Canvas::new(&CONTENT, pal, (odds, None), Vec::new(), (40, 21))
}

/// A room on `canvas`, each corner of its floor cut off by `cut` cells.
fn carved(canvas: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), cut: i32) -> Room {
    let room = Room {
        x,
        y,
        w,
        h,
        doors: Vec::new(),
        vault: false,
    };
    let (x0, y0, x1, y1) = room.interior();
    for p in canvas.cells().filter(|p| room.contains(*p)) {
        let off = (p.x - x0).min(x1 - p.x) + (p.y - y0).min(y1 - p.y);
        let inner = (x0..=x1).contains(&p.x) && (y0..=y1).contains(&p.y);
        let floor = inner && off >= cut;
        let terrain = if floor {
            canvas.pal.floor
        } else {
            canvas.pal.wall
        };
        canvas.set(p, terrain);
    }
    room
}

#[test]
fn a_room_with_its_corners_cut_has_torches_and_no_lamp() {
    let mut canvas = canvas();
    let room = carved(&mut canvas, (5, 5, 12, 9), 2);
    light_rooms(
        &mut canvas,
        &mut crate::rng::Rng::map(1, "room", 0),
        &[room],
        0,
        100,
    );
    let sconces = canvas
        .cells()
        .filter(|p| canvas.get(*p) == canvas.pal.sconce);
    assert_eq!((sconces.count(), canvas.lights.len()), (2, 0));
}

/// Something stands by each corner, so a torch in the corner would cut off the cell beside it.
#[test]
fn a_torch_cuts_no_way() {
    let mut canvas = canvas();
    let room = carved(&mut canvas, (5, 5, 12, 9), 0);
    let (x0, y0, x1, y1) = room.interior();
    for (x, in_x) in [(x0, 1), (x1, -1)] {
        for (y, in_y) in [(y0, 1), (y1, -1)] {
            for at in [(x + 2 * in_x, y), (x + in_x, y + in_y)] {
                canvas.set(Pos::new(at.0, at.1), canvas.pal.wall);
            }
        }
    }
    let middle = Pos::new((x0 + x1) / 2, (y0 + y1) / 2);
    canvas.up = Some(middle);
    let mut rng = crate::rng::Rng::map(1, "room", 0);
    light_rooms(&mut canvas, &mut rng, &[room], 0, 100);
    let reached = canvas.ways().reached(middle);
    let mut cells = canvas.cells();
    assert!(cells.all(|p| canvas.get(p) != canvas.pal.floor || reached[p]));
    let lit = (canvas.cells()).filter(|p| canvas.get(*p) == canvas.pal.sconce);
    assert_eq!(lit.count(), 2);
}

#[test]
fn a_corridor_that_would_run_beside_another_joins_it() {
    let mut canvas = canvas();
    let mut rooms = vec![
        carved(&mut canvas, (12, 13, 9, 6), 0),
        carved(&mut canvas, (17, 1, 5, 4), 0),
        carved(&mut canvas, (11, 1, 5, 4), 0),
    ];
    let mut rng = crate::rng::Rng::map(1, "corridors", 0);
    for room in [1, 2] {
        let ends = [(room, Some(Dir::S)), (0, Some(Dir::N))];
        assert!(join(&mut canvas, &mut rooms, ends, &mut rng, (|_, _| 3, 3)));
    }
    let doors: Vec<usize> = rooms.iter().map(|r| r.doors.len()).collect();
    assert_eq!(doors, [1, 1, 1]);
}
