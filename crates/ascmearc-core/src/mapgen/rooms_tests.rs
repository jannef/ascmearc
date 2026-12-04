//! `rooms`' placement by walking distance (#2683, docs/design/level-generators.md §2.4) and its
//! loops (#2684, §2.5), checked on the canvas, where the rooms are still known.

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
        cut_loops(&mut canvas, &mut rng, &mut rooms, up, &p);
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
        let opened = cut_loops(&mut canvas, &mut rng, &mut rooms, up, &p);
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

/// The rooms floors of the showcase depths are joined (the generator validates every floor) and
/// the same twice from one seed; their loops leave some floors with more doors than the spanning
/// tree's corridors made: a loop opens on most floors.
#[test]
fn rooms_floors_are_joined_and_deterministic_and_looped() {
    let mut looped = 0;
    for seed in 0..12 {
        let Some((mut canvas, mut rng, mut rooms, (_, up), p)) = laid_out(seed, None) else {
            continue;
        };
        looped += usize::from(!cut_loops(&mut canvas, &mut rng, &mut rooms, up, &p).is_empty());
        for depth in [1, 2, 6] {
            let id = format!("depths:{depth}");
            let level = crate::mapgen::generate(&CONTENT, ("showcase", seed), &id, Some("vast"))
                .expect("generates");
            let again = crate::mapgen::generate(&CONTENT, ("showcase", seed), &id, Some("vast"))
                .expect("generates");
            assert_eq!(level, again, "{id} seed {seed}");
        }
    }
    assert!(looped >= 6, "{looped} floors of 12 with a loop");
}

/// Every door of a rooms floor opens onto ground, a vault's entrances too (#2772): a vault
/// stamped on each floor (its chance made certain), laid out with its loops, from showcase
/// depths:1 to depths:8 over many seeds. With only the spanning tree's corridor joining the
/// vault, its other entrances opened onto solid rock.
#[test]
fn every_door_opens_onto_ground_a_vaults_entrances_too() {
    let depths = CONTENT.dungeon("depths").expect("depths");
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let mut vaults_seen = 0;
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
        for seed in 0..40 {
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
            let Some(mut rooms) = lay_out(&mut canvas, &mut rng, needs, &p) else {
                continue;
            };
            let Some((_, up)) = place_up(&mut canvas, &mut rng, &rooms) else {
                continue;
            };
            cut_loops(&mut canvas, &mut rng, &mut rooms, up, &p);
            vaults_seen += rooms.iter().filter(|r| r.vault).count();
            for (i, room) in rooms.iter().enumerate() {
                for &(door, out) in &room.doors {
                    let beyond = door.step(out);
                    assert!(
                        canvas.is_passable(beyond),
                        "{id} seed {seed}: room {i} (vault: {}) has a door at {door} onto rock at {beyond}",
                        room.vault
                    );
                }
            }
        }
    }
    assert!(vaults_seen >= 100, "only {vaults_seen} vaults stamped");
}
