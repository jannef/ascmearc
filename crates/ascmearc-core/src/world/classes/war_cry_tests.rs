//! War cry (#844; `world/classes/war_cry.rs`): the berserker's roar at 25,
//! for 4 rage and a wait; the hostiles that hear and see the berserker and have vitals check
//! their nerve against Strength and Intimidate, and the failed flee; never refused but for want
//! of rage; each cry a mark of Intimidate.

use super::class_active_tests::{suffers, world};
use crate::ability::{Ability, Source, Unavailable};
use crate::content::ClassActive;
use crate::noise::SoundKind;
use crate::skills::{Effect, Trained, Use};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::draws;
use crate::test_support::{last, run};
use crate::world::*;

/// A creature of type `creature` placed at `at`, every score `score`, awake and hostile; its id.
pub(in crate::world) fn foe_at(w: &mut World, creature: &str, at: Pos, score: u8) -> ActorId {
    let content = w.content().clone();
    // The level is emptied of its creatures (`crier`): a fresh showcase lends one to copy.
    let fresh = world("berserker");
    let template = (fresh.state.actors.values())
        .find(|a| a.id != fresh.state.player)
        .cloned()
        .expect("a creature in the showcase");
    let id = ActorId(w.state.next_actor_id);
    w.state.next_actor_id += 1;
    let creature = content.creature_id(creature).expect("a creature type");
    let def = content.creature(creature);
    let mut actor = Actor {
        id,
        key: format!("test/{}", id.0).into(),
        pos: at,
        patrol: None,
        weapon_skills: def.weapon_skills.clone(),
        heard: Vec::new(),
        hp: 50,
        level: w.state.current_level.as_str().into(),
        rare: crate::world::Rare {
            npc: None,
            faction_override: None,
            summoner: None,
            risen: None,
            alignment_override: None,
            faith: None,
            inputs: crate::world::Locked::new(crate::world::RareInputs {
                ally: None,
                ..(*template.rare().inputs).clone()
            }),
            ..template.rare().clone()
        }
        .boxed(),
        inputs: crate::world::Locked::new(crate::world::Inputs {
            creature,
            inventory: Default::default(),
            stats: Stats::new(PerStat::splat(score), PerStat::splat(score)),
            skills: def.skills.clone(),
            effects: Default::default(),
            hp_base: 50,
            ..(*template.inputs).clone()
        }),
        ..template
    };
    actor.rebuild(&w.content);
    w.state.actors.insert(id, actor);
    // It has looked and noticed the player (`notice.rs`).
    crate::test_support::noticed(w);
    id
}

/// A raging berserker with War cry, alone on the level, Strength `strength` (the rest 14).
fn crier(strength: u8) -> World {
    let mut w = world("berserker");
    w.player_takes("war_cry", None);
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player);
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
    let mut w = world("berserker");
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
/// under Class (#2999).
#[test]
fn picked_war_cry_is_listed_under_talents() {
    let mut w = world("berserker");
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

/// Creature `id` trained in Listen to 200 (+12 on its hearing checks): it hears a howl on any
/// roll.
fn sharp_eared(w: &mut World, id: ActorId) {
    let listen = w.content().skill_id("listen").expect("listen");
    let trained = Trained {
        value: 200,
        marks: 0,
    };
    w.edit_actor(id).expect("it").skills = [(listen, trained)].into_iter().collect();
}

#[test]
fn the_roar_is_a_howl_heard_far() {
    let mut w = crier(30);
    let player = w.state.player;
    // Out of its sight, a kobold hears a howl from where the player stands, and, unseeing, it
    // does not quail however mighty the roar.
    let me = w.player_pos();
    let level = w.state.current().clone();
    let heard_howl = |w: &World, id: ActorId| {
        (w.state.actors[&id].heard.iter()).any(|h| h.kind == SoundKind::Howl && h.source == me)
    };
    let far = (-30..30)
        .flat_map(|y| (-30..30).map(move |x| Pos::new(me.x + x, me.y + y)))
        .filter(|&p| p.chebyshev(me) > 1 && level.is_walkable(w.content(), p))
        .find(|&p| {
            let mut probing = w.clone();
            let probe = foe_at(&mut probing, "kobold", p, 3);
            sharp_eared(&mut probing, probe);
            let unseeing = !probing.sees_now(probe, player);
            let _ = probing.war_cry(&mut Vec::new());
            unseeing && heard_howl(&probing, probe)
        })
        .expect("a cell out of sight and within earshot");
    let kobold = foe_at(&mut w, "kobold", far, 3);
    sharp_eared(&mut w, kobold);
    let _ = w.war_cry(&mut Vec::new());
    assert!(heard_howl(&w, kobold));
    assert!(
        !suffers(&w, kobold, "frightened"),
        "it never saw the roarer"
    );
}

#[test]
fn the_faint_hearted_quail_and_the_steady_stand() {
    // A mighty berserker (St 30) against a kobold of Willpower 3: it quails, unless a natural
    // 24.
    let mut w = crier(30);
    let player = w.state.player;
    let at = near(&w);
    let kobold = foe_at(&mut w, "kobold", at, 3);
    w.perceive(&mut Vec::new());
    let out = cry(&mut w);
    assert!(out.took_turn);
    assert!(said(&w, "The kobold quails and flees from you."));
    let fear = w.content().status_id("frightened").expect("frightened");
    let effect = w.state.actors[&kobold].effects.get(fear).copied();
    assert_eq!(
        effect.and_then(|e| e.by),
        Some(player),
        "caused by the player"
    );
    assert!(
        w.state.actors[&kobold].pos.chebyshev(w.player_pos()) > 2,
        "it ran"
    );
    // A feeble one (St 3) against a kobold of Willpower 30: it stands, unless a natural 2.
    let mut w = crier(3);
    let at = near(&w);
    let kobold = foe_at(&mut w, "kobold", at, 30);
    w.perceive(&mut Vec::new());
    cry(&mut w);
    assert!(said(&w, "The kobold does not flinch."));
    assert!(!suffers(&w, kobold, "frightened"));
}

#[test]
fn no_level_cut_and_two_draws_a_hearer() {
    // A troll far above a level-1 berserker still checks, and a mighty roar sends it running.
    let mut w = crier(30);
    let at = near(&w);
    let troll = foe_at(&mut w, "troll", at, 3);
    assert!(w.content().creature(w.state.actors[&troll].creature).level > w.player_level());
    w.perceive(&mut Vec::new());
    let before = draws(&w);
    let mut events = Vec::new();
    let _ = w.war_cry(&mut events);
    assert!(suffers(&w, troll, "frightened"));
    assert_eq!(draws(&w), before + 1, "one draw for the one hearer");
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
    let _ = w.war_cry(&mut events);
    assert_eq!(draws(&w), rng, "no draw");
    assert!(!suffers(&w, bones, "frightened"));
}

#[test]
fn intimidate_hardens_the_check_and_each_cry_marks_it() {
    let mut w = crier(14);
    let content = w.content().clone();
    let intimidate = content.skill_id("intimidate").expect("intimidate");
    let value = |w: &mut World, v: u8| {
        let mut edit = w.edit_player();
        let skills = &mut edit.skills;
        let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != intimidate).collect();
        all.push((intimidate, Trained { value: v, marks: 0 }));
        *skills = all.into_iter().collect();
        drop(edit);
    };
    value(&mut w, 100);
    assert_eq!(
        w.state.player().skill_effect(&content, Effect::Intimidate),
        8
    );
    value(&mut w, 200);
    assert_eq!(
        w.state.player().skill_effect(&content, Effect::Intimidate),
        12
    );
    assert!(w.trains(Use::Intimidate));
    let marks = |w: &World| {
        w.state
            .player()
            .skills
            .get(intimidate)
            .map_or(0, |t| t.marks)
    };
    let before = marks(&w);
    cry(&mut w);
    assert_eq!(marks(&w), before + 1, "a mark a cry, nobody there");
}
