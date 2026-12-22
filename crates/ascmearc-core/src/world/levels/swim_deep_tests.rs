//! Deep water (Swim; `world/levels/swim.rs`).

use crate::burden::Burden;
use crate::content::ContentFiles;
use crate::object::{LightMode, Stack};
use crate::skills::{SkillId, Trained};
use crate::test_support::draws;
use crate::world::*;
use std::sync::{Arc, LazyLock};

const POOL: &str = r#"
name = "Pool"
ambient = [255, 255, 255, 0]
map = '''
###########
#.........#
#.@~~~~~..#
#..~~~~~..#
#..~~~~~.k#
#.........#
###########
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"~" = { terrain = "deep_water" }
"k" = { terrain = "floor", creature = "kobold", wield = "spear", carry = ["spear"] }
"#;

/// A pool in the dark, for water the player cannot see.
const DARK: &str = r#"
name = "Dark"
ambient = [0, 0, 0, 0]
map = '''
#####
#@~~#
#####
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"~" = { terrain = "deep_water" }
"#;

fn files() -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert("levels/mere.toml", POOL);
    files.insert("levels/dark.toml", DARK);
    files.insert(
        "scenarios/mere.toml",
        "name = \"mere\"\nstart_level = \"mere\"\nhp = 100\n",
    );
    files.insert(
        "scenarios/dark.toml",
        "name = \"dark\"\nstart_level = \"dark\"\nhp = 100\n",
    );
    files
}

static CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&files()).expect("test content is valid")));

/// The start of the pool, its kobold gone unless a test wants it, the player trained at 50.
fn swimmer(seed: u64) -> World {
    let mut w = with_kobold(seed);
    let kobold = (w.state.actors.keys().copied()).find(|id| *id != w.state.player);
    w.state.actors.remove(&kobold.expect("the kobold"));
    w
}

fn with_kobold(seed: u64) -> World {
    let mut w = World::new(CONTENT.clone(), "mere", Some(seed)).expect("world");
    set_swim(&mut w, Some(50));
    w
}

fn set_swim(w: &mut World, value: Option<u16>) {
    let id = swim(w);
    let player = w.state.player;
    let mut edit = w.edit_actor(player).expect("player");
    let skills = &mut edit.skills;
    let mut all: Vec<(SkillId, Trained)> = skills.iter().filter(|(s, _)| *s != id).collect();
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
    w.perceive(&mut Vec::new());
}

fn swim(w: &World) -> SkillId {
    w.content().skill_id("swim").expect("swim")
}

/// The player in the water, two cells from the east shore of the row they start on.
fn in_water(seed: u64) -> World {
    let mut w = swimmer(seed);
    place(&mut w, Pos::new(5, 3));
    w
}

fn place(w: &mut World, at: Pos) {
    w.player_mut().pos = at;
    w.perceive(&mut Vec::new());
}

fn carry(w: &mut World, level: Burden) {
    let rock = w.content().object_id("rock").expect("rock");
    let content = w.content().clone();
    while w.actor_load(w.state.player).expect("load").burden() < level {
        let stack = Stack::new(rock, 1);
        w.edit_player().inventory.add(stack, &content);
    }
}

fn last(w: &World) -> String {
    crate::test_support::last_text(w)
}

/// `action` is refused with `said`: no time, no draw, nothing changed.
#[track_caller]
fn refused(w: &mut World, action: Action, said: &str) {
    let (time, rng, at) = (w.state.time, draws(w), w.player_pos());
    let out = w.apply(&action);
    assert!(!out.took_turn, "{said}");
    assert_eq!(w.state.time, time, "{said}");
    assert_eq!(draws(w), rng, "{said}");
    assert_eq!(w.player_pos(), at, "{said}");
    assert_eq!(last(w), said);
}

#[test]
fn a_walkable_swim_terrain_is_refused() {
    let mut files = files();
    files.replace_in_table(
        "terrain",
        "walkable = false\nswim = true\n",
        "swim = true\nwalkable = true\n",
    );
    let error = Content::load(&files).expect_err("refused").to_string();
    assert!(error.contains("deep water"), "{error}");
}

#[test]
fn the_shore_asks_the_untrained_too_and_refuses_the_strained_with_no_time() {
    let mut w = swimmer(1);
    set_swim(&mut w, None);
    hardy(&mut w);
    assert!(
        w.perception().dives_at(Pos::new(3, 2)),
        "it asks the untrained"
    );
    assert!(w.apply(&Action::Move(Dir::E)).took_turn);
    assert_eq!(w.player_pos(), Pos::new(3, 2), "anyone may go in");

    let mut w = swimmer(1);
    assert!(w.perception().dives_at(Pos::new(3, 2)), "it asks");
    carry(&mut w, Burden::Strained);
    w.perceive(&mut Vec::new());
    refused(&mut w, Action::Move(Dir::E), "You would sink.");
    assert!(!w.perception().dives_at(Pos::new(3, 2)), "nothing to ask");
}

#[test]
fn going_in_always_goes_in_and_a_step_in_the_water_asks_none_of_the_shore() {
    let mut w = swimmer(1);
    hardy(&mut w);
    let out = w.apply(&Action::Move(Dir::E));
    assert!(out.took_turn);
    assert_eq!(w.player_pos(), Pos::new(3, 2));
    assert!(
        w.messages()
            .iter()
            .any(|m| m.text == "You dive into the deep water.")
    );
    // Now in: the next cell of water asks no question, nor does the way out.
    assert!(!w.perception().dives_at(Pos::new(4, 2)));
    assert!(!w.perception().dives_at(Pos::new(2, 2)));
}

#[test]
fn water_found_in_the_dark_stops_the_player_so_the_next_step_can_ask() {
    let mut w = World::new(CONTENT.clone(), "dark", Some(1)).expect("world");
    set_swim(&mut w, Some(50));
    let at = w.player_pos();
    let east = Pos::new(at.x + 1, at.y);
    assert!(matches!(
        w.perception().cell(east),
        crate::perception::CellView::Unknown
    ));
    {
        let time = w.state.time;
        let out = w.apply(&Action::Move(Dir::E));
        assert!(!out.took_turn);
        assert_eq!((w.state.time, w.player_pos()), (time, at));
        assert!(last(&w).contains("deep water"), "{}", last(&w));
    }
    assert!(w.perception().dives_at(east), "known now: it asks");
    assert!(w.apply(&Action::Move(Dir::E)).took_turn);
    assert_eq!(w.player_pos(), east);
}

/// Hit points the player cannot run out of in a test's few turns of failed checks.
fn hardy(w: &mut World) {
    w.player_mut().hp = 100_000;
}

#[test]
fn the_difficulty_grows_untrained_burdened_and_by_the_weight_worn() {
    let mut w = in_water(1);
    let content = w.content().clone();
    let rules = content.swim().clone();
    let worn = |w: &World| {
        let me = w.state.player();
        let grams: u64 = (me.equipment().items())
            .map(|(_, at)| me.inventory[at].weight(&content))
            .sum();
        i32::try_from(grams / 2000).expect("grams")
    };
    let of =
        |w: &World, burden| super::swim::difficulty(&content, &rules, w.state.player(), burden);
    let dressed = worn(&w);
    assert_eq!(of(&w, Burden::Unburdened), 11 + dressed);
    assert_eq!(of(&w, Burden::Burdened), 17 + dressed);
    set_swim(&mut w, None);
    assert_eq!(of(&w, Burden::Unburdened), 14 + dressed, "untrained");
    set_swim(&mut w, Some(50));
    // Plate (22 kg) adds 11 by itself.
    let plate = content.object_id("plate_armour").expect("plate");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::new(plate, 1), &content);
    let item = me.inventory.len() - 1;
    hardy(&mut w);
    w.apply(&format!("equip:body:{item}").parse().expect("equip"));
    assert!(worn(&w) >= dressed + 11, "{}", worn(&w));
    assert_eq!(of(&w, Burden::Unburdened), 11 + worn(&w));
}

#[test]
fn water_walking_asks_no_check() {
    let mut w = in_water(1);
    water_borne(&mut w);
    for _ in 0..30 {
        let (hp, rng) = (w.state.player().hp, draws(&w));
        w.apply(&Action::Wait);
        assert_eq!((w.state.player().hp, draws(&w)), (hp, rng));
    }
}

/// The player borne up by Water walking's status: no checks for as long as a test needs.
fn water_borne(w: &mut World) {
    let status = w.content().status_id("water_borne").expect("water_borne");
    let player = w.state.player;
    w.afflict(player, status, 6, None, &mut Vec::new());
}

#[test]
fn marks_fall_on_steps_in_the_water_and_never_on_wade() {
    let mut files = files();
    files.replace_in_table(
        "skills",
        "{ on = \"stroke\", chance = 25 }",
        "{ on = \"stroke\", chance = 100 }",
    );
    files.replace_in_table(
        "skills",
        "{ on = \"wade\", chance = 10 }",
        "{ on = \"wade\", chance = 100 }",
    );
    let content = Arc::new(Content::load(&files).expect("eager content"));
    let mut w = World::new(content, "mere", Some(3)).expect("world");
    let kobold = (w.state.actors.keys().copied()).find(|id| *id != w.state.player);
    w.state.actors.remove(&kobold.expect("the kobold"));
    set_swim(&mut w, Some(50));
    hardy(&mut w);
    let marks = |w: &World| {
        (w.state.player().skills.iter())
            .find(|(id, _)| *id == swim(w))
            .map_or(0, |(_, t)| t.marks)
    };
    // Going in earns no wading mark; its turn in the water is a check, which earns its own.
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w), 1);
    // Made or not, a stroke earns its mark, once.
    for n in 2..=7 {
        let from = w.player_pos();
        w.apply(&Action::Move(Dir::SE));
        assert_eq!(marks(&w), n, "a stroke from {from:?}");
        w.player_mut().pos = from;
    }
}

#[test]
fn wading_prices_apply_to_deep_water() {
    let price_of = |w: &World| {
        let id = w.content().terrain_id("deep_water").expect("deep");
        w.step_price(w.state.player, w.content().terrain(id), false)
    };
    let mut w = swimmer(1);
    set_swim(&mut w, Some(0));
    assert_eq!(price_of(&w), 12000);
    set_swim(&mut w, Some(100));
    assert_eq!(price_of(&w), 8400, "Swim spares part of it");
    for talent in ["strong_swimmer", "undertow", "swimmer"] {
        let mut w = swimmer(1);
        w.player_takes(talent, None);
        assert_eq!(price_of(&w), 6000, "{talent}");
    }
}

#[test]
fn in_the_water_nothing_is_dropped_or_taken_and_no_one_rests_or_searches_or_digs() {
    let mut w = in_water(1);
    let sink = "It would sink.";
    refused(&mut w, "drop".parse().expect("drop"), sink);
    refused(&mut w, "pickup".parse().expect("pickup"), sink);
    let rest = "rest:1m".parse().expect("rest");
    refused(&mut w, rest, "You cannot rest in deep water.");
    refused(
        &mut w,
        Action::Search(10),
        "You cannot search in deep water.",
    );
    refused(&mut w, Action::Dig(Dir::E), "You cannot dig in deep water.");
    // A wait (a turn of searching) goes on, treading water, without looking around (borne
    // up, so that no Swim check trains either).
    water_borne(&mut w);
    let training = w.state.training.clone();
    assert!(w.apply(&Action::Wait).took_turn, "a wait goes on");
    assert!(
        w.apply(&Action::Search(1)).took_turn,
        "so does a search's turn"
    );
    assert_eq!(w.state.training, training, "no search's marks");
}

/// A world whose player has a lantern ready in the Tool slot, lit or not.
fn lantern(w: &mut World, mode: LightMode) -> usize {
    let content = w.content().clone();
    let object = content.object_id("lantern").expect("lantern");
    let mut stack = Stack::new(object, 1);
    stack.set_light_mode(mode);
    let player = w.player_mut();
    player.edit(&content).inventory.push(stack, &content);
    player.inventory.len() - 1
}

#[test]
fn going_in_snuffs_the_light_and_none_can_be_lit_afloat() {
    let mut w = swimmer(1);
    let item = lantern(&mut w, LightMode::Lit);
    assert!(
        w.apply(&Action::Equip {
            slot: "tool".into(),
            item
        })
        .took_turn
    );
    let lit = |w: &World| {
        let me = w.state.player();
        me.ready_light(w.content())
            .map(|i| me.inventory[i].light_mode())
    };
    assert_eq!(lit(&w), Some(LightMode::Lit));
    w.apply(&Action::Move(Dir::E));
    assert_eq!(lit(&w), Some(LightMode::Unlit));
    assert!(w.messages().iter().any(|m| m.text.contains("goes out")));
    refused(&mut w, Action::UseTool, "The water would only put it out.");
    assert_eq!(lit(&w), Some(LightMode::Unlit));
    // A second one, burning in the pack, goes out as it is made ready.
    let other = lantern(&mut w, LightMode::Lit);
    w.apply(&Action::Equip {
        slot: "tool".into(),
        item: other,
    });
    assert_eq!(lit(&w), Some(LightMode::Unlit));
}

#[test]
fn a_creature_goes_around_and_waits_on_the_shore_and_strikes_only_from_beside() {
    let mut w = with_kobold(5);
    let kobold = (w.state.actors.keys().copied())
        .find(|id| *id != w.state.player)
        .expect("kobold");
    let water = |w: &World, p: Pos| {
        let t = w.state.current().terrain[p];
        w.content().terrain(t).swim
    };
    place(&mut w, Pos::new(5, 3));
    water_borne(&mut w);
    w.player_mut().hp = 100;
    for _ in 0..40 {
        w.apply(&Action::Wait);
        let at = w.state.actors[&kobold].pos;
        assert!(!water(&w, at), "it stays out of the water");
    }
    // The middle of the pool is two cells from the nearest ground.
    let at = w.state.actors[&kobold].pos;
    assert_eq!(at.chebyshev(w.player_pos()), 2, "on the shore, at {at:?}");
    assert!(w.state.player().hp >= 100, "out of reach");
}

#[test]
fn an_ally_stays_ashore_and_will_not_be_swapped_into_the_water() {
    let mut w = swimmer(5);
    place(&mut w, Pos::new(2, 2));
    w.apply(&"ally:wolf".parse().expect("ally"));
    let wolf = (w.state.actors.keys().copied())
        .find(|id| *id != w.state.player)
        .expect("wolf");
    let water = |w: &World, p: Pos| {
        let t = w.state.current().terrain[p];
        w.content().terrain(t).swim
    };
    place(&mut w, Pos::new(5, 3));
    water_borne(&mut w);
    for _ in 0..30 {
        w.apply(&Action::Wait);
        assert!(!water(&w, w.state.actors[&wolf].pos));
    }
    // Beside it, climbing out where it stands: it will not take the swimmer's place.
    place(&mut w, Pos::new(7, 3));
    w.state.actors.get_mut(&wolf).expect("wolf").pos = Pos::new(8, 3);
    w.perceive(&mut Vec::new());
    let out = w.apply(&Action::Move(Dir::E));
    assert!(!out.took_turn);
    assert_eq!(w.player_pos(), Pos::new(7, 3));
    assert!(
        last(&w).contains("will not go into the water"),
        "{}",
        last(&w)
    );
}

/// The player's next Swim check (`swim/player`) rolls natural `n`, at the world's clock.
fn swim_rolls(w: &mut World, n: i32) {
    crate::test_support::rig(w, "swim/player", |r| crate::combat::roll_natural(r) == n);
}

/// The Swim check's modifier and difficulty for the player now (`swim.rs`): Toughness and Swim's
/// points, against the rules' difficulty for their burden.
fn swim_odds(w: &World) -> (i32, i32) {
    let content = w.content().clone();
    let me = w.state.player();
    let modifier = me.check_modifier(&content, crate::stats::Stat::Toughness)
        + me.skill_effect(&content, crate::skills::Effect::Swim);
    let rules = content.swim();
    let burden = w.actor_load(w.state.player).expect("load").burden();
    (
        modifier,
        super::swim::difficulty(&content, rules, me, burden),
    )
}

/// The hit points a check failed by `by` takes (`[harm]` of `data/rules/swim.toml`): its percent
/// of the maximum, rounded up.
fn harm_of(w: &World, by: i32) -> i32 {
    let percent = w.content().swim().harm.percent(by) as i32;
    let max = w.state.player().max_hp();
    (max * percent + 99) / 100
}

#[test]
fn a_made_stroke_moves_at_its_price() {
    let mut w = in_water(1);
    swim_rolls(&mut w, crate::combat::HIGHEST);
    let (hp, time) = (w.state.player().hp, w.state.time);
    assert!(w.apply(&Action::Move(Dir::E)).took_turn);
    assert_eq!(w.player_pos(), Pos::new(6, 3));
    assert_eq!(w.state.player().hp, hp);
    assert!(w.state.time > time);
}

#[test]
fn a_failed_stroke_makes_no_headway_and_takes_the_turn() {
    let mut w = in_water(1);
    hardy(&mut w);
    swim_rolls(&mut w, crate::combat::FUMBLE);
    let time = w.state.time;
    assert!(w.apply(&Action::Move(Dir::E)).took_turn);
    assert_eq!(w.player_pos(), Pos::new(5, 3));
    assert!(w.state.time > time);
    assert!(
        (w.messages().iter()).any(|m| m.text.contains("make no headway")),
        "{}",
        last(&w)
    );
}

#[test]
fn a_failed_stroke_costs_hit_points_by_how_far_it_missed() {
    let mut w = in_water(1);
    let (modifier, difficulty) = swim_odds(&w);
    swim_rolls(&mut w, crate::combat::FUMBLE);
    let by = difficulty - (crate::combat::FUMBLE + modifier);
    assert!(by > 0, "a natural 2 fails it");
    let hp = w.state.player().hp;
    w.apply(&Action::Move(Dir::E));
    assert_eq!(hp - w.state.player().hp, harm_of(&w, by));
}

/// The player in the water beside the east shore.
fn by_the_shore() -> World {
    let mut w = swimmer(1);
    place(&mut w, Pos::new(7, 3));
    w
}

#[test]
fn a_step_out_of_the_water_made_reaches_the_shore() {
    let mut w = by_the_shore();
    swim_rolls(&mut w, crate::combat::HIGHEST);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), Pos::new(8, 3));
}

#[test]
fn a_step_out_of_the_water_failed_stays_in_it() {
    let mut w = by_the_shore();
    hardy(&mut w);
    swim_rolls(&mut w, crate::combat::FUMBLE);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), Pos::new(7, 3));
}

#[test]
fn a_failed_check_can_drown_the_player() {
    let mut w = in_water(1);
    w.player_mut().hp = 1;
    swim_rolls(&mut w, crate::combat::FUMBLE);
    w.apply(&Action::Move(Dir::E));
    let death = w.state.death.clone().expect("drowned");
    assert_eq!(death.cause, Some(Cause::Drowned));
    assert!(w.messages().iter().any(|m| m.text == "You drown..."));
}

#[test]
fn drowning_is_told_as_drowned_in_deep_water() {
    assert_eq!(
        crate::test_support::epitaph(&CONTENT, Cause::Drowned),
        "Drowned in deep water"
    );
}

#[test]
fn a_roll_that_makes_a_stroke_unburdened_fails_it_burdened() {
    // The natural that makes the check exactly, unburdened: burdened, its difficulty is 6 more.
    for (burden, moved) in [(Burden::Unburdened, true), (Burden::Burdened, false)] {
        let mut w = in_water(1);
        hardy(&mut w);
        let (modifier, difficulty) = swim_odds(&w);
        carry(&mut w, burden);
        swim_rolls(&mut w, difficulty - modifier);
        let from = w.player_pos();
        w.apply(&Action::Move(Dir::E));
        assert_eq!(w.player_pos() != from, moved, "{burden:?}");
    }
}

#[test]
fn a_roll_that_makes_a_stroke_trained_fails_it_untrained() {
    // The natural that makes the check exactly at Swim 50 (+4): untrained, the modifier is 4 less
    // and the difficulty 3 more.
    let (modifier, difficulty) = swim_odds(&in_water(1));
    for (swim, moved) in [(Some(50), true), (None, false)] {
        let mut w = in_water(1);
        hardy(&mut w);
        set_swim(&mut w, swim);
        swim_rolls(&mut w, difficulty - modifier);
        let from = w.player_pos();
        w.apply(&Action::Move(Dir::E));
        assert_eq!(w.player_pos() != from, moved, "Swim {swim:?}");
    }
}

#[test]
fn a_stroke_is_one_check() {
    let mut w = in_water(1);
    hardy(&mut w);
    let before = draws(&w);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(draws(&w), before + 1);
}

#[test]
fn a_wait_in_the_water_is_one_check() {
    let mut w = in_water(1);
    hardy(&mut w);
    let (before, at) = (draws(&w), w.player_pos());
    assert!(w.apply(&Action::Wait).took_turn);
    assert_eq!(draws(&w), before + 1);
    assert_eq!(w.player_pos(), at);
}

#[test]
fn a_wait_whose_check_fails_hurts_by_how_far_it_missed() {
    let mut w = in_water(1);
    let (modifier, difficulty) = swim_odds(&w);
    swim_rolls(&mut w, crate::combat::FUMBLE);
    let hp = w.state.player().hp;
    w.apply(&Action::Wait);
    let by = difficulty - (crate::combat::FUMBLE + modifier);
    assert_eq!(hp - w.state.player().hp, harm_of(&w, by));
    assert_eq!(w.player_pos(), Pos::new(5, 3));
    assert!(
        (w.messages().iter())
            .any(|m| m.text == "You swallow water." || m.text == "You go under and choke."),
        "{}",
        last(&w)
    );
}
#[test]
fn zz_probe_brimwolf() {
    for (kind, old) in [("brimwolf", true), ("brimwolf", false), ("elder_water_elemental", false)] {
        let mut files = files();
        if old { files.replace_in_table("data/creatures/brimwolf.toml", "\"aquatic\", ", ""); }
        files.insert("levels/mere.toml", &format!("name = \"P\"\nambient = [255, 255, 255, 0]\nmap = '''\n###########\n#.@~~~~.k.#\n###########\n'''\n[legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\"~\" = {{ terrain = \"deep_water\" }}\n\"k\" = {{ terrain = \"floor\", creature = \"{kind}\" }}\n"));
        let mut w = World::new(Arc::new(Content::load(&files).unwrap()), "mere", Some(5)).unwrap();
        w.player_mut().hp = 1_000_000;
        let id = (w.state.actors.keys().copied()).find(|id| *id != w.state.player).unwrap();
        let mut least = 99;
        for _ in 0..15 { w.apply(&Action::Wait); least = least.min(w.state.actors[&id].pos.x); }
        println!("PROBE {kind} old data {old}: leftmost x {least} (water is x 3 to 6)");
    }
}
