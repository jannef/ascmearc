//! Smite (`world/classes/smite.rs`; "Smite"; the paladin design P1, and the faith design
//! §4): the blow's dice and aim, and its cost in stamina and mana.

use super::class_active_tests::{
    active_cost, at_normal_speed, hall, held_stamina, in_hall, reach, set_stamina,
};

use crate::stats::Stat;
use crate::test_support::{
    Noticed, Rolled, beside, last, replays_and_saves, rig_blow, run, texts, times_said_part,
};
use crate::world::*;

fn held(w: &World) -> Option<u16> {
    held_stamina(w)
}

fn set(w: &mut World, value: u16) {
    set_stamina(w, value);
}

/// The player's Smite.
fn smite_of(w: &World) -> crate::talent::Smite {
    let content = w.content().clone();
    (w.state.player().talent_mods(&content).faith.smite).expect("the paladin smites")
}

/// The player holds `mana`, with room for it.
fn hold_mana(w: &mut World, mana: i32) {
    let content = w.content.clone();
    let me = w.player_mut();
    me.edit(&content).mana_base = me.mana_base.max(mana);
    me.mana = mana;
}

/// The smite's extra dice at `target` with `mana` held, as a count of dice.
fn smite_dice(w: &mut World, target: ActorId, mana: i32) -> u32 {
    hold_mana(w, mana);
    let extra = w.smite_profile(target).expect("a smite").extra;
    extra.map_or(0, |d| d.count())
}

#[test]
fn the_smite_aims_with_presence() {
    let mut w = in_hall("paladin");
    let content = w.content().clone();
    let goblin = beside(&mut w, "goblin", Dir::E, 500, Noticed::ByPlayer);
    let plain = w.state.player().melee(&content);
    let smite = w.smite_profile(goblin).expect("a smite");
    let presence = (w.state.player().effective_stats()).modifier(Stat::Presence);
    assert_eq!(smite.to_hit, plain.to_hit + presence, "Presence to hit");
}

#[test]
fn the_smite_falls_harder_on_the_unholy() {
    let mut w = in_hall("paladin");
    let unholy = u32::from(smite_of(&w).unholy);
    let goblin = beside(&mut w, "goblin", Dir::E, 500, Noticed::ByPlayer);
    let on_goblin = smite_dice(&mut w, goblin, 40);
    w.state.actors.remove(&goblin);
    let skeleton = beside(&mut w, "skeleton", Dir::E, 500, Noticed::ByPlayer);
    assert_eq!(smite_dice(&mut w, skeleton, 40), on_goblin + unholy);
}

#[test]
fn a_smite_spends_part_of_the_mana_held() {
    let mut w = in_hall("paladin");
    at_normal_speed(&mut w);
    beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    let percent = i32::from(smite_of(&w).mana_percent);
    hold_mana(&mut w, 30);
    let cost = active_cost(&w, "smite").amount;
    set_stamina(&mut w, cost);
    run(&mut w, "use:smite:E");
    assert_eq!(w.state.player().mana, 30 - 30 * percent / 100);
}

#[test]
fn more_mana_spent_gives_more_smite_dice() {
    let mut w = in_hall("paladin");
    let goblin = beside(&mut w, "goblin", Dir::E, 500, Noticed::ByPlayer);
    let few = smite_dice(&mut w, goblin, 20);
    assert!(smite_dice(&mut w, goblin, 80) > few);
}

#[test]
fn a_smite_with_no_mana_still_lands() {
    let mut w = in_hall("paladin");
    at_normal_speed(&mut w);
    let content = w.content().clone();
    let goblin = beside(&mut w, "goblin", Dir::E, 500, Noticed::ByPlayer);
    hold_mana(&mut w, 0);
    let plain = w.state.player().melee(&content).extra;
    assert_eq!(
        w.smite_profile(goblin).expect("a smite").extra,
        plain,
        "no dice for mana"
    );
    let cost = active_cost(&w, "smite").amount;
    set_stamina(&mut w, cost);
    let turn = w.state.turn;
    run(&mut w, "use:smite:E");
    assert_eq!(w.state.turn, turn + 1, "the blow is struck");
}

#[test]
fn a_smite_with_too_little_mana_for_a_die_spends_none() {
    let mut w = in_hall("paladin");
    at_normal_speed(&mut w);
    beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    let smite = smite_of(&w);
    let (percent, per_mana) = (i32::from(smite.mana_percent), i32::from(smite.per_mana));
    // The most mana whose share buys no die, with a share above none.
    let held = (1..1000)
        .take_while(|held| held * percent / 100 < per_mana)
        .last()
        .filter(|held| held * percent / 100 > 0)
        .expect("a share too small for a die");
    hold_mana(&mut w, held);
    let cost = active_cost(&w, "smite").amount;
    set_stamina(&mut w, cost);
    run(&mut w, "use:smite:E");
    assert_eq!(w.state.player().mana, held);
}

#[test]
fn a_raging_smite_spends_no_mana() {
    let mut w = in_hall("paladin");
    at_normal_speed(&mut w);
    beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    hold_mana(&mut w, 40);
    run(&mut w, "resource:rage");
    let cost = active_cost(&w, "smite").amount;
    set_stamina(&mut w, cost);
    let turn = w.state.turn;
    run(&mut w, "use:smite:E");
    assert!(w.state.turn > turn, "the blow is struck");
    assert_eq!(w.state.player().mana, 40);
}

#[test]
fn a_smite_spends_stamina() {
    let mut w = in_hall("paladin");
    at_normal_speed(&mut w);
    beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    let cost = active_cost(&w, "smite").amount;
    set_stamina(&mut w, cost);
    run(&mut w, "use:smite:E");
    assert_eq!(held_stamina(&w), Some(0));
}

#[test]
fn a_smite_short_of_stamina_is_refused_free() {
    let mut w = in_hall("paladin");
    beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    let cost = active_cost(&w, "smite").amount;
    set_stamina(&mut w, cost - 1);
    let turn = w.state.turn;
    run(&mut w, "use:smite:E");
    assert_eq!(last(&w), "You are short of breath.");
    assert_eq!((w.state.turn, held(&w)), (turn, Some(cost - 1)));
}

#[test]
fn a_smite_replays_and_is_saved() {
    let w = hall().character("human,paladin").kit().world();
    let east = w.player_pos().step(Dir::E);
    let actions = format!(
        "profess:mynster piety:2000 summon:kobold@{},{} use:smite:E wait",
        east.x, east.y
    );
    let (w, _) = replays_and_saves(w, &actions);
    assert_eq!(times_said_part(&w, "You smite!"), 1, "{:?}", texts(&w));
}

/// The paladin's holy actives (`side = "good"`) the player holds as listed abilities.
fn holy_listed(w: &World) -> Vec<crate::content::ClassActive> {
    use crate::content::ClassActive as C;
    let holy = [C::Smite, C::LayOnHands];
    (w.perception().abilities().into_iter())
        .filter_map(|o| match o.ability {
            crate::ability::Ability::Class(a) if holy.contains(&a) => Some(a),
            _ => None,
        })
        .collect()
}

fn lean(w: &mut World, score: i32) {
    w.player_mut().rare_mut().alignment = Some(crate::alignment::Score::new(score));
}

/// The sign of alignment, not a faith, decides a holy power.
#[test]
fn a_faithless_paladin_at_plus_1_smites() {
    let mut w = in_hall("paladin");
    w.player_mut().rare_mut().faith = None;
    lean(&mut w, 1);
    let kobold = beside(&mut w, "kobold", Dir::E, 5000, Noticed::ByPlayer);
    assert_eq!(holy_listed(&w).len(), 2);
    let cost = active_cost(&w, "smite").amount;
    set(&mut w, cost);
    let player = w.state.player;
    rig_blow(&mut w, (player, kobold), Rolled::Hit);
    run(&mut w, "use:smite:E");
    assert!(w.state.actors[&kobold].hp < 5000, "it hits");
}

#[test]
fn a_paladin_at_minus_1_does_not_smite() {
    let mut w = in_hall("paladin");
    lean(&mut w, -1);
    at_normal_speed(&mut w);
    assert_eq!(holy_listed(&w), vec![], "not listed, faith or not");
    let kobold = beside(&mut w, "kobold", Dir::E, 5000, Noticed::ByPlayer);
    set(&mut w, 5);
    let turn = w.state.turn;
    run(&mut w, "use:smite:E");
    assert_eq!((w.state.turn, held(&w)), (turn, Some(5)), "refused, free");
    assert_eq!(w.state.actors[&kobold].hp, 5000);
}

#[test]
fn a_paladin_at_0_holds_no_holy_power() {
    let mut w = in_hall("paladin");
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
    beside(&mut w, "kobold", Dir::E, 5000, Noticed::ByPlayer);
    assert_eq!(holy_listed(&w).len(), 2, "both at +1");
}
