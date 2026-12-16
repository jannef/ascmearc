//! Danger levels and creatures that keep coming (`spawn.rs`): the
//! danger of a level, where and what comes, the cap, uniques, frozen floors, the talents, and
//! determinism.

use crate::content::{ContentFiles, CreatureSpawn, LevelTemplate};
use crate::test_support::{builtin, rig_level, run, said};
use crate::time::{Duration, GameTime};
use crate::world::*;
use std::collections::BTreeSet;

/// A dark hall of 70 by 19 floor cells (the player's lantern lights a few around them), where
/// kobolds of danger 3 live, a chief among them who comes once a run.
const HAUNT: &str = r#"name = "Haunt"
danger = 3
population = ["kobold", "kobold_archer", "kobold_shaman", "chief"]
population_count = 6
spawn = { every = "10m", chance = 100 }
map = '''
########################################################################
#@.....................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#......................................................................#
#.....................................................................>#
#......................................................................#
########################################################################
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
">" = { terrain = "stairs_down", to = "barrow:1" }
"#;

/// A kobold chief: a unique type, of the haunt's danger.
const CHIEF: &str = r##"[[creature]]
id = "chief"
name = "kobold chief"
glyph = "k"
fg = "#c08040"
faction = "kobolds"
level = 3
xp = 25
unique = true
weight = 30000
stats = { strength = 12, dexterity = 12, toughness = 12, intelligence = 8, willpower = 10, presence = 10 }
"##;

/// A branch of danger 2 rising by 1 a floor, its third floor sudden and deep.
const BARROW: &str = r#"
[[dungeon]]
id = "barrow"
name = "Barrow"
depth = 3
[dungeon.level]
generator = { kind = "rooms" }
size = [80, 21]
danger = 2
population = ["kobold", "kobold_archer", "kobold_shaman"]
# A teeming den and a cursed room need a danger, so they would move the map against the floor
# without one.
room_effects = { banned = ["teeming", "cursed"] }
# Chests keep clear of where the population stands, so they would move with it too.
chests = { chance = 0 }

[[dungeon.levels]]
from = 3
danger = { base = 9, per_depth = 0 }

[[dungeon]]
id = "lair"
name = "Lair"
depth = 1
[dungeon.level]
generator = { kind = "caves" }
size = [100, 40]
danger = 3
population = ["chief", "kobold"]
population_count = 30
"#;

fn content() -> Arc<Content> {
    content_with(HAUNT)
}

/// The builtin content with the haunt as `haunt`, the chief, and the barrow.
fn content_with(haunt: &str) -> Arc<Content> {
    Arc::new(Content::load(&files_with(haunt)).expect("content"))
}

/// The files of [`content_with`].
fn files_with(haunt: &str) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert("levels/haunt.toml", haunt);
    files.insert("data/creatures/zz_chief.toml", CHIEF);
    let dungeons = format!(
        "{}{BARROW}",
        include_str!("../../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    files.insert(
        "scenarios/haunt.toml",
        "name = \"Haunt\"\nstart_level = \"haunt\"\nwield = [\"lantern\"]\nhp = 900\n",
    );
    files
}

fn haunt(seed: u64) -> World {
    World::new(content(), "haunt", Some(seed)).expect("world")
}

/// The creatures on the player's level but the player.
fn others(world: &World) -> BTreeSet<ActorId> {
    let level = &world.state.current_level;
    (world.state.actors.values())
        .filter(|a| a.level == *level && a.id != world.state.player)
        .map(|a| a.id)
        .collect()
}

/// Strays come from every hostile type that may stray, named by a population or not; a type marked
/// `stray = false` comes only where a population names it, and one neutral to the player never
/// strays.
#[test]
fn strays_come_from_every_hostile_type_but_those_kept_out() {
    let warden = "[[creature]]\nid = \"warden\"\nname = \"barrow warden\"\nglyph = \"W\"\n\
                  fg = \"#808080\"\nfaction = \"undead\"\nlevel = 3\nstray = false\n\
                  weight = 60000\n";
    let mut files = files_with(HAUNT);
    files.insert("data/creatures/zz_warden.toml", warden);
    let content = Content::load(&files).expect("content");
    let (_, _, spawning) = content.spawning("haunt").expect("rules");
    let id = |name| content.creature_id(name).expect(name);
    assert!(!spawning.population.contains(&id("lich")));
    assert!(
        spawning.generic.contains(&id("lich")),
        "in no population, yet a stray"
    );
    assert!(!spawning.generic.contains(&id("warden")), "kept out");
    assert!(!spawning.generic.contains(&id("deer")), "neutral");
    // The unique chief lives in the haunt, but never strays.
    assert!(!spawning.generic.contains(&id("chief")));
}

#[test]
fn the_danger_is_the_rule_at_the_depth() {
    let w = haunt(1);
    assert_eq!(w.danger("haunt"), 3);
    assert_eq!(
        (
            w.danger("barrow:1"),
            w.danger("barrow:2"),
            w.danger("barrow:3")
        ),
        (2, 3, 9)
    );
    // No danger given: 0, nothing comes (the showcase's hand-made levels).
    for id in ["hub", "arena", "wildlands"] {
        assert_eq!(w.danger(id), 0, "{id}");
        assert!(w.content.spawning(id).is_none(), "{id}");
    }
    // Every branch floor has one (#2067): the Depths' is its depth.
    assert_eq!((w.danger("depths:1"), w.danger("depths:5")), (1, 5));
}

#[test]
fn a_player_scaled_level_follows_the_character() {
    let scaled = HAUNT.replace(
        "danger = 3",
        "danger = { base = 2, player = { percent = 100, from = 1, max = 5 } }",
    );
    let content = content_with(&scaled);
    let mut w = World::new(content, "haunt", Some(1)).expect("world");
    assert_eq!(w.danger("haunt"), 2);
    run(&mut w, "xp:691");
    assert_eq!((w.player_level(), w.danger("haunt")), (3, 4));
    run(&mut w, "levelup:auto xp:100000");
    assert_eq!(w.danger("haunt"), 5);
}

#[test]
fn only_levels_with_a_danger_keep_a_spawner() {
    let w = haunt(1);
    assert!(w.state.current().record.spawner.is_some());
    // The showcase's hand-made levels have none, so their states are as they were.
    let content = builtin();
    let mut d = World::new(content, "arena", Some(3)).expect("world");
    run(&mut d, "rest:24h spawn");
    assert!(d.state.levels.values().all(|l| l.record.spawner.is_none()));
    assert!(said(&d).last().is_some_and(|m| m.contains("no danger")));
}

/// The property test of the design (§9.6): over many seeds, nothing comes in view or within
/// the `[spawn]` `away` cells, nothing above the danger but out-of-depth draws within 3, a unique
/// type once, and the cap holds.
#[test]
fn what_comes_comes_out_of_sight_near_the_danger_and_within_the_cap() {
    for seed in 0..12 {
        let mut w = haunt(seed);
        let danger = w.danger("haunt");
        let mut chiefs = 0;
        for _ in 0..30 {
            let seen = w.computed_perception();
            let Some(id) = w.attempt(true) else {
                continue;
            };
            let actor = &w.state.actors[&id];
            let def = w.content.creature(actor.creature);
            assert!(
                !seen.sees_actors_at(actor.pos),
                "seed {seed}: seen at {}",
                actor.pos
            );
            assert!(
                actor.pos.chebyshev(w.player_pos()) >= w.content().tuning().spawn.away,
                "seed {seed}"
            );
            assert!(def.level <= danger + 3, "seed {seed}: {}", def.id);
            chiefs += usize::from(def.unique);
            // Its cell was free and plain.
            let level = w.state.current();
            assert!(
                level.is_walkable(&w.content, actor.pos) && level.stairs_at(actor.pos).is_none()
            );
        }
        assert!(chiefs <= 1, "seed {seed}: the chief came {chiefs} times");
        assert_eq!(chiefs == 1, w.state.progress.uniques.contains("chief"));
        // No two stand on one cell.
        let cells: BTreeSet<_> = others(&w).iter().map(|a| w.state.actors[a].pos).collect();
        assert_eq!(cells.len(), others(&w).len());
    }
    // Left to the clock, the hall refills only to its cap (6 hostiles).
    let mut w = haunt(5);
    w.state.time += Duration::hours(6);
    w.spawn_tick();
    assert_eq!(others(&w).len(), 6);
    w.state.time += Duration::hours(6);
    w.spawn_tick();
    assert_eq!(others(&w).len(), 6);
}

#[test]
fn an_incorporeal_creature_is_never_placed_inside_a_wall() {
    // The hall with a wall pillar in every other cell, haunted by stone haunts only.
    let hall = HAUNT
        .replace(
            r#"population = ["kobold", "kobold_archer", "kobold_shaman", "chief"]"#,
            r#"population = ["stone_haunt"]"#,
        )
        .replace("......", ".#.#.#");
    for seed in 0..6 {
        let mut w = World::new(content_with(&hall), "haunt", Some(seed)).expect("world");
        for _ in 0..20 {
            w.attempt(true);
        }
        let level = w.state.current();
        assert!(!others(&w).is_empty(), "seed {seed}: haunts came");
        for id in others(&w) {
            let at = w.state.actors[&id].pos;
            assert!(
                level.is_walkable(&w.content, at),
                "seed {seed}: in a wall at {at}"
            );
        }
    }
}

/// When the current level's next attempt is due.
fn due(w: &World) -> GameTime {
    w.state
        .current()
        .record
        .spawner
        .as_ref()
        .expect("a spawner")
        .at
}

#[test]
fn nothing_comes_before_the_first_attempt_is_due() {
    let mut w = haunt(9);
    w.state.time = GameTime::from_seconds(due(&w).seconds() - 1);
    w.spawn_tick();
    assert!(others(&w).is_empty());
}

#[test]
fn one_comes_when_the_attempt_is_due() {
    let mut w = haunt(9);
    w.state.time = due(&w);
    w.spawn_tick();
    assert_eq!(others(&w).len(), 1);
}

#[test]
fn each_attempt_due_brings_one() {
    let mut w = haunt(9);
    // The first due, then two more 10 minutes apart.
    w.state.time = due(&w) + Duration::minutes(20);
    w.spawn_tick();
    assert_eq!(others(&w).len(), 3);
}

/// The haunt with its cap counted by its walkable cells, one in a thousand: one for its floor.
fn counted_haunt() -> World {
    let by_cells = "population_count = { per_1000 = 1, least = 0, most = 9 }";
    let content = content_with(&HAUNT.replace("population_count = 6", by_cells));
    World::new(content, "haunt", Some(9)).expect("world")
}

/// The haunt's spawner, to change.
fn spawner(w: &mut World) -> &mut crate::world::creatures::spawn::Spawner {
    (w.state.current_mut().record.spawner.as_mut()).expect("a spawner")
}

#[test]
fn an_attempt_is_held_at_the_cap_its_records_count_gives() {
    let mut w = counted_haunt();
    let (_, _, spawning) = w.content.spawning("haunt").expect("a danger");
    let cells = crate::world::creatures::spawn::Spawner::count(
        &w.content,
        w.state.current().terrain.iter().map(|(_, t)| t),
    );
    assert!(
        w.hostiles_here() < spawning.cap_for(cells),
        "the floor's cells let one come"
    );
    spawner(&mut w).walkable = 0;
    assert_eq!(w.attempt(false), None);
}

#[test]
fn a_levels_spawner_is_made_with_its_walkable_cells_counted() {
    let w = counted_haunt();
    let level = w.state.current();
    let walkable = (level.terrain.iter())
        .filter(|(_, t)| w.content.terrain(**t).walkable)
        .count();
    let spawner = level.record.spawner.as_ref().expect("a spawner");
    assert_eq!(spawner.walkable as usize, walkable);
}

#[test]
fn a_cell_that_stops_being_walkable_leaves_the_count() {
    let mut w = counted_haunt();
    let (wall, floor) = (w.content.terrain_id("wall"), w.content.terrain_id("floor"));
    let p = Pos::new(10, 10);
    let was = spawner(&mut w).walkable;
    w.set_terrain(p, wall.expect("wall"));
    assert_eq!(spawner(&mut w).walkable, was - 1, "dug back in");
    w.set_terrain(p, floor.expect("floor"));
    assert_eq!(spawner(&mut w).walkable, was, "dug out");
}

#[test]
fn a_turns_end_makes_the_attempt_due() {
    let mut w = haunt(9);
    w.state.time = GameTime::from_seconds(due(&w).seconds() - 1);
    run(&mut w, "wait");
    assert_eq!(others(&w).len(), 1);
}

#[test]
fn creatures_that_come_by_the_clock_replay_exactly() {
    let content = content();
    let mut w = World::new(content.clone(), "haunt", Some(9)).expect("world");
    let mut replay = crate::replay::Replay::new(&w);
    for action in crate::action::parse_actions("skip:10m wait").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(!others(&w).is_empty(), "one came");
    let (again, divergence) = replay.play(content).expect("plays");
    assert_eq!(divergence, None);
    assert_eq!(again.state_hash(), w.state_hash());
}

#[test]
fn floors_the_player_left_stay_frozen() {
    let mut w = haunt(2);
    // Off to the barrow; a day passes there.
    let stairs = Pos::new(70, 18);
    w.player_mut().pos = stairs;
    run(&mut w, "descend");
    assert_eq!(w.state.current_level, "barrow:1");
    // Its first attempt 2 minutes after the player arrived (the stairs took a turn since).
    let barrow = w
        .state
        .current()
        .record
        .spawner
        .clone()
        .expect("the barrow has a spawner");
    let after =
        |at: GameTime, t: GameTime, every: u64| at > t && at <= t + Duration::minutes(every);
    assert!(after(barrow.at, w.state.time, 2));
    run(&mut w, "rest:24h");
    // Nothing came to the haunt meanwhile; back there, its clock starts again on arrival.
    assert!(
        (w.state.actors.values()).all(|a| a.level != "haunt"),
        "{:?}",
        w.state
            .actors
            .values()
            .map(|a| &a.level)
            .collect::<Vec<_>>()
    );
    run(&mut w, "ascend");
    assert_eq!(w.state.current_level, "haunt");
    let haunt = w
        .state
        .current()
        .record
        .spawner
        .clone()
        .expect("the haunt's spawner");
    assert!(after(haunt.at, w.state.time, 10));
}

#[test]
fn an_attempt_puts_the_next_off_by_the_levels_every() {
    let mut w = haunt(4);
    let at = due(&w);
    w.state.time = at;
    w.spawn_tick();
    assert_eq!(due(&w), at + Duration::minutes(10));
}

#[test]
fn off_the_beaten_track_puts_the_next_attempt_off_twice_as_long() {
    let mut w = haunt(4);
    w.player_takes("off_the_beaten_track", None);
    let at = due(&w);
    w.state.time = at;
    w.spawn_tick();
    assert_eq!(due(&w), at + Duration::minutes(20));
}

#[test]
fn the_spawn_dev_action_brings_one_and_replays() {
    let mut w = haunt(6);
    let text = "spawn spawn wait*3";
    run(&mut w, text);
    assert_eq!(others(&w).len(), 2);
    let mut again = haunt(6);
    run(&mut again, text);
    assert_eq!(w.state_hash(), again.state_hash());
    // It is saved with the level.
    let json = serde_json::to_string(&w.state).expect("serialize");
    assert!(json.contains("\"spawner\""));
    // The dev dumps' header says how things stand (2 kobolds of the 6 the hall holds).
    let header = &crate::dump::layer_rows(&w, crate::dump::Layer::Actors)[0];
    assert!(
        header.starts_with("danger 3 population 2/6 spawn next "),
        "{header}"
    );
}

/// A run on a floor of a branch of danger 3 whose vault holds twelve of a monster pool.
fn crowded_run() -> World {
    let mut files = files_with(HAUNT);
    files.insert(
        "vaults/crowd.toml",
        "name = \"Crowd\"\nmap = '''\n########\n#mmmmmm#\n#......#\n#mmmmmm#\n####+###\n'''\n\
         [legend]\n\"m\" = { terrain = \"floor\", monsters = { pool = \"level\" } }\n",
    );
    let dungeons = format!(
        "{}{BARROW}\n[[dungeon]]\nid = \"crowded\"\nname = \"Crowded\"\ndepth = 1\n[dungeon.level]\ngenerator = {{ kind = \"rooms\" }}\n\
         size = [80, 40]\ndanger = 3\npopulation = [\"kobold\", \"rat\"]\n\
         population_count = 25\nspawn = {{ every = \"1m\", chance = 100 }}\n\
         [[dungeon.levels]]\nfrom = 1\nvaults = [\"crowd\"]\n",
        include_str!("../../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    files.insert(
        "scenarios/crowded.toml",
        "name = \"Crowded\"\nstart_level = \"crowded:1\"\nwield = [\"lantern\"]\nhp = 900\n",
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    World::new(content, "crowded", Some(5)).expect("world")
}

/// The creatures of the floor the cap counts go, and only those; returns those it does not.
fn thin_to_the_vault(w: &mut World) -> BTreeSet<ActorId> {
    let outside = (w.state.current().record.spawner.as_ref())
        .map(|s| s.outside.clone())
        .expect("a spawner");
    for id in others(w) {
        if !outside.contains(&id) {
            w.state.actors.remove(&id);
        }
    }
    outside
}

/// The issue's rule: a vault's monster pool stands outside the cap, as a deliberate spike. Were
/// they counted, a floor laid down full would see nothing come until as many had died as the
/// vault holds.
#[test]
fn a_vault_s_monster_pool_is_not_counted_against_the_cap() {
    let mut w = crowded_run();
    let outside = thin_to_the_vault(&mut w);
    assert!(!outside.is_empty(), "the vault's crowd stands");
    assert_eq!(w.spawn_status().expect("a danger").1, 0);
}

#[test]
fn beside_a_vault_s_crowd_the_floor_fills_to_its_cap() {
    let mut w = crowded_run();
    let outside = thin_to_the_vault(&mut w);
    let (_, _, cap, _) = w.spawn_status().expect("a danger");
    // An attempt a minute, certainly: two hours bring far more than the cap.
    w.state.time = due(&w) + Duration::hours(2);
    w.spawn_tick();
    let came = others(&w).difference(&outside).count();
    assert_eq!(came, cap as usize);
}

#[test]
fn what_stands_outside_the_cap_is_saved_with_the_level() {
    let mut w = crowded_run();
    thin_to_the_vault(&mut w);
    let json = serde_json::to_string(&w.state).expect("serialize");
    assert!(json.contains("\"outside\""));
}

/// The barrow's first floor for the run with `seed`.
fn barrow_floor(content: &Content, seed: u64) -> LevelTemplate {
    crate::mapgen::generate(content, ("showcase", seed), "barrow:1", None).expect("barrow:1")
}

/// The builtin content with the barrow at its danger but nobody living there: the same maps.
fn without_population() -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/zz_chief.toml", CHIEF);
    // Every floor keeps its danger (its item level, #2067); nobody lives there.
    let plain: String = (BARROW.lines())
        .map(|l| match l.starts_with("population = [\"kobold\"") {
            true => format!("{l}\npopulation_count = 0\nspawn = {{ chance = 0 }}\n"),
            false => format!("{l}\n"),
        })
        .collect();
    let dungeons = format!(
        "{}{plain}",
        include_str!("../../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    Arc::new(Content::load(&files).expect("content"))
}

/// Steps on foot (eight ways) from `from` over `level`'s walkable cells, doors, and secret doors; `u32::MAX`
/// where none lead.
fn steps(level: &LevelTemplate, content: &Content, from: Pos) -> crate::grid::Grid<u32> {
    let terrain = &level.terrain;
    let passable = |p: Pos| {
        level.secrets.contains_key(&p)
            || terrain.get(p).is_some_and(|t| {
                let def = content.terrain(*t);
                def.walkable || def.is_closed_door()
            })
    };
    let mut dist = crate::grid::Grid::new(terrain.width(), terrain.height(), u32::MAX);
    dist[from] = 0;
    let mut queue = std::collections::VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        for dir in Dir::ALL {
            let q = p.step(dir);
            if passable(q) && dist.get(q) == Some(&u32::MAX) {
                dist[q] = dist[p] + 1;
                queue.push_back(q);
            }
        }
    }
    dist
}

/// The design's §9.3 and §9.6: a generated floor of a branch with a danger is laid down full,
/// by its walkable cells, away from the stairs, near the danger, from its own stream after the
/// loot (the map, traps, secrets, and loot are the same with any population), and its creatures
/// roll their gear from the level's gear stream after it.
/// The barrow's first floor laid down with its population and without, for a run seed rigged
/// ([`rig_level`]) so that both draw the same special rooms (with a danger, the special room's
/// draw weighs the effects that need one, so the draws after it, a shop's among them, may
/// differ; so may the terrain of a room that lays its own), neither has a den (a den's sleepers
/// come after the population, `den::fill`), and one of the population carries gear.
struct Floors {
    content: Arc<Content>,
    seed: u64,
    with: LevelTemplate,
    without: LevelTemplate,
}

impl Floors {
    /// The generator's own creatures (patrols, a vault's, a vault's monster pool), then the
    /// population.
    fn population(&self) -> &[CreatureSpawn] {
        &self.with.creatures[self.without.creatures.len()..]
    }
}

static FLOORS: std::sync::LazyLock<Floors> = std::sync::LazyLock::new(|| {
    let content = content();
    let plain = without_population();
    let laid = |t: &LevelTemplate| {
        (t.rooms.iter())
            .map(|r| (r.effect, content.room_effect(r.effect)))
            .filter(|(_, e)| e.floor.is_some() || e.feature.is_some())
            .map(|(id, _)| id)
            .collect::<Vec<_>>()
    };
    let den =
        |t: &LevelTemplate| (t.rooms.iter()).any(|r| content.room_effect(r.effect).swarm.is_some());
    let (seed, with) = rig_level(&content, ("showcase", "barrow:1"), None, |seed, with| {
        let without = barrow_floor(&plain, seed);
        let population = &with.creatures[without.creatures.len().min(with.creatures.len())..];
        with.shops.len() == without.shops.len()
            && laid(with) == laid(&without)
            && !den(with)
            && !den(&without)
            && population.iter().any(|s| !s.carry.is_empty())
    });
    let without = barrow_floor(&plain, seed);
    Floors {
        content,
        seed,
        with,
        without,
    }
});

#[test]
fn a_population_moves_no_terrain_but_its_own_leavings() {
    let Floors {
        content,
        with,
        without,
        ..
    } = &*FLOORS;
    let floor = content.terrain_id("floor").expect("floor");
    // The population's leavings (`mapgen/leavings.rs`, its own stream) lay terrain of their own,
    // a web on plain floor within its `NEAR` (4 cells) of a creature that leaves it.
    let left: Vec<_> = (with.creatures.iter())
        .flat_map(|c| (content.creature(c.creature).leavings.iter()).map(move |l| (c.pos, l)))
        .filter_map(|(at, l)| match content.leaving(*l) {
            Some(crate::content::Laid::Terrain(t)) => Some((at, t)),
            _ => None,
        })
        .collect();
    for (p, t) in with.terrain.iter() {
        let bare = without.terrain[p];
        let web = |&(at, laid): &(Pos, _)| laid == *t && at.chebyshev(p) <= 4;
        assert!(*t == bare || (bare == floor && left.iter().any(web)), "{p}");
    }
}

#[test]
fn a_population_moves_no_trap() {
    assert_eq!(FLOORS.with.traps, FLOORS.without.traps);
}

#[test]
fn a_population_moves_no_secret() {
    assert_eq!(FLOORS.with.secrets, FLOORS.without.secrets);
}

#[test]
fn a_population_moves_no_loose_object() {
    let Floors {
        content,
        with,
        without,
        ..
    } = &*FLOORS;
    // A tempting hoard's items come with a danger (`mapgen/hoard.rs`), and so does a shop's
    // stock (its base items by the floor's item level, #2048): the rest is the same.
    let hoards: Vec<_> = (with.rooms.iter())
        .filter(|r| content.room_effect(r.effect).hoard.is_some())
        .collect();
    let loose = |objects: &BTreeMap<Pos, Vec<crate::object::Stack>>| {
        let mut objects = objects.clone();
        objects.retain(|p, _| {
            !hoards.iter().any(|r| r.contains(*p)) && !with.shops.iter().any(|s| s.contains(*p))
        });
        objects
    };
    assert_eq!(loose(&with.objects), loose(&without.objects));
}

#[test]
fn the_generators_own_creatures_come_first_where_they_were() {
    let Floors { with, without, .. } = &*FLOORS;
    let placed = |c: &[CreatureSpawn]| -> Vec<_> {
        (c.iter())
            .map(|s| (s.creature, s.pos, s.route.clone()))
            .collect()
    };
    let own = &with.creatures[..without.creatures.len()];
    assert_eq!(placed(own), placed(&without.creatures));
}

#[test]
fn a_floor_is_laid_down_full_by_its_walkable_cells() {
    let Floors { content, with, .. } = &*FLOORS;
    let walkable = (with.terrain.iter())
        .filter(|(_, t)| content.terrain(**t).walkable)
        .count();
    let (_, _, spawning) = content.spawning("barrow:1").expect("rules");
    let count = spawning
        .count
        .for_cells(u32::try_from(walkable).expect("cells"));
    assert_eq!(FLOORS.population().len(), count as usize);
}

#[test]
fn the_population_is_drawn_from_its_lists() {
    let (_, _, spawning) = FLOORS.content.spawning("barrow:1").expect("rules");
    for spawn in FLOORS.population() {
        let kinds = [&spawning.population, &spawning.generic];
        assert!(kinds.iter().any(|k| k.contains(&spawn.creature)));
    }
}

#[test]
fn the_population_stands_on_plain_floor_eight_steps_from_the_stairs() {
    let Floors { content, with, .. } = &*FLOORS;
    let floor = content.terrain_id("floor").expect("floor");
    let walks: Vec<_> = (with.stairs.iter())
        .map(|s| steps(with, content, s.pos))
        .collect();
    // A vault's crowd stands where its map says, by the stairs or in water as may be.
    for spawn in FLOORS.population() {
        if with.outside_cap.contains(&spawn.pos) {
            continue;
        }
        assert_eq!(with.terrain.get(spawn.pos), Some(&floor), "{}", spawn.pos);
        // 8 steps on foot, round walls (`mapgen/population.rs`, #2683).
        assert!(
            walks.iter().all(|walk| walk[spawn.pos] >= 8),
            "{}",
            spawn.pos
        );
    }
}

#[test]
fn no_two_of_a_floors_creatures_share_a_cell() {
    let cells: BTreeSet<_> = FLOORS.with.creatures.iter().map(|s| s.pos).collect();
    assert_eq!(cells.len(), FLOORS.with.creatures.len());
}

#[test]
fn the_populations_routes_loop_and_step_on_no_trap() {
    let with = &FLOORS.with;
    for spawn in FLOORS.population() {
        let mut p = spawn.pos;
        for dir in &spawn.route {
            p = p.step(*dir);
            assert!(!with.traps.contains_key(&p), "a trap at {p}");
        }
        assert_eq!(p, spawn.pos);
    }
}

#[test]
fn the_populations_gear_is_rolled_as_it_is_laid_down() {
    assert!(FLOORS.population().iter().all(|s| !s.rolls_gear));
}

#[test]
fn the_populations_gear_moves_no_creature() {
    // From the level's gear stream after the generator's creatures: without gear tables, the
    // same population, bare.
    let mut files = files_with(HAUNT);
    files.edit_table("creatures", crate::world::items::gear_tests::without_gear);
    let ungeared = Content::load(&files).expect("valid without gear");
    let bare = |t: &LevelTemplate| -> Vec<_> {
        (t.creatures.iter())
            .map(|s| (s.creature, s.pos, s.route.clone()))
            .collect()
    };
    assert_eq!(
        bare(&barrow_floor(&ungeared, FLOORS.seed)),
        bare(&FLOORS.with)
    );
}

#[test]
fn the_same_seed_lays_down_the_same_population() {
    let again = barrow_floor(&FLOORS.content, FLOORS.seed);
    assert_eq!(again.creatures, FLOORS.with.creatures);
}

/// A unique type comes once a run: once on a floor, never on a floor made after it was met.
#[test]
fn a_unique_comes_once_in_a_population_too() {
    let content = content();
    let chief = |t: &LevelTemplate| {
        (t.creatures.iter())
            .filter(|s| content.creature(s.creature).unique)
            .count()
    };
    let lair = crate::mapgen::generate(&content, ("showcase", 3), "lair:1", None).expect("lair");
    assert_eq!(chief(&lair), 1);
    let met = BTreeSet::from(["chief".to_string()]);
    let visit = crate::mapgen::Visit {
        uniques: Some(&met),
        ..Default::default()
    };
    let lair = crate::mapgen::generate_for(&content, ("showcase", 3), "lair:1", None, &visit)
        .expect("lair");
    assert_eq!(chief(&lair), 0);
    assert!(lair.creatures.len() >= 30);
    // In play, the chief laid down on a floor is met: the spawns never bring him again.
    let mut w = haunt(3);
    w.travel("lair:1", None).expect("to the lair");
    assert!(w.state.progress.uniques.contains("chief"));
}

/// What comes in play rolls its type's gear from its own stream, `gear/<actor id>`.
#[test]
fn a_spawn_rolls_its_gear_from_its_own_stream() {
    // A run whose first forced attempt brings one that carries something.
    let came = |w: &mut World| {
        w.attempt(true)
            .filter(|id| !w.state.actors[id].inventory.is_empty())
    };
    let seed = (0..100).find(|&s| came(&mut haunt(s)).is_some());
    let mut w = haunt(seed.expect("a seed brings one armed"));
    let id = came(&mut w).expect("rigged to come armed");
    let actor = &w.state.actors[&id];
    let key = actor.key.to_string();
    let mut rng = crate::rng::Rng::gear(w.state.seed, &key);
    let mut pack = crate::gear::roll(&w.content, &mut rng, actor.creature, 1);
    let mut condition = crate::gear::condition::stream(w.state.seed, &key);
    crate::gear::condition::apply(
        &w.content,
        &mut condition,
        (actor.creature, 1, &w.state.campaign),
        &mut pack,
    );
    assert_eq!(
        (&actor.inventory.to_vec(), actor.equipment()),
        (&pack.items, &pack.equipment)
    );
}

/// A dread shade of the haunt's danger (docs/design/monster-dread.md §8).
const SHADE: &str = r##"[[creature]]
id = "zz_shade"
name = "test shade"
glyph = "G"
fg = "#404040"
faction = "undead"
level = 3
xp = 25
dread = true
stray = false
weight = 30000
"##;

/// The haunt with the shade among its folk and `odds` (its `dread_one_in`, if any), for the run
/// of `seed` (`None`: one rigged so that the first attempt's dread draw, its first draw from
/// the spawn stream, comes `dread` or not).
fn dread_haunt(odds: &str, seed: Option<u64>, dread: bool) -> World {
    let haunt = HAUNT.replace(
        "population = [\"kobold\", \"kobold_archer\", \"kobold_shaman\", \"chief\"]",
        &format!("population = [\"kobold\", \"kobold_archer\", \"zz_shade\"]\n{odds}"),
    );
    let mut files = files_with(&haunt);
    files.insert("data/creatures/zz_shade.toml", SHADE);
    let content = Arc::new(Content::load(&files).expect("content"));
    let seed = seed.unwrap_or_else(|| {
        let (_, _, spawning) = content.spawning("haunt").expect("rules");
        let one_in = content
            .draw_odds_at("haunt")
            .unwrap_or(spawning.odds)
            .dread_one_in;
        crate::test_support::rig_seed("spawn/haunt", |rng| {
            (rng.below(u32::from(one_in)) == 0) == dread
        })
    });
    World::new(content, "haunt", Some(seed)).expect("world")
}

/// The creature type a forced attempt brings to `w`.
fn comes(w: &mut World) -> String {
    let id = w.attempt(true).expect("one came");
    w.content.creature(w.state.actors[&id].creature).id.clone()
}

#[test]
fn where_every_draw_is_dread_the_dread_kind_comes() {
    let mut w = dread_haunt("dread_one_in = 1", Some(1), true);
    assert_eq!(comes(&mut w), "zz_shade");
}

#[test]
fn a_dread_draw_brings_the_dread_kind() {
    let mut w = dread_haunt("", None, true);
    assert_eq!(comes(&mut w), "zz_shade");
}

#[test]
fn a_draw_not_dread_brings_another_kind() {
    let mut w = dread_haunt("", None, false);
    assert_ne!(comes(&mut w), "zz_shade");
}

/// `text` with the first `key = …` line after `anchor` set to `key = value`; `text` unchanged
/// without `anchor`.
fn set_after(text: &str, anchor: &str, key: &str, value: &str) -> String {
    let Some(at) = text.find(anchor) else {
        return text.to_string();
    };
    let line = format!("\n{key} =");
    let start = at + text[at..].find(&line).unwrap_or_else(|| panic!("no {key}")) + 1;
    let end = start + text[start..].find('\n').unwrap_or(text.len() - start);
    format!("{}{key} = {value}{}", &text[..start], &text[end..])
}

/// Three fixture branches under a default `dread_one_in` of 97: `zz_plain` gives none of its
/// own; `zz_own` gives 41, and its third floor 13; `zz_endless` gives 41 and a curve of one in 7
/// from danger 300, its danger the floor's number.
const DREAD_BRANCHES: &str = r#"
[[dungeon]]
id = "zz_plain"
name = "Plain"
depth = 2
[dungeon.level]
generator = { kind = "rooms" }
size = [80, 21]
danger = 1
population = ["rat"]

[[dungeon]]
id = "zz_own"
name = "Own"
depth = 3
[dungeon.level]
generator = { kind = "rooms" }
size = [80, 21]
danger = 1
population = ["rat"]
dread_one_in = 41
[[dungeon.levels]]
from = 3
dread_one_in = 13

[[dungeon]]
id = "zz_endless"
name = "Endless"
[dungeon.level]
generator = { kind = "rooms" }
size = [80, 21]
danger = 1
population = ["rat"]
dread_one_in = 41
[dungeon.endless]
caves = 0
dread = { steps = [[300, 7]] }
"#;

fn dread_branches() -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.edit_table("dungeons", |t| {
        set_after(t, "[defaults]", "dread_one_in", "97")
    });
    files.insert("data/dungeons/zz_dread.toml", DREAD_BRANCHES);
    Arc::new(Content::load(&files).expect("content"))
}

fn dread_one_in(content: &Content, id: &str) -> u16 {
    content.draw_odds_at(id).expect(id).dread_one_in
}

#[test]
fn a_depths_dread_one_in_beats_its_branchs_which_beats_the_default() {
    let content = dread_branches();
    let at = |id: &str| dread_one_in(&content, id);
    assert_eq!(
        [at("zz_plain:1"), at("zz_own:2"), at("zz_own:3")],
        [97, 41, 13]
    );
}

#[test]
fn an_endless_branch_reads_its_curve_at_the_floors_true_depth_past_the_rosters_top() {
    let content = dread_branches();
    let top = (content.dungeon("zz_endless").and_then(|d| d.endless))
        .expect("endless")
        .roster_depth;
    assert!(
        top < 300,
        "the curve's step lies past the roster's top, {top}"
    );
    let at = |id: &str| dread_one_in(&content, id);
    assert_eq!([at("zz_endless:299"), at("zz_endless:300")], [41, 7]);
}
