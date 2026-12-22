//! The ice of a square stored and loaded again (`world/levels/ice_curve.rs`): on the
//! `walk` dev scenario's surface, what the player did to the ice of a square is gone once the
//! square is stored, and a square loaded gets the ice the weather gives it then, whatever its
//! history; what was in its water is on that ice, and what stood on ice that is gone when it
//! loads swims out of the water.

use crate::chunk::Chunk;
use crate::content::{Content, ContentFiles, Trait};
use crate::geom::Pos;
use crate::replay::Replay;
use crate::test_support::{run, stand_at, world};
use crate::world::World;
use crate::world::levels::snow_tests::SNOWY;
use crate::world::turn::record::Residency;

fn anchor(w: &World) -> Chunk {
    w.state.current().anchor.expect("an anchor")
}

/// A cell of chunk `c`, `dx` and `dy` into it.
fn cell(c: Chunk, dx: i32, dy: i32) -> Pos {
    let o = c.origin();
    Pos::new(o.x + dx, o.y + dy)
}

/// Its anchor's rule applied until its ring is made, no time passing.
fn settle(w: &mut World) {
    let mut count = usize::MAX;
    while w.state.current().chunks.len() != count {
        count = w.state.current().chunks.len();
        w.refocus();
    }
}

/// The walk settled around its start (11 November, 08:00).
fn walk() -> World {
    let mut w = world("walk");
    settle(&mut w);
    w
}

/// The player stood in the middle of chunk `c` and the anchor's rule applied: the anchor
/// moves there (no time passes), then its ring is made, and the player looks round there, as a
/// run loaded does (`World::assemble`), so a run saved after it loads as it is.
fn go(w: &mut World, c: Chunk) {
    stand_at(w, cell(c, 60, 60));
    w.refocus();
    assert_eq!(anchor(w), c);
    settle(w);
    *w.perception = w.computed_perception();
    w.perception.remember_in(&mut w.state, &w.content);
}

/// Three squares east of the start's: far enough that the start's square is stored there.
fn east(home: Chunk) -> Chunk {
    Chunk::new(home.x + 3, home.y)
}

/// The ice at `p`, in µm (0: none).
fn um(w: &World, p: Pos) -> u32 {
    w.state.current().ice_at(p).map_or(0, |i| i.um)
}

/// Still water put at `cells`, as a change of the square's terrain.
fn water(w: &mut World, cells: &[Pos]) {
    let content = w.content.clone();
    let water = content.terrain_id("water").expect("water");
    for &p in cells {
        w.set_terrain(p, water);
    }
}

/// A pond of four cells in chunk `c`, away from its middle, where the player stands.
fn pond(c: Chunk) -> [Pos; 4] {
    [
        cell(c, 30, 30),
        cell(c, 31, 30),
        cell(c, 30, 31),
        cell(c, 31, 31),
    ]
}

/// Sixty days on: from 11 November into the frost of January.
const WINTER: &str = "skip:1440h";

#[test]
fn a_melt_is_gone_once_its_square_is_stored_and_loaded_again() {
    let mut w = walk();
    let home = anchor(&w);
    let [melted, kept, ..] = pond(home);
    water(&mut w, &[melted, kept]);
    run(&mut w, WINTER);
    assert!(um(&w, kept) > 0, "the pond froze");
    run(&mut w, &format!("thaw:{},{},0", melted.x, melted.y));
    assert_eq!(um(&w, melted), 0);
    go(&mut w, east(home));
    assert_eq!(w.state.current().residency(home), Residency::Stored);
    go(&mut w, home);
    assert_eq!(um(&w, melted), um(&w, kept));
}

/// The start's square with a pond, left for the east by `first` (actions at home) and loaded
/// again after `second` (actions in the east): the pond's ice as the square is loaded.
fn pond_loaded_after(first: &str, second: &str) -> Vec<u32> {
    let mut w = walk();
    let home = anchor(&w);
    water(&mut w, &pond(home));
    run(&mut w, first);
    go(&mut w, east(home));
    assert_eq!(w.state.current().residency(home), Residency::Stored);
    run(&mut w, second);
    go(&mut w, home);
    pond(home).iter().map(|&p| um(&w, p)).collect()
}

#[test]
fn a_square_loaded_gets_the_same_ice_whatever_its_history() {
    // Stored at once and loaded sixty days on, or kept loaded for thirty and stored for thirty.
    let at_once = pond_loaded_after("", WINTER);
    let later = pond_loaded_after("skip:720h", "skip:720h");
    assert!(at_once.iter().all(|&um| um > 0), "{at_once:?}");
    assert_eq!(at_once, later);
}

#[test]
fn what_was_in_the_water_of_a_square_that_froze_while_stored_is_on_the_ice() {
    let mut w = walk();
    let home = anchor(&w);
    let [p, ..] = pond(home);
    water(&mut w, &[p]);
    // A rat swimming there, and a dagger and a rat's corpse at the bottom.
    let rat = w.content().creature_id("rat").expect("rat");
    run(&mut w, "summon:rat");
    let swimmer = (w.state.actors.values())
        .find(|a| a.creature == rat)
        .map(|a| a.id)
        .expect("the rat");
    w.state.actors.set_pos(swimmer, p);
    let dagger = w.content().object_id("dagger").expect("dagger");
    let corpse = w.content().corpse_of(rat).expect("a corpse");
    let now = w.state.time;
    let pile = vec![
        crate::object::Stack::new(dagger, 1),
        crate::object::Stack::corpse(corpse, now),
    ];
    w.state.current_mut().set_pile(p, pile.clone());
    assert!(w.state.current().is_open_water(&w.content, p));
    go(&mut w, east(home));
    let left = w.state.time;
    run(&mut w, WINTER);
    go(&mut w, home);
    let level = w.state.current();
    let on = w.content().terrain(level.terrain[p]);
    assert!(on.ice.is_some(), "{} is ice", on.id);
    assert_eq!(w.state.actors[&swimmer].pos, p);
    // The square was frozen while away, so the corpse rots on from where it was
    // (`world/turn/freeze.rs`): its death moved on by the time away.
    let away = w.state.time.since(left);
    let pile = vec![
        pile[0].clone(),
        crate::object::Stack::corpse(corpse, now + away),
    ];
    assert_eq!(level.objects_at(p), pile.as_slice());
}

#[test]
fn a_replay_of_squares_stored_and_loaded_in_the_frost_verifies() {
    // From the scenario's start as it is made (a replay starts there), its ring made: thirty
    // days on, a hole melted in the ice of the start's square, two squares east, then three
    // (home stored) and sixty days, then back one square at a time, and a hole melted again.
    // Each part's cells are read when it comes.
    let mut a = world("walk");
    let home = anchor(&a);
    let content = a.content().clone();
    let mut replay = Replay::new(&a);
    let near = |dx: i32| Chunk::new(home.x + dx, home.y);
    let melt = |w: &World| {
        let ice = w.state.current().ice_in(home);
        let (p, _) = ice.first().expect("ice at home");
        format!("thaw:{},{},0", p.x, p.y)
    };
    let parts: [&dyn Fn(&World) -> String; 6] = [
        &|_| "wait*30 skip:720h".to_owned(),
        &|w| format!("{} {}", melt(w), goto(w, near(2))),
        &|w| format!("{} {WINTER}", goto(w, east(home))),
        &|w| goto(w, near(1)),
        &|w| goto(w, home),
        &|w| format!("{} wait", melt(w)),
    ];
    for (n, part) in parts.into_iter().enumerate() {
        if n == 3 {
            assert_eq!(a.state.current().residency(home), Residency::Stored);
        }
        let text = part(&a);
        for action in &crate::action::parse_actions(&text).expect("actions") {
            a.apply(action);
            replay.push(action, &a);
        }
    }
    let replayed = replay.run(content).expect("the replay verifies");
    assert_eq!(replayed.state_hash(), a.state_hash());
}

/// The actions that put the player on a free cell of loaded chunk `c` nearest its middle
/// (`goto:`) and wait there while the anchor's ring is made.
fn goto(w: &World, c: Chunk) -> String {
    let level = w.state.current();
    let p = (0..60)
        .flat_map(|r| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))))
        .map(|(dx, dy)| cell(c, 60 + dx, 60 + dy))
        .find(|&p| {
            level
                .terrain
                .get(p)
                .is_some_and(|t| w.content.terrain(*t).walkable)
                && !(w.state.actors.at_cell(&level.record.id, p)).any(|a| a.pos == p)
        })
        .expect("a walkable cell");
    format!("goto:{},{} wait*20", p.x, p.y)
}

#[test]
fn a_run_saved_while_its_square_is_stored_goes_on_as_the_run_not_saved() {
    let mut w = walk();
    let home = anchor(&w);
    water(&mut w, &pond(home));
    run(&mut w, "skip:720h");
    go(&mut w, east(home));
    run(&mut w, &format!("{WINTER} wait"));
    assert_eq!(w.state.current().residency(home), Residency::Stored);
    let bytes = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
    go(&mut w, home);
    go(&mut loaded, home);
    assert_eq!(loaded.state_hash(), w.state_hash());
    // And saving a run with that square loaded changes nothing.
    let bytes = crate::save::encode(&w);
    let again = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(again.state_hash(), w.state_hash());
}

#[test]
fn a_pond_has_the_same_ice_whatever_way_its_square_reached_the_moment() {
    // Eight months from 11 November, the player `away` squares east through each and back
    // between them: the pond's square in focus all along, in the ring (loaded, and thawed as they
    // come back), or stored (and loaded again). Each cell's ice and look, before and after each
    // return.
    let through = |away: i32, residency: Residency| {
        let mut w = walk();
        let home = anchor(&w);
        water(&mut w, &pond(home));
        let mut months = Vec::new();
        for _ in 0..8 {
            go(&mut w, Chunk::new(home.x + away, home.y));
            run(&mut w, "skip:720h");
            let level = w.state.current();
            assert_eq!(level.residency(home), residency);
            let there = |w: &World| {
                let level = w.state.current();
                pond(home).map(|p| (um(w, p), level.terrain[p]))
            };
            let out = (residency == Residency::Loaded).then(|| there(&w));
            go(&mut w, home);
            let back = there(&w);
            assert_eq!(out.unwrap_or(back), back, "{away} squares away");
            months.push(back);
        }
        months
    };
    let focus = through(0, Residency::Loaded);
    let thickness: Vec<u32> = focus.iter().map(|m| m[0].0).collect();
    assert!(
        thickness.windows(2).any(|m| m[0] < m[1]) && thickness.windows(2).any(|m| m[0] > m[1]),
        "it froze and it melted: {thickness:?}"
    );
    assert_eq!(through(2, Residency::Loaded), focus, "in the ring");
    assert_eq!(through(3, Residency::Stored), focus, "stored");
}

#[test]
fn water_frozen_while_its_square_was_stored_holds_only_the_snow_since() {
    // It snows all year at 0 °C, where nothing freezes or melts, until the last month's −10 °C:
    // a season of snow lies on 11 November, and the pond freezes in December, while stored.
    let month = |t: i32| {
        format!(
            "[[month]]\ntemperature = {t}\nclear = 0\novercast = 0\nrain = 0\nheavy_rain = 100\n"
        )
    };
    let mut files = ContentFiles::builtin();
    let months = format!("{}{}", month(0).repeat(11), month(-10));
    files.insert("data/weather.toml", &format!("swing = 0\n{months}{SNOWY}"));
    let content = std::sync::Arc::new(Content::load(&files).expect("content"));
    let mut w = World::new(content, "walk", None).expect("world");
    settle(&mut w);
    let home = anchor(&w);
    let [p, ..] = pond(home);
    water(&mut w, &[p]);
    go(&mut w, east(home));
    run(&mut w, "skip:720h");
    go(&mut w, home);
    assert!(um(&w, p) > 0, "the pond froze");
    let cover = w.ice_curves.cover().expect("snow");
    let pack = cover.pack.depth();
    let on_ice = crate::snow::on_cell(w.state.current(), &w.content, &cover, p);
    assert!(on_ice > 0 && on_ice < pack / 2, "{on_ice} of {pack}");
}

/// The player remembers each of `cells` as it is now (as if seen before).
fn remembered_as_they_are(w: &mut World, cells: &[Pos]) {
    let level = w.state.current_mut();
    for &p in cells {
        let now = level.terrain[p];
        level.terrain.remember(p, now);
    }
}

#[test]
fn water_frozen_while_its_square_was_stored_is_remembered_open() {
    let mut w = walk();
    let home = anchor(&w);
    let cells = pond(home);
    water(&mut w, &cells);
    remembered_as_they_are(&mut w, &cells);
    let open = w.state.current().terrain[cells[0]];
    go(&mut w, east(home));
    assert_eq!(w.state.current().residency(home), Residency::Stored);
    run(&mut w, WINTER);
    go(&mut w, home);
    let level = w.state.current();
    for p in cells {
        assert_ne!(level.terrain[p], open, "frozen as the square loaded");
        assert_eq!(level.terrain.remembered(p), Some(open));
    }
}

/// From the frost of January into June.
const SUMMER: &str = "skip:3600h";

#[test]
fn ice_thawed_while_its_square_was_stored_is_remembered_frozen() {
    let mut w = walk();
    let home = anchor(&w);
    let cells = pond(home);
    water(&mut w, &cells);
    run(&mut w, WINTER);
    remembered_as_they_are(&mut w, &cells);
    let ice = w.state.current().terrain[cells[0]];
    assert!(w.content().terrain(ice).ice.is_some(), "frozen");
    go(&mut w, east(home));
    assert_eq!(w.state.current().residency(home), Residency::Stored);
    run(&mut w, SUMMER);
    go(&mut w, home);
    let level = w.state.current();
    for p in cells {
        assert_ne!(level.terrain[p], ice, "open as the square loaded");
        assert_eq!(level.terrain.remembered(p), Some(ice));
    }
}

#[test]
fn a_run_saved_with_a_stored_square_remembered_as_it_was_reloads_to_the_same_hash() {
    let mut w = walk();
    let home = anchor(&w);
    let cells = pond(home);
    water(&mut w, &cells);
    run(&mut w, WINTER);
    remembered_as_they_are(&mut w, &cells);
    go(&mut w, east(home));
    // A turn there, so the player has seen where they stand (a run loaded looks around it).
    run(&mut w, "wait");
    assert_eq!(w.state.current().residency(home), Residency::Stored);
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn a_creature_on_lake_ice_stored_in_winter_and_loaded_in_summer_can_swim_out() {
    // A lake of deep water, five cells across, frozen in January with a kobold (which cannot
    // swim) on the ice in its middle; its square stored, and loaded again in June: the kobold is
    // in the water, two cells from the shore, and has a way out of it.
    let mut w = walk();
    let home = anchor(&w);
    let content = w.content.clone();
    let deep = content.terrain_id("deep_water").expect("deep water");
    let lake: Vec<Pos> = (28..=32)
        .flat_map(|x| (28..=32).map(move |y| cell(home, x, y)))
        .collect();
    for &p in &lake {
        w.set_terrain(p, deep);
    }
    let middle = cell(home, 30, 30);
    run(&mut w, WINTER);
    assert!(
        content.terrain(w.state.current().terrain[middle]).walkable,
        "the lake froze"
    );
    run(&mut w, "summon:kobold");
    let kobold = content.creature_id("kobold").expect("kobold");
    let id = (w.state.actors.values())
        .find(|a| a.creature == kobold)
        .map(|a| a.id)
        .expect("the kobold");
    assert!(!w.has_trait(id, Trait::Aquatic));
    w.state.actors.set_pos(id, middle);
    go(&mut w, east(home));
    assert_eq!(w.state.current().residency(home), Residency::Stored);
    run(&mut w, SUMMER);
    go(&mut w, home);
    assert_eq!(w.state.actors[&id].pos, middle);
    assert!(
        content.terrain(w.state.current().terrain[middle]).swim,
        "the ice is gone"
    );
    let level = w.state.current();
    let shore = |q: Pos| level.is_walkable(&content, q);
    assert!(
        matches!(
            w.route(id, middle, 3, shore),
            crate::world::creatures::ai::Route::Step(_)
        ),
        "no way out of the water"
    );
}

#[test]
fn water_in_a_warm_room_gets_the_rooms_ice_as_its_square_loads() {
    // One kind of water at two warmths in one square (its ice is worked out once per
    // water and warmth, not per cell): the half of the pond in a warm room freezes as that room
    // leaves it, the half under the open sky as the sky does.
    let mut w = walk();
    let home = anchor(&w);
    let [warm_a, warm_b, open_a, open_b] = pond(home);
    water(&mut w, &pond(home));
    run(&mut w, WINTER);
    let content = w.content.clone();
    let hearth = content.room_effects().id("hearth").expect("a warm room");
    let room = crate::content::SpecialRoom::rect(hearth, warm_a, warm_b);
    w.state.current_mut().add_room(room);
    w.let_ice_go(crate::content::SURFACE, home);
    w.ice_as_weather_left_it(crate::content::SURFACE, home);
    let ice = [warm_a, warm_b, open_a, open_b].map(|p| um(&w, p));
    assert_eq!((ice[0], ice[2]), (ice[1], ice[3]), "{ice:?}");
    assert!(
        ice[0] < ice[2],
        "the warm room's water froze thinner: {ice:?}"
    );
}
