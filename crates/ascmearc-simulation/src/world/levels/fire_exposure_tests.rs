//! Catching takes exposure (`world/levels/fire.rs`, docs/dev/world.md "Lighting,
//! spreading, burning out"): a burnable cell catches only after standing beside fire, without a
//! break, for its terrain's `catch` time under the weather over it. Rain puts nothing out, but in
//! rain a grass fire dies out while a tree still lights the grass around it.

use crate::content::LevelKind;
use crate::test_support::{here_mut, pond_hall, wizard_in};
use crate::time::{Duration, GameTime};
use crate::weather::{Override, Weather};
use crate::world::*;

/// The hall (open floor x 1 to 18, y 1 to 5, a pond at x 5 to 7, y 2 to 4) as an outdoor level
/// under `weather`, which lasts the day.
fn outdoors(weather: Weather) -> World {
    let mut w = wizard_in(pond_hall(), 1);
    here_mut(&mut w).kind = LevelKind::Outdoor;
    w.state.weather_override = Some(Override::lasting(weather, w.time(), Duration::hours(24)));
    w
}

fn terrain(w: &World, p: Pos) -> String {
    let t = w.state.current().terrain_at(p).expect("on the level");
    w.content().terrain(t).id.clone()
}

fn lay(w: &mut World, p: Pos, id: &str) {
    let t = w.content().terrain_id(id).expect("a terrain");
    w.set_terrain(p, t);
}

/// Terrain `id` on every cell from (x0, y0) to (x1, y1).
fn field(w: &mut World, (x0, y0): (i32, i32), (x1, y1): (i32, i32), id: &str) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            lay(w, Pos::new(x, y), id);
        }
    }
}

fn ignite(w: &mut World, cells: &[Pos]) {
    w.ignite(w.content().damage_type_id("fire"), cells);
}

/// Game time moves to `seconds` after `from`, and the fires catch up.
fn at(w: &mut World, from: GameTime, seconds: u64) {
    w.state.time = from + Duration::seconds(seconds);
    w.fires_burn(&mut Vec::new());
}

fn lit(w: &World, p: Pos) -> Option<GameTime> {
    w.burning().find(|(q, _)| *q == p).map(|(_, b)| b.lit)
}

/// The catch time of terrain `id` under `weather`, from the data.
fn catch(w: &World, id: &str, weather: Weather) -> u64 {
    let t = w.content().terrain_id(id).expect(id);
    let burn = w.content().terrain(t).burn.expect("burns");
    u64::from(burn.catch.under(weather))
}

fn burns(w: &World, id: &str) -> u64 {
    let t = w.content().terrain_id(id).expect(id);
    u64::from(w.content().terrain(t).burn.expect("burns").burns)
}

/// The data tells the story the owner asked for: in rain a grass fire is out before the grass
/// beside it catches, a tree burns long enough to light it, and in heavy rain not even that;
/// clear weather catches fastest, and every burnable terrain is wetter-slower.
#[test]
fn the_catch_times_tell_rain_from_dry_weather() {
    let w = outdoors(Weather::Clear);
    for grass in [
        "grass",
        "tall_grass",
        "dry_grass",
        "flowers",
        "forest_floor",
    ] {
        let wet = catch(&w, grass, Weather::Rain);
        assert!(
            wet > burns(&w, grass),
            "{grass}: a grass fire dies out in rain"
        );
        assert!(
            wet <= burns(&w, "tree"),
            "{grass}: a tree lights it in rain"
        );
        assert!(
            catch(&w, grass, Weather::HeavyRain) > burns(&w, "tree"),
            "{grass}: not even a tree in heavy rain"
        );
        assert!(
            catch(&w, grass, Weather::Clear) <= burns(&w, grass),
            "{grass}: dry, it spreads"
        );
    }
    for weather in [Weather::Clear, Weather::Overcast] {
        assert!(
            catch(&w, "tree", weather) <= burns(&w, "grass"),
            "{weather:?}: a grass fire lights the trees beside it, as it always did"
        );
    }
    for def in w.content().terrain_defs() {
        let Some(burn) = def.burn else {
            continue;
        };
        let times = Weather::ALL.map(|weather| burn.catch.under(weather));
        assert!(times.is_sorted(), "{}: {times:?}", def.id);
    }
}

#[test]
fn a_grass_field_in_rain_burns_out_where_it_was_lit_and_no_further() {
    let mut w = outdoors(Weather::Rain);
    field(&mut w, (9, 1), (18, 5), "grass");
    let start = w.time();
    let lit_at = [Pos::new(13, 3), Pos::new(14, 3)];
    ignite(&mut w, &lit_at);
    assert!(w.catching().count() > 0, "its neighbours wait to catch");
    at(&mut w, start, 3600);
    for y in 1..=5 {
        for x in 9..=18 {
            let p = Pos::new(x, y);
            let want = if lit_at.contains(&p) {
                "scorched_earth"
            } else {
                "grass"
            };
            assert_eq!(terrain(&w, p), want, "at {p}");
        }
    }
    assert!(w.burning().next().is_none() && w.catching().next().is_none());
    assert!(w.state.current().burn_due.is_empty(), "nothing left due");
}

#[test]
fn a_burning_tree_in_rain_lights_the_grass_around_it_and_that_fire_dies_out() {
    let mut w = outdoors(Weather::Rain);
    field(&mut w, (9, 1), (18, 5), "grass");
    let tree = Pos::new(13, 3);
    lay(&mut w, tree, "tree");
    let start = w.time();
    ignite(&mut w, &[tree]);
    let wait = catch(&w, "grass", Weather::Rain);
    at(&mut w, start, wait - 1);
    assert_eq!(terrain(&w, Pos::new(14, 3)), "grass", "not yet");
    at(&mut w, start, wait);
    let then = start + Duration::seconds(wait);
    for d in crate::geom::Dir::ALL {
        assert_eq!(lit(&w, tree.step(d)), Some(then), "beside the tree, {d:?}");
    }
    at(&mut w, start, 3600);
    assert_eq!(terrain(&w, tree), "burnt_tree");
    for d in crate::geom::Dir::ALL {
        assert_eq!(terrain(&w, tree.step(d)), "scorched_earth");
    }
    for p in [
        Pos::new(11, 3),
        Pos::new(15, 3),
        Pos::new(13, 1),
        Pos::new(13, 5),
        Pos::new(15, 5),
    ] {
        assert_eq!(
            terrain(&w, p),
            "grass",
            "two cells off: never caught at {p}"
        );
    }
    assert!(w.catching().next().is_none(), "no wait left");
}

#[test]
fn in_heavy_rain_even_a_tree_burns_out_alone() {
    let mut w = outdoors(Weather::HeavyRain);
    field(&mut w, (12, 2), (14, 4), "grass");
    let tree = Pos::new(13, 3);
    lay(&mut w, tree, "tree");
    let start = w.time();
    ignite(&mut w, &[tree]);
    at(&mut w, start, 3600);
    assert_eq!(terrain(&w, tree), "burnt_tree");
    assert_eq!(terrain(&w, Pos::new(12, 2)), "grass");
    assert_eq!(terrain(&w, Pos::new(14, 4)), "grass");
}

/// A thing that never burns in a burning field: the grass at its foot goes as the grass beside
/// it does, after its own wait, and where that is spared, so is it.
#[test]
fn the_grass_under_what_never_burns_burns_with_the_field() {
    for (weather, left) in [(Weather::Clear, "scorched_earth"), (Weather::Rain, "grass")] {
        let mut w = outdoors(weather);
        field(&mut w, (9, 1), (18, 5), "grass");
        let stone = Pos::new(13, 3);
        lay(&mut w, stone, "standing_stone");
        let start = w.time();
        ignite(&mut w, &[Pos::new(12, 3)]);
        let under = |w: &World| {
            let ground = w.state.current().ground_at(w.content(), stone);
            w.content().terrain(ground.expect("a ground")).id.clone()
        };
        let wait = catch(&w, "grass", weather);
        at(&mut w, start, wait - 1);
        assert_eq!(under(&w), "grass", "{weather:?}: not yet");
        at(&mut w, start, 3600);
        assert_eq!(terrain(&w, stone), "standing_stone");
        assert_eq!(under(&w), left, "{weather:?}");
        assert!(w.state.current().burn_due.is_empty(), "nothing left due");
    }
}

/// Under a clear sky a field burns through, ring by ring, at grass's clear catch time: as it
/// always did.
#[test]
fn under_a_clear_sky_a_grass_field_burns_through() {
    let mut w = outdoors(Weather::Clear);
    field(&mut w, (9, 1), (18, 5), "grass");
    let start = w.time();
    ignite(&mut w, &[Pos::new(9, 3)]);
    let step = catch(&w, "grass", Weather::Clear);
    at(&mut w, start, step);
    assert_eq!(
        lit(&w, Pos::new(10, 3)),
        Some(start + Duration::seconds(step))
    );
    at(&mut w, start, 3 * step);
    assert_eq!(
        lit(&w, Pos::new(12, 3)),
        Some(start + Duration::seconds(3 * step))
    );
    at(&mut w, start, 3600);
    for y in 1..=5 {
        for x in 9..=18 {
            assert_eq!(
                terrain(&w, Pos::new(x, y)),
                "scorched_earth",
                "at ({x}, {y})"
            );
        }
    }
}

/// Overcast is a little slower than clear; the weather of the moment the wait began rules it.
#[test]
fn overcast_slows_it_a_little() {
    let mut w = outdoors(Weather::Overcast);
    field(&mut w, (9, 1), (11, 1), "grass");
    let start = w.time();
    ignite(&mut w, &[Pos::new(9, 1)]);
    let wait = catch(&w, "grass", Weather::Overcast);
    assert!(wait > catch(&w, "grass", Weather::Clear));
    at(&mut w, start, wait);
    assert_eq!(
        lit(&w, Pos::new(10, 1)),
        Some(start + Duration::seconds(wait))
    );
    assert_eq!(w.weather_over(Pos::new(10, 1)), Weather::Overcast);
}

/// Under a roof (a bed on planks) and below ground the rain does not reach: the clear times.
#[test]
fn under_a_roof_and_below_ground_it_catches_as_in_clear_weather() {
    let clear = |w: &World| catch(w, "bed", Weather::Clear);
    // Beds on planks, a roofed floor, in the rain.
    let mut w = outdoors(Weather::Rain);
    for x in [12, 13] {
        lay(&mut w, Pos::new(x, 3), "plank_floor");
        lay(&mut w, Pos::new(x, 3), "bed");
    }
    assert_eq!(
        w.weather_over(Pos::new(13, 3)),
        Weather::Clear,
        "under the roof"
    );
    let start = w.time();
    let dry = clear(&w);
    ignite(&mut w, &[Pos::new(12, 3)]);
    at(&mut w, start, dry);
    assert_eq!(
        lit(&w, Pos::new(13, 3)),
        Some(start + Duration::seconds(dry))
    );
    // The same beds on open ground: the rain's time.
    let mut w = outdoors(Weather::Rain);
    for x in [12, 13] {
        lay(&mut w, Pos::new(x, 3), "bed");
    }
    assert_eq!(w.weather_over(Pos::new(13, 3)), Weather::Rain);
    let start = w.time();
    ignite(&mut w, &[Pos::new(12, 3)]);
    let wet = catch(&w, "bed", Weather::Rain);
    at(&mut w, start, wet - 1);
    assert_eq!(terrain(&w, Pos::new(13, 3)), "bed", "not yet");
    at(&mut w, start, wet);
    assert_eq!(
        lit(&w, Pos::new(13, 3)),
        Some(start + Duration::seconds(wet))
    );
    // Below ground, whatever the sky does.
    let mut w = outdoors(Weather::HeavyRain);
    here_mut(&mut w).kind = LevelKind::Dungeon;
    assert_eq!(w.weather_over(Pos::new(13, 3)), Weather::Clear);
}

/// A door in a house's wall is under the house's roof, shut as open: it stands on the planks.
#[test]
fn a_door_on_planks_is_under_the_roof_shut_or_open() {
    let mut w = outdoors(Weather::Rain);
    lay(&mut w, Pos::new(13, 3), "plank_floor");
    for door in ["door_closed", "door_open"] {
        lay(&mut w, Pos::new(13, 3), door);
        assert_eq!(w.weather_over(Pos::new(13, 3)), Weather::Clear, "{door}");
    }
}

/// The wait needs fire beside it without a break: a short fire that goes out spares a slow
/// neighbour, and a later fire starts the wait again from its own moment.
#[test]
fn the_wait_starts_again_after_a_break() {
    let mut w = outdoors(Weather::Clear);
    let (tree, first, second) = (Pos::new(13, 3), Pos::new(12, 3), Pos::new(14, 3));
    lay(&mut w, tree, "tree");
    lay(&mut w, first, "dry_grass");
    lay(&mut w, second, "grass");
    let start = w.time();
    let wait = catch(&w, "tree", Weather::Clear);
    assert!(
        burns(&w, "dry_grass") < wait,
        "the dry grass burns out too soon"
    );
    ignite(&mut w, &[first]);
    at(&mut w, start, 20);
    assert_eq!(terrain(&w, tree), "tree", "spared");
    assert!(w.catching().next().is_none(), "no wait left");
    ignite(&mut w, &[second]);
    let again = start + Duration::seconds(20 + wait);
    assert_eq!(w.catching().find(|&(p, _)| p == tree), Some((tree, again)));
    at(&mut w, start, 20 + wait - 1);
    assert_eq!(terrain(&w, tree), "tree", "not yet");
    at(&mut w, start, 20 + wait);
    assert_eq!(lit(&w, tree), Some(again), "from the second fire's moment");
}

/// A douse spares the cells beside the fire it puts out, and a doused cell beside a fire still
/// burning starts its wait again.
#[test]
fn a_douse_spares_the_neighbours_and_a_doused_cell_waits_again() {
    let mut w = outdoors(Weather::Clear);
    field(&mut w, (11, 1), (13, 1), "grass");
    let start = w.time();
    ignite(&mut w, &[Pos::new(11, 1), Pos::new(12, 1)]);
    assert!(w.catching().any(|(p, _)| p == Pos::new(13, 1)));
    at(&mut w, start, 6);
    w.douse_fires(&[Pos::new(12, 1)]);
    assert_eq!(terrain(&w, Pos::new(12, 1)), "grass", "put out");
    assert!(
        !w.catching().any(|(p, _)| p == Pos::new(13, 1)),
        "no fire beside it any more"
    );
    let wait = catch(&w, "grass", Weather::Clear);
    let again = start + Duration::seconds(6 + wait);
    assert_eq!(
        w.catching().find(|&(p, _)| p == Pos::new(12, 1)),
        Some((Pos::new(12, 1), again)),
        "it waits again beside the fire still burning"
    );
    let level = w.state.current();
    assert!(
        (level.burn_due.iter())
            .all(|(_, p)| level.is_burning(*p) || level.catching.contains_key(p)),
        "every event is a fire's or a wait's"
    );
    at(&mut w, start, 6 + wait);
    assert_eq!(lit(&w, Pos::new(12, 1)), Some(again));
}

/// The player sees which cells in sight wait to catch and when: the `fire` dump layer says so.
#[test]
fn the_fire_layer_shows_the_cells_waiting_to_catch() {
    let mut w = outdoors(Weather::Rain);
    lay(&mut w, Pos::new(10, 1), "tall_grass");
    lay(&mut w, Pos::new(11, 1), "grass");
    ignite(&mut w, &[Pos::new(10, 1)]);
    w.perceive(&mut Vec::new());
    let wait = catch(&w, "grass", Weather::Rain);
    let view = w.perception();
    assert_eq!(
        view.catches(),
        vec![(Pos::new(11, 1), w.time() + Duration::seconds(wait))]
    );
    assert_eq!(
        crate::dump::layer_rows(&w, crate::dump::Layer::Fire),
        [
            "(10, 1) tall_grass caught 0 s ago, out in 18 s".to_string(),
            format!("(11, 1) grass catches in {wait} s"),
        ]
    );
}

/// A fire that goes out at the very moment another beside the same cell catches is no break:
/// the cell keeps its wait, whichever of the two events comes first by cell order (a row and
/// its mirror image give the same catch).
#[test]
fn a_fire_that_takes_over_at_the_moment_another_goes_out_is_no_break() {
    let waits = |mirror: bool| {
        let mut w = outdoors(Weather::Clear);
        let x = |i: i32| if mirror { 16 - i } else { 10 + i };
        // A short fire, the slow catcher beside it, grass that catches as the short fire goes
        // out, and the long fire that lights that grass.
        lay(&mut w, Pos::new(x(0), 3), "dry_grass");
        lay(&mut w, Pos::new(x(1), 3), "door_closed");
        lay(&mut w, Pos::new(x(2), 3), "grass");
        lay(&mut w, Pos::new(x(3), 3), "grass");
        let start = w.time();
        ignite(&mut w, &[Pos::new(x(0), 3), Pos::new(x(3), 3)]);
        assert_eq!(burns(&w, "dry_grass"), catch(&w, "grass", Weather::Clear));
        let out = burns(&w, "dry_grass");
        at(&mut w, start, out);
        assert!(lit(&w, Pos::new(x(2), 3)).is_some(), "the grass caught");
        let door = (w.catching()).find(|&(p, _)| p == Pos::new(x(1), 3));
        door.map(|(_, t)| t.seconds() - start.seconds())
    };
    let wait = Some(catch(
        &outdoors(Weather::Clear),
        "door_closed",
        Weather::Clear,
    ));
    assert_eq!(waits(false), wait);
    assert_eq!(waits(true), wait);
}
