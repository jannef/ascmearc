//! The steps of a floor of rooms after its layout, checked on the canvas, where the rooms are still
//! known.

use super::*;
use crate::content::{Generator, VoronoiParams};
use crate::mapgen::{Palette, stairs, voronoi};
use crate::test_support::CONTENT;
use proptest::prelude::*;

/// A floor of rooms joined by corridors, before its loops: the canvas, the map stream, the rooms,
/// how many of them are hand-made, and the `<`.
type Joined = (Canvas<'static>, crate::rng::Rng, Vec<Room>, usize, Pos);

/// The floor of rooms `depths:<depth>` of the showcase from `seed`, a hand-made room on it at
/// `vault_chance`, and its parameters; `None` for a floor of another kind.
fn joined(seed: u64, depth: u32, vault_chance: Option<u32>) -> Option<(Joined, VoronoiParams)> {
    let depths = CONTENT.dungeon("depths").expect("depths");
    let plan = depths.plan(depth).expect("a floor");
    let Generator::Voronoi(p) = &plan.generator else {
        return None;
    };
    let mut p = p.clone();
    p.vault_chance = vault_chance.unwrap_or(p.vault_chance);
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let odds = depths.room_odds(depth).expect("odds");
    let vaults = (CONTENT.vaults().iter())
        .filter(|v| !v.pinned && v.stamps_on(depths, depth))
        .collect();
    let size = (plan.width, plan.height);
    let mut canvas = Canvas::new(&CONTENT, pal, (odds, None), vaults, size);
    let id = format!("depths:{depth}");
    let given = stairs::of_floor(&CONTENT, seed, &id).expect("its stairs");
    let needs = Needs {
        down: !given.down.is_empty(),
        creatures: &[],
        key: None,
        vaults: &[],
        seals: [0, 0],
    };
    let mut rng = crate::rng::Rng::map(seed, &id, 0);
    let (rooms, boxes) =
        voronoi::joined(&mut canvas, &mut rng, (needs, &given), &p).expect("joined");
    Some(((canvas, rng, rooms, boxes, given.up[0]), p))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Every loop cut its sides' walk by `min_detour` percent of the floor's longest walk at
    /// least, by a true walk on the floor as it was before it; its door, where it crosses a
    /// room's wall, is one of that room's doors; and a room a loop opened is never locked.
    #[test]
    fn loops_cut_long_detours_and_open_rooms_for_good(seed: u64) {
        let key = CONTENT.object_id("rusty_key").expect("rusty key");
        let ((mut canvas, mut rng, mut rooms, up_room, up), p) =
            joined(seed, 1, None).expect("depths:1 is a floor of rooms");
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
        lock_rooms(&mut canvas, &mut rng, &rooms, up_room, (key, 8));
        for &i in &looped {
            for (d, _) in &rooms[i].doors {
                prop_assert!(!canvas.locks.contains_key(d), "seed {}: a looped room locked at {}", seed, d);
            }
        }
    }
}

/// Every door of a floor of rooms opens onto ground, a hand-made room's entrances too: one on each
/// such floor of the depths (its chance made certain), the loops cut.
#[test]
fn every_door_opens_onto_ground_a_vaults_entrances_too() {
    let mut vaults = 0;
    for (depth, seed) in (1..=8).flat_map(|d| (0..5).map(move |s| (d, s))) {
        let Some(((mut canvas, mut rng, mut rooms, _, up), p)) = joined(seed, depth, Some(100))
        else {
            continue;
        };
        cut_loops(&mut canvas, &mut rng, &mut rooms, up, &p.loops);
        vaults += rooms.iter().filter(|r| r.vault).count();
        for room in &rooms {
            for &(door, out) in &room.doors {
                let beyond = door.step(out);
                assert!(
                    canvas.is_passable(beyond),
                    "depths:{depth} seed {seed}: the door at {door} (vault: {}) opens onto rock",
                    room.vault
                );
            }
        }
    }
    assert!(vaults >= 5, "{vaults} hand-made rooms");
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
        let ends = [(room, Dir::S), (0, Dir::N)];
        assert!(join(&mut canvas, &mut rooms, ends, &mut rng, (|_, _| 3, 3)));
    }
    let doors: Vec<usize> = rooms.iter().map(|r| r.doors.len()).collect();
    assert_eq!(doors, [1, 1, 1]);
}

/// A ring of corridor with the `<` in its corner, a locked door off its far side, and the key a
/// third of the longest walk from it. Whole, the floor keeps both; with the ring cut beside the `<`
/// that walk is twice as long, and the floor gives up its key and its lock.
#[test]
fn a_key_brought_too_near_its_door_goes_with_the_lock() {
    for cut in [false, true] {
        let mut canvas = canvas();
        let (floor, door) = (canvas.pal.floor, Pos::new(5, 4));
        let ring = |p: &Pos| {
            (1..=19).contains(&p.x)
                && (1..=3).contains(&p.y)
                && !((2..=18).contains(&p.x) && p.y == 2)
        };
        for p in canvas.cells().filter(ring).collect::<Vec<_>>() {
            canvas.set(p, floor);
        }
        if cut {
            canvas.set(Pos::new(1, 2), canvas.pal.wall);
        }
        canvas.set(door, canvas.pal.door_closed);
        canvas.up = Some(Pos::new(1, 1));
        let (key, at) = (
            CONTENT.object_id("rusty_key").expect("a key"),
            Pos::new(13, 3),
        );
        canvas.objects.insert(at, vec![Stack::one(key)]);
        canvas.locks.insert(door, Lock::new(None));
        let doors = vec![door];
        keep_key_far(&mut canvas, Locked { key, at, doors });
        let left = (canvas.objects.contains_key(&at), canvas.locks.len());
        assert_eq!(left, if cut { (false, 0) } else { (true, 1) });
    }
}
