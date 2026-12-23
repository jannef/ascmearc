//! Hunger in the world: game time burns nutrition (resting and overworld
//! journeys too) by the body, activities burn more, each state does what it does (Weak, Fainting,
//! Starving, Bloated), meals take their turns and stop like a rest, food feeds and overeating
//! has its price, creatures leave corpses that rot away, corpses do what their creature's
//! `on_eat` says, and all of it saves and replays.

use crate::action::Meal;
use crate::content::{Activity, ObjectId};
use crate::hunger::Hunger;
use crate::rot::Stage as Age;
use crate::stats::Stat;
use crate::test_support::{
    Scene, actor_at, at_the_edge, carried, draws, hp_lost, nutrition, object, pace_with, refused,
    refuses, replays_and_saves, run, scene, set_nutrition, severity, status, take, texts,
    times_said,
};
use crate::world::*;

/// Food underfoot, nothing else about.
fn pantry() -> Scene {
    scene("#######\n#@....#\n#######").legend('@', r#"objects = ["ration*2", "apple", "dagger"]"#)
}

/// [`pantry`] with `from` replaced by `to` in `data/hunger.toml`.
fn pantry_with(from: &str, to: &str) -> Scene {
    pantry().edit("hunger", from, to)
}

/// Food underfoot, and a giant rat that comes into view up the passage, close, within a few
/// turns.
fn larder() -> Scene {
    scene("#########\n#@......#\n#####.###\n#####.###\n#####1###\n#########")
        .legend('@', r#"objects = ["ration*2"]"#)
        .legend('1', r#"creature = "rat", route = "N3 S3""#)
}

/// A giant rat beside the player.
fn pit() -> Scene {
    scene("######\n#@r..#\n######").legend('r', r#"creature = "rat""#)
}

fn hunger(w: &World) -> Hunger {
    w.perception().own_hunger().expect("the player hungers")
}

fn count_of(stacks: &[Stack], object: ObjectId) -> u32 {
    stacks
        .iter()
        .filter(|s| s.object == object)
        .map(|s| s.count)
        .sum()
}

fn underfoot(w: &World) -> Vec<Stack> {
    w.state.current().objects_at(w.player_pos()).to_vec()
}

/// A point a minute for a human: an hour's rest burns 60.
#[test]
fn an_hours_rest_burns_sixty_points() {
    let mut w = pantry().world();
    run(&mut w, "rest:1h");
    assert_eq!(nutrition(&w), 3540);
}

/// Ten waits of six seconds are a minute: a point.
#[test]
fn waits_burn_a_point_a_minute() {
    let mut w = pantry().world();
    run(&mut w, "wait*10");
    assert_eq!(nutrition(&w), 3599);
}

/// The dev time skip passes no turn: nothing is burned, like nothing heals.
#[test]
fn the_dev_skip_burns_nothing() {
    let mut w = pantry().world();
    run(&mut w, "skip:5h");
    assert_eq!(nutrition(&w), 3600);
}

/// Nothing of the counter is perceived but the state.
#[test]
fn the_dump_shows_the_state_and_never_the_counter() {
    let mut w = pantry().world();
    set_nutrition(&mut w, 3487);
    let json = crate::dump::json(&w, &[], false);
    assert_eq!(json["hunger"], "not_hungry");
    assert!(!json.to_string().contains("3487"));
}

/// The banked second-percents of the player's nutrition.
fn banked(w: &World) -> u64 {
    w.state.player().rare().satiation.expect("hungers").banked
}

/// The intensity of `activity` in the data.
fn intensity(w: &World, activity: Activity) -> u64 {
    u64::from(w.content().hunger().activity.of(activity))
}

/// An overworld step is a walk across the square's whole time: the clock burns its time at rest
/// and the walk burns its price's time again at its intensity above idle.
#[test]
fn overworld_journeys_burn_as_walking() {
    // The world scenario: on the road beside the Hall; a step there takes ten minutes or more.
    let mut w = crate::test_support::world("world");
    let to = w.player_pos().step(Dir::E);
    let price = u64::try_from(w.step_price_at(w.state.player, to, false)).unwrap();
    let out = w.apply(&Action::Move(Dir::E));
    let seconds = out.elapsed.as_seconds();
    assert!(seconds >= 600, "{seconds}");
    // At the player's pace, at normal speed (1000 energy a second).
    let pace = u64::from(w.hunger_percent());
    let extra = intensity(&w, Activity::Walk) - 100;
    let burned = u64::try_from(3600 - nutrition(&w)).unwrap() * 6000 + banked(&w);
    assert_eq!(burned, seconds * pace + price * pace * extra / 100_000);
}

/// The resting pace is the body's (`crate::body`), then the talents' percent: a character's
/// own, never a race's number.
#[test]
fn the_resting_pace_follows_the_bodys_mass() {
    for spec in [
        "human,thief",
        "halfling,thief",
        "dwarf,warrior",
        "lizardfolk,warrior",
    ] {
        let w = pantry().character(spec).world();
        let percent = w
            .state
            .player()
            .talent_mods(w.content())
            .hunger
            .hunger_percent;
        assert_eq!(w.hunger_percent(), pace_with(&w, percent), "{spec}");
    }
}

/// Training Strength adds bulk, so appetite; Weak's lowered Strength takes none away.
#[test]
fn trained_strength_adds_appetite_and_weakness_takes_none() {
    let mut w = pantry().character("human,warrior").world();
    let before = w.hunger_percent();
    set_nutrition(&mut w, 300);
    assert_eq!(hunger(&w), Hunger::Weak);
    assert_eq!(w.hunger_percent(), before, "Weak's stats are no body");
    let stronger = w
        .state
        .player()
        .stats
        .raised(|s| i32::from(s == Stat::Strength) * 10);
    w.edit_player().stats = stronger;
    assert!(
        w.hunger_percent() > before,
        "{} > {before}",
        w.hunger_percent()
    );
}

/// A step burns its time once more at walking: a 6-second step banks walking's percent where a
/// wait banks idle's.
#[test]
fn a_step_burns_its_time_at_walking() {
    let mut w = pantry().world();
    run(&mut w, "wait");
    assert_eq!(banked(&w), 600, "6 s at a pace of 100");
    let mut w = pantry().world();
    run(&mut w, "move:E");
    assert_eq!(banked(&w), 6 * intensity(&w, Activity::Walk));
}

/// A blow burns its time once more at fighting: its price's time, which the clock rounds up to
/// whole seconds.
#[test]
fn a_blow_burns_its_time_at_fighting() {
    let mut w = pit().world();
    let rat = actor_at(&w, 2, 1);
    // The rat stands still: this is about the player's blows.
    w.state.actors.get_mut(&rat).unwrap().energy = -1_000_000_000;
    w.state.actors.get_mut(&rat).unwrap().hp = 1000;
    let out = w.apply(&Action::Move(Dir::E));
    assert!(out.took_turn);
    let seconds = out.elapsed.as_seconds();
    let extra = intensity(&w, Activity::Fight) - 100;
    let burned = u64::try_from(3600 - nutrition(&w)).unwrap() * 6000 + banked(&w);
    let walk = seconds * (100 + intensity(&w, Activity::Walk) - 100);
    let (least, most) = (
        seconds * 100 + (seconds - 1) * extra,
        seconds * (100 + extra),
    );
    assert!(
        (least..=most).contains(&burned),
        "{least} ≤ {burned} ≤ {most}"
    );
    assert!(burned > walk, "harder than a step");
}

/// A load that slows the player multiplies an activity's intensity by its slowdown; a wait
/// under it burns nothing more.
#[test]
fn a_load_makes_activity_harder_and_rest_no_harder() {
    let mut w = pantry().world();
    let (content, player) = (w.content.clone(), w.state.player);
    let rock = content.object_id("rock").expect("rock");
    for n in 1.. {
        let me = w.state.actors.get_mut(&player).expect("the player");
        me.edit(&content)
            .inventory
            .set_stacks(vec![Stack::new(rock, n)], &content);
        if w.load_of(player).penalty() == crate::burden::Burden::Burdened {
            break;
        }
    }
    let before = banked(&w);
    w.burn_exertion(6000);
    assert_eq!(banked(&w), before, "idle: nothing more");
    w.exert(Activity::Walk);
    w.burn_exertion(6000);
    let walk = intensity(&w, Activity::Walk);
    let loaded = crate::burden::Burden::Burdened.slow(walk as i64) as u64;
    assert_eq!(banked(&w) - before, 6 * (loaded - 100));
}

/// An action of several activities burns the hardest once.
#[test]
fn the_hardest_activity_of_an_action_counts() {
    let mut w = pantry().world();
    w.exert(Activity::Fight);
    w.exert(Activity::Walk);
    assert_eq!(u64::from(w.action.exertion), intensity(&w, Activity::Fight));
}

/// A form's body never changes the pace: hunger reads the true body.
#[test]
fn a_form_leaves_the_pace_to_the_true_body() {
    let mut w = pantry().character("human,warrior").world();
    let before = w.hunger_percent();
    let (player, bear) = (
        w.state.player,
        w.content().status_id("bear_shaped").expect("a form"),
    );
    w.afflict(player, bear, 1, None, &mut Vec::new());
    assert_ne!(
        w.state.player().creature,
        w.content().ids().player.expect("player")
    );
    assert_eq!(w.hunger_percent(), before);
}

/// Changed into a creature type for good, the body weighs the type's `weight`: a rat's burns
/// less than a human's, a bear's more.
#[test]
fn a_species_burns_by_its_types_weight() {
    let pace = |species: Option<&str>| {
        let mut w = pantry().character("human,warrior").world();
        let species = species.map(|id| w.content().creature_id(id).expect(id));
        w.state.character.as_mut().expect("a character").species = species;
        w.hunger_percent()
    };
    let paces = [pace(Some("rat")), pace(None), pace(Some("bear"))];
    assert!(paces.is_sorted_by(|a, b| a < b), "{paces:?}");
}

#[test]
fn hungry_is_told_and_stops_a_rest() {
    let mut w = pantry().world();
    set_nutrition(&mut w, 1450);
    let out = w.apply(&Action::Rest(Rest::For(Duration::hours(20))));
    assert_eq!(hunger(&w), Hunger::Hungry);
    assert!(times_said(&w, "You are getting hungry.") > 0);
    assert!(
        texts(&w)
            .last()
            .unwrap()
            .starts_with("You stop resting after")
    );
    assert!(out.elapsed <= Duration::minutes(11), "{:?}", out.elapsed);
    // The status bar's state: shown in the dump header as it is.
    let header = crate::dump::ascii(&w, &[]);
    assert!(header.contains(" hunger hungry "), "{header}");
}

#[test]
fn weak_saps_strength_and_dexterity_where_the_rules_use_them() {
    let mut w = pantry().world();
    let fed = w.perception().own_scores();
    let fed_limit = w.perception().own_load().limit;
    let fed_defence = w.perception().own_defence();
    set_nutrition(&mut w, 500);
    assert_eq!(hunger(&w), Hunger::Weak);
    let weak = w.perception().own_scores();
    assert_eq!(weak[Stat::Strength], fed[Stat::Strength] - 1);
    assert_eq!(weak[Stat::Dexterity], fed[Stat::Dexterity] - 1);
    assert_eq!(weak[Stat::Toughness], fed[Stat::Toughness]);
    // A point of Strength less is 3 kg less to carry (1.5 kg × 2).
    assert_eq!(fed_limit - w.perception().own_load().limit, 3000);
    // Dexterity 10 → 9: its modifier drops by 1, and so does Defence.
    assert_eq!(fed_defence - w.perception().own_defence(), 1);
    // The stats themselves are untouched: being fed again restores them.
    set_nutrition(&mut w, 2000);
    assert_eq!(w.perception().own_scores(), fed);
}

/// Fainting, the faint draw (`hunger/faint/player`, one as the turn begins) just under the
/// chance costs 5 more turns on top of the wait, 36 s; on the chance, nothing.
#[test]
fn a_faint_costs_five_turns_on_top_of_the_wait_and_comes_only_under_the_chance() {
    let mut w = pantry().world();
    set_nutrition(&mut w, 100);
    assert_eq!(hunger(&w), Hunger::Fainting);
    let chance = u32::from(w.content().hunger().faint.chance);
    let wait = |w: &mut World| {
        let took = w.apply(&Action::Wait).elapsed;
        (took, times_said(w, "You faint from hunger.") > 0)
    };
    let (faint, none) = ((Duration::seconds(36), true), (Duration::seconds(6), false));
    at_the_edge(&w, "hunger/faint/player", chance, wait, (faint, none));
}

/// Not hungry enough, nobody faints, and nothing is drawn, though fainting is sure.
#[test]
fn the_not_hungry_never_faint_and_draw_nothing() {
    let mut fed = pantry_with("chance = 5", "chance = 100").world();
    let rng = draws(&fed);
    let outs = run(&mut fed, "wait*5");
    assert_eq!(draws(&fed), rng);
    assert!(outs.iter().all(|o| o.elapsed == Duration::seconds(6)));
}

#[test]
fn long_fast_is_never_weakened_by_hunger_nor_faints() {
    let mut w = pantry_with("chance = 5", "chance = 100").world();
    let fed = w.perception().own_scores();
    take(&mut w, "long_fast");
    set_nutrition(&mut w, 500);
    assert_eq!(hunger(&w), Hunger::Weak);
    assert_eq!(w.perception().own_scores(), fed, "Weak takes nothing off");
    set_nutrition(&mut w, 100);
    assert_eq!(hunger(&w), Hunger::Fainting);
    assert_eq!(w.perception().own_scores(), fed);
    // A faint certain for anyone else: none comes, and nothing is drawn.
    let rng = draws(&w);
    let outs = run(&mut w, "wait*5");
    assert!(times_said(&w, "You faint from hunger.") == 0);
    assert!(outs.iter().all(|o| o.elapsed == Duration::seconds(6)));
    assert_eq!(draws(&w), rng);
}

#[test]
fn starving_takes_hit_points_until_the_player_starves_to_death() {
    let pantry = pantry_with("chance = 5", "chance = 0");
    let mut w = pantry.world();
    set_nutrition(&mut w, -1);
    assert_eq!(hunger(&w), Hunger::Starving);
    let player = w.state.player;
    w.state.actors.get_mut(&player).unwrap().hp = 30;
    // Hurt as they are, no hit point comes back while starving: one goes every 10 minutes, and
    // each stops a rest.
    run(&mut w, "rest:1h*6");
    assert_eq!(w.state.player().hp, 24);
    w.state.actors.get_mut(&player).unwrap().hp = 1;
    run(&mut w, "rest:1h");
    let death = w.death().expect("starved");
    assert_eq!(death.cause, Some(Cause::Starvation));
    assert_eq!(death.by, None);
    assert_eq!(texts(&w).last().unwrap(), "You starve to death...");
    assert_eq!(
        crate::test_support::epitaph(w.content(), Cause::Starvation),
        "Starved to death".to_string()
    );
    assert!(!w.apply(&Action::Wait).took_turn, "the run is over");
    // Fed, hit points come back again.
    let mut fed = pantry.world();
    fed.state.actors.get_mut(&player).unwrap().hp = 30;
    run(&mut fed, "rest:1h");
    assert!(fed.state.player().hp > 30);
}

#[test]
fn a_rest_stops_at_the_first_hit_point_starving_costs() {
    let pantry = pantry_with("chance = 5", "chance = 0");
    let mut w = pantry.world();
    set_nutrition(&mut w, -1);
    let hp = w.state.player().hp;
    let out = w.apply(&Action::Rest(Rest::For(Duration::hours(24))));
    assert_eq!(w.state.player().hp, hp - 1);
    assert!(out.elapsed <= Duration::minutes(10), "{:?}", out.elapsed);
    assert!(times_said(&w, "You are wasting away from hunger.") > 0);
    assert!(
        texts(&w)
            .last()
            .unwrap()
            .starts_with("You stop resting after")
    );
    // A rest begun Fainting stops as Starving begins, before it costs anything.
    let mut w = pantry.world();
    set_nutrition(&mut w, 1);
    let hp = w.state.player().hp;
    w.apply(&Action::Rest(Rest::For(Duration::hours(24))));
    assert_eq!(hunger(&w), Hunger::Starving);
    assert_eq!(w.state.player().hp, hp);
    assert!(times_said(&w, "You are starving! Eat, or you will die!") > 0);
}

#[test]
fn other_long_actions_stop_on_getting_hungrier_but_not_on_each_hit_point() {
    let pantry = pantry_with("chance = 5", "chance = 0");
    // A search of a hundred turns (ten minutes) stops as Hungry begins.
    let mut w = pantry.world();
    set_nutrition(&mut w, 1441);
    let out = run(&mut w, "search:100").remove(0);
    assert_eq!(hunger(&w), Hunger::Hungry);
    assert!(out.elapsed < Duration::minutes(3), "{:?}", out.elapsed);
    // While Starving it goes on through the hit point it costs: the words are the rest's alone.
    let mut w = pantry.world();
    set_nutrition(&mut w, -1);
    let player = w.state.player;
    let mut edit = w.edit_actor(player).expect("the player");
    edit.satiation().expect("the player hungers").starving = 300;
    drop(edit);
    let out = run(&mut w, "search:100").remove(0);
    assert!(out.elapsed >= Duration::minutes(10), "{:?}", out.elapsed);
    assert!(times_said(&w, "You are wasting away from hunger.") == 0);
}

#[test]
fn an_overworld_step_while_starving_says_nothing_for_each_hit_point() {
    let mut w = pantry_with("chance = 5", "chance = 0").world_of("world");
    set_nutrition(&mut w, -1);
    let hp = w.state.player().hp;
    let before = w.messages().len();
    let out = w.apply(&Action::Move(Dir::E));
    assert!(out.elapsed >= Duration::minutes(10));
    assert!(w.state.player().hp < hp, "it costs hit points");
    assert_eq!(w.messages().len(), before);
}

#[test]
fn hunger_does_not_depend_on_how_time_is_cut() {
    // Hurt, a few minutes short of starving: hours later it makes no difference whether the time
    // passed at once or second by second. Healing stops exactly as starving begins, and the
    // player starves to death at the same moment.
    let hurt = || {
        let mut w = pantry_with("chance = 5", "chance = 0").world();
        set_nutrition(&mut w, 3);
        let player = w.state.player;
        w.state.actors.get_mut(&player).unwrap().hp = 6;
        w
    };
    let mut events = Vec::new();
    let (mut at_once, mut cut) = (hurt(), hurt());
    let (player, start) = (at_once.state.player, at_once.state.time);
    let hours = 2 * 3600;
    at_once.pass_time(std::iter::once(player), start, hours, &mut events);
    for s in 0..hours {
        cut.pass_time(
            std::iter::once(player),
            start + Duration::seconds(s),
            1,
            &mut events,
        );
    }
    for w in [&at_once, &cut] {
        assert_eq!(
            w.state.player().rare().satiation,
            at_once.state.player().rare().satiation
        );
        assert_eq!(w.state.player().hp, at_once.state.player().hp);
        assert_eq!(w.state.player().regen, at_once.state.player().regen);
    }
    let death = at_once.death().expect("starved");
    assert_eq!(death.cause, Some(Cause::Starvation));
    assert_eq!(cut.death().map(|d| d.time), Some(death.time));
    assert!(
        death.time > start + Duration::seconds(3600),
        "after an hour of starving"
    );
}

#[test]
fn bloated_slows_every_action_like_a_burden() {
    let mut w = pantry().world();
    set_nutrition(&mut w, 6000);
    assert_eq!(hunger(&w), Hunger::Bloated);
    // ×1.25: four waits take 30 s instead of 24.
    let outs = run(&mut w, "wait*4");
    let total: u64 = outs.iter().map(|o| o.elapsed.as_seconds()).sum();
    assert_eq!(total, 30);
    set_nutrition(&mut w, 5000);
    let outs = run(&mut w, "wait*4");
    let total: u64 = outs.iter().map(|o| o.elapsed.as_seconds()).sum();
    assert_eq!(total, 24, "satiated is no slower");
}

#[test]
fn a_meal_takes_its_turns_then_feeds() {
    let mut w = pantry().world();
    let ration = object(&w, "ration");
    // `eat:floor:a`: the rations on top of the pile, four turns.
    let out = w.apply(&Action::Eat(Meal::Floor(0)));
    assert_eq!(out.elapsed, Duration::seconds(24));
    assert_eq!(w.turn(), 4);
    assert_eq!(count_of(&underfoot(&w), ration), 1);
    assert_eq!(nutrition(&w), 3600 + 1500);
    let shown = texts(&w);
    assert_eq!(
        shown[shown.len() - 2..],
        ["You eat the food ration.", "You feel satiated."]
    );
    assert_eq!(hunger(&w), Hunger::Satiated);
    // From the pack: one turn for an apple, and the stack goes when it is eaten.
    run(&mut w, "pickup:b");
    let out = w.apply(&Action::Eat(Meal::Pack(0)));
    assert_eq!(out.elapsed, Duration::seconds(6));
    assert_eq!(carried(&w, "apple"), 0);
    assert!(times_said(&w, "You eat the apple.") > 0);
    // What is no food is refused, and takes no time.
    let dagger = underfoot(&w)
        .iter()
        .position(|s| s.object == object(&w, "dagger"));
    let dagger = Action::Eat(Meal::Floor(dagger.unwrap()));
    refuses(&mut w, dagger, "You cannot consume a dagger.");
    refuses(&mut w, "eat:f", "You carry no such thing.");
}

#[test]
fn a_creature_coming_into_view_stops_a_meal_and_leaves_the_food() {
    let mut w = larder().world();
    let ration = object(&w, "ration");
    let before = nutrition(&w);
    let out = w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(out.took_turn);
    assert!(out.elapsed < Duration::seconds(24), "{:?}", out.elapsed);
    assert_eq!(
        texts(&w).last().unwrap(),
        "A giant rat comes into view; you stop eating."
    );
    assert_eq!(count_of(&underfoot(&w), ration), 2, "nothing was eaten");
    assert!(nutrition(&w) <= before);
}

/// The player of `pantry`, fed to `fed`, after a food ration (1500) more.
fn ate_a_ration(pantry: Scene, fed: i32) -> World {
    let mut w = pantry.world();
    set_nutrition(&mut w, fed);
    w.apply(&Action::Eat(Meal::Floor(0)));
    w
}

/// It feeds nothing, leaves the player hungry, and is a deed that costs Toughness marks.
#[test]
fn overeating_may_come_back_up() {
    let w = ate_a_ration(pantry_with("vomit = 50", "vomit = 100"), 6000);
    assert!(times_said(&w, "You vomit!") > 0);
    assert_eq!(nutrition(&w), 1000);
    assert_eq!(hunger(&w), Hunger::Hungry);
    assert!(w.state.player().rare().stat_marks[Stat::Toughness] < 0);
}

#[test]
fn what_an_overeater_cannot_hold_is_lost() {
    let w = ate_a_ration(pantry_with("vomit = 50", "vomit = 0"), 6000);
    assert!(times_said(&w, "You have a hard time getting it all down.") > 0);
    assert_eq!(nutrition(&w), 6500);
}

#[test]
fn overeating_may_choke_to_death_when_that_is_on() {
    let choking = pantry_with("choke = 0", "choke = 100");
    let w = ate_a_ration(choking.clone(), 6000);
    let ration = object(&w, "ration");
    assert_eq!(w.death().and_then(|d| d.cause), Some(Cause::Choked(ration)));
    let epitaph = crate::test_support::epitaph(w.content(), Cause::Choked(ration));
    assert_eq!(epitaph, "Choked to death on a food ration");
    let last = "You choke to death on the food ration...";
    assert_eq!(texts(&w).last().unwrap(), last);
    // A meal that fits is just eaten.
    let w = ate_a_ration(choking, 4000);
    assert!(w.death().is_none());
    assert_eq!(nutrition(&w), 5500);
}

/// The hearth, which likes a meal eaten, counts none that killed the eater.
#[test]
fn a_meal_choked_on_pleases_no_god() {
    let mut w = pantry_with("choke = 0", "choke = 100").world();
    let hearth = w.content().faiths().id("hearth").expect("the hearth");
    w.player_mut().rare_mut().faith = Some(hearth);
    set_nutrition(&mut w, 6000);
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(w.death().is_some(), "the premise");
    assert_eq!(w.piety_score(hearth), 0);
}

/// Where the pit's rat stands, east of the player.
const RAT: Pos = Pos::new(2, 1);

/// The pit after its rat died by the player's hand (`World::dies`, no fight): its corpse lies
/// where it fell.
fn killed_the_rat() -> World {
    let mut w = pit().world();
    let rat = actor_at(&w, RAT.x, RAT.y);
    let (player, now) = (w.state.player, w.time());
    w.dies(rat, Some(player), None, now, &mut Vec::new());
    w
}

#[test]
fn a_corpse_is_named_coloured_and_weighs_as_its_creature() {
    let w = pit().world();
    let corpse = object(&w, "rat_corpse");
    let def = w.content().object(corpse);
    assert_eq!(def.name, "giant rat corpse");
    assert_eq!((def.glyph, def.weight), ('%', 4000));
    let rat = w
        .content()
        .creature(w.content().creature_id("rat").unwrap());
    assert_eq!(def.fg, rat.fg);
}

/// Small: 400 nutrition, three turns.
#[test]
fn a_corpse_feeds_by_its_creatures_size() {
    let w = pit().world();
    let def = w.content().object(object(&w, "rat_corpse"));
    assert_eq!(def.food.map(|f| (f.nutrition, f.turns)), Some((400, 3)));
}

#[test]
fn a_creature_killed_leaves_its_corpse_on_top_of_where_it_fell() {
    let w = killed_the_rat();
    let pile = w.state.current().objects_at(RAT);
    assert_eq!(pile[0].object, object(&w, "rat_corpse"), "on top");
    assert_eq!(pile[0].died(), Some(w.time()));
}

/// The player never eats their own: there is no player corpse.
#[test]
fn the_player_leaves_no_corpse() {
    let w = pit().world();
    assert!(w.content().object_id("player_corpse").is_none());
}

#[test]
fn level_files_cannot_place_corpses() {
    let morgue = scene("###\n#@#\n###").legend('@', r#"objects = ["rat_corpse"]"#);
    let said = morgue.refusal();
    assert!(
        said.contains("corpses lie only where creatures died"),
        "{said}"
    );
}

/// Old past half of the 8 hours it keeps (fine to eat), then rotten.
#[test]
fn a_corpse_lying_rots_by_its_age() {
    let mut w = killed_the_rat();
    let lying = |w: &World| w.stage(&w.state.current().objects_at(RAT)[0]);
    assert_eq!(lying(&w), Some(Age::Fresh));
    run(&mut w, "skip:3h");
    assert_eq!(lying(&w), Some(Age::Fresh));
    run(&mut w, "skip:1h");
    assert_eq!(lying(&w), Some(Age::Old));
    run(&mut w, "skip:4h");
    assert_eq!(lying(&w), Some(Age::Rotten));
}

/// A day and a half after the death it is gone.
#[test]
fn a_corpse_lying_is_gone_a_day_and_a_half_after_the_death() {
    let mut w = killed_the_rat();
    let corpse = object(&w, "rat_corpse");
    run(&mut w, "skip:36h");
    let lying = w.state.current().objects_at(RAT);
    assert!(lying.iter().all(|s| s.object != corpse));
}

#[test]
fn a_corpse_carried_weighs_what_its_creature_did() {
    let mut w = pantry().world();
    run(&mut w, "wish:corpse:rat");
    assert_eq!(w.perception().own_weight().carried, 4000);
}

/// Carried, it rots away from the pack, said without stopping a rest.
#[test]
fn a_corpse_carried_rots_away_from_the_pack() {
    let mut w = pantry().world();
    run(&mut w, "wish:corpse:rat");
    assert_eq!(carried(&w, "rat_corpse"), 1);
    run(&mut w, "skip:36h wait");
    assert_eq!(carried(&w, "rat_corpse"), 0);
    assert!(times_said(&w, "Your giant rat corpse has rotted away.") > 0);
}

/// The rat's corpse eaten where it fell, the player put on it: what the meal took.
fn ate_the_rat() -> (World, Outcome) {
    let mut w = killed_the_rat();
    run(&mut w, "goto:2,1");
    let out = w.apply(&Action::Eat(Meal::Floor(0)));
    (w, out)
}

#[test]
fn a_small_corpse_takes_three_turns_to_eat() {
    let (_, out) = ate_the_rat();
    assert_eq!(out.elapsed, Duration::seconds(18));
}

#[test]
fn a_fresh_corpse_does_what_its_creature_says() {
    let (w, _) = ate_the_rat();
    assert!(times_said(&w, "You eat the giant rat corpse.") > 0);
    assert!(times_said(&w, "Gamey and stringy, but it stays down.") > 0);
}

/// 400 for a small corpse: the same three turns waited instead burn as much.
#[test]
fn a_fresh_corpse_feeds_its_nutrition() {
    let (eaten, _) = ate_the_rat();
    let mut waited = killed_the_rat();
    run(&mut waited, "goto:2,1 wait*3");
    assert_eq!(eaten.time(), waited.time());
    assert_eq!(nutrition(&eaten), nutrition(&waited) + 400);
}

/// `food`, made or dead `hours` ago, eaten with the rotten food's vomit chance edited to `vomit`.
fn ate_rotten(food: &str, hours: u64, vomit: &str) -> World {
    let vomit = format!("[rotten]\nvomit = {vomit}");
    let mut w = pantry_with("[rotten]\nvomit = 50", &vomit).world();
    let mut rotten = Stack::one(object(&w, food));
    let made = GameTime::from_seconds(w.time().seconds() - hours * 3600);
    rotten.set_died(Some(made));
    let here = w.player_pos();
    w.state.current_mut().set_pile(here, vec![rotten]);
    w.apply(&Action::Eat(Meal::Floor(0)));
    w
}

/// A kobold's corpse keeps 8 hours, bread five days.
const ROTTEN: [(&str, u64, &str); 2] = [
    ("kobold_corpse", 10, "Ugh! The kobold corpse was rotten."),
    ("bread", 6 * 24, "Ugh! The loaf of bread was rotten."),
];

#[test]
fn rotten_food_may_come_back_up() {
    for (food, hours, ugh) in ROTTEN {
        let w = ate_rotten(food, hours, "100");
        assert_eq!(times_said(&w, ugh), 1, "{food}");
        assert_eq!(times_said(&w, "You vomit!"), 1, "{food}");
        assert_eq!(nutrition(&w), 1000, "{food}");
        assert_eq!(hp_lost(&w, w.state.player), 0, "{food}");
        assert!(severity(&w, w.state.player, "poisoned").is_none());
    }
}

/// Food poisoning: a status that costs hit points as time passes. It feeds all the same.
#[test]
fn rotten_food_kept_down_sickens() {
    for (food, hours, ugh) in ROTTEN {
        let mut w = ate_rotten(food, hours, "0");
        assert_eq!(times_said(&w, ugh), 1, "{food}");
        assert_eq!(times_said(&w, "You vomit!"), 0, "{food}");
        // A rotten corpse has lost what its creature does when eaten.
        assert_eq!(times_said(&w, "This kobold meat tastes terrible!"), 0);
        assert_eq!(times_said(&w, "You feel sick."), 1, "{food}");
        assert!(severity(&w, w.state.player, "poisoned").is_some());
        assert!(nutrition(&w) > 3900, "{food}: it feeds");
        run(&mut w, "wait*25");
        assert!(hp_lost(&w, w.state.player) > 0, "{food}");
    }
}

/// The pantry with a kobold's corpse ten hours dead (rotten, past its 8) underfoot, eaten with
/// the rotten food's vomit chance edited to `vomit`; unless `caught` is `None`, the grave rot
/// check (`disease/expose/player`, drawn as the meal ends) rigged to fail by one (`Some(true)`)
/// or be made at its edge. Whether the player caught grave rot.
fn rotten_eaten(vomit: &str, caught: Option<bool>) -> bool {
    let mut w = pantry_with("[rotten]\nvomit = 50", vomit).world();
    let content = w.content().clone();
    let rot = content.disease_id("grave_rot").expect("grave rot");
    let corpse = object(&w, "kobold_corpse");
    let died = GameTime::from_seconds(w.time().seconds() - 10 * 3600);
    let here = w.player_pos();
    w.state
        .current_mut()
        .set_pile(here, vec![Stack::corpse(corpse, died)]);
    if let Some(caught) = caught {
        let def = content.disease(rot);
        let modifier = w.disease_modifier(w.state.player(), def.check);
        let mut meal = w.clone();
        meal.apply(&Action::Eat(Meal::Floor(0)));
        let ends = meal.time().seconds();
        let label = "disease/expose/player";
        crate::test_support::rig_check_at(&mut w, ends, label, (modifier, def.difficulty), !caught);
    }
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(times_said(&w, "Ugh! The kobold corpse was rotten.") > 0);
    w.state.player().rare().diseases.has(rot)
}

/// Rotten food carries grave rot: kept down, the eater makes a check to resist it.
#[test]
fn a_rotten_corpse_kept_down_gives_grave_rot_when_the_check_fails() {
    assert!(rotten_eaten("[rotten]\nvomit = 0", Some(true)));
}

#[test]
fn a_rotten_corpse_kept_down_gives_nothing_when_the_check_is_made() {
    assert!(!rotten_eaten("[rotten]\nvomit = 0", Some(false)));
}

/// Vomited, it never comes to the check.
#[test]
fn a_rotten_corpse_vomited_gives_no_grave_rot() {
    assert!(!rotten_eaten("[rotten]\nvomit = 100", None));
}

#[test]
fn harm_from_food_is_a_known_sickness() {
    let sickness = "sickness = \"poisoned\"\n";
    refused(&[
        (
            "hunger",
            sickness,
            "sickness = \"gout\"\n",
            "unknown status `gout`",
        ),
        ("hunger", sickness, "", "need a `sickness`"),
    ]);
}

/// `pantry` with a fresh corpse of `creature` underfoot.
fn with_corpse(pantry: &Scene, creature: &str) -> World {
    let mut w = pantry.world();
    let corpse = object(&w, &format!("{creature}_corpse"));
    let (here, now) = (w.player_pos(), w.time());
    w.state
        .current_mut()
        .set_pile(here, vec![Stack::corpse(corpse, now)]);
    w
}

#[test]
fn a_corpse_may_heal_and_feed_more_than_its_size() {
    let mut w = with_corpse(&pantry(), "deer");
    w.player_mut().hp = 10;
    let before = nutrition(&w);
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(times_said(&w, "Venison! It does you good.") > 0);
    assert!(times_said(&w, "You feel better.") > 0);
    assert!(w.state.player().hp > 10);
    let medium = w.content().object(object(&w, "kobold_corpse")).food;
    let medium = medium.expect("food").nutrition;
    assert!(
        nutrition(&w) - before > medium.cast_signed(),
        "{}",
        nutrition(&w)
    );
}

/// It costs hit points in time.
#[test]
fn a_corpse_may_make_its_eater_sick() {
    let mut w = with_corpse(&pantry(), "bat");
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(times_said(&w, "You feel sick.") > 0);
    assert!(severity(&w, w.state.player, "poisoned").is_some());
    run(&mut w, "wait*25");
    assert!(hp_lost(&w, w.state.player) > 0);
}

#[test]
fn a_fresh_corpse_may_come_back_up() {
    let on_eat = "on_eat = { message = \"This kobold meat tastes terrible!\", vomit = ";
    let (shipped, sure) = (format!("{on_eat}40 }}"), format!("{on_eat}100 }}"));
    let mut w = with_corpse(&pantry().edit("creatures", &shipped, &sure), "kobold");
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(times_said(&w, "This kobold meat tastes terrible!") > 0);
    assert!(times_said(&w, "You vomit!") > 0);
    assert_eq!(nutrition(&w), 1000);
}

/// A meal of a corpse replays; saved and loaded, nutrition, what time banked, and a corpse's
/// death are as they were, and the loaded run eats as the saved one does.
#[test]
fn a_meal_of_a_corpse_replays_and_hunger_and_corpses_survive_a_save() {
    let (ate, _) = replays_and_saves(pantry().world(), "wish:corpse:rat eat:a wait");
    assert!(
        times_said(&ate, "You eat the giant rat corpse.") > 0,
        "the premise"
    );
    // A meal off the floor is perceived gone before the save.
    let (ate, _) = replays_and_saves(pantry().world(), "eat:floor:a");
    let here = ate.player_pos();
    let level = ate.state.current();
    assert_eq!(level.objects_at(here)[0].count, 1, "one of the two rations");
    assert_eq!(level.object_memory[&here], level.objects_at(here));
    // Carrying the corpse, part of a minute's burn banked.
    let (mut saved, mut loaded) = replays_and_saves(pantry().world(), "wish:corpse:rat wait*3");
    assert_eq!(
        loaded.state.player().rare().satiation,
        saved.state.player().rare().satiation
    );
    run(&mut loaded, "wait*3 eat:a");
    run(&mut saved, "wait*3 eat:a");
    assert!(
        times_said(&saved, "You eat the giant rat corpse.") > 0,
        "the premise"
    );
    assert_eq!(loaded.state_hash(), saved.state_hash());
}

/// The pantry's player with two angelica roots in the pack and grave rot caught: showing (its
/// incubation cut to its last second, then a wait) if `shows`.
fn rotting_with_a_remedy(shows: bool) -> World {
    let mut w = pantry().world();
    let content = w.content.clone();
    let root = object(&w, "angelica_root");
    w.edit_player()
        .inventory
        .edit_stacks(&content, |v| v.insert(0, Stack::new(root, 2)));
    run(&mut w, "infect:grave_rot");
    if shows {
        let grave_rot = w.content().disease_id("grave_rot").expect("grave rot");
        let player = w.state.player;
        let actor = w.state.actors.get_mut(&player).expect("player");
        actor
            .rare_held_mut()
            .and_then(|r| r.diseases.get_mut(grave_rot))
            .expect("caught")
            .left = 1;
        run(&mut w, "wait");
        assert!(
            times_said(&w, "Your skin turns grey and clammy.") > 0,
            "it shows"
        );
    }
    w
}

#[test]
fn a_remedy_cures_a_disease_that_shows_as_it_is_eaten() {
    let mut w = rotting_with_a_remedy(true);
    run(&mut w, "eat:a");
    assert!(times_said(&w, "You eat the angelica root.") > 0);
    assert_eq!(times_said(&w, "The rot is gone from your flesh."), 1);
    let grave_rot = w.content().disease_id("grave_rot").expect("grave rot");
    assert!(w.state.player().rare().diseases.get(grave_rot).is_none());
    assert!(!w.state.player().effects.has(status(&w, "diseased")));
}

#[test]
fn a_remedy_eaten_is_one_of_the_stack() {
    let mut w = rotting_with_a_remedy(true);
    run(&mut w, "eat:a");
    assert_eq!(carried(&w, "angelica_root"), 1);
}

/// Eaten while it incubates, unseen, it cures it as silently as it came.
#[test]
fn a_remedy_cures_a_disease_still_incubating_silently() {
    let mut w = rotting_with_a_remedy(false);
    run(&mut w, "eat:a");
    let grave_rot = w.content().disease_id("grave_rot").expect("grave rot");
    assert!(w.state.player().rare().diseases.get(grave_rot).is_none());
    assert!(times_said(&w, "The rot is gone from your flesh.") == 0);
}

#[test]
fn iron_stomach_keeps_rotten_food_and_too_much_down() {
    // Both chances to vomit certain: with Iron stomach neither comes.
    let overeating = "[overeating]\nchoke = 0\nvomit = ";
    let pantry = pantry_with(&format!("{overeating}50"), &format!("{overeating}100")).edit(
        "hunger",
        "[rotten]\nvomit = 50",
        "[rotten]\nvomit = 100",
    );
    let mut w = pantry.world();
    take(&mut w, "iron_stomach");
    set_nutrition(&mut w, 6000);
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(times_said(&w, "You vomit!") == 0);
    assert!(times_said(&w, "You have a hard time getting it all down.") > 0);
    let mut w = pantry.world();
    take(&mut w, "iron_stomach");
    let corpse = object(&w, "kobold_corpse");
    let died = GameTime::from_seconds(w.time().seconds() - 10 * 3600);
    let here = w.player_pos();
    w.state
        .current_mut()
        .set_pile(here, vec![Stack::corpse(corpse, died)]);
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(times_said(&w, "Ugh! The kobold corpse was rotten.") > 0);
    assert!(times_said(&w, "You vomit!") == 0);
    assert!(nutrition(&w) > 3900, "kept down, it feeds");
}

/// The player at `nutrition`, their stored numbers left stale on purpose (a Toughness gift that
/// makes nothing again), then `seconds` digested: whether the numbers are made afresh after.
fn made_again_by_digesting(nutrition: i32, seconds: u64) -> (World, bool) {
    let mut w = pantry().world();
    set_nutrition(&mut w, nutrition);
    let player = w.state.player;
    let actor = w.state.actors.get_mut(&player).expect("the player");
    actor.inputs_unmade().stats.gift(Stat::Toughness, 6);
    w.digest(player, seconds);
    let fresh = w.state.player().derived_afresh(&w.content);
    (w, fresh)
}

#[test]
fn a_hunger_step_that_stays_on_one_side_of_weak_makes_no_numbers_again() {
    let content = crate::test_support::builtin();
    let def = content.hunger();
    let fed = def.least(Hunger::NotHungry).expect("a least") + 100;
    let (w, fresh) = made_again_by_digesting(fed, 60);
    assert!(nutrition(&w) < fed, "it burned");
    assert_eq!(hunger(&w), Hunger::NotHungry);
    assert!(!fresh, "the stored numbers were left as they were");
}

#[test]
fn a_hunger_step_into_weak_makes_the_numbers_again() {
    let content = crate::test_support::builtin();
    let def = content.hunger();
    let least = def.least(Hunger::Hungry).expect("a least");
    // The burn from the lowest Hungry nutrition to the first Weak point.
    let mut w = pantry().world();
    set_nutrition(&mut w, least);
    let seconds = w.until_hungrier(w.state.player).expect("it hungers");
    let (w, fresh) = made_again_by_digesting(least, seconds);
    assert_eq!(hunger(&w), Hunger::Weak);
    assert!(fresh, "crossing Weak made the stored numbers again");
}
