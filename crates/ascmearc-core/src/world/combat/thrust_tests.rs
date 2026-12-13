//! Gār (#2124): a unique spear whose blow that lands also strikes whoever stands right behind
//! the one struck, friend or foe, rolled on its own, for half the damage (`thrust.rs`).

use crate::action::AttackKind;
use crate::combat::{Blow, Strike};
use crate::content::ContentFiles;
use crate::test_support::{Rolled, rig_blow};
use crate::world::*;
use std::sync::LazyLock;

/// A lit hall: `@` the player, `a` a foe, `b` a peaceful one, `w` a foe that may wield Gār.
fn level(map: &str) -> String {
    format!(
        r##"name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
{map}'''
[legend]
"@" = {{ terrain = "floor", spawn = "player" }}
"a" = {{ terrain = "floor", creature = "th_foe" }}
"b" = {{ terrain = "floor", creature = "th_friend" }}
"w" = {{ terrain = "floor", creature = "th_foe" }}
"##
    )
}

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

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/zz_th_test.toml", CREATURES);
    files.insert("levels/th_line.toml", &level("#######\n#@ab..#\n#######\n"));
    files.insert("levels/th_row.toml", &level("#######\n#wa@..#\n#######\n"));
    for level in ["th_line", "th_row"] {
        let scenario = format!("name = \"Hall\"\nstart_level = \"{level}\"\nhp = 1000\n");
        files.insert(&format!("scenarios/{level}.toml"), &scenario);
    }
    Arc::new(Content::load(&files).expect("test content is valid"))
});

/// The hall `level` (its scenario's name too) of seed `seed`, nobody but the player acting.
fn world(level: &str, seed: u64) -> World {
    let mut w = World::new(CONTENT.clone(), level, Some(seed)).expect("world");
    crate::test_support::noticed(&mut w);
    let player = w.player_id();
    for actor in w.state.actors.values_mut() {
        if actor.id != player {
            actor.energy = -1_000_000_000;
        }
    }
    w
}

/// Actor `id` wields Gār and carries nothing else.
fn wield_gar(w: &mut World, id: ActorId) {
    let content = w.content().clone();
    let gar = content.unique("gar").expect("Gār").stack.clone();
    let me = w.state.actors.get_mut(&id).expect("the actor");
    me.edit(&content).inventory.set_stacks(vec![gar], &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).inventory.put_on(
        &[content.slot_id("main_hand").expect("the main hand")],
        0,
        &content,
    );
}

fn at(w: &World, x: i32) -> ActorId {
    let level = &w.state.current().record.id;
    w.state.actor_at(level, Pos::new(x, 1)).expect("someone").id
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
    let mut w = world("th_line", 1);
    let player = w.player_id();
    wield_gar(&mut w, player);
    let foe = at(&w, 2);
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
    let lines = crate::test_support::said(&w);
    let line = |name: &str| lines.iter().position(|l| l.contains(name));
    let (at_foe, at_friend) = (line("the foe"), line("the friend"));
    assert!(at_foe.is_some() && at_friend > at_foe, "{lines:#?}");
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
        let mut w = world("th_row", 1);
        let player = w.player_id();
        let (wielder, foe) = (at(&w, 1), at(&w, 2));
        wield_gar(&mut w, wielder);
        rig_blow(&mut w, (wielder, foe), rolled);
        let mut events = Vec::new();
        let blow = w.attack(wielder, foe, AttackKind::Melee, &mut events);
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
    };
    assert_eq!(World::thrust_share(hit(9), Some(50)).damage, 4);
    assert_eq!(World::thrust_share(hit(1), Some(50)).damage, 1);
    assert_eq!(World::thrust_share(hit(0), Some(50)).damage, 0);
    assert_eq!(World::thrust_share(hit(9), None).damage, 9);
}

#[test]
fn only_its_melee_blows_carry_the_thrust() {
    let mut w = world("th_line", 1);
    let player = w.player_id();
    wield_gar(&mut w, player);
    let me = w.state.player();
    assert_eq!(me.melee(w.content()).thrust, Some(50));
    // A kick builds no local mods: no thrust.
    assert_eq!(me.kick(w.content()).thrust, None);
}
