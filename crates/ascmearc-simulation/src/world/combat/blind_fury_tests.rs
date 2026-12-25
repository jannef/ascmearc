//! Blind fury (the stages design §4.1; `world/combat/blind_fury.rs`): while Kinbane's
//! holder rages, no action of theirs spares a friend, a neutral, or an ally; calm, the guards
//! stand as ever.

use crate::combat::roll_natural;
use crate::test_support::{Rolled, act, rig, rig_blow, run};
use crate::world::classes::class_active_tests::{suffers, world};
use crate::world::classes::war_cry_tests::foe_at;
use crate::world::*;

/// A berserker who holds Kinbane, alone on the level, raging if `raging`.
fn kinbane(raging: bool) -> World {
    let mut w = world("berserker");
    w.player_takes("fury_hearted", None);
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player);
    if raging {
        run(&mut w, "use:rage");
        assert!(suffers(&w, player, "raging"), "raging");
    }
    w
}

/// The first way, in compass order, to an open cell beside the player with nobody in it.
fn open_way(w: &World) -> Dir {
    let here = w.player_pos();
    let level = w.state.current();
    (Dir::ALL.into_iter())
        .find(|&d| {
            let p = here.step(d);
            level.is_walkable(w.content(), p) && w.state.actor_at(level.id(), p).is_none()
        })
        .expect("an open cell beside the player")
}

/// A deer (wildlife: neither friend nor foe) on the open cell beside the player, seen.
fn deer_beside(w: &mut World) -> (ActorId, Dir) {
    let dir = open_way(w);
    let at = w.player_pos().step(dir);
    let deer = foe_at(w, "deer", at, 10);
    w.perceive(&mut Vec::new());
    assert_eq!(w.stance(w.state.player, deer), Stance::Neutral);
    (deer, dir)
}

/// A panther ally beside the player, and the way to it.
fn ally_beside(w: &mut World) -> (ActorId, Dir) {
    run(w, "ally:panther");
    let ally = (w.state.actors.values())
        .find(|a| a.rare().ally.is_some())
        .expect("an ally");
    let (here, at) = (w.player_pos(), ally.pos);
    let dir = Dir::from_delta(at.x - here.x, at.y - here.y).expect("beside the player");
    (ally.id, dir)
}

/// Whether the player struck `target` in `outcome`.
fn struck(outcome: &Outcome, target: ActorId, player: ActorId) -> bool {
    (outcome.events.iter()).any(|e| {
        matches!(e, Event::Attacked { attacker, target: t, .. } if *attacker == player && *t == target)
    })
}

#[test]
fn blind_fury_strikes_a_neutral_it_walks_into() {
    let mut w = kinbane(true);
    let (deer, dir) = deer_beside(&mut w);
    let (player, here) = (w.state.player, w.player_pos());
    let outcome = w.apply(&Action::Move(dir));
    assert!(struck(&outcome, deer, player), "struck, not swapped");
    assert_eq!(w.player_pos(), here, "no step");
}

#[test]
fn a_neutral_struck_in_blind_fury_turns_hostile() {
    let mut w = kinbane(true);
    let (deer, dir) = deer_beside(&mut w);
    w.apply(&Action::Move(dir));
    assert_eq!(w.stance(w.state.player, deer), Stance::Hostile);
}

#[test]
fn calm_it_swaps_places_with_an_ally() {
    let mut w = kinbane(false);
    let (ally, dir) = ally_beside(&mut w);
    let (player, there) = (w.state.player, w.state.actors[&ally].pos);
    let outcome = w.apply(&Action::Move(dir));
    assert!(!struck(&outcome, ally, player), "spared");
    assert_eq!(w.player_pos(), there, "swapped places");
}

#[test]
fn blind_fury_rushes_an_ally() {
    let mut w = kinbane(true);
    // A hand axe and a buckler, the hands emptied first, and the style that teaches Shield rush.
    let content = w.content().clone();
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    for id in ["hand_axe", "buckler"] {
        let object = content.object_id(id).expect(id);
        me.edit(&content)
            .inventory
            .push(crate::object::Stack::new(object, 1), &content);
        let item = me.inventory.len() - 1;
        let slot = crate::equipment::free_slot(&content, me.equipment(), object).expect("a hand");
        let slots = crate::equipment::slots_taken(&content, object, slot);
        me.edit(&content).inventory.put_on(&slots, item, &content);
    }
    run(&mut w, "weapon:sword_and_board:100");
    let (ally, dir) = ally_beside(&mut w);
    let player = w.state.player;
    let outcome = act(&mut w, &format!("use:shield_rush:{dir}"));
    assert!(outcome.took_turn, "not refused");
    assert!(struck(&outcome, ally, player));
}

#[test]
fn blind_fury_cleaves_an_ally() {
    let mut w = kinbane(true);
    w.player_mut().rare_mut().free_blows.cleave = true;
    // A kobold of one hit point beside the player, then an ally: the blow kills the kobold,
    // and the cleave falls on the one other beside the player.
    let dir = open_way(&w);
    let at = w.player_pos().step(dir);
    let kobold = foe_at(&mut w, "kobold", at, 10);
    w.state.actors.get_mut(&kobold).expect("the kobold").hp = 1;
    let (ally, _) = ally_beside(&mut w);
    w.perceive(&mut Vec::new());
    let player = w.state.player;
    rig_blow(&mut w, (player, kobold), Rolled::Hit);
    let outcome = w.apply(&Action::Move(dir));
    assert!(!w.state.actors.contains_key(&kobold), "the kobold fell");
    assert!(struck(&outcome, ally, player), "the cleave struck the ally");
}

#[test]
fn blind_fury_sweeps_an_ally() {
    // The foes beside the player, what every sweep strikes (Roundhouse, Holy wrath, a weapon's
    // sweep): the ally among them while blind with fury, never while calm.
    let mut w = kinbane(false);
    let (ally, _) = ally_beside(&mut w);
    assert!(w.hostiles_beside(w.state.player).is_empty(), "calm, spared");
    run(&mut w, "use:rage");
    let beside: Vec<ActorId> = w
        .hostiles_beside(w.state.player)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(beside, [ally]);
}

#[test]
fn blind_fury_war_cry_frightens_an_ally() {
    let mut w = kinbane(true);
    w.player_takes("war_cry", None);
    let (ally, _) = ally_beside(&mut w);
    w.perceive(&mut Vec::new());
    // Its nerve fails: a natural 2 on its check.
    let label = format!("fear/war_cry/{}", w.state.actors.key(ally));
    rig(&mut w, &label, |rng| roll_natural(rng) == 2);
    let outcome = w.apply(&Action::Use(crate::content::ClassActive::WarCry, None));
    assert!(outcome.took_turn, "roared");
    assert!(suffers(&w, ally, "frightened"));
}

#[test]
fn blind_fury_ends_with_the_rage() {
    let mut w = kinbane(true);
    let (deer, _) = deer_beside(&mut w);
    let player = w.state.player;
    assert!(w.may_strike(player, deer), "raging, blind");
    let raging = w.content().status_id("raging").expect("raging");
    w.edit_player().effects.remove(raging);
    assert!(!w.may_strike(player, deer), "the rage over, it sees again");
}

/// An open cell two paces from the player, `dir` and on, with the cell between open: where an ally
/// stands before it steps up beside them.
fn two_off(w: &World) -> (Pos, Pos) {
    let here = w.player_pos();
    let level = w.state.current();
    (Dir::ALL.into_iter())
        .map(|d| (here.step(d), here.step(d).step(d)))
        .find(|&(near, far)| {
            [near, far].iter().all(|&p| {
                level.is_walkable(w.content(), p) && w.state.actor_at(level.id(), p).is_none()
            })
        })
        .expect("two open cells in a line")
}

#[test]
fn blind_fury_gatekeeper_strikes_an_ally_stepping_up() {
    // The player's own free blow at one stepping up beside them (Gatekeeper, and Lurk's on the
    // same path, `World::step_up`).
    let mut w = kinbane(true);
    w.player_mut().rare_mut().free_blows.gatekeeper = true;
    let (ally, _) = ally_beside(&mut w);
    let (near, far) = two_off(&w);
    w.state.actors.get_mut(&ally).expect("the ally").pos = near;
    let mut events = Vec::new();
    w.step_up(ally, far, &mut events);
    let player = w.state.player;
    assert!(
        (events.iter()).any(|e| matches!(e, Event::Attacked { attacker, target, .. }
            if *attacker == player && *target == ally)),
        "struck as it came"
    );
}

#[test]
fn blind_fury_opportunist_strikes_an_ally_stepping_away() {
    let mut w = kinbane(true);
    w.player_mut().rare_mut().free_blows.opportunist = true;
    let (ally, _) = ally_beside(&mut w);
    let (_, far) = two_off(&w);
    let mut events = Vec::new();
    w.step_away(ally, far, &mut events);
    let player = w.state.player;
    assert!(
        (events.iter()).any(|e| matches!(e, Event::Attacked { attacker, target, .. }
            if *attacker == player && *target == ally)),
        "struck as it left"
    );
}

#[test]
fn blind_fury_point_blank_shoots_an_ally_stepping_up() {
    let mut w = kinbane(true);
    let content = w.content.clone();
    let player = w.state.player;
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    super::weapon_ability_tests::give(&mut w, player, "short_bow");
    super::weapon_ability_tests::give(&mut w, player, "arrow");
    crate::test_support::weapon_values(&mut w, player, &[("bows", 50)]);
    let (ally, _) = ally_beside(&mut w);
    let (near, far) = two_off(&w);
    w.state.actors.get_mut(&ally).expect("the ally").pos = near;
    let mut events = Vec::new();
    w.approached(ally, far, &mut events);
    assert!(
        (events.iter()).any(|e| matches!(e, Event::Attacked { attacker, target, .. }
            if *attacker == player && *target == ally)),
        "shot as it came: {events:?}"
    );
}
