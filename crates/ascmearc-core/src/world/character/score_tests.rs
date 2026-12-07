//! The run's score (`perception/score.rs`): each of its five terms, read once the run has
//! ended. Every state is set up directly: the arrivals through [`World::discover_level`] (what
//! arriving on a new level calls), the kills through [`World::dies`] (the one way a kill is
//! paid), the quests through the dev `quest_done:`.

use crate::content::Score;
use crate::test_support::{run, world};
use crate::world::*;

/// The `[score]` numbers of the built-in content.
fn rules(w: &World) -> Score {
    w.content().experience().score()
}

/// The player dies where they stand, and the run is over.
fn die(w: &mut World) {
    let (player, now) = (w.state.player, w.time());
    w.dies(player, None, None, now, &mut Vec::new());
    assert!(w.run_over());
}

/// The run's score once the player has died.
fn score_at_death(mut w: World) -> u32 {
    die(&mut w);
    w.perception()
        .own_score()
        .expect("a score once the run is over")
}

/// The newest creature of type `id` on the player's level.
fn newest(w: &World, id: &str) -> ActorId {
    let creature = w.content().creature_id(id).expect(id);
    (w.state.actors.values())
        .filter(|a| a.creature == creature)
        .map(|a| a.id)
        .max()
        .unwrap_or_else(|| panic!("a {id}"))
}

/// A creature of type `id` summoned beside the player, then killed by `by` (the player when
/// `None`).
fn summon_and_kill(w: &mut World, id: &str, by: Option<ActorId>) {
    run(w, &format!("summon:{id}"));
    let victim = newest(w, id);
    let by = by.unwrap_or(w.state.player);
    let now = w.time();
    w.dies(victim, Some(by), None, now, &mut Vec::new());
    assert!(!w.state.actors.contains_key(&victim), "{id} died");
}

/// A creature type's level.
fn level_of(w: &World, id: &str) -> u32 {
    let creature = w.content().creature_id(id).expect(id);
    u32::from(w.content().creature(creature).level)
}

#[test]
fn there_is_no_score_while_the_run_goes_on() {
    let w = world("showcase");
    assert_eq!(w.perception().own_score(), None);
}

#[test]
fn a_fresh_character_dead_at_once_scores_nothing() {
    assert_eq!(score_at_death(world("showcase")), 0);
}

#[test]
fn the_highest_danger_reached_counts_and_a_lower_one_after_it_adds_nothing() {
    let mut w = world("showcase");
    let (low, high) = ("depths:2", "depths:3");
    let danger = |w: &World, id| w.content().floor_danger(id, w.player_level());
    let peak = danger(&w, high);
    assert!(danger(&w, low) < peak && peak <= rules(&w).danger_cap);
    w.discover_level(high);
    w.discover_level(low);
    assert_eq!(score_at_death(w), peak * rules(&world("showcase")).danger);
}

#[test]
fn a_danger_above_the_cap_counts_as_the_cap() {
    let mut w = world("showcase");
    let cap = rules(&w).danger_cap;
    let deep = (1..10_000)
        .map(|d| format!("grundleas:{d}"))
        .find(|id| w.content().floor_danger(id, 1) > cap)
        .expect("an endless floor past the cap");
    w.discover_level(&deep);
    let per = rules(&w).danger;
    assert_eq!(score_at_death(w), cap * per);
}

#[test]
fn a_player_scaled_area_counts_at_its_danger_on_arrival() {
    let mut w = world("showcase");
    let id = "hellegeat@1:1";
    let on_arrival = w.content().floor_danger(id, w.player_level());
    w.discover_level(id);
    run(&mut w, "xp:3000000");
    let now = w.content().floor_danger(id, w.player_level());
    assert!(now > on_arrival, "the area follows the player's level");
    let per = rules(&w).danger;
    assert_eq!(
        score_at_death(w),
        on_arrival.min(rules(&world("showcase")).danger_cap) * per
    );
}

#[test]
fn a_unique_the_player_kills_counts_its_level() {
    let mut w = world("showcase");
    summon_and_kill(&mut w, "ordgar", None);
    let first = level_of(&w, "ordgar") * rules(&w).first_kill;
    let expected = level_of(&w, "ordgar") * rules(&w).unique + first;
    assert_eq!(score_at_death(w), expected);
}

#[test]
fn a_unique_the_players_ally_kills_counts_as_theirs() {
    let mut w = world("showcase");
    run(&mut w, "ally:wolf");
    let wolf = newest(&w, "wolf");
    summon_and_kill(&mut w, "ordgar", Some(wolf));
    let first = level_of(&w, "ordgar") * rules(&w).first_kill;
    let expected = level_of(&w, "ordgar") * rules(&w).unique + first;
    assert_eq!(score_at_death(w), expected);
}

#[test]
fn a_unique_killed_by_another_hand_counts_nothing() {
    let mut w = world("showcase");
    run(&mut w, "summon:kobold");
    let kobold = newest(&w, "kobold");
    summon_and_kill(&mut w, "ordgar", Some(kobold));
    assert_eq!(score_at_death(w), 0);
}

#[test]
fn the_first_kill_of_a_type_counts_its_level_and_the_second_nothing() {
    let mut w = world("showcase");
    summon_and_kill(&mut w, "kobold", None);
    summon_and_kill(&mut w, "kobold", None);
    let expected = level_of(&w, "kobold") * rules(&w).first_kill;
    assert!(expected > 0);
    assert_eq!(score_at_death(w), expected);
}

#[test]
fn a_familys_first_kill_counts_its_least_level_and_a_stronger_member_nothing() {
    let mut w = world("showcase");
    let id = |w: &World, n: usize| {
        let first = w
            .content()
            .creature_id("animated_blade")
            .expect("the family");
        let (least, _) = w.content().family_levels(first).expect("a family");
        let members: Vec<&str> = (w.content().creature_defs().iter())
            .filter(|c| {
                w.content()
                    .family_key(w.content().creature_id(&c.id).expect("id"))
                    == "animated_blade"
            })
            .map(|c| c.id.as_str())
            .collect();
        (members[n].to_string(), u32::from(least))
    };
    let (weaker, least) = id(&w, 0);
    let (stronger, _) = id(&w, 1);
    assert!(level_of(&w, &stronger) > least);
    summon_and_kill(&mut w, &stronger, None);
    summon_and_kill(&mut w, &weaker, None);
    let expected = least * rules(&w).first_kill;
    assert_eq!(score_at_death(w), expected);
}

#[test]
fn a_quest_done_counts_once_however_often_it_is_done() {
    let mut w = world("showcase");
    let quest = w.content().quests().first().expect("a quest").id.clone();
    run(&mut w, &format!("quest_done:{quest} quest_done:{quest}"));
    let per = rules(&w).quest;
    assert_eq!(score_at_death(w), per);
}

#[test]
fn an_ending_adds_its_rows_score() {
    let mut w = World::new(crate::test_support::builtin(), "ascmearc", None).expect("a run");
    run(&mut w, "depart");
    let id = w.ending().expect("left by an ending").id.clone();
    let row = w.content().ending(&id).expect("the row").score;
    assert!(row > 0, "the row taken gives points");
    assert_eq!(w.perception().own_score(), Some(row));
}
