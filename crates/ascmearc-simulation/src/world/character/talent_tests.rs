//! Talents in the world: a level every third brings a pick that must be
//! made before anything else, prerequisites are checked in words, a talent is taken once,
//! each talent changes the one rule it names, picks nothing can be spent on are dropped, and
//! all of it survives saves and replays while runs without talents hash as before.

use crate::character::CharacterSpec;
use crate::combat::Category;
use crate::content::ContentFiles;
use crate::dump::{self, Layer};
use crate::noise::{self, Act};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{english_of, last, level_to, refuses, run, scene, take, trained};
use crate::world::skills::search::{Hidden, Look};
use crate::world::*;
use std::sync::LazyLock;

/// The built-in content without the class tables (`world/classes/class_tests.rs` has those): the
/// warrior's bonus picks and abilities stay out of the talents' way.
static BUILTIN: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    crate::content::strip_class_tables(&mut files);
    Arc::new(Content::load(&files).expect("content"))
});

/// A human warrior (a 100 % experience factor) in the showcase.
fn world() -> World {
    world_with(BUILTIN.clone())
}

fn world_with(content: Arc<Content>) -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(content.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    // Born under no sign, so the talents held are the ones picked (a sign's gifts are talents
    // too: world/character/stars_tests.rs).
    crate::test_support::born_under(&mut w, None);
    // Nor the race's grant (a human's Versatile, world/character/racial_tests.rs).
    let slotted = w.state.player().slotted(&content);
    w.edit_player()
        .rare()
        .talents
        .regrant(&content, slotted, &[]);
    w
}

/// Every score (and potential) of the player set to `score`.
fn set_scores(world: &mut World, score: u8) {
    let content = world.content.clone();
    let player = world.state.player;
    let actor = world.state.actors.get_mut(&player).expect("player");
    actor.edit(&content).stats = Stats::new(PerStat::splat(score), PerStat::splat(score));
}

fn set_score(world: &mut World, stat: Stat, score: u8) {
    let mut scores = player(world).stats.scores();
    scores[stat] = score;
    world.edit_player().stats = Stats::new(scores, PerStat::splat(40));
}

/// The player at `level`, its skill rolls spent (on the first trained skill), so only talent
/// picks are left due.
fn reach(world: &mut World, level: u8) {
    level_to(world, level);
    world.advance_auto();
}

fn player(world: &World) -> &Actor {
    world.state.player()
}

#[test]
fn a_third_level_asks_for_a_talent_and_refuses_everything_else_until_it_is_made() {
    let mut w = world();
    assert_eq!(w.due(), None);
    reach(&mut w, 2);
    assert_eq!(w.due(), None, "level 2 brings no pick");
    reach(&mut w, 3);
    assert_eq!(
        w.due(),
        Some(Due {
            level: 3,
            talents: 1,
            rolls: 0,
            bonus: 0,
            free: 0,
        })
    );
    assert!(
        last(&w).starts_with("Your athletics improves."),
        "the rolls spent"
    );
    let turn = w.turn();
    for refused in ["move:E", "wait", "rest:1h", "search", "xp:10", "skip:1h"] {
        run(&mut w, refused);
        // The log folds repeats into "(×N)".
        assert!(
            last(&w).starts_with("You must choose a talent first."),
            "{refused}: {}",
            last(&w)
        );
        assert_eq!(w.turn(), turn, "{refused} took no turn");
    }
    run(&mut w, "advance:stealth");
    assert_eq!(last(&w), "You have no skill rolls to spend.");
    run(&mut w, "talent:healthy");
    assert_eq!(last(&w), "You learn Healthy.");
    assert_eq!(w.due(), None);
    assert!(player(&w).rare().talents.holds("healthy", None));
    run(&mut w, "wait");
    assert_eq!(w.turn(), turn + 1, "free to act again");
    run(&mut w, "talent:healthy");
    assert_eq!(last(&w), "You have no talent to choose now.");
    run(&mut w, "levelup:auto");
    assert_eq!(last(&w), "Nothing is due.");
}

#[test]
fn prerequisites_are_checked_and_said_in_words() {
    let mut w = world();
    set_scores(&mut w, 10);
    reach(&mut w, 3);
    run(&mut w, "talent:dodge");
    assert_eq!(last(&w), "You cannot take Dodge: you need Dexterity 13.");
    assert!(w.due().is_some(), "still due");
    run(&mut w, "talent:nope");
    assert_eq!(last(&w), "There is no talent `nope`.");
    run(&mut w, "talent:healthy:bows");
    assert_eq!(last(&w), "Healthy takes no choice.");
    run(&mut w, "advance:nope");
    assert_eq!(last(&w), "There is no skill `nope`.");
    set_score(&mut w, Stat::Dexterity, 13);
    run(&mut w, "talent:dodge");
    assert_eq!(last(&w), "You learn Dodge.");
    // Prerequisites hold at the pick and are never checked again: a lower score later keeps it.
    set_scores(&mut w, 10);
    assert_eq!(player(&w).talent_mods(w.content()).defence.dodge, 1);
}

#[test]
fn a_talent_is_picked_once() {
    let mut w = world();
    reach(&mut w, 6);
    run(&mut w, "talent:healthy");
    refuses(&mut w, "talent:healthy", "You have Healthy already.");
}

#[test]
fn a_granted_talent_is_not_picked() {
    let mut w = world();
    reach(&mut w, 3);
    let line = "Versatile is given, not chosen.";
    refuses(&mut w, "talent:versatile", line);
}

#[test]
fn a_bonus_pick_is_of_its_classs_trees_only() {
    // A craftsperson's picks at creation, of the Crafts tree, still due.
    let mut w = (scene("###\n#@#\n###").character("human,craftsperson")).world();
    let due = Due {
        level: 1,
        talents: 0,
        rolls: 0,
        bonus: 1,
        free: 0,
    };
    w.state.progress.due = vec![due];
    let line = "You must choose a talent of Crafts.";
    refuses(&mut w, "talent:healthy", line);
    // With a level's own pick due too, the talent takes that one.
    let own = Due {
        level: 3,
        talents: 1,
        bonus: 0,
        ..due
    };
    w.state.progress.due.push(own);
    run(&mut w, "talent:healthy");
    assert_eq!(last(&w), "You learn Healthy.");
    assert_eq!(w.state.progress.due, [due]);
}

#[test]
fn hardys_hit_points_come_at_the_pick_and_grow_with_the_levels() {
    let max = |w: &World| player(w).max_hp();
    let mut w = world();
    set_scores(&mut w, 17);
    reach(&mut w, 3);
    let (before, hp) = (max(&w), player(&w).hp);
    let mut plain = w.clone();
    run(&mut w, "talent:hardy");
    assert_eq!(last(&w), "You learn Hardy.");
    assert_eq!(max(&w), before + 3, "at least 3");
    assert_eq!(player(&w).hp, hp + 3, "the current hit points too");
    // One for four levels, so 3 is its floor until level 16: one more there.
    for w in [&mut w, &mut plain] {
        w.level_up(3, 15);
    }
    assert_eq!(max(&w), max(&plain) + 3);
    for w in [&mut w, &mut plain] {
        w.level_up(15, 16);
    }
    assert_eq!(max(&w), max(&plain) + 4);
}

#[test]
fn several_levels_at_once_queue_their_picks_and_auto_spends_them_in_order() {
    let mut w = world();
    reach(&mut w, 6);
    assert_eq!(w.due().map(|d| d.level), Some(3));
    assert_eq!(w.state.progress.due.len(), 2);
    run(&mut w, "talent:lean");
    assert_eq!(w.due().map(|d| d.level), Some(6));
    run(&mut w, "levelup:auto");
    assert_eq!(w.due(), None);
    assert_eq!(player(&w).rare().talents.len(), 2);
    // Auto took the first talent of the first tree it may take: Vigour's, in file order,
    // Clotting.
    assert_eq!(last(&w), "You learn Clotting.");
}

/// A warrior trained in nothing (no rolls due) at level 3, its talent pick due.
fn a_pick_due() -> World {
    let mut w = world();
    w.edit_player().skills = Default::default();
    reach(&mut w, 3);
    assert_eq!(w.due().map(|d| (d.talents, d.rolls)), Some((1, 0)));
    w
}

/// The player takes every talent they may take now, each choice of it, until none is left.
fn take_every_offer(w: &mut World) {
    for _ in 0..1000 {
        let offers = crate::talent::offers(w.content(), &w.candidate());
        if offers.is_empty() {
            return;
        }
        let content = w.content().clone();
        for (id, choices) in offers {
            let name = content.talents().get(id).id.clone();
            for choice in choices {
                w.player_takes(&name, choice.as_deref());
            }
        }
    }
    panic!("offers never ran out");
}

#[test]
fn a_pick_nothing_can_be_spent_on_is_dropped() {
    let mut w = a_pick_due();
    take_every_offer(&mut w);
    w.settle_due();
    assert_eq!(w.due(), None);
}

#[test]
fn a_pick_something_can_be_spent_on_stays() {
    let mut w = a_pick_due();
    w.settle_due();
    assert_eq!(w.due().map(|d| d.talents), Some(1));
}

/// What a rule reads of the player.
type Rule = fn(&World) -> i64;

/// A talent, the rule it changes, and what it makes of the plain reading.
type Row = (&'static str, Rule, fn(i64) -> i64);

#[test]
fn each_talent_changes_the_rule_it_names() {
    fn defence(w: &World, of: Category) -> i64 {
        let defence = player(w).defence(w.content(), Burden::Unburdened, None);
        i64::from(defence.bonus(of))
    }
    let healing: Rule = |w| i64::from(w.healing_rate(w.state.player));
    let limit: Rule = |w| w.load_of(w.state.player).limit as i64;
    let rows: [Row; 7] = [
        ("healthy", healing, |rate| rate * 125 / 100),
        ("dodge", |w| defence(w, Category::Dodge), |d| d + 1),
        ("thick_skin", |w| defence(w, Category::Natural), |d| d + 1),
        (
            "brawn",
            |w| i64::from(player(w).melee(w.content()).bonus),
            |damage| damage + 1,
        ),
        // Kept a multiple of 3 grams.
        ("pack_mule", limit, |limit| limit * 110 / 100 / 3 * 3),
        ("quick_learner", |w| i64::from(w.level_rolls()), |n| n + 1),
        (
            "alert",
            |w| i64::from(w.search_modifier(Look::Passive, Hidden::Door(0))),
            |passive| passive + 2,
        ),
    ];
    for (talent, rule, with) in rows {
        let mut w = world();
        let plain = rule(&w);
        take(&mut w, talent);
        assert_eq!(rule(&w), with(plain), "{talent}");
    }
}

#[test]
fn alert_notices_in_passing_without_spot() {
    let mut w = world();
    let door = Hidden::Door(0);
    assert!(!w.notices(w.player_pos(), door), "untrained in Spot");
    take(&mut w, "alert");
    assert!(w.notices(w.player_pos(), door));
}

#[test]
fn lean_slows_hunger_and_no_activity_is_harder_than_walking() {
    let mut w = world();
    assert_eq!(w.hunger_percent(), crate::test_support::pace_with(&w, 0));
    take(&mut w, "lean");
    assert_eq!(w.hunger_percent(), crate::test_support::pace_with(&w, -15));
    let activity = w.content().hunger().activity;
    w.exert(crate::content::Activity::Fight);
    let walk = activity.of(crate::content::Activity::Walk);
    assert_eq!(w.action.exertion, walk);
}

/// The player's Hide, Quiet, Notice, and Listen.
fn senses(w: &World) -> [i32; 4] {
    let (p, content) = (player(w), w.content());
    [
        p.hiding(content),
        p.quiet(content),
        p.notice(content),
        p.listen(content).expect("the player hears"),
    ]
}

/// A talent for each of [`senses`].
const OF_A_SENSE: [&str; 4] = ["shadow_wise", "light_step", "sharp_eyed", "keen_ears"];

#[test]
fn a_talent_named_for_one_sense_moves_that_sense_only() {
    let base = senses(&world());
    for (i, id) in OF_A_SENSE.into_iter().enumerate() {
        let mut w = world();
        take(&mut w, id);
        let mut moved = base;
        moved[i] += 2;
        assert_eq!(senses(&w), moved, "{id}");
    }
}

#[test]
fn each_sense_sums_its_skill_and_its_talents() {
    use crate::skills::Effect;
    let mut w = world();
    for id in OF_A_SENSE.into_iter().chain(["tracker"]) {
        take(&mut w, id);
    }
    trained(&mut w, "stealth", Some(17));
    trained(&mut w, "spot", Some(17));
    let [hide, quiet, notice] = [Effect::Hide, Effect::Quiet, Effect::Spot].map(|effect| {
        let points = player(&w).skill_effect(w.content(), effect);
        assert!(points > 0, "{effect:?}");
        points
    });
    let [.., ears] = senses(&world());
    // Tracker adds 2 to Notice and Listen each.
    assert_eq!(senses(&w), [hide + 2, quiet + 2, notice + 4, ears + 4]);
}

#[test]
fn light_steps_are_as_loud_as_anyones() {
    // Its Quiet is on the listener's check: talents add flat points, never a percent.
    let loud = |w: &World| {
        let step = Act::Step(w.player_pos());
        let level = w.state.current();
        let made = noise::noise(w.content(), level, player(w), Burden::Unburdened, step);
        made.expect("a step is heard").loudness
    };
    let mut w = world();
    let plain = loud(&w);
    take(&mut w, "light_step");
    assert_eq!(loud(&w), plain);
}

#[test]
fn a_talent_may_switch_on_a_free_blow() {
    let content = scene("")
        .file(
            "data/talents/test_cleave.toml",
            r#"
[[talent]]
id = "test_cleave"
name = "Test cleave"
tree = "might"
description = "A blow that kills gives you another."
effects = [{ kind = "free_blow", trigger = "cleave" }, { kind = "healing_percent", value = 1 }]
systems = ["free_blows"]
"#,
        )
        .content();
    let mut w = world_with(content);
    assert!(w.free_blows_of(player(&w)).is_none());
    reach(&mut w, 3);
    run(&mut w, "talent:test_cleave");
    assert_eq!(last(&w), "You learn Test cleave.");
    let blows = w.free_blows_of(player(&w));
    assert!(blows.cleave && !blows.riposte);
}

#[test]
fn talents_survive_saves_and_replays_and_runs_without_them_hash_as_before() {
    // Born under the sign the seed gives (a replay restarts the character from its spec), with
    // whatever gifts it grants before the pick.
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    let need = (w.content().experience()).threshold_for(3, w.experience_factor());
    let (a, loaded) =
        crate::test_support::replays_and_saves(w, &format!("xp:{need} talent:healthy move:E wait"));
    // The sign's gifts and the race's Versatile, then the pick.
    let gifts = (a.character()).map_or(0, |c| c.grants(a.content()).len()) + 1;
    assert_eq!(player(&a).rare().talents.len(), gifts + 1);
    assert_eq!(loaded.perception().own_talents()[gifts].name, "Healthy");

    // A run that picked nothing makes no levels stream: it is made on its first draw.
    let mut w = world();
    run(&mut w, "move:E wait");
    assert!(w.state.levels_rng.is_none());
}

#[test]
fn a_pick_due_shows_what_may_be_taken_and_what_the_others_need() {
    let mut w = world();
    set_scores(&mut w, 10);
    reach(&mut w, 3);
    let progress = dump::ascii(&w, &[Layer::Progress]);
    assert!(progress.contains("due level 3: 1 talent"), "{progress}");
    let takeable = (progress.lines())
        .find_map(|l| l.trim_start().strip_prefix("takeable "))
        .expect("a list");
    let takeable: Vec<&str> = takeable.split(", ").collect();
    assert!(takeable.contains(&"healthy"), "{takeable:?}");
    assert!(!takeable.contains(&"dodge"), "{takeable:?}");
    let view = w.perception();
    assert_eq!(view.due().map(|d| d.level), Some(3));
    let talents = view.talents();
    let named = |name: &str| talents.iter().find(|t| t.name == name).expect(name);
    let dodge = named("Dodge");
    assert!(dodge.openings.is_empty());
    let needs: Vec<(String, bool)> = (dodge.needs.iter())
        .map(|n| (english_of(view.content(), &n.words), n.met))
        .collect();
    assert_eq!(needs, [("Dexterity 13".to_string(), false)]);
    let healthy = named("Healthy");
    assert_eq!(healthy.openings, [None]);
    assert!(healthy.needs.is_empty() && !healthy.held);
    let stars = w.content().talents().tree_id("stars").expect("stars");
    assert_eq!(talents[0].tree, stars, "in display order, the signs' first");
}

#[test]
fn the_talents_held_are_shown_and_dumped_by_name_in_the_order_taken() {
    let mut w = world();
    take(&mut w, "healthy");
    take(&mut w, "hardy");
    let view = w.perception();
    let own: Vec<String> = view.own_talents().iter().map(|t| t.name.clone()).collect();
    assert_eq!(own, ["Healthy", "Hardy"]);
    let listed = view.talents();
    assert!(listed.iter().any(|t| t.name == "Hardy" && t.held));
    let dumped = dump::ascii(&w, &[Layer::Talents]);
    let lines: Vec<&str> = dumped.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(lines[lines.len() - 2..], ["Healthy", "Hardy"]);
    let json = dump::json(&w, &[Layer::View], false);
    assert_eq!(json["talents"][1]["id"], "hardy");
    assert!(json["talents"][0]["choice"].is_null());
    assert!(json["due"].is_null());
}
