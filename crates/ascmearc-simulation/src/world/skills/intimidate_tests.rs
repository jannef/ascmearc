//! Intimidate (Intimidate; `world/skills/intimidate.rs`): the skill's use at one
//! foe, on War cry's check; its degrees by the ladder of `data/rules/intimidate.toml`; its
//! refusals, with no time and no draw; a turn and a voice; each threat a mark of Intimidate.

use crate::ability::Ability;
use crate::content::Trait;
use crate::noise::SoundKind;
use crate::skills::Effect;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    draws, refuses, replays_and_saves, run, scene, severity, skill_marks, times_said, trained,
};
use crate::world::classes::war_cry_tests::foe_at;
use crate::world::*;

const HALL: &str = "\
############
#..@.......#
############
";

/// A warrior alone in a hall, Strength `strength` (the rest 14), Intimidate `value`.
fn bully(strength: u8, value: Option<u8>) -> World {
    let mut w = scene(HALL).character("human,warrior").world();
    let mut scores = PerStat::splat(14);
    scores[Stat::Strength] = strength;
    w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
    trained(&mut w, "intimidate", value);
    w
}

/// Two cells east of the player.
fn near(w: &World) -> Pos {
    let me = w.player_pos();
    Pos::new(me.x + 2, me.y)
}

fn threaten(w: &mut World, at: Pos) -> Outcome {
    w.perceive(&mut Vec::new());
    w.apply(&Action::Intimidate(at))
}

#[test]
fn the_trained_have_it_under_skills_aimed_at_a_place() {
    let mut w = bully(14, Some(10));
    let content = w.content().clone();
    let row = (w.perception().abilities().into_iter()).find(|a| a.ability == Ability::Intimidate);
    assert_eq!(
        row.map(|r| r.unavailable),
        Some(None),
        "usable, not \"not yet\""
    );
    let skill = content.skill_id("intimidate").expect("intimidate");
    assert!(
        !(w.perception().abilities().iter()).any(|a| a.ability == Ability::Skill(skill)),
        "no \"not usable yet\" row"
    );
    let it = Ability::Intimidate;
    assert_eq!(it.aim(&content), crate::ability::Aim::Cell);
    assert_eq!(it.source(), crate::ability::Source::Skill);
    assert_eq!(it.cost(), Some(ActionKind::Intimidate));
    assert_eq!(it.reach(&content), Some(6));
    let at = Pos::new(3, 4);
    assert_eq!(it.action_at(&content, at), Some(Action::Intimidate(at)));
    assert_eq!(it.action(&content, None), None);
    trained(&mut w, "intimidate", None);
    assert!(!(w.perception().abilities().iter()).any(|a| a.ability == Ability::Intimidate));
}

#[test]
fn refusals_take_no_time_and_no_draw() {
    let mut w = bully(30, Some(10));
    let me = w.player_pos();
    let at = near(&w);
    let refused = |w: &mut World, at: Pos, why: &str| {
        refuses(w, format!("intimidate:{},{}", at.x, at.y), why);
    };
    refused(&mut w, at, "You see no one there to intimidate.");
    refused(&mut w, me, "You cannot intimidate yourself.");
    refused(&mut w, Pos::new(me.x + 7, me.y), "That is out of range.");
    let bones = foe_at(&mut w, "skeleton_warrior", at, 3);
    refused(&mut w, at, "The skeleton warrior has no heart to quail.");
    w.state.actors.remove(&bones);
    // A mind, not vitals: vermin have none; an elemental, without vitals, has one.
    let rat = foe_at(&mut w, "rat", at, 3);
    refused(&mut w, at, "The giant rat has no heart to quail.");
    w.state.actors.remove(&rat);
    let elemental = foe_at(&mut w, "fire_elemental", at, 3);
    assert!(w.has_trait(elemental, Trait::NoVitals));
    assert!(
        threaten(&mut w, at).took_turn,
        "an elemental can be threatened"
    );
    assert_eq!(times_said(&w, "You threaten the fire elemental."), 1);
    w.state.actors.remove(&elemental);
    let kobold = foe_at(&mut w, "kobold", at, 3);
    let peaceful = w.content().factions().id("peaceful").expect("peaceful");
    w.state
        .actors
        .get_mut(&kobold)
        .expect("there")
        .rare_mut()
        .faction_override = Some(peaceful);
    refused(&mut w, at, "The kobold is no foe of yours.");
    w.state
        .actors
        .get_mut(&kobold)
        .expect("there")
        .rare_mut()
        .faction_override = None;
    trained(&mut w, "intimidate", None);
    refused(&mut w, at, "You do not know how to intimidate.");
}

#[test]
fn a_threat_takes_a_turn_speaks_aloud_and_marks_the_skill() {
    let mut w = bully(30, Some(10));
    let at = near(&w);
    foe_at(&mut w, "kobold", at, 3);
    let mut waited = w.clone();
    run(&mut waited, "wait");
    let me = w.player_pos();
    let out = threaten(&mut w, at);
    assert!(out.took_turn);
    assert_eq!(w.state.time, waited.state.time, "a turn, as a wait");
    assert_eq!(times_said(&w, "You threaten the kobold."), 1);
    assert!(skill_marks(&w, "intimidate") > Some(0), "a threat marks");
    // The kobold heard it as it was spoken (what it heard is forgotten as its turn is done).
    let mut w = bully(30, Some(10));
    let kobold = foe_at(&mut w, "kobold", at, 3);
    w.perceive(&mut Vec::new());
    let _ = w.intimidate(at, &mut Vec::new());
    let heard = (w.state.actors[&kobold].heard.iter())
        .any(|h| h.kind == SoundKind::Voice && h.source == me);
    assert!(heard, "a voice where the player stands");
}

#[test]
fn the_faint_hearted_quail_and_the_steady_stand() {
    // St 40 against a kobold of Willpower 3: 10 + 15 = 25 is past its 24 - 4, so it quails.
    let mut w = bully(40, Some(10));
    let player = w.state.player;
    let at = near(&w);
    let kobold = foe_at(&mut w, "kobold", at, 3);
    w.perceive(&mut Vec::new());
    let before = draws(&w);
    let spent = w.intimidate(at, &mut Vec::new());
    assert!(matches!(spent, Spent::Turn(_)));
    assert_eq!(draws(&w), before + 1, "one draw");
    assert_eq!(times_said(&w, "The kobold quails and flees from you."), 1);
    let fear_id = w.content().status_id("frightened").expect("frightened");
    let effect = w.state.actors[&kobold].effects.get(fear_id).copied();
    assert_eq!(
        effect.and_then(|e| e.by),
        Some(player),
        "caused by the player"
    );
    // St 3 against Willpower 30: it always stands.
    let mut w = bully(3, Some(10));
    let at = near(&w);
    let kobold = foe_at(&mut w, "kobold", at, 30);
    threaten(&mut w, at);
    assert_eq!(times_said(&w, "The kobold does not flinch."), 1);
    assert_eq!(severity(&w, kobold, "frightened"), None);
}

#[test]
fn a_foe_quails_for_the_degrees_of_the_skills_points() {
    // St 40 against Willpower 3: the kobold always quails (no sure ends).
    let mut w = bully(40, Some(200));
    let at = near(&w);
    let kobold = foe_at(&mut w, "kobold", at, 3);
    let points = (w.state.player()).skill_effect(w.content(), Effect::Intimidate);
    let degrees = w.content().intimidate().degrees_at(points);
    assert!(degrees > w.content().intimidate().degrees_at(0), "{points}");
    let _ = w.intimidate(at, &mut Vec::new());
    assert_eq!(severity(&w, kobold, "frightened"), Some(degrees));
}

#[test]
fn a_threat_replays_and_saves() {
    let w = scene("######\n#@.k.#\n######")
        .character("human,warrior")
        .legend('k', "creature = \"kobold\"")
        .world();
    let (w, _) = replays_and_saves(w, "intimidate:3,1 wait");
    assert_eq!(times_said(&w, "You threaten the kobold."), 1);
}
