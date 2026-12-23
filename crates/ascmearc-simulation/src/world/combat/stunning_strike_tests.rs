//! The ascetic's Stunning strike and the Stunned status (the ki tricks design §6): the trick
//! comes at level 12, is refused (no time, no stamina) before the spend, spends its stamina
//! on a bare-handed blow, and a wounding hit leaves the foe Stunned (what that is:
//! `surprise_tests.rs`), which its next action ends.

use crate::ability::{Ability, Unavailable};
use crate::content::{ClassActive, StatusId};
use crate::object::Stack;
use crate::test_support::{
    Noticed, Rolled, actor_at, beside, last, object, replays_and_saves, rig_blow, run, said, scene,
    wear,
};
use crate::world::classes::class_active_tests::{
    active_cost, at_normal_speed, held_stamina, reach, set_stamina, stamina, suffers, world,
};
use crate::world::*;

const STRIKE: Ability = Ability::Class(ClassActive::StunningStrike);

fn own(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == STRIKE)
        .map(|a| a.unavailable)
}

fn stunned(w: &World) -> StatusId {
    w.content().status_id("stunned").expect("stunned")
}

/// An ascetic with nothing in hand at `level`.
fn ascetic(level: u8) -> World {
    let mut w = world("ascetic");
    let content = w.content.clone();
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    reach(&mut w, level);
    at_normal_speed(&mut w);
    w
}

/// A stunning strike at the kobold east, its blow rigged to hit: what was said of it.
fn stunning_strike(w: &mut World, kobold: ActorId) -> Vec<String> {
    set_stamina(w, 5);
    let player = w.state.player;
    rig_blow(w, (player, kobold), Rolled::Hit);
    let before = w.messages().len();
    run(w, "use:stunning_strike:E");
    (w.messages().iter().skip(before))
        .map(|m| m.display())
        .collect()
}

#[test]
fn a_strike_at_nobody_is_refused_before_the_stamina_is_spent() {
    let mut w = ascetic(12);
    let turn = w.state.turn;
    set_stamina(&mut w, 3);
    run(&mut w, "use:stunning_strike:E");
    assert_eq!(last(&w), "There is nobody there to strike.");
    assert_eq!((w.state.turn, held_stamina(&w)), (turn, Some(3)));
}

#[test]
fn a_strike_is_refused_short_of_stamina() {
    let mut w = ascetic(12);
    let turn = w.state.turn;
    let cost = active_cost(&w, "stunning_strike");
    assert_eq!(cost.resource, stamina(&w), "paid in stamina");
    let kobold = beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    set_stamina(&mut w, cost.amount - 1);
    assert_eq!(own(&w), Some(Some(Unavailable::Short(stamina(&w)))));
    run(&mut w, "use:stunning_strike:E");
    assert_eq!(last(&w), "You are short of breath.");
    assert_eq!(
        (w.state.turn, held_stamina(&w)),
        (turn, Some(cost.amount - 1))
    );
    assert!(!suffers(&w, kobold, "stunned"));
}

#[test]
fn a_strike_with_a_weapon_in_hand_is_refused_before_the_stamina_is_spent() {
    let mut w = ascetic(12);
    let turn = w.state.turn;
    let kobold = beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    set_stamina(&mut w, 3);
    let dagger = Stack::one(object(&w, "dagger"));
    let player = w.state.player;
    wear(&mut w, player, dagger);
    run(&mut w, "use:stunning_strike:E");
    assert_eq!(last(&w), "Your hands are not free.");
    assert_eq!((w.state.turn, held_stamina(&w)), (turn, Some(3)));
    assert!(!suffers(&w, kobold, "stunned"));
}

#[test]
fn a_strike_spends_its_stamina() {
    let mut w = ascetic(12);
    let kobold = beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    stunning_strike(&mut w, kobold);
    let cost = active_cost(&w, "stunning_strike").amount;
    assert_eq!(held_stamina(&w), Some(5 - cost));
}

#[test]
fn a_wounding_strike_stuns() {
    let mut w = ascetic(12);
    let kobold = beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    // Its next action, which ends the stun, not yet come.
    w.state.actors.get_mut(&kobold).expect("kobold").energy = -100_000;
    let turn = w.state.turn;
    let said = stunning_strike(&mut w, kobold);
    assert!(w.state.turn > turn, "a blow's time");
    assert!(said.iter().any(|s| s == "You stun the kobold."), "{said:?}");
    let hp = w.state.actors[&kobold].hp;
    assert!(hp < 500, "it wounded");
    let effect = w.state.actors[&kobold].effects.get(stunned(&w)).copied();
    assert_eq!(effect.map(|e| e.severity), Some(1));
}

#[test]
fn the_stunned_foes_next_action_ends_it() {
    let mut w = ascetic(12);
    let kobold = beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    let status = stunned(&w);
    let def = w.content().status(status).clone();
    (w.edit_actor(kobold).expect("kobold").effects).add(status, &def, 1, None);
    for _ in 0..6 {
        if !suffers(&w, kobold, "stunned") {
            return;
        }
        run(&mut w, "wait");
    }
    panic!("still stunned after six waits");
}

#[test]
fn a_stunning_strike_replays_the_same() {
    let ring = scene("#####\n#@k.#\n#####").legend('k', "creature = \"kobold\"");
    let tough = "id = \"kobold\"\nbase_hp = 1000\n";
    let ring = (ring.character("human,ascetic").start("hp = 1000")).edit(
        "data/creatures/kobold.toml",
        "id = \"kobold\"\n",
        tough,
    );
    let trick = "use:stunning_strike:E";
    let learnt = "xp:100000 levelup:auto";
    // The seed under which the strike lands, once the trick is learnt.
    let mut w = ring.world();
    run(&mut w, learnt);
    let kobold = actor_at(&w, 2, 1);
    let player = w.state.player;
    rig_blow(&mut w, (player, kobold), Rolled::Hit);
    let w = ring.seed(w.state.seed).world();
    let (w, _) = replays_and_saves(w, &format!("{learnt} {trick} wait"));
    let said = said(&w);
    assert!(said.iter().any(|s| s == "You stun the kobold."), "{said:?}");
}
