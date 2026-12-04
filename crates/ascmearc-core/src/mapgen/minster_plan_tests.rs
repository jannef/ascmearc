//! The minster's plan (`minster.rs`, steps 1 to 4) on Fennmynster's floors, checked where the
//! rooms are still known: no room the division laid is left out but those a random vault took.

use super::*;
use crate::content::Generator;
use crate::mapgen::{Palette, spaced_vaults};
use crate::test_support::CONTENT;

/// The rooms of Fennmynster's floor `depth` from `seed`'s first stream: as laid out (after the
/// random vault, if one came), and as kept by the doors (`None` where the layout fails: the
/// floor is made from the next stream).
fn planned(seed: u64, depth: u32) -> Option<(Vec<Room>, Vec<Room>)> {
    let def = CONTENT.dungeon("fennmynster").expect("Fennmynster");
    let floor = def.plan(depth).expect("a floor");
    let Generator::Minster(p) = &floor.generator else {
        panic!("Fennmynster {depth} is a minster floor");
    };
    let id = format!("fennmynster:{depth}");
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let danger = (CONTENT.spawning(&id)).map_or(0, |(rule, at, _)| rule.at(at, 0));
    let vaults = spaced_vaults(&CONTENT, seed, (def, depth), danger);
    let odds = (&floor.room_odds, floor.shop_odds.as_ref());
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
    let mut plan = lay_out(&mut canvas, &mut rng, needs, p)?;
    if rng.chance(p.vault_chance) {
        place_random(&mut canvas, &mut rng, &mut plan);
    }
    let laid = plan.rooms.clone();
    join_plan(&canvas, &mut rng, &mut plan, p);
    Some((laid, plan.rooms))
}

/// Every room laid, a cloister or not, is kept: a part no door can join to the core is joined
/// through the rock (seed 1 lost floor 8's south-west cloister, #2757).
#[test]
fn no_room_is_left_out_as_rock() {
    for seed in 1..=12 {
        for depth in 1..=8 {
            let Some((laid, kept)) = planned(seed, depth) else {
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
