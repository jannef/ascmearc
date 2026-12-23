//! Deep water (Swim; `world/levels/swim.rs`).

use crate::burden::Burden;
use crate::combat::roll_natural;
use crate::object::{LightMode, Stack};
use crate::test_support::{
    Noticed, Scene, afflict, draws, gives, gives_stack, hp_lost, last_text, object, refuses, rig,
    rig_check, run, scene, spawn_at, stand_and_look, texts, trained,
};
use crate::world::*;

fn pool() -> Scene {
    scene(
        "
###########
#.........#
#.@~~~~~..#
#..~~~~~..#
#..~~~~~..#
#.........#
###########",
    )
    .legend('~', "terrain = \"deep_water\"")
}

/// The water beside the start.
const SHALLOW: Pos = Pos::new(3, 2);
/// The middle of the pool, two cells from the nearest shore.
const MIDDLE: Pos = Pos::new(5, 3);

/// The player beside the pool, trained in Swim at 50, with hit points no few failed checks spend.
fn ashore() -> World {
    let mut w = pool().start("hp = 60000").world();
    trained(&mut w, "swim", Some(50));
    w
}

/// [`ashore`], put in the middle of the pool.
fn afloat() -> World {
    let mut w = ashore();
    stand_and_look(&mut w, MIDDLE);
    w
}

/// Rocks taken up until the player is under `level`.
fn carry(w: &mut World, level: Burden) {
    let laden = |w: &World| w.actor_load(w.state.player).expect("load").burden() >= level;
    for _ in 0..1000 {
        if laden(w) {
            break;
        }
        gives(w, "rock", 1);
    }
    assert!(laden(w), "a thousand rocks are not enough for {level:?}");
    w.perceive(&mut Vec::new());
}

/// The player's next Swim check is made at its edge, or failed by one.
fn rig_swim(w: &mut World, made: bool) {
    let (modifier, difficulty) = w.swim_odds();
    rig_check(w, "swim/player", modifier, difficulty, made);
}

/// The player borne up by Water walking's status: no checks for as long as a test needs.
fn water_borne(w: &mut World) {
    afflict(w, w.state.player, "water_borne", 6);
}

fn swims(w: &World, p: Pos) -> bool {
    w.content().terrain(w.state.current().terrain[p]).swim
}

#[test]
fn a_walkable_swim_terrain_is_refused() {
    crate::test_support::refused(&[(
        "terrain",
        "walkable = false\nswim = true\n",
        "swim = true\nwalkable = true\n",
        "deep water",
    )]);
}

#[test]
fn the_shore_asks_trained_or_not_and_a_dive_goes_in() {
    for swim in [None, Some(50)] {
        let mut w = ashore();
        trained(&mut w, "swim", swim);
        w.perceive(&mut Vec::new());
        assert!(w.perception().dives_at(SHALLOW), "{swim:?}: it asks");
        run(&mut w, "move:E");
        assert_eq!(w.player_pos(), SHALLOW, "{swim:?}");
        assert!(
            texts(&w)
                .iter()
                .any(|t| t == "You dive into the deep water.")
        );
        // Now in: neither the next cell of water nor the way out asks.
        assert!(!w.perception().dives_at(Pos::new(4, 2)));
        assert!(!w.perception().dives_at(Pos::new(2, 2)));
    }
}

#[test]
fn the_shore_refuses_the_strained_and_asks_them_nothing() {
    let mut w = ashore();
    carry(&mut w, Burden::Strained);
    assert!(!w.perception().dives_at(SHALLOW));
    refuses(&mut w, "move:E", "You would sink.");
}

#[test]
fn water_found_in_the_dark_stops_the_player_so_the_next_step_can_ask() {
    let mut w = scene("#####\n#@~~#\n#####")
        .level("ambient = [0, 0, 0, 0]")
        .legend('~', "terrain = \"deep_water\"")
        .world();
    let (at, time) = (w.player_pos(), w.state.time);
    let east = at.step(Dir::E);
    assert!(!w.perception().dives_at(east), "unknown");
    run(&mut w, "move:E");
    assert_eq!((w.state.time, w.player_pos()), (time, at));
    assert!(last_text(&w).contains("deep water"), "{}", last_text(&w));
    assert!(w.perception().dives_at(east), "known now: it asks");
    run(&mut w, "move:E");
    assert_eq!(w.player_pos(), east);
}

#[test]
fn a_turn_in_the_water_is_one_check_and_none_for_the_water_borne() {
    for action in ["wait", "move:E"] {
        let mut w = afloat();
        let before = draws(&w);
        run(&mut w, action);
        assert_eq!(draws(&w), before + 1, "{action}");
    }
    let mut w = afloat();
    water_borne(&mut w);
    let before = draws(&w);
    run(&mut w, "wait");
    assert_eq!((draws(&w), hp_lost(&w, w.state.player)), (before, 0));
}

#[test]
fn the_checks_odds_count_swim_the_burden_and_what_is_worn() {
    let w = afloat();
    let (modifier, difficulty) = w.swim_odds();
    let mut untrained = afloat();
    trained(&mut untrained, "swim", None);
    let rules = w.content().swim();
    let (without, harder) = untrained.swim_odds();
    let (me, content) = (w.state.player(), w.content());
    let toughness = me.check_modifier(content, crate::stats::Stat::Toughness);
    let points = me.skill_effect(content, crate::skills::Effect::Swim);
    assert!(points > 0);
    assert_eq!((without, modifier), (toughness, toughness + points));
    // Unburdened, nothing worn: the rules' own numbers.
    assert_eq!(difficulty, rules.difficulty);
    assert_eq!(harder, rules.difficulty + rules.untrained);
    let mut burdened = afloat();
    carry(&mut burdened, Burden::Burdened);
    assert_eq!(
        burdened.swim_odds(),
        (modifier, difficulty + rules.per_burden)
    );
    let mut mailed = afloat();
    let mail = Stack::new(object(&w, "chain_mail"), 1);
    let grams = mail.weight(w.content());
    crate::test_support::outfit(&mut mailed, w.state.player, [mail]);
    let worn = i32::try_from(grams / u64::from(rules.worn)).expect("a weight");
    assert!(worn > 0);
    assert_eq!(mailed.swim_odds().1, difficulty + worn);
}

#[test]
fn a_stroke_made_moves_and_one_failed_takes_the_turn_and_hurts_by_its_miss() {
    // Within the water, and out of it onto the shore.
    for from in [MIDDLE, Pos::new(7, 3)] {
        for made in [true, false] {
            let mut w = ashore();
            stand_and_look(&mut w, from);
            rig_swim(&mut w, made);
            let out = w.apply(&Action::Move(Dir::E));
            let to = if made { from.step(Dir::E) } else { from };
            assert_eq!(w.player_pos(), to, "{from:?}, {made}");
            assert!(out.took_turn);
            let percent = if made {
                0
            } else {
                w.content().swim().harm.percent(1)
            };
            let harm = w.state.player().max_hp() * i32::try_from(percent).expect("percent") / 100;
            assert_eq!(hp_lost(&w, w.state.player), harm, "{from:?}, {made}");
            let stuck = texts(&w).iter().any(|t| t.contains("make no headway"));
            assert_eq!(stuck, !made);
        }
    }
}

#[test]
fn a_wait_whose_check_fails_hurts_and_says_so() {
    let mut w = afloat();
    rig_swim(&mut w, false);
    run(&mut w, "wait");
    assert!(hp_lost(&w, w.state.player) > 0);
    assert_eq!(last_text(&w), "You swallow water.");
}

#[test]
fn a_check_missed_by_far_hurts_more_and_says_so() {
    for (action, line) in [
        ("wait", "You go under and choke."),
        ("move:E", "You make no headway, go under, and choke."),
    ] {
        let mut w = afloat();
        trained(&mut w, "swim", None);
        let (modifier, difficulty) = w.swim_odds();
        let fumble = crate::combat::FUMBLE;
        rig(&mut w, "swim/player", |r| roll_natural(r) == fumble);
        let harm = &w.content().swim().harm;
        let by = u32::try_from(difficulty - modifier - fumble).expect("missed");
        let percent = (harm.least + harm.per_miss * (by - 1)).min(harm.most);
        assert!(percent > harm.percent(1), "by {by}");
        // Rounded up.
        let taken =
            (w.state.player().max_hp() * i32::try_from(percent).expect("percent") + 99) / 100;
        run(&mut w, action);
        assert_eq!(hp_lost(&w, w.state.player), taken, "{action}");
        assert_eq!(last_text(&w), line);
    }
}

#[test]
fn a_failed_check_can_drown_the_player() {
    let mut w = afloat();
    w.player_mut().hp = 1;
    rig_swim(&mut w, false);
    run(&mut w, "move:E");
    let death = w.state.death.clone().expect("drowned");
    assert_eq!(death.cause, Some(Cause::Drowned));
    assert!(texts(&w).iter().any(|t| t == "You drown..."));
}

#[test]
fn a_check_marks_swim_once_and_going_in_is_no_wading() {
    let certain = |on: &str, chance: u32| {
        (
            format!("{{ on = \"{on}\", chance = {chance} }}"),
            format!("{{ on = \"{on}\", chance = 100 }}"),
        )
    };
    let (stroke, wade) = (certain("stroke", 60), certain("wade", 25));
    let mut w = pool()
        .edit("skills", &stroke.0, &stroke.1)
        .edit("skills", &wade.0, &wade.1)
        .world();
    trained(&mut w, "swim", Some(50));
    let marks = |w: &World| crate::test_support::skill_marks(w, "swim");
    run(&mut w, "move:E");
    assert_eq!(marks(&w), Some(1), "the dive's turn");
    for (made, count) in [(true, 2), (false, 3)] {
        stand_and_look(&mut w, MIDDLE);
        rig_swim(&mut w, made);
        run(&mut w, "move:E");
        assert_eq!(marks(&w), Some(count), "a stroke made: {made}");
    }
}

#[test]
fn what_cannot_be_done_in_the_water_is_refused() {
    let mut w = afloat();
    ready_lantern(&mut w);
    for (action, line) in [
        ("drop", "It would sink."),
        ("pickup", "It would sink."),
        ("rest:1m", "You cannot rest in deep water."),
        ("search:10", "You cannot search in deep water."),
        ("dig:E", "You cannot dig in deep water."),
        ("use_tool", "The water would only put it out."),
    ] {
        refuses(&mut w, action, line);
    }
}

#[test]
fn a_turn_treading_water_looks_around_for_nothing() {
    // Borne up, so that no Swim check trains either.
    let mut w = afloat();
    water_borne(&mut w);
    let training = w.state.training.clone();
    for outcome in run(&mut w, "wait search:1") {
        assert!(outcome.took_turn);
    }
    assert_eq!(w.state.training, training, "no search's marks");
}

/// The player readies a burning lantern.
fn ready_lantern(w: &mut World) {
    let mut lantern = Stack::new(object(w, "lantern"), 1);
    lantern.set_light_mode(LightMode::Lit);
    let item = gives_stack(w, lantern);
    run(w, &format!("equip:tool:{item}"));
}

fn light(w: &World) -> LightMode {
    let me = w.state.player();
    let item = me.ready_light(w.content()).expect("a light");
    me.inventory[item].light_mode()
}

#[test]
fn going_in_snuffs_the_ready_light() {
    let mut w = ashore();
    ready_lantern(&mut w);
    assert_eq!(light(&w), LightMode::Lit);
    run(&mut w, "move:E");
    assert_eq!(light(&w), LightMode::Unlit);
    assert!(texts(&w).iter().any(|t| t.contains("goes out")));
}

#[test]
fn a_light_made_ready_afloat_goes_out() {
    let mut w = afloat();
    ready_lantern(&mut w);
    assert_eq!(light(&w), LightMode::Unlit);
}

#[test]
fn a_creature_goes_around_and_waits_on_the_shore() {
    let mut w = afloat();
    water_borne(&mut w);
    let kobold = spawn_at(&mut w, "kobold", Pos::new(9, 1), 20, Noticed::Each);
    for _ in 0..20 {
        run(&mut w, "wait");
        let at = w.state.actors[&kobold].pos;
        assert!(!swims(&w, at), "it stays out of the water");
    }
    let at = w.state.actors[&kobold].pos;
    assert_eq!(at.chebyshev(MIDDLE), 2, "on the shore, at {at:?}");
    assert_eq!(
        hp_lost(&w, w.state.player),
        0,
        "and strikes from beside only"
    );
}

#[test]
fn an_ally_stays_ashore_and_will_not_be_swapped_into_the_water() {
    let mut w = ashore();
    run(&mut w, "ally:wolf");
    let wolf = (w.state.actors.keys().copied()).find(|id| *id != w.state.player);
    let wolf = wolf.expect("wolf");
    stand_and_look(&mut w, MIDDLE);
    water_borne(&mut w);
    for _ in 0..20 {
        run(&mut w, "wait");
        assert!(!swims(&w, w.state.actors[&wolf].pos));
    }
    // Climbing out where it stands: it will not take the swimmer's place.
    w.state.actors.set_pos(wolf, Pos::new(8, 3));
    stand_and_look(&mut w, Pos::new(7, 3));
    let out = w.apply(&Action::Move(Dir::E));
    assert!(!out.took_turn);
    assert_eq!(w.player_pos(), Pos::new(7, 3));
    let said = last_text(&w);
    assert!(said.contains("will not go into the water"), "{said}");
}

#[test]
fn what_falls_from_a_swimmer_lands_on_the_shore() {
    let mut w = pool().character("human,warrior").world();
    let mail = object(&w, "chain_mail");
    let me = w.state.player;
    crate::test_support::outfit(&mut w, me, [Stack::new(mail, 1)]);
    let deep = Pos::new(4, 3);
    crate::test_support::stand_at(&mut w, deep);
    let rat = w.content().creature_id("rat").expect("rats");
    w.change_species(crate::content::Species::Type(rat));
    let level = w.state.current();
    let mailed: Vec<Pos> = (level.objects.iter())
        .filter(|(_, pile)| pile.iter().any(|s| s.object == mail))
        .map(|(p, _)| *p)
        .collect();
    assert_eq!(mailed.len(), 1);
    assert!(level.is_walkable(w.content(), mailed[0]));
    assert_eq!(mailed[0].chebyshev(deep), 2, "the nearest shore");
}
