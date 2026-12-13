//! The ascetic's Stunning strike and the Stunned status (the ki tricks design §6, #848): the trick
//! comes at level 12, is refused (no time, no stamina) before the spend, spends its stamina
//! (#3010) on a bare-handed blow, and a wounding hit leaves the foe Stunned: flat-footed by the status's
//! `flat_footed` field, no free blows, a sneak attack, and its next action is
//! slowed and ends it.

use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::combat::{Category, Defence, Target};
use crate::content::{ClassActive, StatusId};
use crate::equipment::{free_slot, slots_taken};
use crate::object::Stack;
use crate::replay::Replay;
use crate::test_support::{builtin, last, run};
use crate::world::classes::class_active_tests::{
    active_cost, at_normal_speed, beside, held_stamina, reach, set_stamina, stamina, suffers, world,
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

/// A stunning strike at the kobold east, its blow rigged to land (a 24): what was said of it.
fn stunning_strike(w: &mut World, kobold: ActorId) -> Vec<String> {
    set_stamina(w, 5);
    let label = format!(
        "fight/strike/{}/{}",
        w.state.actors.key(w.state.player),
        w.state.actors.key(kobold)
    );
    crate::test_support::rig(w, &label, |r| crate::combat::roll_natural(r) == 24);
    let before = w.messages().len();
    run(w, "use:stunning_strike:E");
    (w.messages().iter().skip(before))
        .map(|m| m.display())
        .collect()
}

#[test]
fn stunning_strike_comes_at_level_twelve_in_place_of_deflect_missiles() {
    let w = ascetic(11);
    assert_eq!(own(&w), None, "not before 12");
    let w = ascetic(12);
    // Had, with no foe beside to strike (#1327).
    let none = Unavailable::NoTarget(crate::beside::Target::Foe);
    assert_eq!(own(&w), Some(Some(none)));
    let talents = &w.state.player().rare().talents;
    assert!(talents.has("stunning_strike"));
    // Dodge missiles (`deflect_missiles`) left the table (a Finesse pick now); a bonus pick may still take it.
    assert!(w.content().classes().iter().all(|c| {
        c.id != "ascetic"
            || c.abilities
                .iter()
                .all(|(_, talent)| talent != "deflect_missiles")
    }));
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
    let kobold = beside(&mut w, "kobold", 500);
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
    let kobold = beside(&mut w, "kobold", 500);
    set_stamina(&mut w, 3);
    let content = w.content().clone();
    let dagger = content.object_id("dagger").expect("a dagger");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::new(dagger, 1), &content);
    let item = me.inventory.len() - 1;
    let slot = free_slot(&content, me.equipment(), dagger).expect("a free slot");
    me.edit(&content)
        .inventory
        .put_on(&slots_taken(&content, dagger, slot), item, &content);
    run(&mut w, "use:stunning_strike:E");
    assert_eq!(last(&w), "Your hands are not free.");
    assert_eq!((w.state.turn, held_stamina(&w)), (turn, Some(3)));
    assert!(!suffers(&w, kobold, "stunned"));
}

#[test]
fn a_strike_spends_its_stamina() {
    let mut w = ascetic(12);
    let kobold = beside(&mut w, "kobold", 500);
    stunning_strike(&mut w, kobold);
    let cost = active_cost(&w, "stunning_strike").amount;
    assert_eq!(held_stamina(&w), Some(5 - cost));
}

#[test]
fn a_wounding_strike_stuns() {
    let mut w = ascetic(12);
    let kobold = beside(&mut w, "kobold", 500);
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
fn stunned_is_flat_footed_by_the_field() {
    let mut w = world("thief");
    let content = w.content().clone();
    let def = content.status(content.status_id("stunned").expect("stunned"));
    assert!(def.flat_footed);
    assert!(def.per_action && def.cost == 150);
    let player = w.state.player;
    let kobold = beside(&mut w, "kobold", 500);
    w.state
        .actors
        .get_mut(&kobold)
        .expect("kobold")
        .rare_mut()
        .free_blows
        .riposte = true;
    let struck = Target::bare(Defence::from_bonuses([
        (Category::Dexterity, 3),
        (Category::Dodge, 4),
        (Category::Armour, 2),
    ]));
    let total = |t: Target| t.defence.total();
    assert!(!w.off_guard(kobold));
    // 10, and Dexterity 3, Dodge 4, Armour 2.
    assert_eq!(total(w.flat_footed(kobold, false, struck.clone())), 19);
    assert!(w.free_blows_of(&w.state.actors[&kobold]).riposte);
    assert!(!w.sneaks(player, kobold, false, false));
    // Stunned: Dexterity and Dodge count nothing, no free blows, and it is a sneak attack.
    w.afflict(kobold, stunned(&w), 1, Some(player), &mut Vec::new());
    assert!(w.off_guard(kobold));
    assert_eq!(
        total(w.flat_footed(kobold, false, struck)),
        12,
        "the armour only"
    );
    assert!(!w.free_blows_of(&w.state.actors[&kobold]).riposte);
    assert!(w.sneaks(player, kobold, false, false));
    assert_eq!(w.status_cost(kobold, stunned(&w)), 150);
}

#[test]
fn the_stunned_foes_next_action_ends_it() {
    let mut w = ascetic(12);
    let kobold = beside(&mut w, "kobold", 500);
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
    let content = builtin();
    let spec: CharacterSpec = "human,male,ascetic".parse().expect("a character");
    let mut w = World::start_run(content, "arena", None, Some(&spec), None, true).expect("world");
    let text = "xp:100000 levelup:auto use:stunning_strike:E move:E*3 use:stunning_strike:E wait";
    let mut replay = Replay::new(&w);
    for action in parse_actions(text).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
