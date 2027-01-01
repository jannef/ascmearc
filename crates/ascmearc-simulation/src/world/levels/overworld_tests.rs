//! The overworld: travel time per terrain, impassable terrain, locations, the walk come down
//! onto with `>` and left with `<`, sight by daylight and moonlight, saves, and replays.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{LevelKind, SURFACE};
use crate::daylight::{SIGHT_DAY, SIGHT_MOONLIT, SIGHT_NIGHT};
use crate::fov::radius2;
use crate::light::Light;
use crate::perception::Emitter;
use crate::test_support::{Scene, last_text as last_message, scene, terrain_at};
use crate::world::turn::light_tests::check_invariants;
use crate::world::*;
use std::sync::LazyLock;

/// Built-in content under an always clear sky, and with nobody hungering: these tests are about
/// travel, daylight, and moonlight (journeys of days would starve the player); `weather_tests.rs`
/// has the weather, `hunger_tests.rs` hunger on the overworld.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| clear().content());

/// The built-in content under a clear sky, nobody hungering.
fn clear() -> Scene {
    scene("").without_weather().without_hunger()
}

/// The `world` scenario: on the road beside the Hall at 08:00.
fn world() -> World {
    World::new(CONTENT.clone(), "world", None).expect("world")
}

/// The `world` scenario under a sky without moons: nights are dark.
fn moonless_world() -> World {
    clear().file("data/sky.toml", "").world_of("world")
}

/// Built-in content with the overworld replaced by `map` (legend as in the real overworld; `@`
/// is the start on a road, `H` the Hall leading to the hub).
fn with_overworld(map: &str) -> Arc<Content> {
    wilds(map).content()
}

/// The scene of [`with_overworld`].
fn wilds(map: &str) -> Scene {
    clear()
        .file(
        "campaigns/showcase/levels/overworld.toml",
        &format!(
            "name = \"Test Wilds\"\nkind = \"overworld\"\nmap = '''\n{map}'''\n[legend]\n\
             \".\" = \"plains\"\n'\"' = \"grassland\"\n\"f\" = \"forest\"\n\
             \"F\" = \"dense_forest\"\n\"h\" = \"hills\"\n\"M\" = \"mountains\"\n\
             \"s\" = \"swamp\"\n\"~\" = {{ terrain = \"river\", flow = \"S\" }}\n\"w\" = \"lake\"\n\"=\" = \"road\"\n\
             \"b\" = \"bridge\"\n\"H\" = {{ terrain = \"hall\", to = \"hub\" }}\n\
             \"@\" = {{ terrain = \"road\", spawn = \"player\" }}\n"
        ),
    )
    // The `forest` scenario starts in a local area of the real overworld.
    .file(
        "campaigns/showcase/scenarios/forest.toml",
        "name = \"Forest\"\nstart_level = \"overworld\"\n",
    )
}

/// The id of the terrain under the player.
fn terrain_id(world: &World) -> String {
    terrain_at(world, world.player_pos()).to_owned()
}

/// Puts the player (`goto:`, no walk) on `target` of the level they are on.
fn put(world: &mut World, target: Pos) {
    crate::test_support::run(world, &format!("goto:{},{}", target.x, target.y));
    assert_eq!(world.player_pos(), target, "{}", last_message(world));
}

/// Goes back up from the walk to the map with `<` (the quick leave), at the square's cell.
fn leave(world: &mut World) {
    let c = Chunk::of(world.player_pos());
    assert!(
        world.apply(&Action::Ascend).took_turn,
        "{}",
        last_message(world)
    );
    assert_eq!(world.perception().level_id(), "overworld");
    assert_eq!(world.player_pos(), Pos::new(c.x, c.y));
}

/// The player's cell in the square they stand in.
fn in_square(world: &World) -> Pos {
    let p = world.player_pos();
    let o = Chunk::of(p).origin();
    Pos::new(p.x - o.x, p.y - o.y)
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
fn every_walkable_overworld_cell_has_a_region_and_every_location_a_way() {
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
    assert!(
        overworld.stairs.iter().all(|s| s.to.is_some()),
        "locations lead somewhere"
    );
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
    world.edit_actor(player).expect("the player").skills = Default::default();
    let content = world.content().clone();
    let map_step = |id: &str| {
        let terrain = content.terrain(content.terrain_id(id).expect("terrain"));
        terrain.map_step.expect("overworld terrain")
    };
    let start = world.time();
    let mut total = Duration::seconds(0);
    for (dir, terrain) in [
        (Dir::N, "forest"),
        (Dir::W, "plains"),
        (Dir::S, "grassland"),
        (Dir::E, "road"),
        (Dir::NE, "dense_forest"),
        (Dir::E, "hills"),
        (Dir::E, "swamp"),
        (Dir::SW, "bridge"),
        (Dir::NE, "swamp"),
        (Dir::E, "road"),
        (Dir::S, "hall"),
    ] {
        let took = map_step(terrain);
        let outcome = world.apply(&Action::Move(dir));
        assert_eq!(terrain_id(&world), terrain, "{dir}");
        assert_eq!(outcome.elapsed, took, "{terrain}");
        assert!(outcome.took_turn);
        total = total + took;
    }
    assert_eq!(world.time().since(start), total);
    assert_eq!(last_message(&world), "The way into the Hub is here.");

    // Every other action takes the 6-second base, here too: waiting, and so a rest's turns.
    let turn = world.turn();
    assert_eq!(world.apply(&Action::Wait).elapsed, Duration::seconds(6));
    let outcome = world.apply(&Action::Rest);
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
    let up = (world.state.current().stairs())
        .find(|s| s.to.as_deref() == Some("overworld"))
        .expect("the stairs nook leads up")
        .pos;
    put(&mut world, up);
    assert!(world.apply(&Action::Ascend).took_turn);
    assert_eq!(world.perception().level_id(), "overworld");
    assert_eq!(world.player_pos(), location(&world, "hub"));
}

#[test]
fn walking_onto_a_cell_and_descending_arrives_on_the_side_walked_in_from() {
    let mut world = world();
    let edge = CHUNK - 1;
    // East along the road, north-west onto grassland, south back onto the road.
    for (step, side) in [(Dir::E, Dir::W), (Dir::NW, Dir::SE), (Dir::S, Dir::N)] {
        let cell = world.player_pos().step(step);
        assert!(world.apply(&Action::Move(step)).took_turn);
        assert_eq!(world.player_pos(), cell);
        assert!(world.apply(&Action::Descend).took_turn);
        assert_eq!(Chunk::of(world.player_pos()), Chunk::new(cell.x, cell.y));
        let here = in_square(&world);
        let (dx, dy) = side.delta();
        let on_side = (dx == 1 && here.x == edge)
            || (dx == -1 && here.x == 0)
            || (dy == 1 && here.y == edge)
            || (dy == -1 && here.y == 0);
        assert!(on_side, "stepped {step}: arrived at {here}");
        leave(&mut world);
        assert_eq!(world.player_pos(), cell);
    }
    // Resting on the cell keeps the way the player came; straight back down after going up
    // comes down where they went up from (`walk_held_tests.rs`).
    assert!(world.apply(&Action::Move(Dir::E)).took_turn);
    world.apply(&Action::Rest);
    assert!(world.apply(&Action::Descend).took_turn);
    assert_eq!(in_square(&world).x, 0, "came from the west");
    let below = world.player_pos();
    leave(&mut world);
    assert!(world.apply(&Action::Descend).took_turn);
    assert_eq!(world.player_pos(), below, "where they went up from");
}

#[test]
fn a_bridge_cell_comes_down_onto_its_crossing_and_the_map_has_no_way_up() {
    let content = with_overworld("MMMMM\nM@bHM\nMMMMM\n");
    let mut world = World::new(content, "world", None).expect("world");
    assert!(!world.apply(&Action::Ascend).took_turn);
    assert_eq!(last_message(&world), "You see no way up here.");
    assert!(world.apply(&Action::Move(Dir::E)).took_turn);
    assert_eq!(terrain_id(&world), "bridge");
    let before = world.time();
    assert!(world.apply(&Action::Descend).took_turn);
    assert_eq!(world.time().since(before), Duration::seconds(6));
    assert_eq!(world.perception().level_id(), SURFACE);
    assert_eq!(Chunk::of(world.player_pos()), Chunk::new(2, 1));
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
    let mut world = wilds(&map).file("data/sky.toml", "").world_of("world");
    let viewer = world.player_pos();
    let at = |dx: i32, dy: i32| Pos::new(viewer.x + dx, viewer.y + dy);
    // Without a sky file the land is on the equator of an untilted world: the sun sets at about
    // 18:04 and is 6° down about 18:28. 08:00 is day; skip to noon, the dusk at 18:15, and night.
    for (skip, radius) in [
        (Duration::hours(4), SIGHT_DAY),
        (Duration::minutes(6 * 60 + 15), 5),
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

/// The base light of the player's cell but the sky's.
fn ambient(world: &World) -> Light {
    let view = world.perception();
    let base = view.base_light(view.viewer()).expect("own cell");
    base.saturating_sub(view.sky().map_or(Light::DARK, |s| s.glow()))
}

/// [`moonless_world`] at 22:00.
fn dark_night() -> World {
    let mut world = moonless_world();
    world.apply(&Action::SkipTime(Duration::hours(14)));
    assert_eq!(world.time().hour(), 22);
    world
}

#[test]
fn the_sky_lights_the_overworld_by_day() {
    let world = moonless_world();
    let view = world.perception();
    assert!(
        view.sun().is_some_and(|s| s.is_up()),
        "the sun is up at 08:00"
    );
    let here = view.light(view.viewer()).expect("own cell").brightness();
    assert!(here > 150, "sun and sky light the overworld: {here}");
    assert!(ambient(&world).is_dark(), "no night light by day");
}

#[test]
fn the_overworld_keeps_a_faint_light_at_night_which_helps_no_eyes() {
    let mut world = dark_night();
    assert!(world.perception().sun().is_some_and(|s| s.is_night()));
    // Only for drawing it; sight ignores light there.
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
}

#[test]
fn a_square_at_night_is_dark_but_for_a_lantern_and_lit_by_day() {
    let mut world = dark_night();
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
    let farther = next_to.step(Dir::E).step(Dir::E);
    assert!(world.perception().is_visible(farther));
}

/// How far one sees: the radius whose rounded circle the farthest visible cell lies on.
fn reach(world: &World) -> i32 {
    let far = visible(world).iter().map(|(_, d2)| *d2).max().unwrap_or(0);
    (0..).find(|r| far <= radius2(*r)).expect("a radius")
}

/// The world at 22:00, `days` days on, and its moon. The scenario starts on the 11th of the
/// month: three days later the moon is full, on the 1st it is new.
fn at_night_in(days: u64) -> (World, crate::light::Moon) {
    let mut world = world();
    world.apply(&Action::SkipTime(Duration::hours(days * 24 + 14)));
    assert_eq!(world.time().hour(), 22);
    let sky = world.perception().sky().expect("under the open sky");
    assert!(sky.sun.is_night());
    let moon = sky.moons[0];
    (world, moon)
}

#[test]
fn a_full_moon_widens_sight_on_the_overworld_and_a_new_one_does_not() {
    let (world, moon) = at_night_in(3);
    assert!(moon.shines() && moon.elevation > 400, "high: {moon:?}");
    assert_eq!(reach(&world), SIGHT_MOONLIT);
    let (world, moon) = at_night_in(20);
    assert_eq!(world.time().day(), 1);
    assert!(moon.light.is_dark());
    assert_eq!(reach(&world), SIGHT_NIGHT);
}

#[test]
fn moonlight_comes_on_top_of_the_overworlds_night_light() {
    let (world, moon) = at_night_in(3);
    let view = world.perception();
    let shone = Emitter::Moon(moon);
    assert!(view.light_sources().iter().any(|s| s.emitter == shone));
    let here = view.light(view.viewer()).expect("own cell").light();
    assert!(here.luma() > crate::daylight::OVERWORLD_NIGHT.luma());
    check_invariants(&world).expect("light invariants");
}

#[test]
fn a_full_moon_shows_the_open_ground_of_a_square() {
    // Normal eyes dimly make it out, lantern unlit.
    let (mut world, _) = at_night_in(3);
    assert!(world.apply(&Action::Descend).took_turn);
    let view = world.perception();
    let seen = visible(&world).len();
    assert!(seen > 100, "moonlit ground in view: {seen}");
    assert!(
        view.light_sources().iter().all(|s| s.pos().is_none()),
        "no lantern"
    );
    check_invariants(&world).expect("light invariants");
}

/// A tour: road and grass, the walk come down onto and left with `<`, the Hall and back, and a
/// rest.
#[test]
fn overworld_replays_verify_and_saves_continue_identically() {
    // Down onto a grassland cell's square from the north-west and back up, then west and
    // north-west to the Hall.
    let tour = "move:E move:SE descend use_tool rest ascend move:W move:W move:W move:NW \
                descend ascend move:E rest*3";
    let (recorded, _) = crate::test_support::replays_and_saves(world(), tour);
    assert_eq!(recorded.perception().level_id(), "overworld");
    assert!(recorded.state.levels.contains_key(SURFACE));
    assert!(recorded.state.levels.contains_key("hub"));
}

#[test]
fn a_run_may_start_in_a_local_area_off_the_walk_with_no_edge_to_leave_by() {
    let mut world = clear()
        .file(
            "campaigns/showcase/scenarios/meadow.toml",
            "name = \"Meadow\"\nstart_level = \"local:49,23\"\n",
        )
        .world_of("meadow");
    assert_eq!(world.perception().level_id(), "local:49,23");
    let level = world.state.current();
    let edge =
        crate::mapgen::local::arrival(level.terrain.dense().expect("dense"), &CONTENT, Dir::S)
            .expect("open ground on the south side");
    put(&mut world, edge);
    assert!(!world.apply(&Action::Move(Dir::S)).took_turn);
    assert_eq!(last_message(&world), "You can't go that way.");
    assert_eq!(world.perception().level_id(), "local:49,23");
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
    // The Depths have a danger; the Hub and the Vast have none.
    let mut dangers = 0;
    for (to, name) in LOCATIONS {
        let world = entered(to);
        let found = world.state.experience;
        let danger = world.danger(to) > 0;
        dangers += usize::from(danger);
        assert_eq!(found > 0, danger, "{to}");
        let line = format!("You gain {found} experience for finding your way here.");
        assert_eq!(latest(&world).contains(&line), danger, "{to}");
        if danger {
            // Said last, after where the player is.
            assert_eq!(latest(&world)[..2], [line, format!("You enter {name}.")]);
        }
    }
    assert_eq!(dangers, 1);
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
        let up = (world.state.current().stairs())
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

/// The `world` scenario, the player stepped east along the road and come down onto the walk in
/// that cell's square; and the cell.
fn down_the_road() -> (World, Pos) {
    let mut world = world();
    assert!(world.apply(&Action::Move(Dir::E)).took_turn);
    let cell = world.player_pos();
    assert!(world.apply(&Action::Descend).took_turn);
    (world, cell)
}

#[test]
fn a_square_is_told_by_its_landscape_and_region() {
    let (world, _) = down_the_road();
    let view = world.perception();
    assert_eq!(view.level_kind(), LevelKind::Outdoor);
    assert_eq!(view.region(), Some("Greenmarch"));
    assert_eq!(last_message(&world), "You explore the road.");
}

#[test]
fn the_music_of_a_place_is_its_own_else_its_regions() {
    let music = |piece: &str| format!("music = {{ pieces = [{piece}] }}\n");
    let (map, area) = (
        "campaigns/showcase/levels/overworld.toml",
        "name = \"Greenmarch\"\n",
    );
    let dungeon = "campaigns/showcase/data/dungeons/showcase.toml";
    let content = clear()
        .edit(map, area, &format!("{area}{}", music("\"horn\"")))
        .edit(
            dungeon,
            "key = \"rusty_key\"\n",
            &format!("key = \"rusty_key\"\n{}", music("\"anvils\"")),
        )
        .edit(
            dungeon,
            "from = 3\n",
            &format!("from = 3\n{}", music("\"fire\"")),
        )
        .edit(dungeon, "from = 5\n", &format!("from = 5\n{}", music("")))
        .content();
    let pieces = |m: Option<&crate::content::Music>| m.map(|m| m.pieces.join(" "));
    let floor = |depth: u32| pieces(content.music(&format!("depths:{depth}")));
    assert_eq!(
        [1, 3, 5, 6].map(floor),
        ["anvils", "fire", "", "anvils"].map(|p| Some(p.to_owned()))
    );
    // In the region: on the map, and on the walk under it.
    let mut world = World::new(content.clone(), "world", None).expect("world");
    assert_eq!(world.perception().region(), Some("Greenmarch"));
    assert_eq!(pieces(world.perception().music()), Some("horn".into()));
    assert!(world.apply(&Action::Move(Dir::E)).took_turn);
    assert!(world.apply(&Action::Descend).took_turn);
    assert_eq!(world.perception().level_id(), SURFACE);
    assert_eq!(pieces(world.perception().music()), Some("horn".into()));
    // A floor under it says its own; a level with none that lies in no region has none.
    let on = |scenario: &str| {
        let world = World::new(content.clone(), scenario, None).expect("a scenario");
        pieces(world.perception().music())
    };
    assert_eq!(on("depths"), Some("anvils".into()));
    assert_eq!(on("showcase"), None);
}

#[test]
fn descending_on_a_cell_walked_onto_from_the_west_arrives_on_its_west_side_on_the_road() {
    let mut world = world();
    assert!(world.apply(&Action::Move(Dir::E)).took_turn);
    let cell = world.player_pos();
    // Down, and the first step there: a normal action each.
    let normal = Duration::seconds(6);
    assert_eq!(world.apply(&Action::Descend).elapsed, normal);
    assert_eq!(world.perception().level_id(), SURFACE);
    assert_eq!(Chunk::of(world.player_pos()), Chunk::new(cell.x, cell.y));
    assert_eq!(in_square(&world).x, 0);
    assert_eq!(terrain_id(&world), "dirt_road");
    assert_eq!(world.apply(&Action::Move(Dir::E)).elapsed, normal);
}

#[test]
fn up_returns_to_the_cell_in_a_normal_action() {
    let (mut world, cell) = down_the_road();
    let before = world.time();
    assert!(world.apply(&Action::Ascend).took_turn);
    assert_eq!(world.time().since(before), Duration::seconds(6));
    assert_eq!(world.perception().level_id(), "overworld");
    assert_eq!(world.player_pos(), cell);
    assert_eq!(last_message(&world), "You return to the Wildlands.");
}

/// The given eye (`sight_percent`) shortens the day's sight on an open field by 40 %: nine cells
/// to five.
#[test]
fn the_given_eye_sees_less_far() {
    let field = format!("{}\n", "\"".repeat(25)).repeat(10);
    let row = format!("{0}@{0}\n", "\"".repeat(12));
    let mut world = wilds(&format!("{field}{row}{field}")).world_of("world");
    world.apply(&Action::SkipTime(Duration::hours(4)));
    let viewer = world.player_pos();
    let sees =
        |w: &World, cells: i32| (w.perception()).is_visible(Pos::new(viewer.x, viewer.y - cells));
    assert!(sees(&world, SIGHT_DAY));
    let gift = world.content.talents().id("the_given_eye");
    world.bestow_gift(gift.expect("the gift"));
    world.apply(&Action::Wait);
    assert!(sees(&world, 5) && !sees(&world, 6));
}
