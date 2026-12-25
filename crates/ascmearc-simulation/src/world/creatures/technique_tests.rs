//! Creatures' weapon actives (`technique.rs`): with the weapon and the skill, for their own
//! stamina, when the moment suits the ability's tags.

use crate::ability::{Ability, Fit, Unavailable};
use crate::geom::Dir;
use crate::object::Stack;
use crate::test_support::{
    Noticed, Rolled, beside, lull, noticed, object, outfit, replays_and_saves, rig, rig_blow, run,
    said, scene, spawn_at, times_said_part, weapon_values,
};
use crate::world::combat::weapon_active::Aimed;
use crate::world::turn::plan::Plan;
use crate::world::*;

const HALL: &str = "\
############
#..........#
#..........#
#...@......#
#..........#
#..........#
############
";

/// A goblin of 400 hit points east of the player, with `values` and carrying `gear`.
fn armed(values: &[(&str, u16)], gear: &[&str]) -> (World, ActorId) {
    let mut w = scene(HALL)
        .level("ambient = [200, 200, 200, 0]")
        .start("hp = 400")
        .world();
    let id = beside(&mut w, "goblin", Dir::E, 400, Noticed::Each);
    arm(&mut w, id, values, gear);
    (w, id)
}

fn arm(w: &mut World, id: ActorId, values: &[(&str, u16)], gear: &[&str]) {
    weapon_values(w, id, values);
    let gear: Vec<Stack> = (gear.iter()).map(|g| Stack::one(object(w, g))).collect();
    outfit(w, id, gear);
}

fn stamina(w: &World, id: ActorId) -> u16 {
    let stamina = w.content.everyone_resource().expect("stamina");
    w.state.actors[&id]
        .held(&w.content, stamina)
        .expect("everyone's")
}

/// The weapon actives, by id, creature `id` chose in a hundred turns of fighting the player from
/// where it stands, each once.
fn chosen(w: &mut World, id: ActorId) -> Vec<String> {
    let (player, at) = (w.state.player, w.player_pos());
    let mut found: Vec<String> = (0..100)
        .filter_map(|_| match w.fight(id, player, at) {
            Plan::Technique { id, .. } => Some(w.content.weapon_ability(id).id.clone()),
            _ => None,
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

#[test]
fn a_creature_uses_the_weapon_active_its_skill_teaches() {
    let (mut w, goblin) = armed(&[("great_weapon", 70)], &["great_sword"]);
    let full = stamina(&w, goblin);
    let label = format!("technique/{}", w.state.actors[&goblin].key);
    let chance = w.content.tuning().weapon_active.creature_percent;
    rig(&mut w, &label, |rng| rng.chance(chance));
    run(&mut w, "wait");
    assert_eq!(times_said_part(&w, "The goblin uses mighty swing."), 1);
    assert_eq!(stamina(&w, goblin), full - 5);
}

#[test]
fn a_creature_whose_skill_teaches_none_strikes_plainly() {
    let (mut w, goblin) = armed(&[("great_weapon", 60)], &["great_sword"]);
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    // Nor with the skill and another weapon in hand.
    arm(&mut w, goblin, &[("great_weapon", 70)], &["dagger"]);
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

#[test]
fn a_creature_s_stamina_is_spent_refused_and_comes_back() {
    let (mut w, goblin) = armed(&[("great_weapon", 70)], &["great_sword"]);
    let content = w.content.clone();
    let id = content.weapon_ability_id("mighty_swing").expect("it");
    let style = content.weapon_skills().id("great_weapon").expect("it");
    let full = stamina(&w, goblin);
    let swing = Plan::Technique {
        id,
        aim: Aimed::Dir(Dir::W),
    };
    let base = w.blow_price(goblin);
    let price = w.carry_out(goblin, swing, &mut Vec::new());
    assert_eq!(price, w.active_price(goblin, id, base));
    let mut left = full - 5;
    while left >= 5 {
        w.carry_out(goblin, swing, &mut Vec::new());
        left -= 5;
    }
    let fit = Ability::Weapon(style, id).fit(&w.state.actors[&goblin], &content);
    let short = Unavailable::Short(content.everyone_resource().expect("stamina"));
    assert_eq!(fit, Fit::Blocked(short));
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    // Full again, nothing of it is written down.
    lull(&mut w, goblin);
    run(&mut w, "wait*200");
    assert_eq!(stamina(&w, goblin), full);
    assert!(w.state.actors[&goblin].rare().resources.is_empty());
}

#[test]
fn a_shield_rush_drives_the_player_back() {
    let (mut w, goblin) = armed(&[("sword_and_board", 70)], &["short_sword", "small_shield"]);
    let player = w.state.player;
    let from = w.player_pos();
    rig_blow(&mut w, (goblin, player), Rolled::Hit);
    let id = w.content.weapon_ability_id("shield_rush").expect("it");
    let rush = Plan::Technique {
        id,
        aim: Aimed::Dir(Dir::W),
    };
    w.carry_out(goblin, rush, &mut Vec::new());
    assert_eq!(w.player_pos(), from.step(Dir::W));
    assert!(said(&w).iter().any(|l| l == "You are driven back."));
    let staggered = crate::test_support::status(&w, "staggered");
    assert!(w.state.player().effects.has(staggered));
}

/// Fire cloak answers the blow, and the one who struck it dies in the middle of its own active.
#[test]
fn a_creature_may_die_of_its_own_technique() {
    for (values, gear, active) in [
        (("great_weapon", 70), &["great_sword"][..], "mighty_swing"),
        (("staff_fighter", 70), &["quarterstaff"], "staff_sweep"),
        (
            ("sword_and_board", 70),
            &["short_sword", "small_shield"],
            "shield_rush",
        ),
    ] {
        let (mut w, goblin) = armed(&[values], gear);
        let player = w.state.player;
        // Its back to the wall: a rush would slam it there.
        w.move_actor(player, Pos::new(1, 3));
        w.move_actor(goblin, Pos::new(2, 3));
        let cloak = crate::test_support::status(&w, "fire_cloaked");
        w.afflict(player, cloak, 50, None, &mut Vec::new());
        w.state_mut().actors.get_mut(&goblin).expect("it").hp = 1;
        rig_blow(&mut w, (goblin, player), Rolled::Hit);
        let id = w.content.weapon_ability_id(active).expect("it");
        let aim = Aimed::Dir(Dir::W);
        let price = w.carry_out(goblin, Plan::Technique { id, aim }, &mut Vec::new());
        assert!(!w.state.actors.contains_key(&goblin), "{active}: burnt");
        assert!(price > 0, "{active}");
    }
}

#[test]
fn a_sweep_waits_for_two_foes() {
    let (mut w, goblin) = armed(&[("staff_fighter", 70)], &["quarterstaff"]);
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    let at = w.state.actors[&goblin].pos;
    let wolf = w.content.creature_id("wolf").expect("wolf");
    let source = crate::world::allies::ally::AllySource::Summoned { spell: None };
    let wolf = w.make_ally(wolf, at.step(Dir::E), source, None);
    noticed(&mut w);
    // It counts only those it has noticed.
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    let key = w.state.actors[&wolf].key;
    let goblin_now = w.state_mut().actors.get_mut(&goblin).expect("it");
    goblin_now.noticed.insert(key, 0);
    assert_eq!(chosen(&mut w, goblin), ["staff_sweep"]);
}

#[test]
fn a_shield_wall_is_for_the_hurt() {
    let (mut w, goblin) = armed(&[("sword_and_board", 90)], &["short_sword", "small_shield"]);
    assert_eq!(chosen(&mut w, goblin), ["shield_rush"]);
    w.state_mut().actors.get_mut(&goblin).expect("it").hp = 100;
    assert_eq!(chosen(&mut w, goblin), ["shield_rush", "shield_wall"]);
}

#[test]
fn a_lunge_reaches_from_two_cells_off() {
    let (mut w, goblin) = armed(&[("spears", 90)], &["spear"]);
    let at = w.player_pos();
    w.move_actor(goblin, Pos::new(at.x + 2, at.y));
    assert_eq!(chosen(&mut w, goblin), ["lunge"]);
    // Off the straight line it closes in.
    w.move_actor(goblin, Pos::new(at.x + 2, at.y + 1));
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

#[test]
fn an_archer_s_shots_spare_its_friends() {
    let (mut w, goblin) = armed(&[("great_weapon", 10)], &[]);
    let at = w.player_pos();
    let archer = spawn_at(
        &mut w,
        "skeleton_archer",
        Pos::new(at.x + 5, at.y),
        50,
        Noticed::Each,
    );
    arm(
        &mut w,
        archer,
        &[("marksman", 80), ("bows", 90)],
        &["short_bow", "arrow"],
    );
    w.move_actor(goblin, Pos::new(1, 1));
    let shots = ["gap_shot", "piercing_shot", "volley"];
    assert_eq!(chosen(&mut w, archer), shots);
    // A friend behind the player, on the line of a shot that flies on.
    w.move_actor(goblin, at.step(Dir::W));
    assert!(w.stance(archer, goblin) != crate::content::Stance::Hostile);
    assert_eq!(chosen(&mut w, archer), [""; 0]);
}

#[test]
fn one_for_the_player_alone_is_never_considered() {
    let (mut w, goblin) = armed(&[("wind_style", 40)], &[]);
    let id = w.content.weapon_ability_id("wind_step").expect("it");
    assert!(w.content.weapon_ability(id).purpose.player_only.is_some());
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

/// A run with creatures that use them replays, and goes on the same from a save.
#[test]
fn techniques_replay_and_survive_saves() {
    let hall = HALL.replacen("@.", "@w", 1);
    let w = scene(&hall)
        .level("ambient = [200, 200, 200, 0]")
        .legend('w', "creature = \"orc+warlord\"")
        .start("hp = 400")
        .world();
    replays_and_saves(w, "wait*30");
}
