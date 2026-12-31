//! Gār: a unique spear whose blow that lands also strikes whoever stands right behind
//! the one struck, friend or foe, rolled on its own, for half the damage (`thrust.rs`).

use crate::action::AttackKind;
use crate::combat::{Blow, Strike};
use crate::content::Power;
use crate::test_support::{
    Rolled, actor_at, noticed, rig_blow, rig_trial, said_in_order, scene, wear,
};
use crate::world::*;

const CREATURES: &str = r##"
[[creature]]
id = "th_foe"
name = "foe"
glyph = "f"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000

[[creature]]
id = "th_friend"
name = "friend"
glyph = "f"
fg = "#806040"
weight = 60000
faction = "peaceful"
speed = 100
base_hp = 1000
"##;

/// A hall of `map` where nobody but the player acts, of seed 1, everyone noticed: `a` and `w`
/// foes, `b` a peaceful one, `F` one with death throes, the one at `x` wielding Gār.
fn armed(map: &str, x: i32) -> World {
    let foe = "creature = \"th_foe\"";
    let hall = (scene(map).legend('a', foe).legend('w', foe))
        .legend('b', "creature = \"th_friend\"")
        .legend('F', "creature = \"fire_elemental\"")
        .file("data/creatures/zz_th_test.toml", CREATURES);
    let mut w = hall.seed(1).still().world();
    noticed(&mut w);
    let gar = w.content().unique("gar").expect("Gār").stack.clone();
    let wielder = actor_at(&w, x, 1);
    wear(&mut w, wielder, gar);
    w
}

fn at(w: &World, x: i32) -> ActorId {
    actor_at(w, x, 1)
}

/// Each blow `by` struck in `events`: at whom, and whether it hit.
fn blows(events: &[Event], by: ActorId) -> Vec<(ActorId, bool)> {
    (events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                attacker,
                target,
                kind: AttackKind::Melee,
                strike,
                ..
            } if *attacker == by => Some((*target, strike.is_some_and(|s| s.is_hit()))),
            _ => None,
        })
        .collect()
}

/// The player with the gar in the line of foe and friend, their thrust at the foe rigged to
/// come to `rolled`: the world and the blows struck.
fn thrust(rolled: Rolled) -> (World, Vec<(ActorId, bool)>) {
    let mut w = armed("#######\n#@ab..#\n#######", 1);
    let (player, foe) = (w.player_id(), at(&w, 2));
    rig_blow(&mut w, (player, foe), rolled);
    let outcome = w.apply(&Action::Move(Dir::E));
    let struck = blows(&outcome.events, player);
    assert_eq!(struck.first().map(|s| s.0), Some(at(&w, 2)));
    (w, struck)
}

#[test]
fn a_hit_strikes_the_one_behind_too() {
    let (w, struck) = thrust(Rolled::Hit);
    let friend = at(&w, 3);
    // The friend behind is struck too: a spear does not know.
    assert_eq!(
        struck.iter().filter(|(t, _)| *t == friend).count(),
        1,
        "{struck:?}"
    );
    // Said after the first blow's line.
    said_in_order(&w, "the foe", "the friend");
}

#[test]
fn a_kill_behind_is_said_before_the_death_throes() {
    let mut w = armed("#######\n#@aF..#\n#######", 1);
    let behind = at(&w, 3);
    w.state.actors.get_mut(&behind).expect("there").hp = 1;
    let thrust = Action::Move(Dir::E);
    rig_trial(
        &mut w,
        |w| w.apply(&thrust),
        |w, _| !w.state.actors.contains_key(&behind),
    );
    w.apply(&thrust);
    said_in_order(&w, "The fire elemental dies.", "comes apart in flame");
}

#[test]
fn a_miss_strikes_no_one_behind() {
    let (w, struck) = thrust(Rolled::Miss);
    let friend = at(&w, 3);
    assert!(struck.iter().all(|(t, _)| *t != friend), "{struck:?}");
}

#[test]
fn a_creature_wielding_it_thrusts_through_to_the_player() {
    for (rolled, hit) in [(Rolled::Hit, true), (Rolled::Miss, false)] {
        let mut w = armed("#######\n#wa@..#\n#######", 1);
        let player = w.player_id();
        let (wielder, foe) = (at(&w, 1), at(&w, 2));
        rig_blow(&mut w, (wielder, foe), rolled);
        let mut events = Vec::new();
        let blow = w.attack(wielder, foe, &mut events);
        let at_player = blows(&events, wielder).iter().any(|&(t, _)| t == player);
        assert_eq!(blow.is_some_and(|b| b.strike.is_hit()), hit);
        assert_eq!(at_player, hit, "through on a hit only");
    }
}

#[test]
fn the_thrust_deals_half_the_damage_at_least_one() {
    let hit = |damage| Blow {
        strike: Strike::Hit { critical: false },
        damage,
        kind: None,
        ..Blow::missed(None)
    };
    assert_eq!(World::thrust_share(hit(9), Some(50)).damage, 4);
    assert_eq!(World::thrust_share(hit(1), Some(50)).damage, 1);
    assert_eq!(World::thrust_share(hit(0), Some(50)).damage, 0);
    assert_eq!(World::thrust_share(hit(9), None).damage, 9);
}

#[test]
fn the_thrust_heals_who_absorbs_it_by_half_too() {
    let absorbed = Blow {
        strike: Strike::Absorbed,
        heals: 9,
        ..Blow::missed(None)
    };
    assert_eq!(World::thrust_share(absorbed, Some(50)).heals, 4);
}

#[test]
fn only_its_melee_blows_carry_the_thrust() {
    let w = armed("#######\n#@ab..#\n#######", 1);
    let me = w.state.player();
    assert_eq!(me.melee(w.content()).power, Some(Power::Thrust(50)));
    // A kick builds no local mods: no thrust.
    assert_eq!(me.kick(w.content()).power, None);
}
