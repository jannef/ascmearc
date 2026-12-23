//! Scrift: its Shrive power (`shrive.rs`) takes prayer strain off the player who lands
//! its blows: so much a hit, more a critical, all of it for a kill of the undead or a fiend, never
//! below 0; nothing for a miss, another weapon, a creature's blow, or one who never prayed.

use crate::content::{Power, UniqueDef};
use crate::object::Stack;
use crate::test_support::{CONTENT, Rolled, outfit, rig_blow, scene};
use crate::world::faith::pray::Strain;
use crate::world::*;

/// A creature of traits `tags` with hit points to spare and nothing to fight back with.
fn creature(id: &str, tags: &str) -> String {
    format!(
        r##"
[[creature]]
id = "{id}"
level = 1
xp = 1
name = "{id}"
glyph = "z"
fg = "#808080"
faction = "vermin"
vision = "normal"
sight = 6
ears = -4
weight = 50000
base_hp = 500
stats = {{ strength = 10 }}
traits = [{tags}]
[creature.attack]
damage = "1d2"
name = "claw"
verb = "claws"
"##
    )
}

/// The player wields Scrift (or `stack`), with `strain` of prayer strain (none: never prayed),
/// in a lit room, a ghoul (undead) and a brute (not) beside them.
fn world(stack: Option<Stack>, strain: Option<u16>) -> World {
    let chapel = (scene("#######\n#g@b..#\n#######").start("hp = 30"))
        .legend('g', "creature = \"zz_ghoul\"")
        .legend('b', "creature = \"zz_brute\"")
        .file(
            "data/creatures/zz_ghoul.toml",
            &creature("zz_ghoul", "\"undead\""),
        )
        .file("data/creatures/zz_brute.toml", &creature("zz_brute", ""));
    let mut w = chapel.seed(1).world();
    let stack = stack.unwrap_or_else(|| scrift().stack.clone());
    let player = w.state.player;
    outfit(&mut w, player, [stack]);
    let at = w.state.time;
    w.state.progress.prayer = strain.map(|value| Strain {
        value,
        at,
        pace: None,
    });
    w
}

fn foe(w: &World, id: &str) -> ActorId {
    let kind = w.content().creature_id(id).expect(id);
    (w.state.actors.values())
        .find(|a| a.creature == kind)
        .map(|a| a.id)
        .expect("the foe")
}

/// The player's blow at `target`, rigged to come to `rolled`.
fn strike(w: &mut World, target: &str, rolled: Rolled) {
    let (player, target) = (w.state.player, foe(w, target));
    rig_blow(w, (player, target), rolled);
    let blow = w.attack(player, target, &mut Vec::new());
    assert_eq!(
        blow.expect("a blow").strike.is_hit(),
        rolled != Rolled::Miss
    );
}

/// `target` is a blow from death.
fn fell(w: &mut World, target: &str) {
    let target = foe(w, target);
    w.state.actors.get_mut(&target).expect("the foe").hp = 1;
}

fn scrift() -> &'static UniqueDef {
    CONTENT.unique("scrift").expect("Scrift")
}

/// What a hit and a critical of Scrift's take off.
fn shrives() -> (u16, u16) {
    match scrift().power {
        Some(Power::Shrive(s)) => (s.per_hit, s.per_crit),
        _ => panic!("Scrift's power is Shrive"),
    }
}

fn strain(w: &World) -> Option<u16> {
    let rules = w.content().prayer();
    (w.state.progress.prayer).map(|s| s.now(rules, w.state.time))
}

#[test]
fn its_power_rides_its_blows_and_no_other_weapons() {
    let w = world(None, None);
    let player = w.state.player;
    let power = w.state.actors[&player].melee(&CONTENT).power;
    assert!(power.is_some() && power == scrift().power);
    let mace = Stack::one(CONTENT.object_id("mace").expect("a mace"));
    let w = world(Some(mace), None);
    assert_eq!(w.state.actors[&player].melee(&CONTENT).power, None);
}

#[test]
fn a_hit_takes_its_strain_off_and_a_critical_its_own_never_below_0() {
    let (hit, critical) = shrives();
    let mut w = world(None, Some(hit + critical + 1));
    strike(&mut w, "zz_brute", Rolled::Hit);
    assert_eq!(strain(&w), Some(critical + 1));
    strike(&mut w, "zz_brute", Rolled::Critical);
    assert_eq!(strain(&w), Some(1));
    strike(&mut w, "zz_brute", Rolled::Critical);
    assert_eq!(strain(&w), Some(0));
}

#[test]
fn a_kill_of_the_undead_takes_it_all_and_another_kill_a_hit() {
    let after_a_hit = 300 - shrives().0;
    for (target, kill, left) in [
        ("zz_brute", true, after_a_hit),
        ("zz_ghoul", false, after_a_hit),
        ("zz_ghoul", true, 0),
    ] {
        let mut w = world(None, Some(300));
        if kill {
            fell(&mut w, target);
        }
        strike(&mut w, target, Rolled::Hit);
        assert_eq!(strain(&w), Some(left), "{target}, killed: {kill}");
    }
}

#[test]
fn a_miss_another_weapon_or_one_who_never_prayed_takes_nothing() {
    // One who never prayed has no strain, and gets none.
    let mut w = world(None, None);
    strike(&mut w, "zz_brute", Rolled::Critical);
    assert_eq!(w.state.progress.prayer, None);
    // A plain mace takes nothing off.
    let mace = Stack::one(CONTENT.object_id("mace").expect("a mace"));
    let mut w = world(Some(mace), Some(300));
    strike(&mut w, "zz_brute", Rolled::Critical);
    assert_eq!(strain(&w), Some(300));
    // A miss takes nothing off.
    let mut w = world(None, Some(300));
    strike(&mut w, "zz_brute", Rolled::Miss);
    assert_eq!(strain(&w), Some(300));
}
