//! Natural attacks struck beside a wielded weapon (`natural.rs`); several struck in turn are in
//! `world/creatures/breath_tests.rs`.

use crate::action::Event;
use crate::content::Role;
use crate::object::Stack;
use crate::test_support::{actor_at, object, outfit, scene};
use crate::world::{ActorId, World};

/// The player with a creature of type `kind` beside them, wielding `weapon`.
fn facing(kind: &str, weapon: Option<&str>) -> (World, ActorId) {
    let mut w = scene("#####\n#@.v#\n#####\n")
        .legend('v', &format!("creature = \"{kind}\""))
        .world();
    let foe = actor_at(&w, 3, 1);
    let held = weapon.map(|id| Stack::one(object(&w, id)));
    outfit(&mut w, foe, held);
    (w, foe)
}

const VAMPIRE: &str = "hobgoblin_sergeant+vampire";

/// It bites once either way: beside its weapon after the weapon's blow, or in its stead.
#[test]
fn a_vampire_bites_beside_its_weapon() {
    for (weapon, blows) in [(Some("dagger"), vec![None, Some(0)]), (None, vec![None])] {
        let (mut w, foe) = facing(VAMPIRE, weapon);
        let player = w.state.player;
        w.player_mut().hp = 1000;
        let mut events = Vec::new();
        w.attack(foe, player, &mut events);
        let struck: Vec<_> = (events.iter())
            .filter_map(|e| match e {
                Event::Attacked { natural, .. } => Some(*natural),
                _ => None,
            })
            .collect();
        assert_eq!(struck, blows, "{weapon:?}");
    }
}

/// The bite drains and the weapon does not; the bite is as good with a weapon in hand as without,
/// and trains no weapon's skill.
#[test]
fn the_bite_takes_nothing_from_the_weapon_beside_it() {
    let (armed, foe) = facing(VAMPIRE, Some("dagger"));
    let (bare, biter) = facing(VAMPIRE, None);
    let me = &armed.state.actors[&foe];
    let [(0, bite)] = &me.more_natural_blows(armed.content())[..] else {
        panic!("one bite");
    };
    let alone = bare.state.actors[&biter].melee(bare.content());
    assert_eq!(
        (bite.damage, bite.to_hit, bite.bonus, bite.on_hit.len()),
        (alone.damage, alone.to_hit, alone.bonus, 1)
    );
    assert!(me.melee(armed.content()).on_hit.is_empty());
    let unarmed = armed.content().weapon_skills().of_role(Role::Unarmed);
    assert_ne!(me.melee_skill(armed.content()), unarmed);
}

/// It bites beside a bash too, a shield in each hand.
#[test]
fn a_vampire_bites_beside_two_shields() {
    let (mut w, foe) = facing(VAMPIRE, None);
    let shields = ["small_shield", "small_shield"].map(|id| Stack::one(object(&w, id)));
    outfit(&mut w, foe, shields);
    let me = &w.state.actors[&foe];
    assert!(me.two_shields(w.content()).is_some());
    assert_eq!(me.more_natural_blows(w.content()).len(), 1);
}

/// Any other natural attack gives way to the weapon.
#[test]
fn a_weapon_stands_in_for_what_is_not_kept_beside_it() {
    let (w, foe) = facing("wolf", Some("dagger"));
    let more = w.state.actors[&foe].more_natural_blows(w.content());
    assert!(more.is_empty());
}
