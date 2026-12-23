//! Every shipped creature that rolls gear takes up what it is given to fight with.

use crate::rng::Rng;
use crate::test_support::CONTENT;

#[test]
fn a_creature_given_a_weapon_in_its_gear_holds_one() {
    let fights = |object| {
        let def = CONTENT.object(object);
        def.attack.is_some() || def.launches.is_some()
    };
    let mut armed = 0;
    for def in CONTENT.creature_defs() {
        let creature = CONTENT.creature_id(&def.id).expect("its id");
        for draw in 0..8 {
            let mut rng = Rng::gear(draw, "test");
            let pack = crate::gear::roll(&CONTENT, &mut rng, creature, def.level);
            let weapons: Vec<usize> = (0..pack.items.len())
                .filter(|&i| fights(pack.items[i].object))
                .collect();
            armed += weapons.len();
            let held = weapons.iter().any(|&i| pack.equipment.holds(i));
            assert!(weapons.is_empty() || held, "{}, {draw}: {pack:?}", def.id);
        }
    }
    assert!(armed > 0);
}
