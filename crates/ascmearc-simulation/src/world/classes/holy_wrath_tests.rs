//! Holy wrath as a toggle (`world/classes/holy_wrath.rs`; #2796 §4):
//! on and off from the abilities menu, its stamina and mana taken every turn it lasts, and every
//! swing while it is on striking all the hostiles beside the player.

use super::class_active_tests::{at_normal_speed, in_hall, set_stamina, suffers};
use crate::action::{AttackKind, Event, Outcome};
use crate::geom::Dir;
use crate::test_support::{Noticed, beside, run};
use crate::world::*;

/// A paladin holding Holy wrath, at half their stamina and mana (room to regain both), at normal
/// speed, with hit points enough for any fight.
fn paladin() -> World {
    let mut w = in_hall("paladin");
    at_normal_speed(&mut w);
    let pool = w.content().resource_id("stamina").expect("stamina");
    let max = w.resource_max(w.state.player, pool);
    set_stamina(&mut w, max / 2);
    let mana = w.state.player().max_mana();
    assert!(
        mana >= 4,
        "a paladin with mana for a few turns of it: {mana}"
    );
    w.player_mut().mana = mana / 2;
    w.player_mut().hp = 100_000;
    w
}

/// Holy wrath's status (`status/holy_wrath.toml`).
fn wrath_status(w: &World) -> crate::content::StatusId {
    w.content().status_id("holy_wrath").expect("the status")
}

/// The player is in Holy wrath, put there directly (not by the ability, which takes a turn).
fn in_wrath(w: &mut World) {
    let (player, status) = (w.state.player, wrath_status(w));
    w.afflict(player, status, 1, Some(player), &mut Vec::new());
}

fn wrathful(w: &World) -> bool {
    suffers(w, w.state.player, "holy_wrath")
}

fn one(w: &mut World, action: &str) -> Outcome {
    run(w, action).pop().expect("an outcome")
}

#[test]
fn using_holy_wrath_turns_it_on() {
    let mut w = paladin();
    one(&mut w, "use:holy_wrath");
    assert!(wrathful(&w));
}

#[test]
fn using_holy_wrath_again_ends_it() {
    let mut w = paladin();
    in_wrath(&mut w);
    one(&mut w, "use:holy_wrath");
    assert!(!wrathful(&w));
}

#[test]
fn ending_holy_wrath_takes_no_time() {
    let mut w = paladin();
    in_wrath(&mut w);
    assert!(!one(&mut w, "use:holy_wrath").took_turn);
}

#[test]
fn holy_wrath_is_refused_without_a_turns_stamina() {
    let mut w = paladin();
    set_stamina(&mut w, 0);
    let outcome = one(&mut w, "use:holy_wrath");
    assert!(!outcome.took_turn && !wrathful(&w));
}

#[test]
fn holy_wrath_drains_stamina_and_mana_each_turn() {
    let mut w = paladin();
    let pool = w.content().resource_id("stamina").expect("stamina");
    // The same wait without it: the difference is its price, a turn's at a time.
    let mut calm = World::from_state(w.content().clone(), (*w.state).clone()).expect("restores");
    in_wrath(&mut w);
    let elapsed = one(&mut w, "wait").elapsed;
    one(&mut calm, "wait");
    let tick = w.content().status(wrath_status(&w)).tick.expect("it ticks");
    let turns = u16::try_from(elapsed.as_seconds() / u64::from(tick)).expect("turns");
    assert!(turns >= 1, "a wait lasts a turn of it");
    let wrath = (w.state.player().talent_mods(w.content()).faith.holy_wrath).expect("Holy wrath");
    let held = |w: &World| {
        let me = w.state.player();
        (
            me.rare().resources.get(pool).map_or(0, |p| p.value),
            me.mana,
        )
    };
    let ((stamina, mana), (calm_stamina, calm_mana)) = (held(&w), held(&calm));
    assert_eq!(
        (calm_stamina - stamina, calm_mana - mana),
        (wrath.stamina * turns, wrath.mana * i32::from(turns))
    );
}

/// A creature's full pool is not written down: Holy wrath is paid from it all the same.
#[test]
fn holy_wrath_is_paid_from_a_pool_not_written_down() {
    let mut w = paladin();
    in_wrath(&mut w);
    let pool = w.content().resource_id("stamina").expect("stamina");
    let mut me = w.state.player().clone();
    me.rare_mut().resources.remove(pool);
    let wrath = (me.talent_mods(w.content()).faith.holy_wrath).expect("Holy wrath");
    let full = me.resource_max(w.content(), pool);
    assert_eq!(super::holy_wrath::upkeep(&mut me, w.content(), 1), None);
    assert_eq!(me.held(w.content(), pool), Some(full - wrath.stamina));
}

#[test]
fn holy_wrath_ends_when_mana_runs_out() {
    let mut w = paladin();
    in_wrath(&mut w);
    w.player_mut().mana = 0;
    one(&mut w, "wait");
    assert!(!wrathful(&w));
}

#[test]
fn a_swing_in_holy_wrath_strikes_every_hostile_beside() {
    let mut w = paladin();
    let east = beside(&mut w, "goblin", Dir::E, 100_000, Noticed::ByPlayer);
    let west = beside(&mut w, "goblin", Dir::W, 100_000, Noticed::ByPlayer);
    *w.perception = w.computed_perception();
    in_wrath(&mut w);
    let player = w.state.player;
    let outcome = one(&mut w, "move:E");
    let struck: Vec<ActorId> = (outcome.events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                attacker,
                target,
                kind: AttackKind::Melee,
                ..
            } if *attacker == player => Some(*target),
            _ => None,
        })
        .collect();
    assert!(
        struck.contains(&east) && struck.contains(&west),
        "{struck:?}"
    );
}

#[test]
fn holy_wrath_ends_when_its_holder_stops_leaning_good() {
    let mut w = paladin();
    in_wrath(&mut w);
    w.player_mut().rare_mut().alignment = Some(crate::alignment::Score::new(-200));
    one(&mut w, "wait");
    assert!(!wrathful(&w));
}
