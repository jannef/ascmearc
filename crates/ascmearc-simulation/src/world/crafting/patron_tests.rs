//! The craftsperson's patron (`world/crafting/patron.rs`, the craftsperson design §7.4): placed in
//! Cēaptūn as the ability comes at level 12, of the player's race; the pool; the offer and the
//! stock advanced; the log; the hand-in, plain and waiting; the next at once; the death; a save.

use super::patron;
use crate::character::CharacterSpec;
use crate::magic::worked::Quality;
use crate::test_support::{
    CONTENT, Scene, carried, english_of, level_to_spent, quest_log, replays_and_saves, run as act,
    scene, texts, times_said_part, trained,
};
use crate::world::*;

/// A run in Cēaptūn as `character`, with its kit.
fn run(character: &str) -> World {
    let spec: CharacterSpec = character.parse().expect("a character");
    World::start_run(CONTENT.clone(), "ceaptun", None, Some(&spec), None, true)
        .expect("a run in Cēaptūn")
}

/// What the patron said last.
fn spoke(world: &World) -> String {
    (texts(world).into_iter().rev())
        .find(|m| m.starts_with("Your patron says: "))
        .unwrap_or_default()
}

fn the_patron(world: &World) -> Option<&Actor> {
    let content = world.content();
    (world.state.actors.values()).find(|a| {
        content
            .dialogue_of(a.creature, a.rare().npc.as_deref())
            .is_some_and(|d| content.dialogue(d).patron.is_some())
    })
}

/// A craftsperson with a patron east of them.
fn parlour() -> Scene {
    scene("####\n#@p#\n####")
        .in_campaign("ascmearc")
        .legend('p', "creature = \"patron\", npc = \"patron\"")
        .character("human,craftsperson")
        .kit()
}

/// The craftsperson of [`parlour`], trained in Metalcraft alone, at 40.
fn at_the_patron() -> World {
    let mut w = parlour().world();
    w.edit_player().skills = Default::default();
    trained(&mut w, "metalcraft", Some(40));
    w
}

/// The open commission's object id.
fn work(w: &World) -> ObjectId {
    let open = w.state.patron.open.as_ref().expect("a commission open");
    let recipe = CONTENT.recipe(CONTENT.recipes().id(&open.recipe).expect("a recipe"));
    recipe.result.as_ref().expect("a result").object
}

/// Gives the player one of `object`, worked to `quality` (or plain).
fn give(w: &mut World, object: ObjectId, quality: Option<Quality>) {
    let mut stack = Stack::new(object, 1);
    if let Some(worked) = quality.and_then(|q| q.worked(CONTENT.object(object))) {
        stack.set_worked(worked);
    }
    let content = w.content.clone();
    w.edit_player().inventory.add(stack, &content);
}

#[test]
fn a_patron_of_the_players_race_comes_to_town_once_with_the_ability() {
    for (character, npc) in [
        ("human,craftsperson", Some("patron")),
        ("dwarf,craftsperson", Some("patron_dwarf")),
        // The ability is the craftsperson's.
        ("human,merchant", None),
    ] {
        let mut w = run(character);
        assert!(the_patron(&w).is_none(), "{character}: not from the start");
        level_to_spent(&mut w, 12);
        let holds = w.state.player().rare().talents.has("patron");
        assert_eq!(holds, npc.is_some(), "{character}");
        let came = the_patron(&w);
        assert_eq!(
            came.and_then(|p| p.rare().npc.as_deref()),
            npc,
            "{character}"
        );
        let Some(patron) = came else { continue };
        assert_eq!(patron.level.as_str(), "ceaptun");
        assert_eq!(w.called(patron), "your patron");
        // Never twice: more levels place no second one.
        level_to_spent(&mut w, 14);
        let patrons = (w.state.actors.values()).filter(|a| a.rare().npc.as_deref() == npc);
        assert_eq!(patrons.count(), 1, "{character}");
    }
}

#[test]
fn the_pool_is_every_graded_one_off_recipe_within_the_players_trades() {
    let w = at_the_patron();
    let pool: Vec<&str> = (patron::pool(&CONTENT, w.state.player()).into_iter())
        .map(|r| CONTENT.recipe(r).id.as_str())
        .collect();
    assert!(pool.contains(&"long_sword"), "{pool:?}");
    assert!(pool.contains(&"dagger"), "{pool:?}");
    // Counted goods, tools without a grade, built-in recipes, and anything beyond the skill
    // are never asked for.
    for never in [
        "arrowheads",
        "lantern",
        "smelt",
        "temper",
        "cut",
        "set",
        "gold_ring",
    ] {
        assert!(!pool.contains(&never), "{never} in {pool:?}");
    }
    for &id in &pool {
        let recipe = CONTENT.recipe(CONTENT.recipes().id(id).expect("a recipe"));
        let value = w.state.player().skills.value(recipe.skill);
        assert!(value.is_some_and(|v| v >= recipe.from), "{id}");
    }
}

#[test]
fn the_long_sword_advance_is_its_blades_steel() {
    let recipe = CONTENT.recipe(CONTENT.recipes().id("long_sword").expect("a recipe"));
    let stock = patron::advance(&CONTENT, recipe);
    let names: Vec<String> = (stock.iter())
        .map(|s| format!("{} {}", s.count, s.names(&CONTENT).0))
        .collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].contains("steel"), "{names:?}");
    // No gem: the ornament is the maker's.
    assert!(stock.iter().all(|s| s.gem(&CONTENT).is_none()));
}

#[test]
fn a_commission_is_offered_with_the_stock_for_it() {
    let mut w = at_the_patron();
    let before = w.state.player().inventory.len();
    act(&mut w, "chat:E");
    assert!(
        spoke(&w).contains("Fine or better. Do take"),
        "{}",
        spoke(&w)
    );
    assert_eq!(w.state.patron.taken, 1);
    assert_eq!(times_said_part(&w, "You receive "), 1);
    assert!(w.state.player().inventory.len() > before, "the stock");
}

/// In the log, active, a commission by its keys (the work, the patron, their words), which
/// reads the same once loaded; no quest record of it.
#[test]
fn an_open_commission_is_in_the_log_and_reads_the_same_loaded() {
    let mut w = at_the_patron();
    act(&mut w, "chat:E");
    let logged = |w: &World| {
        let log = quest_log(w).into_iter();
        log.filter(|q| q.kind.id() == "commission")
            .collect::<Vec<_>>()
    };
    let log = logged(&w);
    assert_eq!(log.len(), 1);
    let open = &log[0];
    assert!(open.active);
    assert_eq!(open.giver, "your patron");
    assert_eq!(open.status, "Not made yet.");
    let asked = "Your patron wants you to bring them a Fine ";
    assert!(open.objective.starts_with(asked), "{}", open.objective);
    assert!(open.name.starts_with("Commission: a"), "{}", open.name);
    assert!(open.offer.contains("Fine or better"), "{}", open.offer);
    assert!(w.state.quests.records().next().is_none());
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    let said = |w: &World| {
        let q = &logged(w)[0];
        [&q.name, &q.giver, &q.offer, &q.objective].map(String::clone)
    };
    assert_eq!(said(&loaded), said(&w));
}

#[test]
fn nothing_made_or_a_plain_one_leaves_the_commission_open() {
    let mut w = at_the_patron();
    act(&mut w, "chat:E");
    let object = work(&w);
    act(&mut w, "chat:E");
    assert!(
        spoke(&w).contains("The stock I gave you was for"),
        "{}",
        spoke(&w)
    );
    give(&mut w, object, None);
    act(&mut w, "chat:E");
    let plain = "and no more. I asked for Fine work";
    assert!(spoke(&w).contains(plain), "{}", spoke(&w));
    assert!(w.state.patron.open.is_some());
    assert_eq!(carried(&w, &CONTENT.object(object).id), 1, "kept");
}

#[test]
fn a_fine_one_is_taken_and_paid_its_worth_and_the_next_is_offered() {
    let mut w = at_the_patron();
    act(&mut w, "chat:E");
    let object = work(&w);
    give(&mut w, object, None);
    give(&mut w, object, Some(Quality::Fine));
    let fine = w.state.player().inventory.last().expect("the fine one");
    let worth = u32::try_from(fine.value(&CONTENT)).expect("worth");
    let status = w.perception().commission().expect("open").status;
    assert_eq!(english_of(&CONTENT, &status), "Return to your patron.");
    let coins = carried(&w, "gold_coin");
    act(&mut w, "chat:E");
    let paid = format!("{worth} gold, as agreed");
    assert!(spoke(&w).contains(&paid), "{}", spoke(&w));
    assert_eq!(carried(&w, "gold_coin"), coins + worth);
    let left = carried(&w, &CONTENT.object(object).id);
    assert_eq!(left, 1, "the plain one kept");
    assert!(w.perception().commission().is_none());
    assert!(w.state.quests.records().next().is_none(), "no quest");
    // The next at once.
    act(&mut w, "chat:E");
    assert!(spoke(&w).contains("Fine or better"), "{}", spoke(&w));
    assert_eq!(w.state.patron.taken, 2);
}

#[test]
fn a_fine_one_the_player_is_wed_to_is_not_taken() {
    let mut w = at_the_patron();
    act(&mut w, "chat:E");
    let open = w.state.patron.open.as_mut().expect("a commission open");
    open.recipe = "long_sword".into();
    let object = work(&w);
    give(&mut w, object, Some(Quality::Fine));
    let at = (w.state.player().inventory.iter()).position(|s| s.object == object);
    let at = crate::action::position_text(at.expect("the sword"));
    act(
        &mut w,
        &format!("equip:main_hand:{at} gift:wed_to_the_blade chat:E"),
    );
    assert!(w.state.patron.open.is_some());
    assert_eq!(carried(&w, "long_sword"), 1);
}

#[test]
fn a_patron_has_no_work_for_one_who_knows_no_craft() {
    let mut w = at_the_patron();
    w.edit_player().skills = Default::default();
    act(&mut w, "chat:E");
    assert!(spoke(&w).contains("worth hiring, my dear"), "{}", spoke(&w));
    assert!(w.state.patron.is_empty());
}

#[test]
fn the_patrons_death_drops_the_commission() {
    let mut w = at_the_patron();
    act(&mut w, "chat:E");
    assert!(w.state.patron.open.is_some());
    let id = the_patron(&w).expect("a patron").id;
    w.patron_dies(id);
    assert!(w.state.patron.open.is_none());
    let line = "With your patron dead, the commission is off.";
    assert_eq!(times_said_part(&w, line), 1);
}

#[test]
fn a_commission_replays_and_is_saved() {
    let actions = "chat:E chat:E wait";
    let (w, _) = replays_and_saves(parlour().world(), actions);
    assert!(w.state.patron.open.is_some(), "{:?}", texts(&w));
}
