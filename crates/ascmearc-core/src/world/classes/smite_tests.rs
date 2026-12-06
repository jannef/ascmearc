//! Smite (`world/classes/smite.rs`; "Smite"; the paladin design P1, #910, and the faith design
//! §4, #3116): the blow's dice and aim, and its cost in stamina.

use super::class_active_tests::{
    active_cost, at_normal_speed, beside, held_stamina, reach, set_stamina, world,
};

use crate::replay::Replay;
use crate::stats::Stat;
use crate::test_support::{builtin, last, run};
use crate::world::*;

fn held(w: &World) -> Option<u16> {
    held_stamina(w)
}

fn set(w: &mut World, value: u16) {
    set_stamina(w, value);
}

#[test]
fn the_smite_aims_with_presence_and_falls_harder_on_the_unholy() {
    let mut w = world("paladin");
    let content = w.content().clone();
    let goblin = beside(&mut w, "goblin", 500);
    let plain = w.state.player().melee(&content);
    let smite = w.smite_profile(goblin).expect("a smite");
    let presence = (w.state.player().effective_stats(&content)).modifier(Stat::Presence);
    assert_eq!(smite.to_hit, plain.to_hit + presence, "Presence to hit");
    assert_eq!(smite.extra.map(|d| d.to_string()), Some("1d6".into()));
    w.state.actors.remove(&goblin);
    let skeleton = beside(&mut w, "skeleton", 500);
    let smite = w.smite_profile(skeleton).expect("a smite");
    assert_eq!(
        smite.extra.map(|d| d.to_string()),
        Some("2d6".into()),
        "a die more on the undead"
    );
    reach(&mut w, 20);
    let smite = w.smite_profile(skeleton).expect("a smite");
    assert_eq!(smite.extra.map(|d| d.to_string()), Some("3d6".into()));
}

#[test]
fn a_smite_spends_stamina() {
    let mut w = world("paladin");
    at_normal_speed(&mut w);
    beside(&mut w, "kobold", 500);
    let cost = active_cost(&w, "smite").amount;
    set_stamina(&mut w, cost);
    run(&mut w, "use:smite:E");
    assert_eq!(held_stamina(&w), Some(0));
}

#[test]
fn a_smite_short_of_stamina_is_refused_free() {
    let mut w = world("paladin");
    beside(&mut w, "kobold", 500);
    let cost = active_cost(&w, "smite").amount;
    set_stamina(&mut w, cost - 1);
    let turn = w.state.turn;
    run(&mut w, "use:smite:E");
    assert_eq!(last(&w), "You are short of breath.");
    assert_eq!((w.state.turn, held(&w)), (turn, Some(cost - 1)));
}

#[test]
fn a_replay_of_a_smite_verifies() {
    // A paladin of the showcase from the start, as a replay records it: a smite at nobody
    // (refused, free), waits, and Lay on hands for the mana held.
    let content = builtin();
    let spec: crate::character::CharacterSpec = "human,male,paladin".parse().expect("spec");
    let mut w = World::start_run(
        content.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    let mut replay = Replay::new(&w);
    let actions = "profess:mynster use:smite:E wait*12 use:lay_on_hands wait";
    for action in crate::action::parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
}

/// The paladin's holy actives (`side = "good"`) the player holds as listed abilities.
fn holy_listed(w: &World) -> Vec<crate::content::ClassActive> {
    use crate::content::ClassActive as C;
    let holy = [
        C::Smite,
        C::BrandingSmite,
        C::WrathfulSmite,
        C::BanishingSmite,
        C::LayOnHands,
    ];
    (w.perception().abilities().into_iter())
        .filter_map(|o| match o.ability {
            crate::ability::Ability::Class(a) if holy.contains(&a) => Some(a),
            _ => None,
        })
        .collect()
}

fn lean(w: &mut World, score: i32) {
    w.player_mut().alignment = Some(crate::alignment::Score::new(score));
}

#[test]
fn a_faithless_paladin_at_plus_1_smites() {
    // The sign of alignment, not a faith, decides a holy power (#2924).
    let mut w = world("paladin");
    w.player_mut().faith = None;
    lean(&mut w, 1);
    at_normal_speed(&mut w);
    // The shield put away: its slowness (#2834 §8) would make a smite dearer than a turn.
    let content = w.content().clone();
    let me = w.player_mut();
    let shield = me.shield_item(&content).expect("the paladin's shield");
    me.equipment.take_off(shield);
    let kobold = beside(&mut w, "kobold", 5000);
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    let smite = (w.perception().abilities().into_iter())
        .find(|o| o.ability == crate::ability::Ability::Class(crate::content::ClassActive::Smite))
        .map(|o| o.unavailable);
    assert_eq!(smite, Some(None), "listed and usable");
    let profile = w.smite_profile(kobold).expect("a smite");
    assert_eq!(profile.extra.map(|d| d.to_string()), Some("1d6".into()));
    for _ in 0..10 {
        set(&mut w, 5);
        let turn = w.state.turn;
        run(&mut w, "use:smite:E");
        assert_eq!(w.state.turn, turn + 1, "a melee attack's time");
        // Three spent; a hit gives one back and a blow taken one.
        assert!(held(&w) <= Some(4), "stamina spent: {:?}", held(&w));
    }
    assert!(w.state.actors[&kobold].hp < 5000, "it hits");
}

#[test]
fn a_paladin_at_minus_1_does_not_smite() {
    let mut w = world("paladin");
    lean(&mut w, -1);
    at_normal_speed(&mut w);
    assert_eq!(holy_listed(&w), vec![], "not listed, faith or not");
    let kobold = beside(&mut w, "kobold", 5000);
    set(&mut w, 5);
    let turn = w.state.turn;
    run(&mut w, "use:smite:E");
    assert_eq!((w.state.turn, held(&w)), (turn, Some(5)), "refused, free");
    assert_eq!(w.state.actors[&kobold].hp, 5000);
}

#[test]
fn a_paladin_at_0_holds_no_holy_power() {
    let mut w = world("paladin");
    reach(&mut w, 50);
    lean(&mut w, 0);
    assert_eq!(holy_listed(&w), vec![], "exactly 0 holds neither side");
    let (turn, hp) = (w.state.turn, w.state.player().hp);
    run(&mut w, "use:lay_on_hands");
    assert_eq!(
        (w.state.turn, w.state.player().hp),
        (turn, hp),
        "refused, free"
    );
    lean(&mut w, 1);
    assert_eq!(holy_listed(&w).len(), 5, "all five at +1");
}
