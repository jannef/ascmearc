//! Foraging (#547): only those trained in Survival may forage, only in the
//! wild (the overworld's land and its local areas, never water, a town, or a dungeon); a forage
//! takes its time, then finds food by the ground's chance plus Survival, fresh, into the pack;
//! refusals take none; it trains Survival; replays verify.

use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::content::{ContentFiles, Landscape};
use crate::replay::Replay;
use crate::skills::{Effect, SkillId, Trained};
use crate::test_support::last_text as last_message;
use crate::test_support::plain_marks;
use crate::world::*;

/// The built-in content, with Survival earning a mark on every forage when `eager`, and every
/// ground's chance `chance` percent when given.
fn content(eager: bool, chance: Option<u8>) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    if eager {
        files.replace_in_table(
            "skills",
            "{ on = \"forage\", chance = 25 }",
            "{ on = \"forage\", chance = 100 }",
        );
    }
    if let Some(chance) = chance {
        let text = include_str!("../../../../../assets/data/forage.toml");
        let mut out = String::new();
        for line in text.lines() {
            if line.starts_with("chance = ") {
                out.push_str(&format!("chance = {chance}\n"));
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
        files.insert("data/forage.toml", &out);
    }
    Arc::new(Content::load(&files).expect("test content is valid"))
}

fn world(scenario: &str) -> World {
    World::new(content(false, None), scenario, None).expect("world")
}

fn survival(w: &World) -> SkillId {
    w.content().skill_id("survival").expect("Survival")
}

/// The player trained in Survival at `value` (`None`: untrained), and never in Herbalism (a
/// ranger may start with it: its herbs would join the finds).
fn train(w: &mut World, value: Option<u16>) {
    let id = survival(w);
    let herbalism = w.content().skill_id("herbalism").expect("Herbalism");
    let player = w.state.player;
    let mut edit = w.edit_actor(player).expect("player");
    let skills = &mut edit.skills;
    let mut all: Vec<(SkillId, Trained)> = (skills.iter())
        .filter(|(s, _)| *s != id && *s != herbalism)
        .collect();
    if let Some(value) = value {
        all.push((
            id,
            Trained {
                value: u8::try_from(value).unwrap_or(u8::MAX),
                marks: 0,
            },
        ));
    }
    *skills = all.into_iter().collect();
    drop(edit);
}

fn forage_in_menu(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Forage)
        .map(|a| a.unavailable)
}

fn food_count(w: &World) -> u32 {
    let content = w.content();
    (w.state.player().inventory.iter())
        .filter(|s| content.object(s.object).food.is_some())
        .map(|s| s.count)
        .sum()
}

/// The landscape the player forages on, if any.
fn ground(w: &World) -> Option<Landscape> {
    forage_ground(
        w.content(),
        (&w.state.campaign, w.state.seed),
        w.state.current(),
        w.player_pos(),
    )
    .map(|g| g.landscape)
}

#[test]
fn only_those_trained_in_survival_may_forage() {
    let mut w = world("world");
    train(&mut w, None);
    assert_eq!(forage_in_menu(&w), None, "untrained: not in the menu");
    let out = w.apply(&Action::Forage);
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(
        last_message(&w),
        "You do not know how to live off the land."
    );
    train(&mut w, Some(0));
    assert!(forage_in_menu(&w).is_some(), "trained at 0: listed");
    let survival = survival(&w);
    assert!(
        !(w.perception().abilities().iter())
            .any(|a| matches!(a.ability, Ability::Skill(id) if id == survival)),
        "Survival is listed as its use, not as a skill"
    );
    // A ranger is trained in it from the start.
    assert!(forage_in_menu(&world("forest")).is_some());
}

#[test]
fn foraging_is_for_the_wild_only() {
    // A dungeon, a hand-made courtyard: listed, greyed out, refused with no time.
    for scenario in ["showcase", "courtyard", "depths"] {
        let mut w = world(scenario);
        train(&mut w, Some(20));
        assert_eq!(ground(&w), None, "{scenario}");
        assert_eq!(
            forage_in_menu(&w),
            Some(Some(Unavailable::NotHere)),
            "{scenario}"
        );
        let out = w.apply(&Action::Forage);
        assert!(!out.took_turn && out.elapsed.is_zero(), "{scenario}");
        assert_eq!(last_message(&w), "There is nothing to forage here.");
    }
    // A local area forages as its overworld cell: the Thornwood's glade is forest.
    let w = world("forest");
    assert!(
        matches!(ground(&w), Some(Landscape::Forest | Landscape::DenseForest)),
        "{:?}",
        ground(&w)
    );
    assert_eq!(forage_in_menu(&w), Some(None));
    // On the overworld, by the terrain underfoot: a road gives nothing, wild land does.
    let w = world("world");
    let content = w.content().clone();
    let (level, _) = w.ground_truth();
    let mut seen = (false, false);
    for (p, t) in level.terrain.iter() {
        let landscape = content.terrain(*t).landscape;
        let found = forage_ground(&content, (&w.state.campaign, w.state.seed), level, p)
            .map(|g| g.landscape);
        match landscape {
            Some(l) if content.forage().expect("rules").ground(l).is_some() => {
                assert_eq!(found, Some(l), "{p:?}");
                seen.0 = true;
            }
            _ => {
                assert_eq!(found, None, "{p:?}");
                seen.1 = true;
            }
        }
    }
    assert_eq!(seen, (true, true));
    // Water underfoot is never foraged, whatever the area.
    let mut w = world("forest");
    let content = w.content().clone();
    let level = w.state.current_mut();
    let water = (level.terrain.iter())
        .find(|(_, t)| content.terrain(**t).freeze.is_some())
        .map(|(p, _)| p);
    if let Some(p) = water {
        assert!(
            forage_ground(
                &content,
                (&w.state.campaign, w.state.seed),
                w.state.current(),
                p
            )
            .is_none()
        );
    }
}

/// The Thornwood's glade with the player alone in it (no one comes into view to cut a forage
/// short), trained in Survival at `survival` and never in Herbalism.
fn forager(survival: u16) -> World {
    let mut w = world("forest");
    crate::test_support::alone(&mut w);
    train(&mut w, Some(survival));
    w
}

/// The second the forage begun now ends at, when its find is drawn.
fn forage_ends(w: &World) -> u64 {
    let seconds = w.content().forage().expect("rules").seconds;
    w.state.time.seconds() + u64::from(seconds)
}

/// The chance in percent the player's forage here finds food: the ground's and Survival's.
fn food_chance(w: &World) -> u32 {
    let ground = forage_ground(
        w.content(),
        (&w.state.campaign, w.state.seed),
        w.state.current(),
        w.player_pos(),
    )
    .expect("wild");
    let bonus = w.state.player().skill_effect(w.content(), Effect::Forage);
    (i32::from(ground.chance) + bonus)
        .clamp(0, 100)
        .unsigned_abs()
}

/// Rigs the find of the forage begun now (`forage/food/player`, its chance's `below(100)`) to
/// draw `drawn`: the run seed becomes the first under which that draw is so and the forage runs
/// its time (nothing said on the way cuts it short).
fn rig_food(w: &mut World, drawn: u32) {
    rig_forage(w, &[("forage/food/player", drawn)]);
}

/// [`rig_food`] for several of the forage's draws: each label's `below(100)` drawn as given.
fn rig_forage(w: &mut World, draws: &[(&str, u32)]) {
    let (end, start) = (forage_ends(w), w.state.time);
    let seed = (0..100_000u64)
        .find(|&seed| {
            let peeked = (draws.iter())
                .all(|(label, d)| w.state.draws.peek(seed, end, label).below(100) == *d);
            peeked && {
                let mut copy = w.clone();
                copy.reseed(seed);
                copy.apply(&Action::Forage);
                copy.state.time.seconds() == end && copy.state.time > start
            }
        })
        .expect("a seed rigs the forage");
    w.reseed(seed);
}

/// A forager of Survival 0 whose forage begun now finds food (drawn just under its chance).
fn finding() -> World {
    let mut w = forager(0);
    let chance = food_chance(&w);
    rig_food(&mut w, chance - 1);
    w
}

#[test]
fn a_forage_takes_its_time() {
    let mut w = finding();
    let seconds = w.content().forage().expect("rules").seconds;
    let start = w.state.time;
    w.apply(&Action::Forage);
    assert_eq!(
        w.state.time.since(start),
        Duration::seconds(u64::from(seconds))
    );
}

#[test]
fn a_forage_finds_food_on_a_draw_under_its_chance() {
    let mut w = finding();
    let before = food_count(&w);
    w.apply(&Action::Forage);
    assert!(food_count(&w) > before);
}

#[test]
fn a_forage_finds_nothing_on_a_draw_of_its_chance() {
    let mut w = forager(0);
    let chance = food_chance(&w);
    assert!(chance < 100, "a chance that may fail: {chance}");
    rig_food(&mut w, chance);
    let before = food_count(&w);
    w.apply(&Action::Forage);
    assert_eq!(food_count(&w), before);
    assert_eq!(last_message(&w), "You find nothing worth eating.");
}

#[test]
fn a_find_is_told() {
    let mut w = finding();
    w.apply(&Action::Forage);
    assert!(
        last_message(&w).starts_with("You gather "),
        "{}",
        last_message(&w)
    );
}

#[test]
fn a_find_is_one_of_the_grounds_finds_by_its_count() {
    let mut w = finding();
    let before = food_count(&w);
    w.apply(&Action::Forage);
    let ground = forage_ground(
        w.content(),
        (&w.state.campaign, w.state.seed),
        w.state.current(),
        w.player_pos(),
    )
    .expect("wild");
    let got = food_count(&w) - before;
    assert!(
        (1..=ground.count.max().unsigned_abs()).contains(&got),
        "{got}"
    );
}

#[test]
fn food_found_is_fresh() {
    let mut w = finding();
    w.apply(&Action::Forage);
    let ground = forage_ground(
        w.content(),
        (&w.state.campaign, w.state.seed),
        w.state.current(),
        w.player_pos(),
    )
    .expect("wild");
    let made: Vec<_> = (w.state.player().inventory.iter())
        .filter(|s| ground.finds.iter().any(|(o, _)| *o == s.object))
        .map(|s| s.died())
        .collect();
    assert!(made.contains(&Some(w.state.time)), "made as it was found");
}

#[test]
fn a_forage_that_found_nothing_may_be_tried_again_at_once() {
    let mut w = forager(0);
    let chance = food_chance(&w);
    rig_food(&mut w, chance);
    w.apply(&Action::Forage);
    let out = w.apply(&Action::Forage);
    assert!(out.took_turn && !out.elapsed.is_zero());
}

#[test]
fn survival_adds_its_forage_effect_to_the_grounds_chance() {
    // The draw a master finds food on, just under the ground's chance and their Survival's.
    let mut master = forager(100);
    let chance = food_chance(&master);
    assert!(chance < 100, "{chance}");
    rig_food(&mut master, chance - 1);
    let before = food_count(&master);
    master.apply(&Action::Forage);
    assert!(food_count(&master) > before, "found");
}

#[test]
fn without_survivals_effect_the_masters_draw_finds_nothing() {
    let drawn = food_chance(&forager(100)) - 1;
    let mut novice = forager(0);
    assert!(
        food_chance(&novice) <= drawn,
        "Survival 100 adds to the chance"
    );
    rig_food(&mut novice, drawn);
    let before = food_count(&novice);
    novice.apply(&Action::Forage);
    assert_eq!(food_count(&novice), before);
}

#[test]
fn a_forage_trains_survival() {
    let mut w = World::new(content(true, None), "forest", None).expect("world");
    plain_marks(&mut w);
    train(&mut w, Some(10));
    let marks = |w: &World| w.state.player().skills.get(survival(w)).map(|t| t.marks);
    assert_eq!(marks(&w), Some(0));
    w.apply(&Action::Forage);
    assert_eq!(marks(&w), Some(1));
    // A refused forage trains nothing.
    let mut w = World::new(content(true, None), "showcase", None).expect("world");
    train(&mut w, Some(10));
    w.apply(&Action::Forage);
    assert_eq!(marks(&w), Some(0));
}

#[test]
fn forage_replays_verify() {
    let content = content(false, None);
    let mut w = World::new(content.clone(), "forest", None).expect("world");
    let mut replay = Replay::new(&w);
    for action in parse_actions("forage forage move:N forage").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let (verified, divergence) = replay.play(content).expect("replays");
    assert_eq!(divergence, None);
    assert_eq!(verified.state_hash(), w.state_hash());
}

/// The player trained in Herbalism at `value` too.
fn train_herbalism(w: &mut World, value: u16) {
    let id = w.content().skill_id("herbalism").expect("Herbalism");
    w.edit_player().skills.add(id, value.into());
}

fn herbs_found(w: &World) -> usize {
    (w.messages().iter())
        .filter(|m| m.text.starts_with("Your eye for herbs finds "))
        .count()
}

/// A forager of Survival 0 and Herbalism 200 whose forage begun now finds food, its herb's draw
/// (`forage/herbs/player`, Herbalism's chance's `below(100)`) rigged to `drawn` (`None`: just
/// under the chance); the world and the herbs any ground may give.
fn herbalist(drawn: Option<u32>) -> (World, Vec<crate::content::ObjectId>) {
    let mut w = forager(0);
    train_herbalism(&mut w, 200);
    let herbs = w.state.player().skill_effect(w.content(), Effect::Herbs);
    let herbs = u32::try_from(herbs.clamp(1, 100)).expect("a percent");
    let drawn = drawn.unwrap_or(herbs - 1);
    let food = food_chance(&w) - 1;
    rig_forage(
        &mut w,
        &[("forage/food/player", food), ("forage/herbs/player", drawn)],
    );
    let rules = w.content().forage().expect("forage.toml");
    let all = (rules.grounds.iter())
        .flat_map(|g| g.herbs.iter().map(|(o, _)| *o))
        .collect();
    (w, all)
}

fn roots(w: &World, herbs: &[crate::content::ObjectId]) -> u32 {
    (w.state.player().inventory.iter())
        .filter(|s| herbs.contains(&s.object))
        .map(|s| s.count)
        .sum()
}

#[test]
fn a_herbalists_find_brings_a_herb_on_a_draw_under_herbalisms_chance() {
    let (mut w, herbs) = herbalist(None);
    let before = roots(&w, &herbs);
    w.apply(&Action::Forage);
    assert_eq!(herbs_found(&w), 1);
    assert!(roots(&w, &herbs) > before, "the herb is in the pack");
}

#[test]
fn a_herbalists_find_brings_no_herb_on_a_draw_of_herbalisms_chance() {
    let herbs = {
        let (w, _) = herbalist(Some(0));
        w.state.player().skill_effect(w.content(), Effect::Herbs)
    };
    assert!(herbs < 100, "a chance that may fail: {herbs}");
    let (mut w, _) = herbalist(Some(herbs.unsigned_abs()));
    w.apply(&Action::Forage);
    assert_eq!(herbs_found(&w), 0);
}

#[test]
fn a_forage_without_herbalism_draws_as_before() {
    // The same forages with and without the `herbs` lists: one untrained in Herbalism draws
    // nothing more, so the runs hash alike.
    let with = content(false, None);
    let text = include_str!("../../../../../assets/data/forage.toml");
    // Every `herbs = [...]`, on one line or several, left out.
    let mut bare = String::new();
    let mut skipping = false;
    for line in text.lines() {
        if line.starts_with("herbs = ") {
            skipping = !line.ends_with(']');
            continue;
        }
        if skipping {
            skipping = line != "]";
            continue;
        }
        bare.push_str(line);
        bare.push('\n');
    }
    assert_ne!(bare, text);
    let mut files = ContentFiles::builtin();
    files.insert("data/forage.toml", &bare);
    let without = Arc::new(Content::load(&files).expect("valid"));
    for seed in 0..10 {
        let run = |content: &Arc<Content>, herbalist: bool| {
            let mut w = World::new(content.clone(), "forest", Some(seed)).expect("world");
            train(&mut w, Some(100));
            if herbalist {
                train_herbalism(&mut w, 200);
            }
            for _ in 0..4 {
                w.apply(&Action::Forage);
            }
            (w.state_hash(), herbs_found(&w))
        };
        assert_eq!(run(&with, false), run(&without, false), "seed {seed}");
        // A herbalist on ground with no herbs draws nothing more either.
        assert_eq!(run(&without, true).1, 0);
    }
}

#[test]
fn a_forage_marks_herbalism_now_and_then() {
    let mut w = World::new(content(true, None), "forest", None).expect("world");
    plain_marks(&mut w);
    train(&mut w, Some(10));
    train_herbalism(&mut w, 10);
    let id = w.content().skill_id("herbalism").expect("Herbalism");
    let marks = |w: &World| w.state.player().skills.get(id).map(|t| t.marks);
    w.apply(&Action::Forage);
    assert_eq!(marks(&w), Some(1), "eager: every forage marks");
}
