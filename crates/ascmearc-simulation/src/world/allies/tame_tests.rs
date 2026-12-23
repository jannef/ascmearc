//! Taming (`tame.rs`; Tame): who may try (trained, no companion), which beasts
//! (tameable, not hostile or unaware, any level), the channel and what stops it, the food, the
//! check's modifier and difficulty, what a tamed beast becomes, the refusals' cost, the mark,
//! the menu's reason, and a replay.

use crate::ability::{Ability, Unavailable};
use crate::action::Action;
use crate::content::Stance;
use crate::geom::Dir;
use crate::stats::{Stat, Stats};
use crate::test_support::{
    afflict, carried, english_of, last_text as last, object, replays_and_saves, scene, severity,
    skill_marks, take, texts, times_said_part, trained,
};
use crate::world::*;

/// The nook with `beast` (of `faction`, if given), walled in on three sides above the player so
/// it cannot wander off; the player a human of `class` carrying `carry`.
fn world_with(beast: &str, faction: Option<&str>, class: &str, carry: &str) -> World {
    let faction = faction.map_or(String::new(), |f| format!(", faction = \"{f}\""));
    let nook = scene("#####\n##b##\n#.@.#\n#...#\n#####");
    let nook = nook.legend('b', &format!("creature = \"{beast}\"{faction}"));
    let you = format!("character = {{ race = \"human\", class = \"{class}\" }}\ncarry = [{carry}]");
    nook.start(&you).in_campaign("showcase").seed(7).world()
}

fn world(beast: &str) -> World {
    world_with(beast, None, "commoner", "")
}

fn beast(w: &World) -> ActorId {
    let at = Pos::new(2, 1);
    (w.state.actors.values())
        .find(|a| a.pos == at && a.id != w.state.player)
        .map(|a| a.id)
        .expect("the beast")
}

fn tame(w: &mut World) -> Outcome {
    w.apply(&Action::Tame(Dir::N))
}

fn menu(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Tame)
        .map(|a| a.unavailable)
}

#[test]
fn handle_animal_gives_tame_in_its_place_and_untrained_is_refused() {
    let mut w = world("hound");
    assert_eq!(menu(&w), Some(None), "a commoner is trained: usable");
    let skills: Vec<&str> = (Ability::every(w.content()).into_iter())
        .filter(|a| a.source() == crate::ability::Source::Skill)
        .map(|a| a.id(w.content()))
        .collect();
    assert!(skills.contains(&"tame") && !skills.contains(&"handle_animal"));
    trained(&mut w, "handle_animal", None);
    assert_eq!(menu(&w), None, "untrained: not in the menu");
    let time = w.time();
    let out = tame(&mut w);
    assert!(!out.took_turn);
    assert_eq!(w.time(), time);
    assert_eq!(last(&w), "You do not know how to tame beasts.");
}

/// The nook's hound tamed by a sure hand; the world, the hound, and the time it took.
fn tamed() -> (World, ActorId, Duration) {
    let mut w = world_with("hound", None, "commoner", "\"dried_meat*2\"");
    trained(&mut w, "handle_animal", Some(200));
    let (hound, start) = (beast(&w), w.time());
    assert!(tame(&mut w).took_turn);
    let took = w.time().since(start);
    (w, hound, took)
}

#[test]
fn a_calm_beast_is_tamed_after_the_turns_for_one_of_the_food() {
    let (w, hound, took) = tamed();
    let turns = w.content().companions().tame.turns;
    assert_eq!(took, Duration::seconds(u64::from(turns) * 6));
    assert_eq!(
        times_said_part(&w, "You crouch by the hound and hold out"),
        1
    );
    let name = &w.state.actors[&hound]
        .companion()
        .expect("a companion")
        .name;
    assert_eq!(
        last(&w),
        format!("The hound comes to your hand. You call it {name}.")
    );
    assert_eq!(carried(&w, "dried_meat"), 1);
}

#[test]
fn a_tamed_beast_is_a_companion_that_forgot_what_it_was_about() {
    let (w, hound, _) = tamed();
    let (actor, player) = (&w.state.actors[&hound], w.state.player);
    assert_eq!((w.companion(), actor.master()), (Some(hound), Some(player)));
    assert_eq!(
        actor.companion().expect("its data").grade,
        1,
        "its level, as its master's"
    );
    assert_eq!(w.stance(player, hound), Stance::Neutral);
    assert_eq!(
        actor.faction(w.content()),
        w.state.player().faction(w.content())
    );
    let mind = &actor.mind;
    assert_eq!((mind.last_seen, mind.noise, mind.post), (None, None, None));
}

#[test]
fn a_second_companion_is_refused_without_time() {
    let (mut w, ..) = tamed();
    let why = Unavailable::HaveCompanion;
    let said = english_of(w.content(), &why.reason(w.content()));
    assert_eq!(said, "you already have a companion");
    assert_eq!(menu(&w), Some(Some(why)));
    let time = w.time();
    assert!(!tame(&mut w).took_turn);
    assert_eq!(w.time(), time);
    assert_eq!(last(&w), "You already have a companion.");
}

#[test]
fn the_check_is_the_will_the_skill_the_food_and_a_talent_against_the_beasts_level() {
    let nook = scene("#####\n##b##\n#.@.#\n#...#\n#####").legend('b', "creature = \"wolf\"");
    let rules = "[tame]\nturns = 1\ndifficulty = 50\nper_level = 100\nfood = 7\n";
    let odds = |file: &str| {
        let (start, rest) = file.split_once("[tame]").expect("the taming");
        let after = rest.find("\n[").expect("a table after it");
        format!("{start}{rules}{}", &rest[after..])
    };
    let nook = nook.character("human,commoner").rewrite("companions", odds);
    let mut w = nook.world();
    let wolf = beast(&w);
    let level = i32::from(w.content().creature(w.state.actors[&wolf].creature).level);
    let at = |w: &mut World, skill: u8, fed: bool| {
        trained(w, "handle_animal", Some(skill));
        w.tame_odds(wolf, fed)
    };
    let (bare, difficulty) = at(&mut w, 0, false);
    assert_eq!(difficulty, 50 + 100 * level);
    assert_eq!(at(&mut w, 0, true).0, bare + 7);
    // A point for ten of the skill.
    assert_eq!(at(&mut w, 100, false).0, bare + 10);
    // The will behind it: a point for two of the score.
    let mut scores = w.state.player().stats.scores();
    scores[Stat::Willpower] += 4;
    w.edit_player().stats = Stats::new(scores, scores);
    assert_eq!(at(&mut w, 0, false).0, bare + 2);
    let bare = bare + 2;
    // The ranger's Animal companion adds its own.
    take(&mut w, "animal_companion");
    let bonus = w.state.player().talent_mods(w.content()).beast.tame;
    assert!(bonus > 0);
    assert_eq!(at(&mut w, 0, false).0, bare + bonus);
}

/// Whether the try at `bear` fails on any roll: its modifier and the most of 2d12 (24) fall
/// short of its difficulty (at Handle animal 0 and unfed, 0 against 10 + 2 × 12).
fn beyond_reach(w: &World, bear: ActorId) {
    let (modifier, difficulty) = w.tame_odds(bear, false);
    assert!(modifier + 24 < difficulty, "{modifier} {difficulty}");
}

/// The nook's bear, the player at Handle animal 0, after a try that no roll makes; and the
/// bear.
fn failed_at_the_bear() -> (World, ActorId, Outcome) {
    let mut w = world("bear");
    trained(&mut w, "handle_animal", Some(0));
    let bear = beast(&w);
    beyond_reach(&w, bear);
    let out = tame(&mut w);
    (w, bear, out)
}

#[test]
fn no_level_gate_a_bear_may_be_tried() {
    let (_, _, out) = failed_at_the_bear();
    assert!(out.took_turn, "never refused for its level");
}

#[test]
fn a_failed_try_costs_only_the_time() {
    let (w, bear, _) = failed_at_the_bear();
    assert_eq!(last(&w), "The bear snaps at you and backs away.");
    assert!(w.state.actors[&bear].rare().ally.is_none());
    assert_eq!(w.stance(w.state.player, bear), Stance::Neutral);
}

#[test]
fn a_try_marks_handle_animal() {
    let mut w = world("bear");
    trained(&mut w, "handle_animal", Some(0));
    tame(&mut w);
    assert!(skill_marks(&w, "handle_animal") > Some(0));
}

#[test]
fn a_hostile_beast_that_has_seen_you_is_refused_and_an_asleep_one_may_be_tried() {
    let mut w = world_with("rat", None, "commoner", "");
    crate::test_support::noticed(&mut w);
    let rat = beast(&w);
    assert_eq!(w.stance(w.state.player, rat), Stance::Hostile);
    let time = w.time();
    assert!(!tame(&mut w).took_turn);
    assert_eq!(w.time(), time);
    assert_eq!(
        last(&w),
        "The giant rat has seen you: it will not be tamed now."
    );
    // Asleep, it has seen no one.
    let mut w = world_with("rat", None, "commoner", "");
    let rat = beast(&w);
    afflict(&mut w, rat, "asleep", 1);
    w.perceive(&mut Vec::new());
    crate::test_support::rig_trial(&mut w, tame, |c, _| c.companion().is_none());
    assert!(tame(&mut w).took_turn, "{:?}", texts(&w));
    assert_eq!(
        times_said_part(&w, "The giant rat snaps at you and backs away."),
        1
    );
    assert_eq!(severity(&w, rat, "asleep"), None, "the try woke it");
}

#[test]
fn what_cannot_be_tamed_is_refused_without_time() {
    for (beast, faction, line) in [
        ("kobold", None, "The kobold cannot be tamed."),
        (
            "hound",
            Some("kobolds"),
            "The hound has seen you: it will not be tamed now.",
        ),
    ] {
        let mut w = world_with(beast, faction, "commoner", "");
        crate::test_support::noticed(&mut w);
        let time = w.time();
        assert!(!tame(&mut w).took_turn, "{beast}");
        assert_eq!(w.time(), time);
        assert_eq!(last(&w), line);
    }
    let mut w = world("hound");
    let time = w.time();
    assert!(!w.apply(&Action::Tame(Dir::S)).took_turn);
    assert_eq!(w.time(), time);
    assert_eq!(last(&w), "There is no beast there to tame.");
}

#[test]
fn a_blow_stops_the_taming_with_nothing_lost_but_the_time() {
    let mut w = world_with("hound", None, "commoner", "\"dried_meat\"");
    trained(&mut w, "handle_animal", Some(200));
    let hound = beast(&w);
    // Bleeding hurts the player every turn: the first stops it.
    let player = w.state.player;
    afflict(&mut w, player, "bleeding", 3);
    let out = tame(&mut w);
    assert!(out.took_turn);
    assert!(w.state.actors[&hound].rare().ally.is_none(), "not tamed");
    let said = texts(&w);
    assert!(
        said.iter().any(|t| t == "You stop taming the hound."),
        "{said:?}"
    );
    assert_eq!(
        carried(&w, "dried_meat"),
        1,
        "an interrupted try eats nothing"
    );
}

#[test]
fn a_tame_replays() {
    let w = world_with("hound", None, "commoner", "\"dried_meat*3\"");
    let (w, _) = replays_and_saves(w, "wait tame:N tame:N tame:N wait");
    assert_ne!(times_said_part(&w, "You crouch by"), 0);
}

#[test]
fn a_witch_with_a_familiar_may_still_tame_a_companion() {
    let mut w = world_with("hound", None, "witch", "\"dried_meat*2\"");
    trained(&mut w, "handle_animal", Some(200));
    let hound = beast(&w);
    w.give_familiar();
    assert!(w.familiar().is_some());
    assert!(w.companion().is_none());
    assert!(tame(&mut w).took_turn);
    assert_eq!(w.companion(), Some(hound), "{:?}", texts(&w));
    assert!(w.familiar().is_some(), "the familiar stays");
    assert_eq!(w.perception().kept().count(), 2);
}

#[test]
fn a_beast_gone_mid_try_is_the_beast() {
    let mut w = world("hound");
    trained(&mut w, "handle_animal", Some(200));
    let hound = beast(&w);
    let Spent::Tame(taming) = w.start_tame(Dir::N) else {
        panic!("no try: {}", last(&w));
    };
    w.state.actors.remove(&hound);
    w.tame(taming, &mut Vec::new());
    assert_eq!(last(&w), "The beast leaves your side; you stop taming it.");
}

/// A beast is never fed what a quest asks for (`untakeable.rs`): the next food goes.
#[test]
fn a_quests_food_is_never_fed_to_a_beast() {
    let mut w = world_with("hound", None, "commoner", "\"apple*3\", \"dried_meat*2\"");
    let apple = object(&w, "apple");
    assert!(
        w.quest_objects().contains(&apple),
        "a quest asks for apples"
    );
    trained(&mut w, "handle_animal", Some(200));
    tame(&mut w);
    assert_eq!(carried(&w, "apple"), 3, "the apples kept");
    assert_eq!(carried(&w, "dried_meat"), 1, "the meat fed");
}

/// The player a Hearth follower at alignment 0: the Hearth's score, `None` before it has one,
/// and the alignment.
fn hearths(w: &mut World) -> impl Fn(&World) -> (Option<i32>, i32) + use<> {
    let hearth = w.content().faiths().id("hearth").expect("the Hearth");
    w.player_mut().rare_mut().faith = Some(hearth);
    w.player_mut().rare_mut().alignment = Some(crate::alignment::Score::new(0));
    move |w: &World| {
        let piety = w.state.progress.piety.get(&hearth).map(|p| p.value());
        let alignment = w.state.player().rare().alignment.map_or(0, |s| s.value());
        (piety, alignment)
    }
}

/// A beast tamed is peace made (`Deed::MadePeace`), once: a Hearth follower's +8 and
/// alignment's `make_peace`; a failed try raises nothing.
#[test]
fn a_beast_tamed_is_peace_made_once() {
    let mut w = world_with("hound", None, "commoner", "\"dried_meat\"");
    trained(&mut w, "handle_animal", Some(200));
    let read = hearths(&mut w);
    crate::test_support::rig_trial(&mut w, tame, |c, _| c.companion().is_some());
    tame(&mut w);
    assert!(w.companion().is_some(), "{:?}", texts(&w));
    let made = w.content().alignment().shift.make_peace;
    assert_eq!(made, 5);
    assert_eq!(
        read(&w),
        (Some(8), made),
        "once: the Hearth's 8, alignment's 5"
    );
}

#[test]
fn a_failed_try_is_no_peace() {
    let mut w = world("bear");
    trained(&mut w, "handle_animal", Some(0));
    let read = hearths(&mut w);
    beyond_reach(&w, beast(&w));
    tame(&mut w);
    assert_eq!(last(&w), "The bear snaps at you and backs away.");
    assert_eq!(read(&w), (None, 0), "a failed try is no peace");
}
