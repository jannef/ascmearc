//! What a unique weapon keeps of the blows its bearer takes (`tally.rs`): Wergild's Tally,
//! a debt while Raging paid by its next blow that lands, and the Wrecend's Grudge, more
//! damage against each creature for every hit it landed.

use crate::content::Power;
use crate::object::Stack;
use crate::test_support::{Noticed, Rolled, beside, lull, outfit, rig_blow, run, wear};
use crate::world::classes::class_active_tests::world as class_world;
use crate::world::combat::fight::Harm;
use crate::world::*;

/// A berserker in the showcase, alone on the level but for two goblins beside them (each with
/// hit points to spare), carrying nothing: the world and the goblins.
fn arena() -> (World, ActorId, ActorId) {
    let mut w = class_world("berserker");
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player);
    outfit(&mut w, player, []);
    let [a, b] = [Dir::E, Dir::W].map(|dir| {
        let goblin = beside(&mut w, "goblin", dir, 10_000, Noticed::Each);
        lull(&mut w, goblin);
        goblin
    });
    (w, a, b)
}

fn unique(w: &World, id: &str) -> Stack {
    w.content().unique(id).expect("the unique").stack.clone()
}

/// Puts unique `id` in the player's pack and in their hands.
fn wield(w: &mut World, id: &str) {
    let (player, stack) = (w.state.player, unique(w, id));
    wear(w, player, stack);
}

/// `foe` hurts the player by `damage` with a blow.
fn struck(w: &mut World, foe: ActorId, damage: i32) {
    let player = w.state.player;
    let died = w.hurt(player, damage, Harm::Actor(foe), &mut Vec::new());
    assert!(!died);
}

/// The player strikes `foe` in melee with what they wield, rigged to come to `rolled`.
fn strike(w: &mut World, foe: ActorId, rolled: Rolled) -> crate::combat::Blow {
    let player = w.state.player;
    rig_blow(w, (player, foe), rolled);
    w.attack(player, foe, &mut Vec::new()).expect("a blow")
}

/// The most Wergild is owed at the player's level.
fn most_owed(w: &World) -> u32 {
    match w.content().unique("wergild").expect("Wergild").power {
        Some(Power::Tally { cap_per_level }) => {
            u32::from(cap_per_level) * u32::from(w.player_level())
        }
        _ => panic!("Wergild keeps a tally"),
    }
}

/// What the Wrecend deals more for each grudge.
fn per_grudge(w: &World) -> i32 {
    match w.content().unique("wrecend").expect("the Wrecend").power {
        Some(Power::Grudge { per_hit }) => per_hit.into(),
        _ => panic!("the Wrecend bears grudges"),
    }
}

fn owed(w: &World) -> u32 {
    w.state.player().rare().tallies.owed
}

/// The player's description of their own `stack`, identified, in English.
fn described(w: &mut World, item: usize) -> Vec<String> {
    let content = w.content.clone();
    w.edit_player()
        .inventory
        .change(item, &content, |s| s.identify());
    let stack = w.state.player().inventory[item].clone();
    let content = w.content().clone();
    (w.perception().describe_item(&stack).into_iter())
        .map(|l| l.english(&content))
        .collect()
}

#[test]
fn the_weapons_blows_carry_what_it_keeps() {
    for id in ["wergild", "wrecend"] {
        let mut w = arena().0;
        wield(&mut w, id);
        let own = w.content().unique(id).expect(id).power.clone();
        assert!(own.is_some());
        assert_eq!(w.state.player().melee(w.content()).power, own, "{id}");
    }
}

#[test]
fn wergild_is_owed_only_while_raging_and_up_to_its_cap() {
    let (mut w, a, _) = arena();
    wield(&mut w, "wergild");
    struck(&mut w, a, 5);
    assert_eq!(owed(&w), 0, "calm, nothing is written down");
    run(&mut w, "use:rage");
    struck(&mut w, a, 2);
    assert_eq!(owed(&w), 2);
    // Up to so much a level.
    let most = most_owed(&w);
    assert!(most > 2 && most < 9, "{most}");
    struck(&mut w, a, 7);
    assert_eq!(owed(&w), most);
    // Higher, more.
    crate::world::classes::class_active_tests::reach(&mut w, 10);
    assert!(most_owed(&w) > most + 20);
    struck(&mut w, a, 20);
    assert_eq!(owed(&w), most + 20);
    // Harm that is not a creature's attack writes nothing.
    let player = w.state.player;
    let harm = Harm::Status {
        of: None,
        by: None,
        when: w.state.time,
    };
    w.hurt(player, 2, harm, &mut Vec::new());
    assert_eq!(owed(&w), most + 20);
}

#[test]
fn wergild_pays_the_whole_debt_once_with_its_next_blow_that_lands() {
    let (mut w, a, _) = arena();
    wield(&mut w, "wergild");
    crate::world::classes::class_active_tests::reach(&mut w, 10);
    run(&mut w, "use:rage");
    let mut calm = World::from_state(w.content.clone(), (*w.state).clone()).expect("restores");
    struck(&mut w, a, 20);
    assert_eq!(owed(&w), 20);
    // A miss keeps it.
    for w in [&mut w, &mut calm] {
        assert!(!strike(w, a, Rolled::Miss).strike.is_hit());
    }
    assert_eq!(owed(&w), 20);
    // A hit adds it, once, to the same roll, and it is paid.
    let paid = strike(&mut w, a, Rolled::Hit);
    let plain = strike(&mut calm, a, Rolled::Hit);
    assert!(paid.strike.is_hit());
    assert_eq!(paid.strike, plain.strike, "the same draws");
    assert_eq!(paid.damage, plain.damage + 20);
    assert_eq!(owed(&w), 0);
}

#[test]
fn the_rage_ending_forgives_the_debt() {
    let (mut w, a, _) = arena();
    wield(&mut w, "wergild");
    run(&mut w, "use:rage");
    struck(&mut w, a, 2);
    assert_eq!(owed(&w), 2);
    let rage = w.content().resource_id("rage").expect("rage");
    let player = w.state.player;
    w.end_resource(player, rage, &mut Vec::new());
    assert_eq!(owed(&w), 0);
}

#[test]
fn wergild_says_what_it_is_owed_in_words_while_raging() {
    let (mut w, a, _) = arena();
    wield(&mut w, "wergild");
    crate::world::classes::class_active_tests::reach(&mut w, 10);
    let owes = |w: &mut World| {
        described(w, 0)
            .into_iter()
            .filter(|l| l.starts_with("It is owed"))
            .collect::<Vec<_>>()
    };
    assert!(owes(&mut w).is_empty(), "calm: nothing");
    run(&mut w, "use:rage");
    assert!(owes(&mut w).is_empty(), "owed nothing yet");
    struck(&mut w, a, 10);
    assert_eq!(owes(&mut w), ["It is owed a little."]);
    struck(&mut w, a, 5);
    assert_eq!(owes(&mut w), ["It is owed much."]);
    struck(&mut w, a, 10);
    assert_eq!(owes(&mut w), ["It is owed a fortune."]);
}

#[test]
fn the_wrecend_bears_a_grudge_against_each_creature_that_struck() {
    let content = crate::test_support::builtin();
    let (mut w, a, b) = arena();
    // Carried in the pack, not wielded: it counts all the same.
    let wrecend = unique(&w, "wrecend");
    w.edit_player().inventory.push(wrecend, &content);
    for _ in 0..3 {
        struck(&mut w, a, 1);
    }
    struck(&mut w, b, 1);
    let grudges = &w.state.player().rare().tallies.grudges;
    assert_eq!(grudges.get(&a).map(|g| g.hits), Some(3));
    assert_eq!(grudges.get(&b).map(|g| g.hits), Some(1));
    // Drawn, it deals more a grudge to that one creature: three against a, one against b.
    w.edit_player().inventory.set_stacks(Vec::new(), &content);
    wield(&mut w, "wrecend");
    let player = w.state.player;
    let profile = w.state.player().melee(w.content());
    let bonus = |w: &World, at: ActorId| w.tallied(player, at, profile.clone()).bonus;
    assert_eq!(bonus(&w, a), profile.bonus + 3 * per_grudge(&w));
    assert_eq!(bonus(&w, b), profile.bonus + per_grudge(&w));
    // Its description counts them, the most first.
    let lines: Vec<String> = described(&mut w, 0)
        .into_iter()
        .filter(|l| l.contains("grudge"))
        .collect();
    assert_eq!(
        lines,
        [
            "It bears three grudges against the goblin.",
            "It bears a grudge against the goblin."
        ]
    );
    // A creature's death ends the grudges against it.
    w.dies(a, Some(player), None, w.state.time, &mut Vec::new());
    assert!(!w.state.player().rare().tallies.grudges.contains_key(&a));
    assert!(w.state.player().rare().tallies.grudges.contains_key(&b));
}

#[test]
fn nothing_is_kept_without_the_weapon() {
    let (mut w, a, _) = arena();
    run(&mut w, "use:rage");
    struck(&mut w, a, 3);
    assert!(w.state.player().rare().tallies.is_empty());
}

#[test]
fn what_a_weapon_keeps_is_saved() {
    let (mut w, a, _) = arena();
    wield(&mut w, "wrecend");
    struck(&mut w, a, 3);
    let saved = crate::save::encode(&w);
    let loaded = crate::save::decode(&saved, w.content.clone()).expect("loads");
    let kept = |w: &World| w.state.player().rare().tallies.clone();
    assert!(!kept(&w).is_empty());
    assert_eq!(kept(&loaded), kept(&w));
}
