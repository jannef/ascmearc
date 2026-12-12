//! The overworld: travel time per terrain, impassable terrain, locations,
//! local areas entered with `>` and left by their edges, persistence, sight by daylight and
//! moonlight, saves, and replays.

use crate::content::{ContentFiles, LevelKind, local_area_id};
use crate::daylight::{SIGHT_DAY, SIGHT_MOONLIT, SIGHT_NIGHT, SIGHT_TWILIGHT};
use crate::fov::radius2;
use crate::grid::Grid;
use crate::perception::Emitter;
use crate::replay::Replay;
use crate::test_support::last_text as last_message;
use crate::world::turn::light_tests::check_invariants;
use crate::world::*;
use std::collections::VecDeque;
use std::sync::LazyLock;

/// Built-in content under an always clear sky, and with nobody hungering: these tests are about
/// travel, daylight, and moonlight (journeys of days would starve the player); `weather_tests.rs`
/// has the weather, `hunger_tests.rs` hunger on the overworld.
static CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&clear_files()).expect("builtin content")));

/// The built-in content files without the weather and hunger.
fn clear_files() -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.remove("data/weather.toml");
    files.remove("data/hunger.toml");
    files
}

/// The `world` scenario: on the road beside the Hall at 08:00.
fn world() -> World {
    World::new(CONTENT.clone(), "world", None).expect("world")
}

/// The `world` scenario under a sky without moons: nights are dark.
fn moonless_world() -> World {
    let mut files = clear_files();
    files.insert("data/sky.toml", "");
    let content = Arc::new(Content::load(&files).expect("loads"));
    World::new(content, "world", None).expect("world")
}

/// Built-in content with the overworld replaced by `map` (legend as in the real overworld; `@`
/// is the start on a road, `H` the Hall leading to the hub).
fn with_overworld(map: &str) -> Arc<Content> {
    Arc::new(Content::load(&overworld_files(map)).expect("test content loads"))
}

/// The files of [`with_overworld`].
fn overworld_files(map: &str) -> ContentFiles {
    let mut files = clear_files();
    files.insert(
        "campaigns/showcase/levels/overworld.toml",
        &format!(
            "name = \"Test Wilds\"\nkind = \"overworld\"\nmap = '''\n{map}'''\n[legend]\n\
             \".\" = \"plains\"\n'\"' = \"grassland\"\n\"f\" = \"forest\"\n\
             \"F\" = \"dense_forest\"\n\"h\" = \"hills\"\n\"M\" = \"mountains\"\n\
             \"s\" = \"swamp\"\n\"~\" = {{ terrain = \"river\", flow = \"S\" }}\n\"w\" = \"lake\"\n\"=\" = \"road\"\n\
             \"b\" = \"bridge\"\n\"H\" = {{ terrain = \"hall\", to = \"hub\" }}\n\
             \"@\" = {{ terrain = \"road\", spawn = \"player\" }}\n"
        ),
    );
    // The `forest` scenario starts in a local area of the real overworld.
    files.insert(
        "campaigns/showcase/scenarios/forest.toml",
        "name = \"Forest\"\nstart_level = \"overworld\"\n",
    );
    files
}

fn terrain_id(world: &World) -> String {
    let (level, _) = world.ground_truth();
    world
        .content()
        .terrain(level.terrain[world.player_pos()])
        .id
        .clone()
}

/// Puts the player (`goto:`, no walk) on `target` of the level they are on.
fn put(world: &mut World, target: Pos) {
    crate::test_support::run(world, &format!("goto:{},{}", target.x, target.y));
    assert_eq!(world.player_pos(), target, "{}", last_message(world));
}

/// Puts the player on side `dir` of a local area (where arriving from there puts them) and steps
/// off it.
fn leave(world: &mut World, dir: Dir) {
    let id = world.perception().level_id().to_string();
    let level = world.state.current();
    let edge =
        crate::mapgen::local::arrival(level.terrain.dense().expect("dense"), &world.content, dir)
            .expect("a way out on every side");
    put(world, edge);
    assert!(
        world.apply(&Action::Move(dir)).took_turn,
        "{}",
        last_message(world)
    );
    assert_ne!(world.perception().level_id(), id, "left going {dir}");
}

/// The overworld cell of the location leading to `to`.
fn location(world: &World, to: &str) -> Pos {
    let overworld = world
        .content
        .overworld_of("showcase")
        .expect("an overworld");
    overworld
        .stairs
        .iter()
        .find(|s| s.to.as_deref() == Some(to))
        .map(|s| s.pos)
        .expect("a location")
}

#[test]
fn the_world_scenario_starts_on_the_overworld_beside_the_hall() {
    let world = world();
    let view = world.perception();
    assert_eq!(view.level_id(), "overworld");
    assert_eq!(view.level_kind(), LevelKind::Overworld);
    assert_eq!(crate::test_support::level_name(&world), "The Wildlands");
    assert_eq!(view.region(), Some("Greenmarch"));
    assert_eq!(terrain_id(&world), "road");
    let hall = location(&world, "hub");
    assert_eq!(world.player_pos().chebyshev(hall), 2);
}

#[test]
fn every_walkable_overworld_cell_has_a_region_and_every_location_a_level() {
    let content = &*CONTENT;
    let overworld = content.overworld_of("showcase").expect("an overworld");
    for y in 0..overworld.terrain.height() {
        for x in 0..overworld.terrain.width() {
            let p = Pos::new(x, y);
            if content.terrain(overworld.terrain[p]).walkable {
                assert!(overworld.region_at(p).is_some(), "{p} has no region");
            }
        }
    }
    let mut targets: Vec<_> = overworld
        .stairs
        .iter()
        .map(|s| s.to.as_deref().expect("locations lead somewhere"))
        .collect();
    targets.sort_unstable();
    assert_eq!(targets, ["depths:1", "hub", "vast"]);
}

#[test]
fn a_step_takes_the_travel_time_of_the_terrain_stepped_onto() {
    let content = with_overworld(
        "MMMMMMMM\n\
         M.fFhs=M\n\
         M\"@~bwHM\n\
         MMMMMMMM\n",
    );
    let mut world = World::new(content, "world", None).expect("world");
    // Untrained in survival, which would make journeys quicker (`skills_tests.rs`).
    let player = world.state.player;
    world
        .state
        .actors
        .get_mut(&player)
        .expect("the player")
        .skills = Default::default();
    let minutes = |m| Duration::minutes(m);
    for (dir, terrain, took) in [
        (Dir::N, "forest", minutes(90)),
        (Dir::W, "plains", minutes(45)),
        (Dir::S, "grassland", minutes(50)),
        (Dir::E, "road", minutes(20)),
        (Dir::NE, "dense_forest", minutes(150)),
        (Dir::E, "hills", minutes(120)),
        (Dir::E, "swamp", minutes(150)),
        (Dir::SW, "bridge", minutes(20)),
        (Dir::NE, "swamp", minutes(150)),
        (Dir::E, "road", minutes(20)),
        (Dir::S, "hall", minutes(30)),
    ] {
        let outcome = world.apply(&Action::Move(dir));
        assert_eq!(terrain_id(&world), terrain, "{dir}");
        assert_eq!(outcome.elapsed, took, "{terrain}");
        assert!(outcome.took_turn);
    }
    assert_eq!(world.time().hour(), 8 + 14);
    assert_eq!(last_message(&world), "The way into the Hub is here.");

    // Every other action takes the 6-second base, here too: waiting, and so a rest's turns.
    let turn = world.turn();
    assert_eq!(world.apply(&Action::Wait).elapsed, Duration::seconds(6));
    let outcome = world.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(outcome.elapsed, Duration::hours(1));
    assert_eq!(world.turn(), turn + 1 + 600);
}

#[test]
fn mountains_and_open_water_are_impassable() {
    let content = with_overworld(
        "MMMMMMMM\n\
         M.fFhs=M\n\
         M\"@~bwHM\n\
         MMMMMMMM\n",
    );
    let mut world = World::new(content, "world", None).expect("world");
    for (dir, blocker) in [
        (Dir::E, "The river blocks your way."),
        (Dir::S, "The mountain range blocks your way."),
    ] {
        let start = (world.player_pos(), world.time());
        let outcome = world.apply(&Action::Move(dir));
        assert!(!outcome.took_turn && outcome.elapsed.is_zero());
        assert_eq!((world.player_pos(), world.time()), start);
        assert_eq!(last_message(&world), blocker);
    }
    // Over the bridge to the Hall, then try the deep water beside it.
    for dir in [Dir::NE, Dir::E, Dir::E, Dir::E, Dir::S] {
        assert!(world.apply(&Action::Move(dir)).took_turn);
    }
    assert_eq!(terrain_id(&world), "hall");
    assert!(!world.apply(&Action::Move(Dir::W)).took_turn);
    assert_eq!(last_message(&world), "The deep water blocks your way.");
}

#[test]
fn the_hub_leads_up_to_the_overworld_hall() {
    let mut world = World::new(CONTENT.clone(), "showcase", None).expect("world");
    let up = world
        .state
        .current()
        .record
        .stairs
        .iter()
        .find(|s| s.to.as_deref() == Some("overworld"))
        .expect("the stairs nook leads up")
        .pos;
    let mut log = Vec::new();
    // Open the doors on the way (bumping opens them).
    for _ in 0..200 {
        if world.player_pos() == up {
            break;
        }
        let level = world.state.current();
        let content = world.content.clone();
        let passable = |p: Pos| {
            level.terrain.get(p).is_some_and(|t| {
                let def = content.terrain(*t);
                def.walkable || def.is_closed_door()
            })
        };
        let mut dist = Grid::new(level.width(), level.height(), u32::MAX);
        dist[up] = 0;
        let mut queue = VecDeque::from([up]);
        while let Some(p) = queue.pop_front() {
            for dir in Dir::ALL {
                let q = p.step(dir);
                if passable(q) && dist[q] == u32::MAX {
                    dist[q] = dist[p] + 1;
                    queue.push_back(q);
                }
            }
        }
        let here = world.player_pos();
        let dir = Dir::ALL
            .into_iter()
            .filter(|d| {
                let q = here.step(*d);
                dist.get(q).is_some_and(|n| *n < dist[here])
                    && world.state.actor_at(&level.record.id, q).is_none()
            })
            .min_by_key(|d| dist[here.step(*d)]);
        let action = dir.map_or(Action::Wait, Action::Move);
        world.apply(&action);
        log.push(action);
    }
    assert_eq!(world.player_pos(), up);
    assert!(world.apply(&Action::Ascend).took_turn);
    assert_eq!(world.perception().level_id(), "overworld");
    assert_eq!(world.player_pos(), location(&world, "hub"));
}

#[test]
fn walking_onto_a_cell_and_descending_arrives_on_the_side_walked_in_from() {
    let mut world = world();
    let (w, h) = crate::mapgen::local::SIZE;
    // East along the road, north-west onto grassland, south back onto the road.
    for (step, side) in [(Dir::E, Dir::W), (Dir::NW, Dir::SE), (Dir::S, Dir::N)] {
        let cell = world.player_pos().step(step);
        assert!(world.apply(&Action::Move(step)).took_turn);
        assert_eq!(world.player_pos(), cell);
        assert!(world.apply(&Action::Descend).took_turn);
        let here = world.player_pos();
        let (dx, dy) = side.delta();
        let on_side = (dx == 1 && here.x == w - 1)
            || (dx == -1 && here.x == 0)
            || (dy == 1 && here.y == h - 1)
            || (dy == -1 && here.y == 0);
        assert!(on_side, "stepped {step}: arrived at {here}");
        // Stepping back the way the player came leaves at once.
        assert!(world.apply(&Action::Move(side)).took_turn);
        assert_eq!(world.perception().level_id(), "overworld");
        assert_eq!(world.player_pos(), cell);
    }
    // Resting on the cell keeps the way the player came; a level change forgets it.
    assert!(world.apply(&Action::Move(Dir::E)).took_turn);
    world.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert!(world.apply(&Action::Descend).took_turn);
    assert_eq!(world.player_pos().x, 0, "came from the west");
    leave(&mut world, Dir::E);
    assert!(world.apply(&Action::Descend).took_turn);
    assert_eq!(world.state.current().start, Some(world.player_pos()));
}

#[test]
fn local_areas_persist_per_overworld_cell() {
    let mut world = world();
    let cell = world.player_pos();
    assert!(world.apply(&Action::Descend).took_turn);
    let id = local_area_id(cell);
    for _ in 0..5 {
        world.apply(&Action::Move(Dir::E));
    }
    leave(&mut world, Dir::S);
    assert_eq!(world.perception().level_id(), "overworld");
    let remembered = world.state.levels[&id].terrain.memory_cells();
    assert!(remembered.iter().any(Option::is_some));
    // A neighboring cell has its own area; the first one is kept as it was.
    assert!(world.apply(&Action::Move(Dir::W)).took_turn);
    let other = local_area_id(world.player_pos());
    assert!(world.apply(&Action::Descend).took_turn);
    assert_eq!(world.perception().level_id(), other);
    assert_ne!(other, id);
    assert_eq!(world.state.levels[&id].terrain.memory_cells(), remembered);
    leave(&mut world, Dir::N);
    assert!(world.apply(&Action::Move(Dir::E)).took_turn);
    assert!(world.apply(&Action::Descend).took_turn);
    assert_eq!(world.perception().level_id(), id);
    let level = world.state.current();
    assert_eq!(
        Some(world.player_pos()),
        crate::mapgen::local::arrival(level.terrain.dense().expect("dense"), &CONTENT, Dir::W),
        "in from the west"
    );
    // Same area as generated on the first visit, memory included.
    let generated = crate::mapgen::generate(&CONTENT, ("showcase", world.seed()), &id, None)
        .expect("generates");
    assert_eq!(*world.state.current().terrain, generated.terrain);
    assert!(
        (world.state.levels[&id].terrain.memory_cells().iter())
            .zip(remembered.iter())
            .all(|(now, then)| then.is_none() || now == then)
    );
}

#[test]
fn some_cells_have_nothing_to_explore_and_no_way_up() {
    let content = with_overworld("MMMMM\nM@bHM\nMMMMM\n");
    let mut world = World::new(content, "world", None).expect("world");
    assert!(!world.apply(&Action::Ascend).took_turn);
    assert_eq!(last_message(&world), "You see no way up here.");
    assert!(world.apply(&Action::Move(Dir::E)).took_turn);
    assert_eq!(terrain_id(&world), "bridge");
    let before = world.time();
    assert!(!world.apply(&Action::Descend).took_turn);
    assert_eq!(world.time(), before);
    assert_eq!(last_message(&world), "There is nothing to explore here.");
    assert!(
        world
            .state
            .levels
            .keys()
            .all(|id| !id.starts_with("local:"))
    );
}

/// Cells visible from the player, as squared distances, for a sight test field.
fn visible(world: &World) -> Vec<(Pos, i32)> {
    let view = world.perception();
    let mut cells = Vec::new();
    for y in 0..view.height() {
        for x in 0..view.width() {
            let p = Pos::new(x, y);
            if view.is_visible(p) {
                cells.push((p, p.dist2(view.viewer())));
            }
        }
    }
    cells
}

#[test]
fn overworld_sight_reaches_as_far_as_daylight_and_mountains_block_it() {
    // An open field; a mountain two cells east of the player and dense forest two cells west.
    let mut map = String::new();
    for y in 0..21 {
        let row: String = (0..25)
            .map(|x| match (x, y) {
                (12, 10) => '@',
                (14, 10) => 'M',
                (10, 10) => 'F',
                _ => '"',
            })
            .collect();
        map.push_str(&row);
        map.push('\n');
    }
    // No moons: the night is dark (moonlight has its own test).
    let mut files = overworld_files(&map);
    files.insert("data/sky.toml", "");
    let content = Arc::new(Content::load(&files).expect("loads"));
    let mut world = World::new(content, "world", None).expect("world");
    let viewer = world.player_pos();
    let at = |dx: i32, dy: i32| Pos::new(viewer.x + dx, viewer.y + dy);
    // Without a sky file the land is on the equator of an untilted world: the sun sets at about
    // 18:04 and is 6° down about 18:28. 08:00 is day; skip to noon, the dusk at 18:15, and night.
    for (skip, radius) in [
        (Duration::hours(4), SIGHT_DAY),
        (Duration::minutes(6 * 60 + 15), SIGHT_TWILIGHT),
        (Duration::hours(4), SIGHT_NIGHT),
    ] {
        world.apply(&Action::SkipTime(skip));
        let cells = visible(&world);
        let reach = cells
            .iter()
            .map(|(_, d2)| *d2)
            .max()
            .expect("the player sees");
        assert!(reach <= radius2(radius), "radius {radius}: {reach}");
        let view = world.perception();
        assert!(view.is_visible(at(0, -radius)), "radius {radius}");
        assert!(!view.is_visible(at(0, -radius - 1)), "radius {radius}");
        // Light does not matter: even at night everything within the radius is seen.
        assert!(view.is_visible(at(-1, -1)) && view.is_visible(at(1, 1)));
    }
    world.apply(&Action::SkipTime(Duration::hours(14)));
    assert_eq!((world.time().hour(), world.time().minute()), (12, 15));
    let view = world.perception();
    assert!(view.is_visible(at(2, 0)), "the mountain itself is seen");
    assert!(!view.is_visible(at(4, 0)), "but not what lies behind it");
    assert!(
        view.is_visible(at(-2, 0)),
        "the dense forest's edge is seen"
    );
    assert!(!view.is_visible(at(-4, 0)), "but not into it");
    assert!(view.is_visible(at(0, 8)));
}

#[test]
fn the_sky_lights_the_overworld_and_local_areas_by_day_only() {
    let mut world = moonless_world();
    let ambient = |world: &World| world.perception().ambient();
    let view = world.perception();
    assert!(
        view.sun().is_some_and(|s| s.is_up()),
        "the sun is up at 08:00"
    );
    let here = view.light(view.viewer()).expect("own cell").brightness();
    assert!(here > 150, "sun and sky light the overworld: {here}");
    assert!(ambient(&world).is_dark(), "no night light by day");
    world.apply(&Action::SkipTime(Duration::hours(14)));
    assert_eq!(world.time().hour(), 22);
    assert!(world.perception().sun().is_some_and(|s| s.is_night()));
    // The overworld keeps a faint night light (only for drawing it; sight ignores light there).
    assert_eq!(ambient(&world), crate::daylight::OVERWORLD_NIGHT);
    // Even darkvision does not see farther on the overworld at night, nor marks cells dim.
    world.apply(&Action::SetVision("darkvision".into()));
    let view = world.perception();
    let cells = visible(&world);
    assert!(cells.iter().all(|(_, d2)| *d2 <= radius2(SIGHT_NIGHT)));
    assert!(
        cells
            .iter()
            .all(|(p, _)| !view.light(*p).expect("visible").darkvision)
    );
    world.apply(&Action::SetVision("normal".into()));

    // A local area at night is dark: only a lantern shows anything.
    assert!(world.apply(&Action::Descend).took_turn);
    assert!(ambient(&world).is_dark());
    let next_to = world.player_pos().step(Dir::E);
    assert!(!world.perception().is_visible(next_to));
    assert!(world.apply(&Action::UseTool).took_turn);
    assert!(world.perception().is_visible(next_to));
    // Hooded, then out.
    world.apply(&Action::UseTool);
    world.apply(&Action::UseTool);
    world.apply(&Action::SkipTime(Duration::hours(12)));
    assert_eq!(world.time().hour(), 10);
    assert!(
        world
            .perception()
            .is_visible(next_to.step(Dir::E).step(Dir::E))
    );
}

#[test]
fn moonlight_widens_night_sight_on_the_overworld_and_lights_local_areas() {
    // The world scenario starts on the 11th of the month: three days later the moon is full.
    let mut world = world();
    world.apply(&Action::SkipTime(Duration::hours(86)));
    assert_eq!((world.time().day(), world.time().hour()), (14, 22));
    let view = world.perception();
    let sky = view.sky().expect("under the open sky");
    assert!(sky.sun.is_night());
    let moon = sky.moons[0];
    assert!(
        moon.shines() && moon.elevation > 400,
        "nearly full, high: {moon:?}"
    );
    // How far one sees: the radius whose rounded circle the farthest visible cell lies on.
    let reach = |world: &World| {
        let far = visible(world).iter().map(|(_, d2)| *d2).max().unwrap_or(0);
        (0..).find(|r| far <= radius2(*r)).expect("a radius")
    };
    assert_eq!(reach(&world), SIGHT_MOONLIT);
    assert!(
        view.light_sources()
            .iter()
            .any(|s| s.emitter == Emitter::Moon(moon))
    );
    // Moonlight comes on top of the overworld's faint night light.
    let here = view.light(view.viewer()).expect("own cell").light();
    assert!(here.luma() > crate::daylight::OVERWORLD_NIGHT.luma());
    check_invariants(&world).expect("light invariants");

    // In a local area normal eyes dimly make out the open ground by the moon, lantern unlit.
    assert!(world.apply(&Action::Descend).took_turn);
    let view = world.perception();
    let seen = visible(&world).len();
    assert!(seen > 100, "moonlit ground in view: {seen}");
    assert!(
        view.light_sources().iter().all(|s| s.pos().is_none()),
        "no lantern"
    );
    check_invariants(&world).expect("light invariants");
    leave(&mut world, Dir::S);

    // A new moon two weeks later: back to two cells.
    world.apply(&Action::SkipTime(Duration::hours(17 * 24)));
    assert_eq!((world.time().day(), world.time().hour()), (1, 22));
    assert!(
        world.perception().sky().expect("sky").moons[0]
            .light
            .is_dark()
    );
    assert_eq!(reach(&world), SIGHT_NIGHT);
}

/// A tour: road and grass, a local area left by its edge, the Hall and back, and a rest.
fn tour() -> Vec<Action> {
    // Into the area of a grassland cell from the north-west and straight back out that way,
    // then west and north-west to the Hall.
    crate::action::parse_actions(
        "move:E move:SE descend use_tool rest:1h move:NW move:W move:W move:W move:NW descend \
         ascend move:E rest:dusk",
    )
    .expect("actions parse")
}

#[test]
fn overworld_replays_verify_and_saves_continue_identically() {
    let actions = tour();
    let mut recorded = world();
    let mut replay = Replay::new(&recorded);
    for action in &actions {
        recorded.apply(action);
        replay.push(action, &recorded);
    }
    assert_eq!(recorded.perception().level_id(), "overworld");
    assert!(
        recorded
            .state
            .levels
            .keys()
            .any(|id| id.starts_with("local:"))
    );
    assert!(recorded.state.levels.contains_key("hub"));
    let parsed = Replay::from_json(&replay.to_json()).expect("parses");
    let replayed = parsed.run(CONTENT.clone()).expect("verifies");
    assert_eq!(replayed.state_hash(), recorded.state_hash());

    // Save inside a local area, load, and continue: identical to never saving.
    let (first, rest) = actions.split_at(5);
    let mut a = world();
    for action in first {
        a.apply(action);
    }
    assert!(a.perception().level_id().starts_with("local:"));
    let mut b = crate::save::decode(&crate::save::encode(&a), CONTENT.clone()).expect("decodes");
    assert_eq!(a.state(), b.state());
    for action in rest {
        a.apply(action);
        b.apply(action);
    }
    assert_eq!(a.state(), b.state());
    assert_eq!(a.state_hash(), recorded.state_hash());
}

#[test]
fn a_run_may_start_in_a_local_area() {
    let mut files = clear_files();
    files.insert(
        "campaigns/showcase/scenarios/meadow.toml",
        "name = \"Meadow\"\nstart_level = \"local:49,23\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("loads"));
    let mut world = World::new(content, "meadow", None).expect("starts");
    assert_eq!(world.perception().level_id(), "local:49,23");
    leave(&mut world, Dir::S);
    assert_eq!(world.perception().level_id(), "overworld");
    assert_eq!(world.player_pos(), Pos::new(49, 23));
}

/// The locations of the `world` scenario's overworld: where each leads, and its name.
const LOCATIONS: [(&str, &str); 3] = [
    ("hub", "the Hub"),
    ("vast", "the Vast Caverns"),
    ("depths:1", "the Depths 1"),
];

/// The `world` scenario with the player stepped onto the location leading to `to` from a cell
/// beside it.
fn on_location(to: &str) -> World {
    let mut world = world();
    let at = location(&world, to);
    let level = world.state.current();
    let dir = (Dir::ALL.into_iter())
        .find(|&d| level.is_walkable(&world.content, at.step(d.opposite())))
        .expect("a way onto it");
    put(&mut world, at.step(dir.opposite()));
    assert!(world.apply(&Action::Move(dir)).took_turn);
    assert_eq!(world.player_pos(), at);
    world
}

/// [`on_location`], then entering it.
fn entered(to: &str) -> World {
    let mut world = on_location(to);
    assert!(world.apply(&Action::Descend).took_turn);
    world
}

#[test]
fn stepping_onto_a_location_says_the_way_in_is_here() {
    for (to, name) in LOCATIONS {
        let world = on_location(to);
        let short = name.trim_end_matches(" 1");
        assert_eq!(
            last_message(&world),
            format!("The way into {short} is here.")
        );
    }
}

#[test]
fn entering_a_location_takes_a_normal_action_into_its_level() {
    for (to, _) in LOCATIONS {
        let mut world = on_location(to);
        let before = world.time();
        assert!(world.apply(&Action::Descend).took_turn);
        assert_eq!(world.time().since(before), Duration::seconds(6), "{to}");
        assert_eq!(world.perception().level_id(), to);
    }
}

/// The last four lines said, the latest first.
fn latest(world: &World) -> Vec<String> {
    (world.messages().iter().rev().take(4))
        .map(|m| m.text.clone())
        .collect()
}

#[test]
fn entering_a_location_says_where_the_player_is() {
    for (to, name) in LOCATIONS {
        let world = entered(to);
        assert!(
            latest(&world).contains(&format!("You enter {name}.")),
            "{to}"
        );
    }
}

#[test]
fn only_a_new_level_with_a_danger_is_worth_finding() {
    // The Depths 1, danger 1, is worth 5, said last; the Hub and the Vast have none (#2086).
    let found = "You gain 5 experience for finding your way here.";
    for (to, name) in LOCATIONS {
        let said = latest(&entered(to));
        assert_eq!(
            said.contains(&found.to_string()),
            to == "depths:1",
            "{to}: {said:?}"
        );
        if to == "depths:1" {
            assert_eq!(said[..2], [found.to_string(), format!("You enter {name}.")]);
        }
    }
}

#[test]
fn the_halls_stairs_nook_is_a_sanctuary_and_says_so() {
    let said = latest(&entered("hub"));
    assert!(
        said.contains(&"You feel at peace here.".to_string()),
        "{said:?}"
    );
}

#[test]
fn a_location_entered_arrives_on_its_stairs_out() {
    for (to, _) in LOCATIONS {
        let world = entered(to);
        let up = (world.state.current().record.stairs.iter())
            .find(|s| s.to.as_deref() == Some("overworld"))
            .expect("stairs back up to the overworld")
            .pos;
        assert_eq!(world.player_pos(), up, "{to}");
        assert_eq!(
            world.state.current().stairs_at(up).map(|s| s.dir),
            Some(StairsDir::Up),
            "{to}"
        );
    }
}

#[test]
fn climbing_out_of_a_location_returns_to_it_in_a_normal_action() {
    for (to, _) in LOCATIONS {
        let mut world = entered(to);
        let before = world.time();
        assert!(world.apply(&Action::Ascend).took_turn);
        assert_eq!(world.time().since(before), Duration::seconds(6), "{to}");
        assert_eq!(world.perception().level_id(), "overworld");
        assert_eq!(world.player_pos(), location(&world, to));
        assert_eq!(last_message(&world), "You climb out to the Wildlands.");
    }
}

/// The `world` scenario, the player stepped east along the road and gone down into that cell's
/// local area; and the cell.
fn down_the_road() -> (World, Pos) {
    let mut world = world();
    assert!(world.apply(&Action::Move(Dir::E)).took_turn);
    let cell = world.player_pos();
    assert!(world.apply(&Action::Descend).took_turn);
    (world, cell)
}

#[test]
fn descending_on_a_cell_enters_its_local_area_in_a_normal_action() {
    let mut world = world();
    assert!(world.apply(&Action::Move(Dir::E)).took_turn);
    let cell = world.player_pos();
    let before = world.time();
    assert!(world.apply(&Action::Descend).took_turn);
    assert_eq!(world.time().since(before), Duration::seconds(6));
    assert_eq!(world.perception().level_id(), local_area_id(cell));
}

#[test]
fn a_local_area_is_told_by_its_landscape_and_region() {
    let (world, _) = down_the_road();
    let view = world.perception();
    assert_eq!(view.level_kind(), LevelKind::Outdoor);
    assert_eq!(crate::test_support::level_name(&world), "Road");
    assert_eq!(view.region(), Some("Greenmarch"));
    assert_eq!(last_message(&world), "You explore the road.");
    let (w, h) = crate::mapgen::local::SIZE;
    assert_eq!((view.width(), view.height()), (w, h));
}

#[test]
fn walked_in_from_the_west_the_player_arrives_on_the_west_side_on_its_road() {
    let (mut world, _) = down_the_road();
    assert_eq!(world.player_pos().x, 0);
    assert_eq!(terrain_id(&world), "dirt_road");
    assert_eq!(
        world.apply(&Action::Move(Dir::E)).elapsed,
        Duration::seconds(6)
    );
}

#[test]
fn a_step_off_the_edge_returns_to_the_cell_in_a_normal_action() {
    let (mut world, cell) = down_the_road();
    let before = world.time();
    assert!(world.apply(&Action::Move(Dir::W)).took_turn);
    assert_eq!(world.time().since(before), Duration::seconds(6));
    assert_eq!(world.perception().level_id(), "overworld");
    assert_eq!(world.player_pos(), cell);
    assert_eq!(last_message(&world), "You return to the Wildlands.");
}

#[test]
fn not_having_walked_onto_the_cell_the_player_arrives_at_its_start() {
    let (mut world, _) = down_the_road();
    leave(&mut world, Dir::W);
    assert!(world.apply(&Action::Descend).took_turn);
    assert_eq!(world.state.current().start, Some(world.player_pos()));
}

#[test]
fn every_edge_of_a_local_area_leads_back_to_its_cell() {
    let (mut world, cell) = down_the_road();
    for dir in [Dir::N, Dir::E, Dir::S, Dir::SE, Dir::NW] {
        leave(&mut world, dir);
        assert_eq!(world.player_pos(), cell, "{dir}");
        assert!(world.apply(&Action::Descend).took_turn);
    }
}
