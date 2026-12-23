//! Food rotting in the world: its stages by age, rotting away from a pack at
//! the exact moment however the time is cut (the player's, told; a creature's, silently, and
//! frozen on another level), piles cleaned as they are perceived, stacks keeping the oldest age,
//! eating rotten food of any kind, shops and rotten food, the dev dump, saves, and replays.

use crate::action::{Meal, Positions};
use crate::object::Stack;
use crate::rot::{self, Stage as Age};
use crate::test_support::{Scene, object, replays_and_saves, run, scene, texts, times_said};
use crate::world::*;

/// Food underfoot (two loaves of bread on top, keeping five days and lasting ten; a food
/// ration, keeping a month), and stairs down to a cellar: apples on the floor (keeping two weeks,
/// lasting four), and a kobold who fights no one, carrying a loaf of bread. The player burns a
/// point of nutrition a day (so rests of weeks never starve them).
fn place() -> Scene {
    let cellar = (scene("#######\n#<a..k#\n#######").level("ambient = [200, 200, 200, 0]"))
        .legend('<', "terrain = \"stairs_up\", to = \"scene\"")
        .legend('a', "objects = [\"apple*2\"]")
        .legend(
            'k',
            "creature = \"kobold\", faction = \"peaceful\", carry = [\"bread\"]",
        );
    (scene("#########\n#@.....>#\n#########").level("ambient = [200, 200, 200, 0]"))
        .legend('@', "objects = [\"bread*2\", \"ration\"]")
        .legend('>', "terrain = \"stairs_down\", to = \"cellar\"")
        .also("cellar", cellar)
        // In the showcase, for its gardener's quest.
        .file(
            "campaigns/showcase/scenarios/larder.toml",
            "name = \"larder\"\nstart_level = \"scene\"\nhp = 1000\n",
        )
        .edit("hunger", "burn_seconds = 60", "burn_seconds = 86400")
}

/// The bread's shelf life: it keeps five days and lasts ten.
const KEEPS: u64 = 5 * 24;
const LASTS: u64 = 10 * 24;

fn content() -> Arc<Content> {
    // Nobody's stats rise, which would stop a rest where they do.
    place().without_stat_training().content()
}

fn larder(content: &Arc<Content>) -> World {
    World::new(content.clone(), "larder", None).expect("world")
}

fn hours(h: u64) -> Duration {
    Duration::hours(h)
}

/// The stack of `id` in `stacks`, if any.
fn find<'a>(w: &World, stacks: &'a [Stack], id: &str) -> Option<&'a Stack> {
    let o = object(w, id);
    stacks.iter().find(|s| s.object == o)
}

fn underfoot(w: &World) -> Vec<Stack> {
    w.state.current().objects_at(w.player_pos()).to_vec()
}

#[test]
fn food_is_made_as_it_comes_into_the_world_and_ages_from_then() {
    let content = content();
    let mut w = larder(&content);
    let start = w.time();
    let bread = find(&w, &underfoot(&w), "bread").cloned().expect("bread");
    assert_eq!(bread.died(), Some(start), "made as the level was");
    assert!(bread.is_valid_for(&content));
    // Only food knows its age (and the dagger of a fixture does not).
    let stage = |w: &World, id: &str| w.stage(find(w, &underfoot(w), id).expect(id));
    assert_eq!(stage(&w, "bread"), Some(Age::Fresh));
    run(&mut w, "skip:59h");
    assert_eq!(stage(&w, "bread"), Some(Age::Fresh));
    run(&mut w, "skip:1h");
    assert_eq!(stage(&w, "bread"), Some(Age::Old), "past half of five days");
    run(&mut w, "skip:60h");
    assert_eq!(stage(&w, "bread"), Some(Age::Rotten));
    assert_eq!(
        stage(&w, "ration"),
        Some(Age::Fresh),
        "a ration keeps a month"
    );
    run(&mut w, "skip:119h");
    assert_eq!(stage(&w, "bread"), Some(Age::Rotten));
    // Ten days on it has rotted away, gone from the floor as it is perceived.
    run(&mut w, "skip:1h");
    assert!(find(&w, &underfoot(&w), "bread").is_none(), "gone");
    assert!(find(&w, &underfoot(&w), "ration").is_some());
}

/// A larder world in which the player has picked up the bread and the ration, and how long
/// from then until the bread rots away.
fn carrying() -> (World, u64) {
    let mut w = larder(&content());
    let start = w.time();
    run(&mut w, "pickup");
    let bread = find(&w, &w.state.player().inventory, "bread").expect("carried");
    assert_eq!(bread.count, 2);
    let gone = rot::gone_at(w.content(), bread).expect("it rots");
    assert_eq!(gone, start + hours(LASTS));
    let left = gone.since(w.time()).as_seconds();
    (w, left)
}

#[test]
fn food_in_the_pack_rots_away_at_its_moment_however_the_time_is_cut() {
    const LOST: &str = "Your 2 loaves of bread have rotted away.";
    let (at_once, left) = carrying();
    let (player, start) = (at_once.state.player, at_once.time());
    let total = left + 3600;
    let pass = |w: &mut World, cuts: &[u64]| {
        let mut passed = 0;
        for &cut in cuts.iter().chain([&(total - cuts.iter().sum::<u64>())]) {
            w.pass_time(
                std::iter::once(player),
                start + Duration::seconds(passed),
                cut,
                &mut Vec::new(),
            );
            passed += cut;
        }
    };
    let mut worlds = Vec::new();
    for cuts in [
        vec![],
        vec![3599; usize::try_from(left / 3599).unwrap()],
        vec![left],
        vec![left - 1, 1],
        vec![left - 7, 6, 1],
    ] {
        let (mut w, _) = carrying();
        pass(&mut w, &cuts);
        worlds.push(w);
    }
    for w in &worlds {
        let inventory = &w.state.player().inventory;
        assert!(find(w, inventory, "bread").is_none(), "rotted away");
        assert!(find(w, inventory, "ration").is_some(), "a ration keeps");
        assert_eq!(times_said(w, LOST), 1, "{:#?}", texts(w));
        assert_eq!(inventory, &worlds[0].state.player().inventory);
        assert_eq!(
            w.state.player().rare().satiation,
            worlds[0].state.player().rare().satiation
        );
    }
    // Up to the second before, it is there; at that second it is gone.
    let (mut w, left) = carrying();
    w.pass_time(std::iter::once(player), start, left - 1, &mut Vec::new());
    assert!(find(&w, &w.state.player().inventory, "bread").is_some());
    assert_eq!(times_said(&w, LOST), 0);
    let at = start + Duration::seconds(left - 1);
    w.pass_time(std::iter::once(player), at, 1, &mut Vec::new());
    assert!(find(&w, &w.state.player().inventory, "bread").is_none());
    assert_eq!(times_said(&w, LOST), 1);
}

#[test]
fn rests_of_any_length_lose_the_food_at_the_same_moment_without_being_stopped() {
    const LOST: &str = "Your 2 loaves of bread have rotted away.";
    let rested = |rest: u64| {
        let (mut w, _) = carrying();
        let end = w.time() + hours(241);
        while w.time() < end {
            w.rest_until(end.min(w.time() + hours(rest)), &mut Vec::new());
        }
        w
    };
    // Ten days and an hour, cut three ways.
    let worlds = [rested(24), rested(16), rested(7)];
    let turn = |w: &World| {
        let log = w.messages();
        let lost = (log.iter()).find(|m| m.text == LOST);
        lost.map(|m| m.turn).expect("told")
    };
    for w in &worlds {
        assert_eq!(w.time(), worlds[0].time());
        assert!(find(w, &w.state.player().inventory, "bread").is_none());
        assert_eq!(times_said(w, LOST), 1);
        // Each turn of a rest is six seconds, so the turn it was told on is its moment.
        assert_eq!(turn(w), turn(&worlds[0]));
        // The note did not stop the rest: every rest ran to its end.
        assert!(!texts(w).iter().any(|t| t.contains("You stop resting")));
    }
}

/// Food a quest asks for never rots away from the player's pack (`untakeable.rs`): it
/// stays, rotten, and no step of time ends at it.
#[test]
fn a_quests_food_never_rots_away_from_the_pack() {
    // The showcase gardener's quest asks for bread in place of apples.
    let content = place()
        .edit("quests", "target = \"apple\"", "target = \"bread\"")
        .content();
    let mut w = larder(&content);
    run(&mut w, "pickup");
    assert!(w.quest_objects().contains(&object(&w, "bread")));
    let (player, from, seconds) = (w.state.player, w.time(), LASTS * 3600 * 2);
    w.pass_time(std::iter::once(player), from, seconds, &mut Vec::new());
    let later = from + Duration::seconds(seconds);
    let bread = find(&w, &w.state.player().inventory, "bread").expect("kept");
    assert_eq!(bread.count, 2);
    assert_eq!(rot::stage(w.content(), bread, later), Some(Age::Gone));
    assert_eq!(
        times_said(&w, "Your 2 loaves of bread have rotted away."),
        0
    );
    let kept = w.quest_objects();
    let inventory = &w.state.player().inventory;
    assert_eq!(
        crate::world::health::rot::until_rots(inventory, w.content(), later, kept),
        rot::gone_at(
            w.content(),
            find(&w, inventory, "ration").expect("a ration")
        )
        .map(|at| at.since(later).as_seconds()),
        "only the ration's moment is waited for"
    );
}

/// Nor from the floor: a quest's food dropped lies there, rotten, to be picked up again,
/// while other food beside it rots away.
#[test]
fn a_quests_food_never_rots_away_from_the_floor() {
    let content = place()
        .edit("quests", "target = \"apple\"", "target = \"bread\"")
        .content();
    let mut w = larder(&content);
    run(&mut w, "pickup");
    let bread = object(&w, "bread");
    let at = (w.state.player().inventory.iter())
        .position(|s| s.object == bread)
        .expect("bread carried");
    let letter = crate::action::letter(at).expect("a letter");
    run(&mut w, &format!("drop:{letter}"));
    assert!(find(&w, &underfoot(&w), "bread").is_some(), "dropped");
    // Past the bread's ten days: still lying there, rotten.
    run(&mut w, "skip:24h*11");
    let pile = underfoot(&w);
    let lying = find(&w, &pile, "bread").expect("still lying there");
    assert_eq!(lying.count, 2);
    assert_eq!(w.stage(lying), Some(Age::Gone));
    run(&mut w, "pickup");
    assert!(
        find(&w, &w.state.player().inventory, "bread").is_some(),
        "picked up again"
    );
}

#[test]
fn stacks_of_food_keep_the_oldest_age_when_they_join() {
    let (mut w, _) = carrying();
    let made = find(&w, &w.state.player().inventory, "bread")
        .unwrap()
        .died();
    run(&mut w, "skip:100h");
    // A fresh loaf lies underfoot; picked up, it joins the old ones, which keep their age.
    let bread = object(&w, "bread");
    let mut fresh = Stack::one(bread);
    fresh.set_died(Some(w.time()));
    let here = w.player_pos();
    w.state.current_mut().set_pile(here, vec![fresh]);
    run(&mut w, "pickup");
    let inventory = w.state.player().inventory.clone();
    let stacks: Vec<&Stack> = inventory.iter().filter(|s| s.object == bread).collect();
    assert_eq!(stacks.len(), 1, "one stack, not one per age");
    assert_eq!((stacks[0].count, stacks[0].died()), (3, made));
    // Dropping some takes the age along.
    let letter = inventory.iter().position(|s| s.object == bread).unwrap();
    let c = crate::action::letter(letter).unwrap();
    run(&mut w, &format!("drop:{c}"));
    assert_eq!(find(&w, &underfoot(&w), "bread").unwrap().died(), made);
}

#[test]
fn rotted_food_leaves_the_piles_of_other_levels_when_the_player_comes() {
    // The showcase gardener's quest asks for a dagger in place of apples: a quest's apples would
    // never rot away.
    let content = place()
        .edit("quests", "target = \"apple\"", "target = \"dagger\"")
        .content();
    let mut w = larder(&content);
    run(&mut w, "move:E*6");
    let arrived = w.time();
    run(&mut w, "descend");
    assert_eq!(w.state.current().id(), "cellar");
    let apples_at = Pos::new(2, 1);
    let apples = |w: &World| {
        let cellar = &w.state.levels["cellar"];
        find(w, cellar.objects_at(apples_at), "apple").cloned()
    };
    assert_eq!(
        apples(&w).unwrap().died(),
        Some(arrived),
        "made as the cellar was"
    );
    run(&mut w, "ascend");
    // Four weeks and more later, the cellar's apples have rotted away, but nobody has looked.
    run(&mut w, "skip:24h*29");
    assert!(apples(&w).is_some(), "lying where nobody perceives them");
    run(&mut w, "descend");
    assert!(apples(&w).is_none(), "gone as the player arrives");
}

#[test]
fn creatures_lose_their_food_at_its_moment_and_only_while_they_live_through_time() {
    let content = content();
    let mut w = larder(&content);
    run(&mut w, "move:E*6 descend");
    let kobold = (w.state.actors.values())
        .find(|a| a.level == "cellar" && a.id != w.state.player)
        .map(|a| a.id)
        .expect("the kobold");
    let carries_bread = |w: &World| find(w, &w.state.actors[&kobold].inventory, "bread").is_some();
    assert!(carries_bread(&w));
    // Away on another level, the kobold is frozen: its bread rots away only once it lives
    // through time again, in the turn the player arrives.
    run(&mut w, "ascend rest*264");
    assert!(carries_bread(&w), "frozen on the cellar");
    run(&mut w, "descend");
    assert!(!carries_bread(&w));
    assert!(
        !texts(&w).iter().any(|t| t.contains("rotted away")),
        "nobody is told of a creature's food"
    );
    // Beside the player, it goes at its moment.
    let mut w = larder(&content);
    run(&mut w, "move:E*6");
    let made = w.time();
    run(&mut w, "descend");
    run(&mut w, &format!("rest*{}", LASTS - 1));
    assert!(carries_bread(&w));
    let until = (made + hours(LASTS)).since(w.time());
    w.rest_until(w.time() + until, &mut Vec::new());
    assert_eq!(w.time(), made + hours(LASTS));
    assert!(!carries_bread(&w));
}

/// Old bread (three days of five) is eaten as fresh.
#[test]
fn old_food_is_eaten_as_fresh() {
    let content = content();
    let mut w = larder(&content);
    run(&mut w, &format!("skip:{}h", KEEPS - 48));
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert_eq!(times_said(&w, "You eat the loaf of bread."), 1);
    assert!(!texts(&w).iter().any(|t| t.contains("rotten")));
}

/// Rotten bread kept down, its grave rot check (`disease/expose/player`, drawn as the meal ends)
/// rigged to fail by one (`caught`) or be made at its edge: whether the eater caught it.
fn rotten_bread_exposes(caught: bool) -> bool {
    let content = (place().edit("hunger", "[rotten]\nvomit = 50", "[rotten]\nvomit = 0")).content();
    let rot = content.disease_id("grave_rot").expect("grave rot");
    let mut w = larder(&content);
    run(&mut w, &format!("skip:{KEEPS}h"));
    let def = content.disease(rot);
    let modifier = w.disease_modifier(w.state.player(), def.check);
    let mut meal = w.clone();
    meal.apply(&Action::Eat(Meal::Floor(0)));
    let ends = meal.time().seconds();
    let label = "disease/expose/player";
    crate::test_support::rig_check_at(&mut w, ends, label, (modifier, def.difficulty), !caught);
    w.apply(&Action::Eat(Meal::Floor(0)));
    w.state.player().rare().diseases.has(rot)
}

/// Kept down, rotten bread exposes the eater to grave rot as a rotten corpse does.
#[test]
fn rotten_food_kept_down_gives_grave_rot_when_the_check_fails() {
    assert!(rotten_bread_exposes(true));
}

#[test]
fn rotten_food_kept_down_gives_nothing_when_the_check_is_made() {
    assert!(!rotten_bread_exposes(false));
}

/// The dev dump (truth) names each food's stage; the player's pack, the same names whatever the
/// age. The carried bread's age set past its keeping, not rested out.
fn carrying_rotten_bread() -> World {
    let content = crate::test_support::builtin();
    let (mut w, _) = carrying();
    let bread = object(&w, "bread");
    let made = GameTime::from_seconds(w.time().seconds() - KEEPS * 3600);
    w.edit_player().inventory.edit_stacks(&content, |pack| {
        for stack in pack {
            if stack.object == bread {
                stack.set_died(Some(made));
            }
        }
    });
    w.perceive(&mut Vec::new());
    w
}

#[test]
fn the_dev_dump_shows_the_stage_of_food() {
    let w = carrying_rotten_bread();
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Actors);
    assert!(
        rows.iter()
            .any(|r| r.starts_with("food bread*2 carried by 0: made ") && r.ends_with(", rotten")),
        "{rows:#?}"
    );
    assert!(
        rows.iter()
            .any(|r| r.starts_with("food ration carried by 0") && r.ends_with("fresh"))
    );
}

#[test]
fn the_player_sees_food_by_its_name_whatever_its_age() {
    let w = carrying_rotten_bread();
    let view = w.perception();
    let names: Vec<String> = (view.inventory().iter())
        .map(|s| s.describe(w.content()))
        .collect();
    assert_eq!(names, ["2 loaves of bread", "a food ration"]);
}

/// The ages are saved, and the food goes when it would have.
#[test]
fn food_ages_replay_and_are_saved() {
    let half = LASTS / 2;
    let actions = format!("pickup skip:{half}h wait skip:{half}h wait");
    let (_, loaded) = replays_and_saves(larder(&content()), &actions);
    let gone = "Your 2 loaves of bread have rotted away.";
    assert_eq!(times_said(&loaded, gone), 1);
}

/// Food that does not know its age is no valid save.
#[test]
fn food_without_its_age_is_no_valid_save() {
    let content = content();
    let mut broken = larder(&content);
    let bread = object(&broken, "bread");
    (broken.edit_player().inventory).push(Stack::one(bread), &content);
    assert!(crate::save::decode(&crate::save::encode(&broken), content.clone()).is_err());
}
/// Where the shop's dried meat lies.
const MEAT_AT: Pos = Pos::new(3, 1);

/// The player in Grimbold's store, on the dried meat for sale; `rotten`, it is two months and a
/// day old. The meat as it lies.
fn in_the_store(rotten: bool) -> (World, Stack) {
    let shop = "[[shop]]\nkind = \"general_store\"\nkeeper = \"Grimbold\"\n\
                area = [1, 1, 3, 2]\npost = [1, 1]\n";
    let mut w = (scene("#######\n#..@#.#\n#...'.#\n#######").level(shop))
        .legend('\'', "terrain = \"door_open\"")
        .legend('@', "objects = [\"dried_meat*6\"]")
        .world();
    let pile = w.state.current().objects_at(MEAT_AT);
    let mut meat = find(&w, pile, "dried_meat").cloned().expect("the meat");
    if rotten {
        let made = w.time().seconds() - 61 * 24 * 3600;
        meat.set_died(Some(GameTime::from_seconds(made)));
        w.state.current_mut().set_pile(MEAT_AT, vec![meat.clone()]);
    }
    w.perceive(&mut Vec::new());
    (w, meat)
}

fn asked(w: &World, s: &Stack) -> Option<u32> {
    w.perception().shop_here().and_then(|v| v.price(s))
}

#[test]
fn fresh_food_is_for_sale() {
    let (w, meat) = in_the_store(false);
    assert!(asked(&w, &meat).is_some());
}

#[test]
fn rotten_food_is_not_for_sale() {
    let (w, meat) = in_the_store(true);
    assert_eq!(asked(&w, &meat), None);
}

/// Not for sale, it is free to take: nothing is owed for it.
#[test]
fn rotten_food_taken_in_a_shop_is_owed_nothing() {
    let (mut w, _) = in_the_store(true);
    run(&mut w, "pickup");
    assert!(find(&w, &w.state.player().inventory, "dried_meat").is_some());
    assert!(w.state.current().shops[0].unpaid.is_empty());
}

/// [`in_the_store`] with the meat in the player's pack instead, rotten or not: its place there.
fn carried_in_the_store(rotten: bool) -> (World, usize) {
    let content = crate::test_support::builtin();
    let (mut w, meat) = in_the_store(rotten);
    w.state.current_mut().set_pile(MEAT_AT, Vec::new());
    let at = w.edit_player().inventory.push(meat, &content);
    w.perceive(&mut Vec::new());
    (w, at)
}

#[test]
fn a_shopkeeper_buys_no_rotten_food() {
    let (mut w, at) = carried_in_the_store(true);
    assert_eq!(w.perception().sale(&Positions::of([at])), None);
    let letter = crate::action::letter(at).expect("a letter");
    run(&mut w, &format!("sell:{letter}"));
    assert_eq!(
        times_said(
            &w,
            "Grimbold sniffs at 6 strips of dried meat and says: \"Not at any price.\""
        ),
        1,
        "{:#?}",
        texts(&w)
    );
    assert!(find(&w, &w.state.player().inventory, "dried_meat").is_some());
}

#[test]
fn a_shopkeeper_buys_the_same_food_fresh() {
    let (w, at) = carried_in_the_store(false);
    assert!(w.perception().sale(&Positions::of([at])).is_some());
}
