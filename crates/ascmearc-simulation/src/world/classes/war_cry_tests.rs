//! War cry (`world/classes/war_cry.rs`): the berserker's roar at 25,
//! for 4 rage and a wait; the hostiles that hear and see the berserker and have vitals check
//! their nerve against Strength and Intimidate, and the failed flee; never refused but for want
//! of rage; each cry a mark of Intimidate.

use super::class_active_tests::{hall, in_hall, suffers, world_in};
use super::war_cry::threat;
use crate::ability::{Ability, Source, Unavailable};
use crate::content::ClassActive;
use crate::noise::SoundKind;
use crate::skills::{Effect, Use};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    Noticed, Scene, draws, last, rig_check, run, scene, skill_marks, spawn_at, status, trained,
};
use crate::world::*;

/// A creature of type `creature` placed at `at`, every score `score`, awake and hostile; its id.
pub(in crate::world) fn foe_at(w: &mut World, creature: &str, at: Pos, score: u8) -> ActorId {
    let id = spawn_at(w, creature, at, 50, Noticed::Each);
    w.edit_actor(id).expect("placed").stats =
        Stats::new(PerStat::splat(score), PerStat::splat(score));
    id
}

/// A raging berserker with War cry, alone in the hall, Strength `strength` (the rest 14).
fn crier(strength: u8) -> World {
    crier_in(&hall(), strength)
}

/// [`crier`] in `place`.
fn crier_in(place: &Scene, strength: u8) -> World {
    let mut w = world_in(place, "berserker");
    w.player_takes("war_cry", None);
    let mut scores = PerStat::splat(14);
    scores[Stat::Strength] = strength;
    w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
    run(&mut w, "use:rage");
    w
}

/// The player's rage, if they hold it.
fn rage(w: &World) -> Option<u16> {
    let rage = w.content().resource_id("rage").expect("rage");
    w.state.player().rare().resources.get(rage).map(|p| p.value)
}

fn own(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Class(ClassActive::WarCry))
        .map(|a| a.unavailable)
}

fn said(w: &World, text: &str) -> bool {
    w.messages().iter().any(|m| m.display() == text)
}

fn cry(w: &mut World) -> Outcome {
    w.apply(&Action::Use(ClassActive::WarCry, None))
}

/// Two cells east of the player.
fn near(w: &World) -> Pos {
    let me = w.player_pos();
    Pos::new(me.x + 2, me.y)
}

#[test]
fn war_cry_without_rage_is_refused_for_want_of_it() {
    let mut w = in_hall("berserker");
    w.player_takes("war_cry", None);
    let rage_id = w.content().resource_id("rage").expect("rage");
    assert_eq!(own(&w), Some(Some(Unavailable::Short(rage_id))));
    assert_eq!(
        crate::test_support::english_of(
            w.content(),
            &Unavailable::Short(rage_id).reason(w.content())
        ),
        "you have not the rage for it"
    );
    let time = w.state.time;
    let out = cry(&mut w);
    assert!(!out.took_turn);
    assert_eq!(w.state.time, time, "no time");
    assert_eq!(last(&w), "You have not the rage for it.");
    run(&mut w, "use:rage");
    assert_eq!(own(&w), Some(None), "raging, it may roar");
    let rows: Vec<_> = (w.perception().abilities().into_iter())
        .filter_map(|a| match a.ability {
            Ability::Class(active) => Some(active),
            _ => None,
        })
        .collect();
    assert_eq!(
        rows,
        [ClassActive::Rage, ClassActive::WarCry],
        "both listed"
    );
}

/// A class active picked as a talent is listed under Talents; one a class's table gives stays
/// under Class.
#[test]
fn picked_war_cry_is_listed_under_talents() {
    let mut w = in_hall("berserker");
    w.player_takes("war_cry", None);
    let source = |active| {
        (w.perception().abilities().into_iter())
            .find(|a| a.ability == Ability::Class(active))
            .map(|a| a.source)
    };
    assert_eq!(source(ClassActive::WarCry), Some(Source::Talent));
    assert_eq!(source(ClassActive::Rage), Some(Source::Class));
}

#[test]
fn a_roar_at_an_empty_room_spends_its_turn_and_four_rage() {
    let mut w = crier(14);
    let mut waited = w.clone();
    run(&mut waited, "wait");
    let out = cry(&mut w);
    assert!(out.took_turn);
    assert_eq!(w.state.time, waited.state.time, "the time of a wait");
    assert_eq!(
        rage(&w).map(|r| r + 4),
        rage(&waited),
        "four rage more than a wait"
    );
    assert_eq!(last(&w), "You roar your fury!");
}

/// Round the corner, a kobold hears it as a howl from where the player stands, and, unseeing, does
/// not quail however mighty the roar.
#[test]
fn the_roar_is_a_howl_heard_by_those_who_do_not_see_and_do_not_quail() {
    let corner = "\
######
#@...#
####.#
#....#
######";
    let place = scene(corner).without_hearing_checks();
    let mut w = crier_in(&place, 30);
    let (player, me) = (w.state.player, w.player_pos());
    let kobold = foe_at(&mut w, "kobold", Pos::new(1, 3), 3);
    assert!(!w.sees_now(kobold, player), "the premise");
    let _ = w.war_cry(w.state.player, &mut Vec::new());
    let mut heard = w.state.actors[&kobold].heard.iter();
    assert!(heard.any(|h| h.kind == SoundKind::Howl && h.source == me));
    assert!(!suffers(&w, kobold, "frightened"));
}

/// A crier of Strength 14 and a `creature` near, its nerve against the roar rigged to hold
/// (`stands`) or not, by one; the world after, and the creature.
fn roared_at(creature: &str, stands: bool) -> (World, ActorId) {
    let mut w = crier(14);
    let at = near(&w);
    let foe = foe_at(&mut w, creature, at, 14);
    w.perceive(&mut Vec::new());
    let cry = w.state.player().talent_mods(w.content()).martial.war_cry;
    let difficulty = threat(
        w.state.player(),
        w.content(),
        cry.expect("War cry").difficulty,
    );
    let them = &w.state.actors[&foe];
    let nerve = them.check_modifier(w.content(), Stat::Willpower);
    let label = format!("fear/war_cry/{}", them.key);
    rig_check(&mut w, &label, nerve, difficulty, stands);
    let _ = w.war_cry(w.state.player, &mut Vec::new());
    w.say_news();
    (w, foe)
}

#[test]
fn the_faint_hearted_quail_before_the_player() {
    let (w, kobold) = roared_at("kobold", false);
    assert!(said(&w, "The kobold quails and flees from you."));
    let fear = status(&w, "frightened");
    let effect = w.state.actors[&kobold].effects.get(fear);
    assert_eq!(
        effect.and_then(|e| e.by),
        Some(w.state.player),
        "caused by the player"
    );
}

#[test]
fn the_steady_stand() {
    let (w, kobold) = roared_at("kobold", true);
    assert!(said(&w, "The kobold does not flinch."));
    assert!(!suffers(&w, kobold, "frightened"));
}

/// A troll far above a level-1 berserker checks as any does.
#[test]
fn no_level_is_above_the_roar() {
    let (w, troll) = roared_at("troll", false);
    let level = w.content().creature(w.state.actors[&troll].creature).level;
    assert!(level > w.player_level(), "the premise");
    assert!(suffers(&w, troll, "frightened"));
}

#[test]
fn the_fearless_and_the_peaceful_draw_nothing() {
    // A skeleton has no heart to quail; a peaceful creature is not a foe.
    let mut w = crier(30);
    let at = near(&w);
    let bones = foe_at(&mut w, "skeleton_warrior", at, 3);
    let other = Pos::new(at.x, at.y + 1);
    let friend = foe_at(&mut w, "kobold", other, 3);
    let peaceful = w.content().factions().id("peaceful").expect("peaceful");
    w.state
        .actors
        .get_mut(&friend)
        .expect("there")
        .rare_mut()
        .faction_override = Some(peaceful);
    assert_ne!(w.stance(w.state.player, friend), Stance::Hostile);
    w.perceive(&mut Vec::new());
    let rng = draws(&w);
    let mut events = Vec::new();
    let _ = w.war_cry(w.state.player, &mut events);
    assert_eq!(draws(&w), rng, "no draw");
    assert!(!suffers(&w, bones, "frightened"));
}

#[test]
fn intimidate_hardens_the_check() {
    let mut w = crier(14);
    trained(&mut w, "intimidate", None);
    let untrained = threat(w.state.player(), w.content(), 0);
    trained(&mut w, "intimidate", Some(200));
    let more = w
        .state
        .player()
        .skill_effect(w.content(), Effect::Intimidate);
    assert!(more > 0);
    assert_eq!(threat(w.state.player(), w.content(), 0), untrained + more);
}

#[test]
fn each_cry_marks_intimidate_with_nobody_there() {
    let mut w = crier(14);
    trained(&mut w, "intimidate", Some(100));
    assert!(w.trains(Use::Intimidate));
    cry(&mut w);
    assert!(skill_marks(&w, "intimidate") > Some(0));
}
