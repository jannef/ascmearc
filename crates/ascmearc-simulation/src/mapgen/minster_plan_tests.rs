//! The minster's plan (`minster.rs`, steps 1 to 4) on Fennmynster's floors, checked where the
//! rooms are still known: no room the division laid is left out but those a random vault took.

use super::*;
use crate::content::Generator;
use crate::mapgen::stairs::of_floor;
use crate::mapgen::{Palette, spaced_vaults};
use crate::test_support::CONTENT;

/// The rooms of Fennmynster's floor `depth` from `seed`'s first stream: as laid out (after the
/// random vault, if one came), and as kept by the doors (`None` where the layout fails: the
/// floor is made from the next stream).
fn planned(seed: u64, depth: u32, stairs: Vec<Pos>) -> Option<(Vec<Room>, Vec<Room>)> {
    let def = CONTENT.dungeon("fennmynster").expect("Fennmynster");
    let floor = def.plan(depth).expect("a floor");
    let Generator::Minster(p) = &floor.generator else {
        panic!("Fennmynster {depth} is a minster floor");
    };
    let id = format!("fennmynster:{depth}");
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let danger = (CONTENT.spawning(&id)).map_or(0, |(rule, at, _)| rule.at(at, 0));
    let vaults = spaced_vaults(&CONTENT, seed, (def, depth), danger);
    let odds = (&floor.room_odds, Some(&floor.shop_odds));
    let size = (floor.width, floor.height);
    let mut canvas = Canvas::new(&CONTENT, pal, odds, vaults, size);
    let needs = Needs {
        down: def.leads_down(depth),
        creatures: &floor.creatures,
        key: floor.key,
        vaults: &floor.vaults,
        seals: floor.seals,
    };
    let mut rng = crate::rng::Rng::map(seed, &id, 0);
    let mut plan = lay_out(&mut canvas, &mut rng, (needs, stairs), p)?;
    if rng.chance(p.vault_chance) {
        place_random(&mut canvas, &mut rng, &mut plan);
    }
    let laid = plan.rooms.clone();
    join_plan(&canvas, &mut rng, &mut plan, p);
    Some((laid, plan.rooms))
}

/// Every room laid, a cloister or not, is kept: a part no door can join to the core is joined
/// through the rock (seed 1 lost floor 8's south-west cloister).
#[test]
fn no_room_is_left_out_as_rock() {
    for seed in 1..=12 {
        for depth in 1..=8 {
            let given = of_floor(&CONTENT, seed, &format!("fennmynster:{depth}")).expect("given");
            let stairs = [given.up, given.down].concat();
            let Some((laid, kept)) = planned(seed, depth, stairs) else {
                continue;
            };
            let lost: Vec<String> = (laid.iter())
                .filter(|r| !kept.iter().any(|k| k.bounds() == r.bounds()))
                .map(|r| format!("{:?} {:?}", r.kind, r.bounds()))
                .collect();
            assert!(lost.is_empty(), "seed {seed} depth {depth}: {lost:?}");
        }
    }
}

/// A stair on any cell [`takes`] answers for has floor all round it, in a room that is kept.
#[test]
fn a_room_lies_on_every_stair_the_floor_takes() {
    let floor = (CONTENT.dungeon("fennmynster").and_then(|d| d.plan(8))).expect("the bottom");
    let Generator::Minster(p) = &floor.generator else {
        panic!("a minster floor");
    };
    let size = (floor.width, floor.height);
    let floor = ascmearc_floors::Rect::new(0, 0, size.0, size.1);
    let cells = voronoi::stair_cells(floor)
        .cells()
        .filter(|s| takes(size, &[*s], p));
    let mut seed = 0;
    for stair in cells {
        seed += 1;
        let (_, kept) = planned(seed, 8, vec![stair]).expect("laid out");
        let (min, max) = hall(stair);
        let round = |r: &Room| r.contains(min) && r.contains(max);
        assert!(kept.iter().any(round), "seed {seed}: {stair}");
    }
    assert!(seed > 0);
}
