//! Experience in the world: only the player's own kills are worth
//! anything, levels follow from the total and the character's factor, each level up to the cap
//! grows the hit points, and the first kill of a type and the first arrival on a level are worth
//! a little more.

use crate::character::CharacterSpec;
use crate::content::{ContentFiles, StairsDir};
use crate::replay::Replay;
use crate::stats::Stat;
use crate::test_support::{CONTENT as BUILTIN, Rolled, rig_blow, rig_trial, run, said};
use crate::world::*;

const TERRAIN: &str = r##"
[[terrain]]
id = "floor"
name = "floor"
glyph = "."
fg = "#808080"

[[terrain]]
id = "wall"
name = "wall"
glyph = "#"
fg = "#a0a0a0"
walkable = false
transparent = false
"##;

const FACTIONS: &str = r##"
[[faction]]
id = "player"
name = "you"

[[faction]]
id = "pests"
name = "pests"
hostile = ["player"]

[[faction]]
id = "hunters"
name = "hunters"
hostile = ["pests"]
"##;

// The pup dies of a scratch (two of them, the first worth twice, make level 2); the elder is a
// higher-level monster, the hunter a strong killer.
const CREATURES: &str = r##"
[[creature]]
id = "player"
name = "you"
glyph = "@"
fg = "#ffffff"
weight = 70000

[[creature]]
id = "pup"
name = "pup"
glyph = "p"
fg = "#806040"
weight = 5000
faction = "pests"
stats = { toughness = 1, dexterity = 1 }
level = 1
xp = 300

[[creature]]
id = "elder"
name = "elder"
glyph = "e"
fg = "#806040"
weight = 5000
faction = "pests"
stats = { toughness = 1, dexterity = 1 }
level = 5
xp = 50

[[creature]]
id = "hunter"
name = "hunter"
glyph = "h"
fg = "#60a040"
weight = 20000
faction = "hunters"
stats = { strength = 30, dexterity = 20 }
attack = { damage = "1d10", name = "claw", verb = "claws" }
"##;

const VISION: &str = "[[vision]]\nid = \"normal\"\nname = \"Normal\"\nthreshold = 40\n";

const OBJECTS: &str = r##"
[[object]]
id = "bow"
name = "short bow"
glyph = "}"
fg = "#c0c0c0"
class = "missile_weapons"
materials = ["wood"]
weight = 700
value = 0
slot = "missile_weapon"
launches = "arrow"
damage = "1d8"
strength = 10
range = 8

[[object]]
id = "arrow"
name = "arrow"
glyph = "/"
fg = "#c0c0c0"
class = "missiles"
materials = ["wood"]
weight = 30
value = 0
stackable = true
slot = "missiles"
ammo = "arrow"
"##;

const SLOTS: &str = r##"
[[slot]]
id = "missile_weapon"
name = "Missile weapon"
action = "ready"
mark = "readied"

[[slot]]
id = "missiles"
name = "Missiles"
action = "ready"
mark = "quivered"
"##;

const LEGEND: &str = r##"
[legend]
"." = "floor"
"#" = "wall"
"p" = { terrain = "floor", creature = "pup" }
"e" = { terrain = "floor", creature = "elder" }
"h" = { terrain = "floor", creature = "hunter" }
"@" = { terrain = "floor", spawn = "player", objects = ["bow", "arrow*30"] }
"##;

/// The experience rules as shipped.
const EXPERIENCE: &str = include_str!("../../../../../assets/data/experience.toml");

/// A world on `map`, fully lit, with the scenario's `hp` (the stand-in for class hit points) 8.
fn world_on(map: &str) -> World {
    World::new(
        content_with(map, CREATURES).expect("test content is valid"),
        "xp",
        None,
    )
    .expect("world")
}

/// This file's content with `creatures` for its creatures, on `map`.
fn content_with(map: &str, creatures: &str) -> Result<Arc<Content>, crate::content::ContentError> {
    let mut files = ContentFiles::default();
    files.insert(
        "data/item_classes.toml",
        crate::content::BUILTIN_ITEM_CLASSES,
    );
    for (path, text) in [
        ("data/terrain.toml", TERRAIN),
        ("data/factions.toml", FACTIONS),
        ("data/creatures.toml", creatures),
        ("data/vision.toml", VISION),
        ("data/objects.toml", OBJECTS),
        ("data/slots.toml", SLOTS),
        ("data/experience.toml", EXPERIENCE),
        ("data/legend.toml", LEGEND),
        (
            "data/materials.toml",
            "[[material]]\nid = \"wood\"\nname = \"wood\"\n",
        ),
    ] {
        files.insert(path, text);
    }
    files.insert(
        "levels/xp.toml",
        &format!("name = \"Xp\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n"),
    );
    files.insert(
        "scenarios/xp.toml",
        "name = \"Xp\"\nstart_level = \"xp\"\nhp = 8\nstats = { strength = 30 }\n",
    );
    Content::load(&files).map(Arc::new)
}

fn pups_left(world: &World) -> usize {
    let pup = world.content().creature_id("pup").expect("pup");
    (world.state().actors.values())
        .filter(|a| a.creature == pup)
        .count()
}

/// What one level adds for this world's player: half the scenario's 8, plus the Toughness modifier.
fn per_level(world: &World) -> i32 {
    (4 + world.state().player().stats.modifier(Stat::Toughness)).max(1)
}

/// The pups' row: the player at its west end, four pups east of them.
const ROW: &str = "########\n#@pppp.#\n########\n";

/// Kills the nearest pup east of the player with one blow, put beside it, the blow rigged to
/// hit: a pup dies of a scratch.
fn kill_pup(world: &mut World) {
    let pup = world.content().creature_id("pup").expect("pup");
    let (id, at) = (world.state().actors.values())
        .filter(|a| a.creature == pup)
        .map(|a| (a.id, a.pos))
        .min_by_key(|(_, p)| p.x)
        .expect("a pup left");
    let beside = at.step(Dir::W);
    if world.player_pos() != beside {
        run(world, &format!("goto:{},{}", beside.x, beside.y));
    }
    rig_blow(world, (world.state.player, id), Rolled::Hit);
    run(world, "move:E");
    assert!(!world.state().actors.contains_key(&id), "the pup died");
}

/// The row after the first pup's death.
fn one_pup_killed() -> World {
    let mut w = world_on(ROW);
    kill_pup(&mut w);
    w
}

#[test]
fn a_first_kill_is_worth_its_xp_twice() {
    // Each pup is level 1 and worth 300, the first one twice (a first kill): 600, past the 128
    // of level 2 and the 461 of level 3.
    let w = world_on(ROW);
    assert_eq!((w.player_level(), w.player_xp()), (1, 0));
    assert_eq!(w.perception().own_experience().next, Some(128));
    let w = one_pup_killed();
    assert_eq!((w.player_level(), w.player_xp()), (3, 600));
}

#[test]
fn a_level_up_is_said_after_the_death_with_the_level_reached_once() {
    let w = one_pup_killed();
    let log = said(&w);
    let i = log.iter().rposition(|m| m == "You feel more experienced.");
    let i = i.expect("level up said");
    assert_eq!(log[i + 1], "Welcome to level 3.", "the level reached, once");
    let dies = log.iter().rposition(|m| m == "The pup dies.");
    assert!(dies.expect("dies") < i, "after the death: {log:?}");
}

#[test]
fn the_first_kill_of_a_kind_is_learned_right_after_its_death() {
    let w = one_pup_killed();
    let log = said(&w);
    let dies = log
        .iter()
        .rposition(|m| m == "The pup dies.")
        .expect("dies");
    let learn = log
        .iter()
        .rposition(|m| m == "You learn something of pups.");
    assert_eq!(learn, Some(dies + 1), "{log:?}");
}

#[test]
fn levels_grow_the_hit_points_and_their_maximum() {
    let w = world_on(ROW);
    let (hp0, max0) = {
        let p = w.state().player();
        (p.hp, p.max_hp(w.content()))
    };
    let w = one_pup_killed();
    let p = w.state().player();
    assert_eq!(p.max_hp(w.content()), max0 + 2 * per_level(&w));
    assert_eq!(
        p.hp,
        hp0 + 2 * per_level(&w),
        "the current hit points rose too"
    );
}

#[test]
fn a_kill_two_levels_below_is_worth_three_fifths() {
    let mut w = one_pup_killed();
    kill_pup(&mut w);
    assert_eq!((w.player_level(), w.player_xp()), (3, 780));
}

#[test]
fn only_the_first_kill_of_a_kind_is_learned() {
    let mut w = one_pup_killed();
    kill_pup(&mut w);
    let learned = said(&w)
        .iter()
        .filter(|m| m.starts_with("You learn"))
        .count();
    assert_eq!(learned, 1);
}

#[test]
fn two_kills_more_reach_level_four() {
    // 780 and two more at 180: 1 140, past the 1 080 of level 4.
    let mut w = one_pup_killed();
    for _ in 0..3 {
        kill_pup(&mut w);
    }
    assert_eq!((w.player_level(), w.player_xp()), (4, 780 + 180 + 180));
    assert!(said(&w).iter().any(|m| m == "Welcome to level 4."));
    assert_eq!(w.perception().own_experience().next, Some(2_070));
}

#[test]
fn shots_are_worth_xp_too() {
    let mut w = world_on("##########\n#@.....p.#\n##########\n");
    run(&mut w, "pickup equip:missile_weapon:a equip:missiles:b");
    let pup = (w.state.actors.values())
        .find(|a| a.id != w.state.player)
        .map(|a| a.id)
        .expect("the pup");
    let player = w.state.player;
    rig_blow(&mut w, (player, pup), Rolled::Hit);
    w.apply(&Action::Fire(Pos::new(7, 1)));
    assert_eq!(pups_left(&w), 0, "the pup was shot");
    assert_eq!(
        w.player_xp(),
        600,
        "its XP, and once more for the first of its kind"
    );
}

/// A hunter beside a pup in a room the player cannot see into, rigged so the hunter kills it in
/// the next wait: then the wait.
fn the_hunter_kills() -> World {
    let mut w = world_on("#######\n#@...##\n#######\n#######\n#hp...#\n#######\n");
    rig_trial(&mut w, |c| c.apply(&Action::Wait), |c, _| pups_left(c) == 0);
    w.apply(&Action::Wait);
    assert_eq!(pups_left(&w), 0, "the hunter killed the pup");
    w
}

#[test]
fn kills_by_others_are_worth_nothing() {
    let w = the_hunter_kills();
    assert_eq!((w.player_level(), w.player_xp()), (1, 0));
}

#[test]
fn nothing_is_learned_of_a_kill_by_others() {
    let w = the_hunter_kills();
    assert!(w.state.progress.is_empty());
}

#[test]
fn a_hand_set_xp_percent_scales_the_kill_and_the_first_kill_bonus() {
    // The elder, worth 50, four levels above the player: +20 %, and as much again the first
    // time; with xp_percent its 50 becomes 50 × percent first.
    let gained = |percent: &str| {
        let creatures = CREATURES.replace("xp = 50", &format!("xp = 50\nxp_percent = {percent}"));
        let content = content_with("#####\n#@..#\n#####\n", &creatures).expect("valid");
        let mut w = World::new(content, "xp", None).expect("world");
        let elder = w.content().creature_id("elder").expect("elder");
        assert_eq!(w.content().creature(elder).xp, 50, "the base stays");
        w.earn_kill(elder);
        w.player_xp()
    };
    assert_eq!(gained("100"), 60 + 50, "as without it");
    assert_eq!(gained("150"), 90 + 75, "75: +20 %, and 75 for the first");
    assert_eq!(gained("1000"), 600 + 500, "no ceiling");
    assert_eq!(gained("0"), 0, "worth nothing, and nothing learned");
    // A negative percent is refused at load.
    let creatures = CREATURES.replace("xp = 50", "xp = 50\nxp_percent = -10");
    assert!(content_with("#####\n#@..#\n#####\n", &creatures).is_err());
}

#[test]
fn a_higher_level_monster_is_worth_more() {
    let mut w = world_on("#####\n#@..#\n#####\n");
    let elder = w.content().creature_id("elder").expect("elder");
    w.earn_kill(elder);
    assert_eq!(
        w.player_xp(),
        60 + 50,
        "50 and 4 levels above: +20%, and 50 for the first"
    );
    w.earn_kill(elder);
    assert_eq!(w.player_xp(), 110 + 60, "the second: no more to learn");
}

#[test]
fn a_first_kill_pays_its_full_xp_whatever_the_levels() {
    let mut w = world_on("#####\n#@..#\n#####\n");
    let pup = w.content().creature_id("pup").expect("pup");
    let rules = w.content().experience().clone();
    // At level 10 a level 1 pup is grey: the kill gives nothing, the first kill still 300.
    w.state.experience = rules.threshold(10);
    w.earn_kill(pup);
    assert_eq!(w.player_xp(), rules.threshold(10) + 300);
    w.earn_kill(pup);
    assert_eq!(w.player_xp(), rules.threshold(10) + 300, "grey, and known");
    w.say_news();
    assert_eq!(
        said(&w).last().map(String::as_str),
        Some("You learn something of pups.")
    );
    let kills: Vec<&str> = (w.state.progress.discovered.kills.iter())
        .map(String::as_str)
        .collect();
    assert_eq!(kills, ["pup"]);
}

#[test]
fn several_levels_come_at_once_and_hit_points_grow_up_to_the_cap() {
    let mut w = world_on("#####\n#@..#\n#####\n");
    let (hp0, max0) = {
        let p = w.state().player();
        (p.hp, p.max_hp(w.content()))
    };
    let step = per_level(&w);
    let rules = w.content().experience().clone();
    w.grant_xp(rules.threshold(4));
    assert_eq!(w.player_level(), 4, "levels 2, 3, and 4 at once");
    let p = w.state().player();
    assert_eq!(
        (p.max_hp(w.content()), p.hp),
        (max0 + 3 * step, hp0 + 3 * step)
    );
    w.say_news();
    let log = said(&w);
    assert_eq!(
        &log[log.len() - 2..],
        ["You feel more experienced.", "Welcome to level 4."]
    );

    // To level 49, and over the last growing level: level 50 grows, level 51 does not.
    w.state.experience = rules.threshold(49);
    let max49 = w.state().player().max_hp(w.content());
    w.grant_xp(rules.threshold(50) - rules.threshold(49));
    assert_eq!(w.player_level(), 50);
    assert_eq!(w.state().player().max_hp(w.content()), max49 + step);
    let max50 = w.state().player().max_hp(w.content());
    w.grant_xp(rules.threshold(51) - rules.threshold(50));
    assert_eq!(w.player_level(), 51);
    assert_eq!(
        w.state().player().max_hp(w.content()),
        max50,
        "no more hit points past level 50"
    );
    // The top: 60, and no further.
    w.grant_xp(u32::MAX);
    assert_eq!(w.player_level(), 60);
    assert_eq!(w.perception().own_experience().next, None);
}

/// The showcase as `character`.
fn showcase_as(character: &str) -> World {
    let spec: CharacterSpec = character.parse().expect("a character");
    World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world")
}

#[test]
fn race_factors_scale_the_thresholds() {
    // The race's factor alone (#2807: a class has none): an elf wizard needs 140 % of the XP, a
    // half-orc commoner 90 %: level 2 at 179 and at 115.
    let mut wizard = showcase_as("elf,male,wizard");
    let mut commoner = showcase_as("half_orc,female,commoner");
    assert_eq!(wizard.perception().own_experience().next, Some(179));
    assert_eq!(commoner.perception().own_experience().next, Some(115));
    for w in [&mut wizard, &mut commoner] {
        w.grant_xp(150);
    }
    assert_eq!(wizard.player_level(), 1);
    assert_eq!(commoner.player_level(), 2);
    let next = |w: &World| w.perception().own_experience().next;
    assert_eq!(next(&commoner), Some(415), "461 × 90 %");
    // The showcase's human thief: a human's 100 %.
    assert_eq!(
        next(&World::new(BUILTIN.clone(), "showcase", None).expect("world")),
        Some(128)
    );
}

/// Puts the player on the current level's first stairs going `dir`, then takes them.
fn take_stairs(world: &mut World, dir: StairsDir) {
    let at = (world.state.current().record.stairs.iter())
        .find(|s| s.dir == dir)
        .map(|s| s.pos)
        .expect("stairs");
    world
        .state
        .actors
        .get_mut(&world.state.player)
        .expect("player")
        .pos = at;
    world.apply(&match dir {
        StairsDir::Down => Action::Descend,
        StairsDir::Up => Action::Ascend,
    });
}

#[test]
fn the_first_arrival_on_a_level_is_worth_its_item_level() {
    // The Depths start on their first level, which gives nothing; the second is worth 5 × 2.
    let mut w = World::new(BUILTIN.clone(), "depths", Some(3)).expect("world");
    take_stairs(&mut w, StairsDir::Down);
    assert_eq!(w.state.current_level, "depths:2");
    assert_eq!(w.player_xp(), 10);
    let log = said(&w);
    let i = (log.iter())
        .position(|m| m == "You gain 10 experience for finding your way here.")
        .expect("said");
    assert!(log[i - 1].starts_with("You descend the stairs"), "{log:?}");
    // Back up, and down again: both levels are known.
    take_stairs(&mut w, StairsDir::Up);
    take_stairs(&mut w, StairsDir::Down);
    assert_eq!(w.state.current_level, "depths:2");
    assert_eq!(w.player_xp(), 10, "known levels give nothing");
    // Arrivals remember only the highest danger reached, for the score (`perception/score.rs`).
    let danger = w.content().floor_danger("depths:2", w.player_level());
    let rest = Progress {
        peak_danger: 0,
        ..w.state.progress.clone()
    };
    assert_eq!(
        (w.state.progress.peak_danger, rest),
        (danger, Progress::default())
    );
}

#[test]
fn the_overworld_and_its_local_areas_give_nothing() {
    // A local area of the wildlands is never worth anything, even the first time.
    let mut w = World::new(BUILTIN.clone(), "world", None).expect("world");
    w.apply(&Action::Descend);
    assert!(
        w.state.current_level.starts_with("local:"),
        "{}",
        w.state.current_level
    );
    assert_eq!(w.player_xp(), 0);
    // Beside the Hall: the Hub below it is a hand-made level without a danger, worth nothing.
    let mut w = World::new(BUILTIN.clone(), "world", None).expect("world");
    let hall = (w.state.current().record.stairs.iter())
        .find(|s| s.to.as_deref() == Some("hub"))
        .map(|s| s.pos)
        .expect("the Hall");
    w.state.actors.get_mut(&w.state.player).expect("player").pos = hall;
    w.apply(&Action::Descend);
    assert_eq!(w.state.current_level, "hub");
    assert_eq!(w.player_xp(), 0);
    assert!(!said(&w).iter().any(|m| m.contains("finding your way")));
    // Back out to the overworld: nothing either.
    let out = (w.state.current().record.stairs.iter())
        .find(|s| s.to.as_deref() == Some("overworld"))
        .map(|s| s.pos)
        .expect("the way out");
    w.state.actors.get_mut(&w.state.player).expect("player").pos = out;
    w.apply(&Action::Ascend);
    assert_eq!(w.state.current_level, "overworld");
    assert_eq!(w.player_xp(), 0);
}

#[test]
fn experience_replays_exactly() {
    let mut a = world_on(ROW);
    let mut replay = Replay::new(&a);
    for _ in 0..4 {
        a.apply(&Action::Move(Dir::E));
        replay.push(&Action::Move(Dir::E), &a);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(a.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), a.state_hash());
}

#[test]
fn experience_survives_a_save() {
    let a = one_pup_killed();
    assert!(!a.state.progress.is_empty(), "the first kill is remembered");
    let bytes = crate::save::encode(&a);
    let loaded = crate::save::decode(&bytes, a.content().clone()).expect("loads");
    assert_eq!(loaded.state(), a.state());
    assert_eq!(loaded.player_xp(), a.player_xp());
    assert_eq!(loaded.player_level(), a.player_level());
}

/// Hit points and mana are the race's whatever the class (#2807): what the character starts
/// with and what each level adds, for the same stats, are the same for every class a race may
/// take, and the start is the race's own `hp` and `mana`.
#[test]
fn hit_points_and_mana_are_the_races_whatever_the_class() {
    let content = BUILTIN.clone();
    let date = content.scenario("world").expect("world").start;
    for race in &content.races().list {
        let mut seen = std::collections::BTreeMap::new();
        for class in content.classes() {
            let text = format!("{},female,{}", race.id, class.id);
            let spec: CharacterSpec = text.parse().expect("a character");
            let Ok(start) = spec.start(&content, 7, date) else {
                continue; // a pair character creation does not offer
            };
            let Ok(mut w) =
                World::with_character(content.clone(), "showcase", Some(7), Some(&spec))
            else {
                continue;
            };
            let scores = crate::stats::PerStat::splat(10);
            w.player_mut().stats =
                crate::stats::Stats::new(scores, crate::stats::PerStat::splat(40));
            let got = (
                start.hp,
                start.mana,
                w.level_hp(&content),
                w.level_mana(&content),
            );
            seen.entry(got)
                .or_insert_with(Vec::new)
                .push(class.id.clone());
        }
        assert_eq!(seen.len(), 1, "{}: {seen:?}", race.id);
        let (hp, mana, _, _) = *seen.keys().next().expect("a class");
        assert_eq!((hp, mana), (race.hp, race.mana), "{}", race.id);
    }
}
