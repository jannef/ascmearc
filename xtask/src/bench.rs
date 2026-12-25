//! `cargo xtask bench-turns`: turn-processing time in the hub, the vast level, the first
//! generated level of the depths, the sunlit courtyard at dawn, the overworld, a generated
//! forest area of the overworld at dawn, the courtyard and the forest area at midnight under the
//! full moon, the arena, where a dozen creatures fight, a generated 120×60 cave floor at
//! full population, 80 creatures of danger 8, the drake's floor of Fyrdelf where it lies in the
//! world (`delve`), the cave floor of animated panoplies at danger 40, the deepest floor of a
//! 40-floor cave branch fresh and after visiting the other 39 (a long run's actors), the
//! surface (`walk`: its squares made around the player as they go; `walk-long`, the same after
//! 2,000 squares made elsewhere; `arrive`, `>` from the map onto it, its 9 squares made at once), a
//! 200×120 field of dry grass burning at night (`fire`), each wearing and wielding up to ten things (the vast level's budget; a generated 80×21
//! level, the courtyard, the 100×50 overworld, an 80×40 local area, and the 72×21 arena get the
//! hub's), and the time a night's rest takes on each (dusk to dawn: 7200 turns of six seconds,
//! the overworld's too). Fights are real: a walk that gets the player killed starts over from
//! the scenario's start, untimed.

use ascmearc_simulation::action::Meal;
use ascmearc_simulation::chunk::{CHUNK, Chunk};
use ascmearc_simulation::content::Content;
use ascmearc_simulation::geom::Pos;
use ascmearc_simulation::hunger::Hunger;
use ascmearc_simulation::light::Sun;
use ascmearc_simulation::time::Duration;
use ascmearc_simulation::world::Residency;
use ascmearc_simulation::{Action, Dir, World};
use std::sync::Arc;
use std::time::Instant;

const TURNS: usize = 400;
/// Longest a rest from dusk to dawn may take, in ms.
const REST_BUDGET_MS: f64 = 500.0;

/// From the courtyard's and the forest's start (the 11th, 08:30) to midnight under the full moon
/// (the 16th), in minutes.
const TO_FULL_MOON: u64 = (4 * 24 + 15) * 60 + 30;

/// A cave branch of the campaign's deepest kind: a 120×60 floor of
/// danger 8 laid down at full population (80 creatures, the ceiling), every one awake to the
/// player, who has hit points enough to walk among them, and a teeming den (its sleepers on top);
/// the turn budget is the vast level's.
const DELF_BRANCH: &str = r#"
[[dungeon]]
id = "bench_delf"
name = "Bench delf"
depth = 1
[dungeon.level]
generator = { kind = "caves" }
size = [120, 60]
danger = 8
population = ["bat", "beetle", "kobold", "kobold+archer", "kobold+shaman", "rat"]
room_effects = { chance = 100, per_level = 1, favoured = { teeming = 100 } }
"#;
const DELF_SCENARIO: &str = "name = \"Bench delf\"\nstart_level = \"bench_delf:1\"\nseed = 1\n\
                             wield = [\"lantern\"]\nhp = 900\n";

/// The drake's floor of Fyrdelf, a full floor where it lies in the world, in the rock of its depth.
const DELVE_SCENARIO: &str = "name = \"Bench delve\"\nstart_level = \"fyrdelf:12\"\nseed = 1\n\
                              wield = [\"lantern\"]\nhp = 60000\n";

/// The same cave floor with a high-level ranger and their companion: the beast an
/// ally in every turn of the floor, the coarse turns of a rest included (it follows the
/// player, so it is never far). A ranger has the hit points of their level: a walk that
/// gets them killed starts over, untimed. The budget is the vast level's.
const PET_SCENARIO: &str = "name = \"Bench pet\"\nstart_level = \"bench_delf:1\"\nseed = 1\n\
                            character = { race = \"human\", class = \"ranger\" }\n";

/// Rows whose rest is shown but not judged by [`REST_BUDGET_MS`]. `d-pet`'s rest runs the whole night (7600 turns, about 0.33 ms a turn): fewer neutral animals
/// interrupt it, and only a hostile within five steps stops it. `l-1`'s and `long`'s
/// run the whole night among 75 creatures too (about 0.1 ms a turn): shown to compare the two.
/// So is `walk-long`'s, the world's `long`, beside `walk`'s: 8 to 11 % more with no reader
/// walking the whole run, spread over the turn (a map of 10,000 actors to look up in).
const UNJUDGED_REST: [&str; 4] = ["d-pet", "l-1", "long", WALK_LONG];

/// The same cave floor at danger 40, all of it animated panoplies:
/// each wears and wields its pieces, whose magic every rule reads through `Mods::worn`, the
/// design's open performance risk; the budget is the
/// vast level's.
const PANOPLY_BRANCH: &str = r#"
[[dungeon]]
id = "bench_panoply"
name = "Bench panoply"
depth = 1
[dungeon.level]
generator = { kind = "caves" }
size = [120, 60]
danger = 40
population = ["animated_panoply"]
"#;
const PANOPLY_SCENARIO: &str = "name = \"Bench panoply\"\nstart_level = \"bench_panoply:1\"\n\
                                seed = 1\nwield = [\"lantern\"]\nhp = 900\n";

/// A long run's branch: forty 120×60 cave floors like `delf`'s, of danger 8 each, so a
/// run that has visited them all holds their 3,000-odd creatures; the walk is on the deepest.
const LONG_BRANCH: &str = r#"
[[dungeon]]
id = "bench_long"
name = "Bench long"
depth = 40
[dungeon.level]
generator = { kind = "caves" }
size = [120, 60]
danger = { base = 8, per_depth = 0 }
population = ["bat", "beetle", "kobold", "kobold+archer", "kobold+shaman", "rat"]
"#;
const LONG_SCENARIO: &str = "name = \"Bench long\"\nstart_level = \"bench_long:40\"\nseed = 1\n\
                             wield = [\"lantern\"]\nhp = 900\n";
/// The floors of `LONG_BRANCH`.
const LONG_DEPTH: u32 = 40;
/// The row that visits every other floor of `LONG_BRANCH` first (untimed), then walks the
/// deepest: against `l-1`, the same floor walked fresh, what the run's other levels cost a turn.
const LONG: &str = "long";

/// The `walk` after the run has made [`WALK_LONG_SQUARES`] squares of the surface elsewhere
/// (untimed, `walk_far`), so the actor map holds every creature they made (design §8.6): its
/// turn within [`WALK_LONG_SLACK`] of `walk`'s, the turn not growing with the actors made.
const WALK_LONG: &str = "walk-long";
/// The squares `walk-long` has made before its walk.
const WALK_LONG_SQUARES: usize = 2_000;
/// How much slower `walk-long`'s average turn may be than `walk`'s, run in the same table
/// (design §8.6): what a run's thousands of creatures and stored squares may add, no reader
/// walking them all.
const WALK_LONG_SLACK: f64 = 1.10;

/// The field that burns: dry grass, walled in, `FIRE_SIZE` across.
const FIRE_SIZE: (usize, usize) = (200, 120);
const FIRE_SCENARIO: &str = "name = \"Bench fire\"\nstart_level = \"bench_fire\"\nseed = 1\n\
                             start_time = \"23:00\"\nhp = 60000\n";

/// The level file of the `fire` row: the player thirty cells west of the middle, which is lit.
fn fire_level() -> String {
    let (wide, high) = FIRE_SIZE;
    let row = |y: usize| -> String {
        let cell = |x: usize| match (x, y) {
            _ if x == 0 || y == 0 || x == wide - 1 || y == high - 1 => '#',
            _ if (x, y) == (wide / 2 - 30, high / 2) => '@',
            _ => '"',
        };
        (0..wide).map(cell).chain(['\n']).collect()
    };
    let map: String = (0..high).map(row).collect();
    format!(
        "name = \"Bench fire\"\nkind = \"outdoor\"\nmap = '''\n{map}'''\n[legend]\n\
         '\"' = \"dry_grass\"\n\"@\" = {{ terrain = \"dry_grass\", spawn = \"player\" }}\n"
    )
}

/// (scenario, level label, budget in ms, minutes skipped before the walk)
const CASES: [(&str, &str, f64, u64); 18] = [
    ("showcase", "hub", 5.0, 0),
    ("vast", "vast", 16.0, 0),
    ("depths", "depths", 5.0, 0),
    // Starts at 08:30, just after sunrise, while shadows are long.
    ("courtyard", "court", 5.0, 0),
    ("world", "world", 5.0, 0),
    // A generated forest area of the overworld at 08:30 (walking off an edge, the walk goes
    // straight back in).
    ("forest", "forest", 5.0, 0),
    // Moon shadows instead of sun shadows.
    ("courtyard", "c-moon", 5.0, TO_FULL_MOON),
    ("forest", "f-moon", 5.0, TO_FULL_MOON),
    // Every creature thinks: they see, path, and attack each other (and the player) all along.
    ("arena", "arena", 5.0, 0),
    // A generated 120×60 cave floor at full population (`DELF_BRANCH`).
    ("bench_delf", "delf", 16.0, 0),
    // The drake's floor of Fyrdelf where it lies in the world, a full floor in rock.
    ("bench_delve", "delve", 16.0, 0),
    // `delf`'s with a ranger and their companion beside the player (`PET_SCENARIO`).
    ("bench_pet", "d-pet", 16.0, 0),
    // The same at danger 40, of panoplies (`PANOPLY_BRANCH`).
    ("bench_panoply", "panop", 16.0, 0),
    // The deepest floor of a 40-floor cave branch (`LONG_BRANCH`), fresh: the only level.
    ("bench_long", "l-1", 16.0, 0),
    // The same floor after visiting the other 39: a long run's actors on every one.
    ("bench_long", LONG, 16.0, 0),
    // The surface, `world:0`: the 5 × 5 around the anchor made, more made as the walk moves it,
    // one square an action, their terrain made ahead on the worker (`world/levels/worker.rs`).
    ("walk", "walk", 16.0, 0),
    // The same walk after 2,000 squares made (`WALK_LONG`).
    ("walk", WALK_LONG, 16.0, 0),
    // A whole field burning, lit in its middle (`fire_level`).
    ("bench_fire", "fire", 16.0, 0),
];

/// The builtin content with the bench's cave branch and its scenario.
fn content() -> Result<Content, String> {
    let mut files = ascmearc_assets::files();
    let dungeons = format!(
        "{}{DELF_BRANCH}{PANOPLY_BRANCH}{LONG_BRANCH}",
        include_str!("../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    files.insert("scenarios/bench_delf.toml", DELF_SCENARIO);
    files.insert(
        "campaigns/ascmearc/scenarios/bench_delve.toml",
        DELVE_SCENARIO,
    );
    files.insert("scenarios/bench_panoply.toml", PANOPLY_SCENARIO);
    files.insert("scenarios/bench_long.toml", LONG_SCENARIO);
    files.insert("scenarios/bench_pet.toml", PET_SCENARIO);
    files.insert("scenarios/bench_fire.toml", FIRE_SCENARIO);
    files.insert("levels/bench_fire.toml", &fire_level());
    Content::load(&files).map_err(|e| e.to_string())
}

/// Tiny deterministic generator for the scripted walk (kept local; the game RNG is not involved).
fn next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state >> 33
}

struct Stats {
    avg_ms: f64,
    max_ms: f64,
    turns: usize,
    /// A rest from dusk to dawn after the walk.
    rest_ms: f64,
    rest_turns: u64,
}

fn measure(
    content: &Arc<Content>,
    scenario: &str,
    label: &str,
    skip: u64,
) -> Result<Stats, String> {
    // The scenario's start; a walk that gets the player killed starts over from it, untimed.
    let fresh = || -> Result<World, String> {
        let mut world = World::new(content.clone(), scenario, None).map_err(|e| e.to_string())?;
        if skip > 0 {
            world.apply(&Action::SkipTime(Duration::minutes(skip)));
        }
        if scenario == "bench_pet" {
            // A ranger of a high level (the companion grown with them, hit points enough to
            // walk among the cave's creatures for a while).
            for text in ["xp:300000", "levelup:auto", "levelup:auto", "levelup:auto"] {
                world.apply(&text.parse::<Action>().map_err(|e| e.to_string())?);
            }
        }
        if scenario == "bench_fire" {
            let (x, y) = (FIRE_SIZE.0 / 2, FIRE_SIZE.1 / 2);
            let lit = format!("zone:fire@{x},{y},0").parse::<Action>();
            world.apply(&lit.map_err(|e| e.to_string())?);
        }
        if label == LONG {
            // Every other floor visited, then back to the deepest, where the run started.
            let start = world.perception().level_id().to_string();
            for depth in 1..LONG_DEPTH {
                (world.dev_travel(&format!("bench_long:{depth}"))).map_err(|e| e.to_string())?;
            }
            world.dev_travel(&start).map_err(|e| e.to_string())?;
            // Discovering them brought levels: their choices made, or every action waits.
            for _ in 0..4 {
                world.apply(&Action::LevelUpAuto);
            }
        }
        if label == WALK_LONG {
            walk_far(&mut world)?;
        }
        Ok(world)
    };
    let mut world = fresh()?;
    let level = world.perception().level_id().to_string();
    let mut deaths = 0;
    if scenario == "bench_pet" {
        eprintln!("{scenario}: companion {}", world.companion().is_some());
    }
    let mut rng = 1u64;
    let mut heading = Dir::E;
    let mut times = Vec::with_capacity(TURNS);
    // Walk with a persistent heading, picking a new one when blocked; every 7th action waits.
    let mut attempts = 0;
    while times.len() < TURNS && attempts < TURNS * 20 {
        attempts += 1;
        let action = if attempts % 7 == 0 {
            Action::Wait
        } else {
            Action::Move(heading)
        };
        let start = Instant::now();
        let outcome = world.apply(&action);
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        if outcome.took_turn {
            times.push(elapsed);
        } else {
            heading = Dir::ALL[next(&mut rng) as usize % Dir::ALL.len()];
        }
        // Walked off a local area: back in, untimed, and on in another direction.
        if world.perception().level_id() != level {
            world.apply(&Action::Descend);
            heading = Dir::ALL[next(&mut rng) as usize % Dir::ALL.len()];
        }
        // Hungry (a body's mass burns the walk's food faster): a ration eaten, untimed, or the
        // walk starves and restarts, and the row times different work.
        if world
            .perception()
            .own_hunger()
            .is_some_and(|h| h <= Hunger::Hungry)
        {
            world.apply(&"wish:ration".parse::<Action>().map_err(|e| e.to_string())?);
            let ration = content.object_id("ration").ok_or("no ration object")?;
            let at = world
                .perception()
                .inventory()
                .iter()
                .position(|s| s.object == ration);
            if let Some(at) = at {
                world.apply(&Action::Eat(Meal::Pack(at)));
            }
        }
        // Killed (the walk blunders into fights): the run starts over, untimed.
        if world.death().is_some() {
            deaths += 1;
            world = fresh()?;
        }
        // A level gained on the walk (its kills): its choices made, untimed, or every action
        // after it is refused and the walk ends short of its turns.
        if world.due().is_some() {
            world.apply(&Action::LevelUpAuto);
        }
    }
    if deaths > 0 {
        eprintln!("{scenario}: the walk was killed {deaths} times (restarted, untimed)");
    }
    if times.is_empty() {
        return Err(format!("no turns taken in scenario `{scenario}`"));
    }
    // Rest from dusk to dawn wherever the walk ended (a creature may cut it short; rain
    // starting wakes the player, who rests on until dawn).
    let to_dusk = (Sun::next_set(world.time(), content.sky()))
        .ok_or("the sun never sets")?
        .since(world.time());
    world.apply(&Action::SkipTime(to_dusk));
    let dawn = Sun::next_rise(world.time(), content.sky()).ok_or("the sun never rises")?;
    let (start, turn) = (Instant::now(), world.turn());
    // An hour at a time; what cuts one short cuts the next too, so as many hours as a night has.
    for _ in 0..16 {
        world.apply(&Action::Rest);
        if world.time() >= dawn {
            break;
        }
    }
    let rest_ms = start.elapsed().as_secs_f64() * 1000.0;
    let rest_turns = world.turn() - turn;
    Ok(Stats {
        avg_ms: times.iter().sum::<f64>() / times.len() as f64,
        max_ms: times.iter().copied().fold(0.0, f64::max),
        turns: times.len(),
        rest_ms,
        rest_turns,
    })
}

/// Every row, or those `rows` names by label (`fight` the arena's rest, `town` Cēaptūn's).
pub fn run(rows: &[String]) -> Result<(), String> {
    let wanted = |label: &str| rows.is_empty() || rows.iter().any(|r| r == label);
    if cfg!(debug_assertions) {
        eprintln!(
            "warning: debug build; run `cargo xtask bench-turns` in release for real numbers"
        );
    }
    let content = Arc::new(content()?);
    println!(
        "{:<9} {:>6} {:>10} {:>10} {:>10}  {:>11} {:>8}  verdict (rest budget {REST_BUDGET_MS} ms)",
        "level", "turns", "avg ms", "max ms", "budget ms", "rest turns", "rest ms"
    );
    let mut failed = false;
    // `walk`'s average turn, which `walk-long`'s is judged against when both run, and its rest,
    // which `walk-long`'s is shown beside.
    let mut walk = None;
    for (scenario, label, budget, skip) in CASES {
        if !wanted(label) {
            continue;
        }
        let s = measure(&content, scenario, label, skip)?;
        let rest_ok = s.rest_ms <= REST_BUDGET_MS || UNJUDGED_REST.contains(&label);
        if label == "walk" {
            walk = Some((s.avg_ms, s.rest_ms));
        }
        // `walk-long` against `walk`: the turn does not grow with the actors made.
        let slack = (label == WALK_LONG)
            .then_some(walk)
            .flatten()
            .map(|(avg, rest)| (s.avg_ms / avg, s.rest_ms / rest));
        let ok =
            s.max_ms <= budget && rest_ok && slack.is_none_or(|(turn, _)| turn <= WALK_LONG_SLACK);
        failed |= !ok;
        println!(
            "{label:<9} {:>6} {:>10.3} {:>10.3} {budget:>10.1}  {:>11} {:>8.1}  {}{}",
            s.turns,
            s.avg_ms,
            s.max_ms,
            s.rest_turns,
            s.rest_ms,
            if ok { "ok" } else { "OVER BUDGET" },
            slack.map_or(String::new(), |(turn, rest)| format!(
                "  (on walk's: avg {:+.1} %, at most {:+.0} %; rest {:+.1} %)",
                (turn - 1.0) * 100.0,
                (WALK_LONG_SLACK - 1.0) * 100.0,
                (rest - 1.0) * 100.0
            )),
        );
    }
    if wanted(ARRIVE) {
        let (avg, max) = arrive(&content)?;
        let ok = max <= ARRIVE_BUDGET_MS;
        failed |= !ok;
        println!(
            "{ARRIVE:<9} {ARRIVALS:>6} {avg:>10.3} {max:>10.3} {ARRIVE_BUDGET_MS:>10.1}  {:>11} {:>8}  {}  (`>` from the map onto the walk: 9 squares made)",
            "-",
            "-",
            if ok { "ok" } else { "OVER BUDGET" }
        );
    }
    // A rest beside a fight nobody perceives, until one side is dead: every fighter
    // seeing, aiming, and attacking each turn, in view range, so no turn passes unperceived.
    // And a winter's night on Cēaptūn's market square: its townsfolk's steps are heard
    // nearly every other turn, and a turn heard is perceived.
    for (label, scenario, walk, budget, place) in [
        (
            "fight",
            "arena",
            FIGHT_WALK,
            REST_BUDGET_MS,
            "arena camp, fight out of sight",
        ),
        (
            "town",
            "ceaptun",
            "",
            TOWN_REST_BUDGET_MS,
            "Cēaptūn's market in November, snow",
        ),
    ] {
        if !wanted(label) {
            continue;
        }
        let (turns, ms) = night_rest(&content, scenario, walk)?;
        let ok = ms <= budget;
        failed |= !ok;
        println!(
            "{label:<9} {:>6} {:>10} {:>10} {:>10}  {turns:>11} {ms:>8.1}  {}  ({place}; budget {budget} ms)",
            "-",
            "-",
            "-",
            "-",
            if ok { "ok" } else { "OVER BUDGET" }
        );
    }
    if failed {
        Err("turn time over budget".into())
    } else {
        Ok(())
    }
}

/// The surface's arrivals the `arrive` row times.
const ARRIVALS: usize = 5;
/// Longest an arrival on the surface may take, its 9 focus squares made at once, in ms (design
/// §8.6, native).
const ARRIVE_BUDGET_MS: f64 = 150.0;
/// The row that times an arrival on the surface.
const ARRIVE: &str = "arrive";
/// The map steps east from the walk's start before `arrive`'s `>`: past the 5 × 5 left behind,
/// so the arrival makes all 9 squares of its focus.
const ARRIVE_STEPS: usize = 5;

/// An arrival on the surface (design §8.3), as `>` makes it from the map: its anchor set, its
/// ring asked of the worker, and its 9 focus squares made at once, terrain and contents, in the
/// arrival's own time. From the `walk` scenario's start (untimed): `<` to the map, then
/// [`ARRIVE_STEPS`] map steps east, so no square of the 5 × 5 left is in the new one's focus;
/// each timed `>` is a whole action, its turn after it, on a clone of that run. One untimed
/// first, then [`ARRIVALS`]; returns their average and longest in ms.
fn arrive(content: &Arc<Content>) -> Result<(f64, f64), String> {
    let mut map = World::new(content.clone(), "walk", None).map_err(|e| e.to_string())?;
    let surface = map.perception().level_id().to_owned();
    let steps = std::iter::repeat_n(Action::Move(Dir::E), ARRIVE_STEPS);
    for action in std::iter::once(Action::Ascend).chain(steps) {
        if !map.apply(&action).took_turn {
            return Err(format!(
                "{ARRIVE}: {action:?} on the way to the map's square failed"
            ));
        }
    }
    let down = |mut world: World| -> Result<f64, String> {
        let start = Instant::now();
        let took = world.apply(&Action::Descend).took_turn;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        if !took || world.perception().level_id() != surface {
            return Err(format!("{ARRIVE}: `>` did not come down onto the walk"));
        }
        drop(world);
        Ok(ms)
    };
    down(map.clone())?;
    let mut times = Vec::with_capacity(ARRIVALS);
    for _ in 0..ARRIVALS {
        times.push(down(map.clone())?);
    }
    let avg = times.iter().sum::<f64>() / times.len() as f64;
    Ok((avg, times.iter().copied().fold(0.0, f64::max)))
}

/// `walk-long`'s setup, untimed (design §8.6: the walk after 2,000 squares): from the walk's
/// start, the player jumps (`goto:`) up to two squares at a time over the surface, in rows five
/// squares apart, each jump followed by waits until the 5 × 5 around them is loaded, until the
/// run has made [`WALK_LONG_SQUARES`]; then back by the same jumps to the start's cell, at the
/// time of day the walk starts, a day on. The squares left behind are stored, their creatures
/// still in the actor map.
fn walk_far(world: &mut World) -> Result<(), String> {
    let start = world.player_pos();
    let clock = world.time();
    let (wide, high) = {
        let level = world.ground_truth().0;
        (level.width() / CHUNK, level.height() / CHUNK)
    };
    'sweep: for (row, y) in (2..high).step_by(5).enumerate() {
        let mut xs: Vec<i32> = (2..wide).step_by(2).collect();
        if row % 2 == 1 {
            xs.reverse();
        }
        for x in xs {
            if made(world) >= WALK_LONG_SQUARES {
                break 'sweep;
            }
            go(world, Chunk::new(x, y))?;
        }
    }
    let squares = made(world);
    if squares < WALK_LONG_SQUARES {
        return Err(format!(
            "{WALK_LONG}: the sweep made only {squares} squares"
        ));
    }
    go(world, Chunk::of(start))?;
    if !put(world, start, 0) && !put(world, start, 20) {
        return Err(format!("{WALK_LONG}: no way back to the walk's start"));
    }
    settle(world)?;
    let later = world.time().next_at(u64::from(clock.second_of_day()));
    world.apply(&Action::SkipTime(later.since(world.time())));
    eprintln!(
        "{WALK_LONG}: {} squares made, {} actors on the surface",
        made(world),
        world.ground_truth().1.count()
    );
    Ok(())
}

/// The squares of the current (world-sized) level made, stored or loaded.
fn made(world: &World) -> usize {
    let level = world.ground_truth().0;
    let (wide, high) = (level.width() / CHUNK, level.height() / CHUNK);
    (0..high)
        .flat_map(|y| (0..wide).map(move |x| Chunk::new(x, y)))
        .filter(|&c| level.residency(c) != Residency::Unmade)
        .count()
}

/// Jumps the player toward chunk `to`, up to two squares at a time, over loaded squares only,
/// settling after each (`settle`), until they stand in it or no jump brings them nearer: then
/// `to` is left out (water, mountains, a location's square, or none reached by such jumps).
fn go(world: &mut World, to: Chunk) -> Result<(), String> {
    let far = |c: Chunk| (c.x - to.x).abs().max((c.y - to.y).abs());
    let near = |c: Chunk| (c.x - to.x).pow(2) + (c.y - to.y).pow(2);
    loop {
        let here = Chunk::of(world.player_pos());
        if here == to {
            return Ok(());
        }
        let level = world.ground_truth().0;
        let mut ways: Vec<Chunk> = (-2..=2)
            .flat_map(|dy| (-2..=2).map(move |dx| Chunk::new(here.x + dx, here.y + dy)))
            .filter(|&c| far(c) < far(here) && level.residency(c) == Residency::Loaded)
            .collect();
        ways.sort_by_key(|&c| (far(c), near(c), c));
        let mut moved = false;
        for c in ways {
            let o = c.origin();
            let mid = Pos::new(o.x + CHUNK / 2, o.y + CHUNK / 2);
            if put(world, mid, CHUNK / 2 - 3) {
                settle(world)?;
                moved = true;
                break;
            }
        }
        if !moved {
            return Ok(());
        }
    }
}

/// Puts the player (`goto:`) on the first free walkable cell at most `reach` cells from `at`,
/// nearest rings first, every third cell; false if none takes them.
fn put(world: &mut World, at: Pos, reach: i32) -> bool {
    let content = world.content().clone();
    for r in (0..=reach).step_by(3) {
        for dy in (-r..=r).step_by(3) {
            for dx in (-r..=r).step_by(3) {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let p = Pos::new(at.x + dx, at.y + dy);
                let level = world.ground_truth().0;
                let walkable = level
                    .terrain_at(p)
                    .is_some_and(|t| content.terrain(t).walkable);
                if !walkable {
                    continue;
                }
                world.apply(&Action::Goto(p));
                if world.player_pos() == p {
                    return true;
                }
            }
        }
    }
    false
}

/// Waits until every land square of the 5 × 5 around the player's square is loaded: the anchor
/// moves to it on the first wait, its focus loaded then, and its ring one square a wait.
fn settle(world: &mut World) -> Result<(), String> {
    let content = world.content().clone();
    let campaign = world.campaign().to_owned();
    for _ in 0..40 {
        world.apply(&Action::Wait);
        if world.death().is_some() {
            return Err(format!("{WALK_LONG}: killed while the squares were made"));
        }
        let here = Chunk::of(world.player_pos());
        let level = world.ground_truth().0;
        let waiting = (-2..=2)
            .flat_map(|dy| (-2..=2).map(move |dx| Chunk::new(here.x + dx, here.y + dy)))
            .filter(|&c| level.residency(c) != Residency::Loaded)
            .any(|c| content.surface_square(&campaign, c).is_some());
        if !waiting {
            return Ok(());
        }
    }
    Err(format!(
        "{WALK_LONG}: the squares around {here:?} are not loaded",
        here = Chunk::of(world.player_pos())
    ))
}

/// The arena's walk into its camp, the door shut behind: the fight in the pit goes on unseen
/// and unheard.
const FIGHT_WALK: &str = "move:W*5 move:NW*4 move:N open:W move:W*2 close:E";

/// Longest the `town` row's rest from dusk to dawn may take, in ms: a November night is some
/// 9,300 turns, and about every other one is perceived.
const TOWN_REST_BUDGET_MS: f64 = 2500.0;

/// A night's rest in `scenario` after `walk` from its start, from dusk to dawn. Returns the
/// turns rested and the time it took in ms.
fn night_rest(content: &Arc<Content>, scenario: &str, walk: &str) -> Result<(u64, f64), String> {
    let mut world = World::new(content.clone(), scenario, None).map_err(|e| e.to_string())?;
    for action in ascmearc_simulation::action::parse_actions(walk)? {
        world.apply(&action);
    }
    let to_dusk = (Sun::next_set(world.time(), content.sky()))
        .ok_or("the sun never sets")?
        .since(world.time());
    world.apply(&Action::SkipTime(to_dusk));
    let (start, turn) = (Instant::now(), world.turn());
    // As many hours as a November night has.
    for _ in 0..16 {
        world.apply(&Action::Rest);
    }
    Ok((world.turn() - turn, start.elapsed().as_secs_f64() * 1000.0))
}

/// What fifty glowing actors may cost a frame at 2560x1440, in ms (the spell circles' budget,
/// which the glow alone keeps).
const GLOW_BUDGET: f64 = 0.2;

/// Writes the replay of the `rain` row to `path`: the forest scenario at noon, in heavy rain.
fn rain_replay(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    use ascmearc_simulation::action::parse_actions;
    use ascmearc_simulation::replay::Replay;
    let content = Arc::new(ascmearc_assets::content().map_err(|e| e.to_string())?);
    let mut world = World::new(content, "forest", None).map_err(|e| e.to_string())?;
    let mut replay = Replay::new(&world);
    for action in parse_actions("skip:330m weather:heavy")? {
        world.apply(&action);
        replay.push(&action, &world);
    }
    std::fs::write(path, replay.to_json()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path.to_path_buf())
}

/// A replay of a big grass fire in the courtyard: a fire zone of radius 8 in the
/// meadow and three turns, every cell of it burning in view.
fn fire_replay(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    use ascmearc_simulation::action::parse_actions;
    use ascmearc_simulation::replay::Replay;
    let content = Arc::new(ascmearc_assets::content().map_err(|e| e.to_string())?);
    let mut world = World::new(content, "courtyard", None).map_err(|e| e.to_string())?;
    let mut replay = Replay::new(&world);
    for action in parse_actions("zone:fire@22,9,8 wait wait wait")? {
        world.apply(&action);
        replay.push(&action, &world);
    }
    std::fs::write(path, replay.to_json()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path.to_path_buf())
}

/// Frame-time measurement: runs the release game offscreen with `--capture-after-frames` N and
/// M, and divides the wall-clock difference by M - N, which cancels startup and capture cost.
/// A capture has no window and waits for no display (the engine's `run_headless` is unpaced),
/// and `ASCMEARC_DRAW_EVERY_FRAME=1` has it draw every frame, not only the captured one, so
/// this measures CPU + GPU throughput per frame (offscreen render, no presentation).
pub fn frames(window: &str) -> Result<(), String> {
    use crate::{target_dir, workspace_root};
    use std::process::Command;

    let root = workspace_root();
    crate::run(
        Command::new(env!("CARGO")).current_dir(&root).args([
            "build",
            "--quiet",
            "--release",
            "--package",
            crate::GAME,
            "--features",
            "showcase",
        ]),
        "release build",
    )?;
    let target = target_dir()?;
    let exe = target.join("release/ascmearc");
    let out = target.join("xtask/bench-frame.png");
    std::fs::create_dir_all(out.parent().expect("has parent")).map_err(|e| e.to_string())?;
    const LOW: u32 = 10;
    const HIGH: u32 = 2010;
    const RUNS: usize = 5;
    println!(
        "{:<6} {:>10} {:>12} {:>10}  verdict ({window}, scale 1, best of {RUNS} runs, {} frames)",
        "level",
        "fps",
        "ms/frame",
        "budget ms",
        HIGH - LOW
    );
    // Fifty glowing actors (`bench_glow.rs`), and the same hall with the spell glow off, whose
    // difference is the glow's own cost.
    let (content, replay) = crate::bench_glow::fixture()?;
    let off = target.join("xtask/bench-glow/off");
    std::fs::create_dir_all(&off).map_err(|e| e.to_string())?;
    std::fs::write(off.join("settings.toml"), "[effects]\nspell_glow = false\n")
        .map_err(|e| e.to_string())?;
    let glow = |config: Option<&std::path::Path>| {
        let mut args = vec!["--content-dir".into(), content.clone().into_os_string()];
        args.extend(["--replay".into(), replay.clone().into_os_string()]);
        if let Some(dir) = config {
            args.extend(["--config-dir".into(), dir.as_os_str().to_owned()]);
        }
        args
    };
    // The hub with the Flicker switch off: steady light, so the visual light is composited
    // only when the turn or the view changes (`render/lighting.rs::update`).
    let steady = target.join("xtask/bench-steady");
    std::fs::create_dir_all(&steady).map_err(|e| e.to_string())?;
    std::fs::write(steady.join("settings.toml"), "[effects]\nflicker = false\n")
        .map_err(|e| e.to_string())?;
    let scenario = |id: &str| vec!["--scenario".into(), id.into()];
    let mut flat = scenario("showcase");
    flat.extend(["--config-dir".into(), steady.into_os_string()]);
    // The forest in heavy rain (the golden `forest-heavy-rain`'s turn): the particle layer at
    // its densest, three fields over the whole view.
    let rain = rain_replay(&target.join("xtask/bench-rain.replay.json"))?;
    // A big grass fire in view, with the fire's burn mask (`ui/fire_burn.rs`) and without it
    // (`motion` off: cells change whole), whose difference is about the mask's cost.
    let fire = fire_replay(&target.join("xtask/bench-fire.replay.json"))?;
    let still = target.join("xtask/bench-fire-off");
    std::fs::create_dir_all(&still).map_err(|e| e.to_string())?;
    std::fs::write(still.join("settings.toml"), "[effects]\nmotion = false\n")
        .map_err(|e| e.to_string())?;
    let burning = |config: Option<&std::path::Path>| {
        let mut args = vec!["--replay".into(), fire.clone().into_os_string()];
        if let Some(dir) = config {
            args.extend(["--config-dir".into(), dir.as_os_str().to_owned()]);
        }
        args
    };
    // The title scene behind the main menu: some 15,000 painted dabs, their sky, and the
    // scene's bloom (docs/dev/rendering.md, "The title scene").
    let title = vec!["--screen".into(), "main".into()];
    let rows: [(&str, Vec<std::ffi::OsString>); 9] = [
        ("hub", scenario("showcase")),
        ("steady", flat),
        ("vast", scenario("vast")),
        ("glow", glow(None)),
        ("g-off", glow(Some(&off))),
        ("rain", vec!["--replay".into(), rain.into_os_string()]),
        ("fire", burning(None)),
        ("f-off", burning(Some(&still))),
        ("title", title),
    ];
    let mut failed = false;
    let mut times = Vec::new();
    for (label, args) in &rows {
        let time = |frames: u32| -> Result<f64, String> {
            let mut best = f64::MAX;
            for _ in 0..RUNS {
                let start = Instant::now();
                let status = Command::new(&exe)
                    .current_dir(&root)
                    .env("ASCMEARC_DRAW_EVERY_FRAME", "1")
                    .args(args)
                    .args(["--window", window, "--scale", "1"])
                    .args(["--capture-after-frames", &frames.to_string(), "--capture"])
                    .arg(&out)
                    .status()
                    .map_err(|e| format!("failed to run the game: {e}"))?;
                if !status.success() {
                    return Err(format!("game exited with {status}"));
                }
                best = best.min(start.elapsed().as_secs_f64());
            }
            Ok(best)
        };
        let ms = (time(HIGH)? - time(LOW)?) * 1000.0 / f64::from(HIGH - LOW);
        let budget = 1000.0 / 60.0;
        let ok = ms <= budget;
        failed |= !ok;
        println!(
            "{label:<6} {:>10.1} {ms:>12.3} {budget:>10.2}  {}",
            1000.0 / ms,
            if ok { "ok" } else { "OVER BUDGET" }
        );
        times.push(ms);
    }
    // Shown, not judged: the difference of two best-of-five runs carries noise of about the
    // budget's size (0.05 to 0.1 ms between runs on the same build).
    println!(
        "fifty glows cost {:.3} ms a frame at {window} (glow - g-off; budget {GLOW_BUDGET} ms \
         at 2560x1440)",
        times[3] - times[4]
    );
    println!(
        "the fire's burn mask costs {:.3} ms a frame at {window} (fire - f-off)",
        times[6] - times[7]
    );
    if failed {
        Err("frame time over budget".into())
    } else {
        Ok(())
    }
}
