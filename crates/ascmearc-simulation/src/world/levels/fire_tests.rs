//! Fire on the ground (`world/levels/fire.rs`, `data/rules/fire.toml`, each terrain's `burn`):
//! what burns and what never does, the catch's timing per terrain, the burn-out's remains, the
//! harm, a douse, a chain across mixed terrain, creatures keeping out of it, the overworld, and
//! saves. The other fire tests share its helpers.

use crate::content::{Burn, LevelKind};
use crate::test_support::{
    cast_untrained, here_mut, kobold_at, lay_terrain as lay, pond_hall, run, spell_id,
    terrain_at as terrain, wizard_in,
};
use crate::time::{Duration, GameTime};
use crate::weather::Weather;
use crate::world::creatures::ai::Plan;
use crate::world::*;

/// The hall (a pond at x 5 to 7, y 2 to 4; the player at (2, 3)) with Fireball and Frost known.
fn hall() -> World {
    let mut w = wizard_in(pond_hall(), 1);
    for spell in ["fireball", "frost"] {
        w.player_mut()
            .spells
            .insert(spell_id(spell), crate::skills::Trained::at(10));
    }
    w
}

fn fire(w: &World) -> Option<crate::content::DamageTypeId> {
    w.content().damage_type_id("fire")
}

/// Game time moves to `seconds` after `from`, and the fires catch up.
pub(super) fn at(w: &mut World, from: GameTime, seconds: u64) {
    w.state.time = from + Duration::seconds(seconds);
    w.fires_burn(&mut Vec::new());
}

/// When the fire on `p` was lit.
pub(super) fn lit(w: &World, p: Pos) -> Option<GameTime> {
    w.burning().find(|(q, _)| *q == p).map(|(_, b)| b.lit)
}

fn burn(w: &World, id: &str) -> Burn {
    let terrain = w.content().terrain_id(id).expect(id);
    w.content().terrain(terrain).burn.expect("it burns")
}

/// The seconds terrain `id` takes to catch beside fire under `weather`.
pub(super) fn catch(w: &World, id: &str, weather: Weather) -> u64 {
    u64::from(burn(w, id).catch.under(weather))
}

/// The seconds terrain `id` burns.
pub(super) fn burns(w: &World, id: &str) -> u64 {
    u64::from(burn(w, id).burns)
}

#[test]
fn each_terrain_catches_after_its_own_time() {
    for id in ["dry_grass", "grass", "bush"] {
        let mut w = hall();
        for x in 10..=12 {
            lay(&mut w, Pos::new(x, 1), id);
        }
        let (start, catch) = (w.time(), catch(&w, id, Weather::Clear));
        w.ignite(fire(&w), &[Pos::new(10, 1)]);
        assert_eq!(lit(&w, Pos::new(10, 1)), Some(start));
        at(&mut w, start, catch - 1);
        assert_eq!(terrain(&w, Pos::new(11, 1)), id, "{id}: not yet");
        at(&mut w, start, catch);
        let then = start + Duration::seconds(catch);
        assert_eq!(lit(&w, Pos::new(11, 1)), Some(then), "{id}: at its catch");
        assert_eq!(terrain(&w, Pos::new(12, 1)), id, "{id}: one cell a catch");
    }
}

#[test]
fn it_burns_and_sheds_light_for_its_time_and_leaves_its_remains() {
    for id in ["dry_grass", "tree", "door_closed", "door_open", "table"] {
        let mut w = hall();
        let p = Pos::new(15, 1);
        lay(&mut w, p, id);
        let start = w.time();
        w.ignite(fire(&w), &[p]);
        let burning = w.state.current().terrain[p];
        assert!(w.content().terrain(burning).light.is_some(), "{id}");
        let time = burns(&w, id);
        at(&mut w, start, time - 1);
        assert_eq!(w.state.current().terrain[p], burning, "{id}: still");
        at(&mut w, start, time);
        // With no remains of its own, the hall's floor.
        let left = (burn(&w, id).leaves).map_or("floor", |t| &w.content().terrain(t).id);
        assert_eq!(terrain(&w, p), left, "{id}");
        assert!(w.burning().next().is_none(), "{id}: no fire left");
        assert!(w.state.current().burn_due.is_empty());
    }
}

/// A feature with no `leaves` of its own burns away to the ground its cell keeps
/// (`crate::ground`): planks under a web, a table, or a bed stay planks, the level's floor
/// where nothing is kept, the feature's own default where the level says nothing either (a
/// closed door's, its open door's). A door leaves no pieces when it burns.
#[test]
fn a_feature_burns_away_to_the_ground_it_stood_on() {
    let burn_out = |w: &mut World, p: Pos, id: &str| {
        lay(w, p, id);
        let start = w.time();
        w.ignite(fire(w), &[p]);
        assert!(w.state.current().is_burning(p), "{id} burns");
        at(w, start, 200);
        assert!(!w.state.current().is_burning(p), "{id} burnt out");
        terrain(w, p).to_owned()
    };
    // Laid on planks: the cell keeps them.
    for (id, left) in [
        ("web", "plank_floor"),
        ("table", "plank_floor"),
        ("bed", "plank_floor"),
        ("door_closed", "plank_floor"),
        ("gate_closed", "plank_floor"),
    ] {
        let mut w = hall();
        let p = Pos::new(15, 1);
        lay(&mut w, p, "plank_floor");
        assert_eq!(burn_out(&mut w, p, id), left, "{id} on planks");
        assert!(
            !w.state.current().objects.contains_key(&p),
            "{id}: nothing left"
        );
    }
    // Laid on grass: what the fire leaves of that.
    let mut w = hall();
    let p = Pos::new(15, 1);
    lay(&mut w, p, "grass");
    assert_eq!(burn_out(&mut w, p, "gate_closed"), "scorched_earth");
    // Nothing kept: the level's floor; no floor either: the feature's own default.
    let mut w = hall();
    let p = Pos::new(15, 1);
    let flagstones = w.content().terrain_id("flagstones");
    here_mut(&mut w).floor = flagstones;
    lay(&mut w, p, "flagstones");
    assert_eq!(burn_out(&mut w, p, "web"), "flagstones");
    for (id, left) in [
        ("bed", "plank_floor"),
        ("web", "floor"),
        ("door_closed", "floor"),
    ] {
        let mut w = hall();
        here_mut(&mut w).floor = None;
        lay(&mut w, p, "wall");
        assert_eq!(burn_out(&mut w, p, id), left, "{id}'s own default");
    }
}

/// What a fire leaves standing stands on what it left of the ground there, if that burns.
#[test]
fn a_burnt_tree_stands_on_burnt_ground() {
    for (under, left) in [("grass", "scorched_earth"), ("flagstones", "flagstones")] {
        let mut w = hall();
        let p = Pos::new(15, 1);
        lay(&mut w, p, under);
        lay(&mut w, p, "tree");
        let start = w.time();
        w.ignite(fire(&w), &[p]);
        at(&mut w, start, 200);
        assert_eq!(terrain(&w, p), "burnt_tree");
        let ground = w.state.current().ground_at(w.content(), p);
        assert_eq!(ground, w.content().terrain_id(left), "on {under}");
    }
}

#[test]
fn a_chain_runs_across_mixed_terrain_in_its_own_time_and_stops_at_what_never_burns() {
    let mut w = hall();
    let row = ["dry_grass", "grass", "bush", "tree", "floor", "grass"];
    let cell = |i: usize| Pos::new(10 + i as i32, 5);
    for (i, id) in row.iter().enumerate() {
        lay(&mut w, cell(i), id);
    }
    // The dry grass burns out the very moment the grass beside it catches, which still counts.
    let next = catch(&w, "grass", Weather::Clear);
    assert_eq!(burns(&w, "dry_grass"), next);
    let start = w.time();
    w.ignite(fire(&w), &[cell(0)]);
    let mut when = 0;
    for (i, id) in row.iter().enumerate().take(4).skip(1) {
        when += catch(&w, id, Weather::Clear);
        at(&mut w, start, when - 1);
        assert_eq!(terrain(&w, cell(i)), *id, "not yet");
        at(&mut w, start, when);
        assert_eq!(
            lit(&w, cell(i)),
            Some(start + Duration::seconds(when)),
            "{id}"
        );
    }
    at(&mut w, start, 1000);
    assert_eq!(terrain(&w, cell(4)), "floor");
    assert_eq!(terrain(&w, cell(5)), "grass", "past the floor");
}

#[test]
fn water_and_marsh_stop_it() {
    let mut w = hall();
    // Dry grass all round the pond (x 5 to 7, y 2 to 4) but on its far side, past marsh.
    for x in 3..=9 {
        lay(&mut w, Pos::new(x, 1), "dry_grass");
    }
    lay(&mut w, Pos::new(10, 1), "marsh");
    lay(&mut w, Pos::new(11, 1), "dry_grass");
    let start = w.time();
    w.ignite(fire(&w), &[Pos::new(3, 1)]);
    at(&mut w, start, 600);
    assert_eq!(terrain(&w, Pos::new(9, 1)), "scorched_earth");
    assert_eq!(terrain(&w, Pos::new(6, 2)), "water");
    assert_eq!(terrain(&w, Pos::new(10, 1)), "marsh");
    assert_eq!(
        terrain(&w, Pos::new(11, 1)),
        "dry_grass",
        "the marsh stopped it"
    );
}

#[test]
fn only_fire_sets_it_alight_and_a_fireball_does() {
    let mut w = hall();
    lay(&mut w, Pos::new(12, 3), "dry_grass");
    lay(&mut w, Pos::new(13, 3), "dry_grass");
    w.ignite(w.content().damage_type_id("cold"), &[Pos::new(12, 3)]);
    assert_eq!(
        terrain(&w, Pos::new(12, 3)),
        "dry_grass",
        "cold lights nothing"
    );
    cast_untrained(&mut w, "fireball", Pos::new(12, 3), None);
    assert_eq!(terrain(&w, Pos::new(12, 3)), "burning_grass");
    assert_eq!(terrain(&w, Pos::new(13, 3)), "burning_grass");
}

#[test]
fn a_fire_left_on_a_cell_lights_what_burns_there() {
    let mut w = hall();
    lay(&mut w, Pos::new(12, 3), "grass");
    let light = w.content().light_id("burning_web").expect("a light");
    w.lay_fire(Pos::new(12, 3), light, 30);
    assert_eq!(terrain(&w, Pos::new(12, 3)), "burning_grass");
}

#[test]
fn it_burns_who_starts_a_turn_in_it() {
    let mut w = hall();
    let id = kobold_at(&mut w, (8, 0), 10_000);
    let p = w.state.actors[&id].pos;
    lay(&mut w, p, "grass");
    w.ignite(fire(&w), &[p]);
    let hp = w.state.actors[&id].hp;
    w.fire_turn_start(id, &mut Vec::new());
    assert!(w.state.actors[&id].hp < hp);
}

#[test]
fn it_burns_who_steps_in_to_death() {
    let mut w = hall();
    lay(&mut w, Pos::new(3, 3), "dry_grass");
    w.ignite(fire(&w), &[Pos::new(3, 3)]);
    w.player_mut().hp = 1;
    run(&mut w, "move:E");
    let death = w.state.death.as_ref().expect("burned to death");
    assert_eq!(death.cause, Some(Cause::Fire));
}

#[test]
fn a_douse_puts_it_out_and_it_is_what_it_was() {
    let mut w = hall();
    let p = Pos::new(12, 3);
    lay(&mut w, p, "door_closed");
    lay(&mut w, Pos::new(13, 3), "grass");
    w.ignite(fire(&w), &[p, Pos::new(13, 3)]);
    assert_eq!(terrain(&w, p), "burning_wood");
    cast_untrained(&mut w, "frost", p, None);
    assert_eq!(terrain(&w, p), "door_closed", "put out");
    assert_eq!(terrain(&w, Pos::new(13, 3)), "grass", "put out");
    assert!(w.burning().next().is_none());
    assert!(w.state.current().burn_due.is_empty(), "nothing left due");
}

#[test]
fn creatures_go_round_fire_and_step_out_of_it() {
    let mut w = hall();
    let id = kobold_at(&mut w, (8, 0), 10_000);
    let p = w.state.actors[&id].pos;
    lay(&mut w, p, "grass");
    w.ignite(fire(&w), &[p]);
    // Standing in fire, it steps out, whatever it meant to do.
    match w.flee_fire(id, Plan::Wait) {
        Plan::Step(d) => assert!(!w.state.current().is_burning(p.step(d))),
        plan => panic!("it stays in the fire: {plan:?}"),
    }
    // Its way east along row 3 runs through a burning cell: it goes round it.
    let at = Pos::new(p.x + 4, p.y);
    w.state.actors.get_mut(&id).expect("there").pos = Pos::new(p.x + 1, p.y);
    lay(&mut w, Pos::new(p.x + 2, p.y), "grass");
    w.ignite(fire(&w), &[Pos::new(p.x + 2, p.y)]);
    match w.route(id, at, 0, |q| q == at) {
        crate::world::creatures::ai::Route::Step(d) => {
            assert!(!w.state.current().is_burning(Pos::new(p.x + 1, p.y).step(d)));
        }
        r => panic!("no way: {r:?}"),
    }
}

#[test]
fn the_overworld_never_burns() {
    for (kind, burns) in [(LevelKind::Overworld, false), (LevelKind::Outdoor, true)] {
        let mut w = hall();
        let p = Pos::new(12, 3);
        lay(&mut w, p, "dry_grass");
        here_mut(&mut w).kind = kind;
        w.catch_fire(&[p]);
        assert_eq!(w.state.current().is_burning(p), burns, "{kind:?}");
    }
}

#[test]
fn a_fire_saves_and_hashes_and_burns_on_after_a_load() {
    let mut w = hall();
    lay(&mut w, Pos::new(12, 3), "dry_grass");
    lay(&mut w, Pos::new(13, 3), "dry_grass");
    let hash = w.state_hash();
    let start = w.time();
    w.ignite(fire(&w), &[Pos::new(12, 3)]);
    assert_ne!(w.state_hash(), hash);
    let saved = serde_json::to_string(&w.state).expect("saves");
    let state: WorldState = serde_json::from_str(&saved).expect("loads");
    let mut again = World::from_state(w.content.clone(), state).expect("restores");
    assert_eq!(again.state.current().burning, w.state.current().burning);
    assert_eq!(again.state.current().catching, w.state.current().catching);
    assert_eq!(again.state.current().burn_due, w.state.current().burn_due);
    at(&mut again, start, catch(&w, "dry_grass", Weather::Clear));
    assert_eq!(terrain(&again, Pos::new(13, 3)), "burning_grass");
}

/// A rest passes many turns in one action: the fire keeps its moments in them.
#[test]
fn a_fire_burns_on_through_a_rest() {
    let mut w = hall();
    for x in 9..=18 {
        lay(&mut w, Pos::new(x, 1), "dry_grass");
    }
    let (start, turn) = (w.time(), w.state.turn);
    w.ignite(fire(&w), &[Pos::new(9, 1)]);
    w.rest_until(w.time() + Duration::minutes(3), &mut Vec::new());
    assert_eq!(w.time(), start + Duration::minutes(3));
    assert!(w.state.turn > turn);
    for x in 9..=18 {
        assert_eq!(terrain(&w, Pos::new(x, 1)), "scorched_earth", "at {x}");
    }
}

/// The player sees a burning cell's blaze, what it was and exactly when it caught, for
/// presentation to play the front by (docs/dev/world.md "What the player sees"); a fire out of
/// sight shows nothing, and a remembered one only its burning terrain.
#[test]
fn the_player_sees_a_blaze_in_sight_and_nothing_of_one_out_of_it() {
    let mut w = hall();
    // (20, 1) is the kobold's walled-up closet.
    let (seen, hidden) = (Pos::new(10, 1), Pos::new(20, 1));
    lay(&mut w, seen, "tall_grass");
    lay(&mut w, hidden, "grass");
    let start = w.time();
    w.ignite(fire(&w), &[seen, hidden]);
    w.perceive(&mut Vec::new());
    let tall = w.content().terrain_id("tall_grass");
    let view = w.perception();
    let blaze = view.blaze(seen).expect("in sight");
    assert_eq!((Some(blaze.from), blaze.lit), (tall, start));
    assert!(
        w.state.current().is_burning(hidden),
        "it burns in the closet"
    );
    assert_eq!(view.blaze(hidden), None, "walled up: unseen");
    assert_eq!(view.blazes(), vec![(seen, blaze)]);
    assert_eq!(
        crate::dump::layer_rows(&w, crate::dump::Layer::Fire),
        [format!(
            "(10, 1) tall_grass caught 0 s ago, out in {} s",
            burns(&w, "tall_grass")
        )]
    );
    // Walled in: the fire in the hall is remembered, as its burning terrain only.
    for d in Dir::ALL {
        let beside = w.player_pos().step(d);
        lay(&mut w, beside, "wall");
    }
    w.perceive(&mut Vec::new());
    let view = w.perception();
    let burning = w
        .content()
        .terrain_id("burning_grass")
        .expect("burning grass");
    assert_eq!(
        view.cell(seen),
        crate::perception::CellView::Remembered(burning)
    );
    assert_eq!(view.blaze(seen), None, "remembered: no blaze");
    assert!(view.blazes().is_empty());
    assert_eq!(
        crate::dump::layer_rows(&w, crate::dump::Layer::Fire),
        ["no fire in sight"]
    );
}

/// Two grass cells under the hall's north wall, the pond beside the first, which was set alight
/// at the time returned.
fn two_of_grass() -> (World, GameTime) {
    let mut w = hall();
    for p in [GRASS, GRASS.step(Dir::E)] {
        lay(&mut w, p, "grass");
    }
    let start = w.time();
    w.ignite(fire(&w), &[GRASS]);
    (w, start)
}

const GRASS: Pos = Pos::new(8, 1);

fn soot(w: &World, p: Pos) -> Option<crate::blood::Stain> {
    w.state.current().scorch.get(&p).copied()
}

#[test]
fn a_burn_out_soots_the_floor_and_the_wall_beside_it() {
    let (mut w, start) = two_of_grass();
    let out = burns(&w, "grass");
    at(&mut w, start, out - 1);
    assert!(w.state.current().scorch.is_empty(), "nothing yet");
    at(&mut w, start, out);
    assert_eq!(
        soot(&w, GRASS),
        None,
        "scorched earth shows the burn itself"
    );
    assert_eq!(
        soot(&w, GRASS.step(Dir::E)),
        None,
        "still burning: no stain"
    );
    assert_eq!(soot(&w, Pos::new(7, 2)), None, "water takes none");
    assert!(soot(&w, GRASS.step(Dir::S)).is_some());
    let wall = soot(&w, GRASS.step(Dir::N)).expect("the wall above it");
    assert!(wall.on_face(Dir::S) && !wall.on_face(Dir::N));
}

#[test]
fn a_second_burn_out_soots_the_same_floor_no_more() {
    let (mut w, start) = two_of_grass();
    let out = burns(&w, "grass");
    let (floor, wall) = (GRASS.step(Dir::S), GRASS.step(Dir::N));
    at(&mut w, start, out);
    let once = soot(&w, floor);
    let caught = out + catch(&w, "grass", Weather::Clear);
    at(&mut w, start, caught);
    assert_eq!(terrain(&w, GRASS.step(Dir::E)), "scorched_earth");
    assert_eq!(soot(&w, GRASS), None, "what burnt takes no soot");
    assert_eq!(soot(&w, floor), once);
    let wall = soot(&w, wall).expect("still sooted");
    assert!(wall.on_face(Dir::SE), "its face toward the second too");
    assert!(soot(&w, Pos::new(10, 1)).is_some(), "past the second");
    assert_eq!(soot(&w, Pos::new(11, 1)), None, "nothing two cells off");
}

#[test]
fn what_burns_away_to_the_ground_chars_its_own_cell() {
    let mut w = hall();
    let table = Pos::new(14, 3);
    lay(&mut w, table, "table");
    let start = w.time();
    w.ignite(fire(&w), &[table]);
    let time = burns(&w, "table");
    at(&mut w, start, time);
    assert_eq!(terrain(&w, table), "floor");
    let (own, beside) = (soot(&w, table), soot(&w, table.step(Dir::E)));
    let (own, beside) = (own.expect("charred"), beside.expect("sooted"));
    assert!(own.amount > beside.amount, "{own:?}, {beside:?}");
}
