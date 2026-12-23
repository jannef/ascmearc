//! Temperature and ice through the whole turn pipeline: dungeon
//! temperatures and the sky's, water freezing and thawing lazily with game time however it
//! passes, ice holding by weight (what is carried included), falling through and climbing out,
//! holes refreezing, objects sinking, creatures falling in, the instant frost and heat bursts,
//! blasts, saves, replays, and catching up after a long absence.

use crate::content::TerrainId;
use crate::ice::{self, Shock};
use crate::perception::CellView;
use crate::temperature::{self, Temperature};
use crate::test_support::{
    CONTENT, Scene, at_the_edge, draws, hp_lost, outfit, rig, run, scene, stand_and_look,
    terrain_at, texts,
};
use crate::world::*;

/// A lit pond below freezing: thin ice (t, 20 mm), ice (i, 50 mm), thick ice (T, 200 mm), open
/// water (~), a dagger on thin ice (d), and a puddle behind a wall (bottom right).
fn pond() -> Scene {
    scene(
        "
##########
#@.......#
#.~~~~~~.#
#.tiTt~d.#
#.~~~~~~.#
#......#~#
##########",
    )
    .level("temperature = -5")
    .legend('t', "terrain = \"water\", ice = 20")
    .legend('i', "terrain = \"water\", ice = 50")
    .legend('T', "terrain = \"water\", ice = 200")
    .legend('d', "terrain = \"water\", ice = 20, objects = [\"dagger\"]")
}

/// The same pond above freezing.
fn warm() -> Scene {
    scene("#######\n#@.TT~#\n#..tt~#\n#######")
        .level("temperature = 5")
        .legend('t', "terrain = \"water\", ice = 20")
        .legend('T', "terrain = \"water\", ice = 200")
}

/// A deer's round crosses thin ice.
fn crossing() -> Scene {
    scene(
        "
#######
#@....#
#.....#
#d.tt.#
#.....#
#######",
    )
    .level("temperature = -5")
    .legend('d', "creature = \"deer\", route = \"E4 W4\"")
    .legend('t', "terrain = \"water\", ice = 20")
}

/// The player crosses ice that holds them to an ox, who makes way onto it.
fn ferry() -> Scene {
    scene("#######\n#@io..#\n#######")
        .level("temperature = -5")
        .legend('i', "terrain = \"water\", ice = 50")
        .legend('o', "creature = \"ox\"")
}

/// A fireball trap beside thick ice, and further on a frost trap above open water.
fn bursts() -> Scene {
    // Tough enough for a fireball and a burst of frost.
    scene("############\n#@f.....F..#\n#.TT...~~~.#\n############")
        .level("temperature = -5")
        .legend('f', "trap = \"fireball\"")
        .legend('F', "trap = \"frost\"")
        .legend('T', "terrain = \"water\", ice = 200")
        .legend('~', "terrain = \"water\"")
        .start("hp = 100")
}

/// A heavy beast that makes way for anyone.
const OX: &str = r##"
[[creature]]
id = "ox"
name = "ox"
glyph = "q"
fg = "#a08060"
weight = 400000
faction = "peaceful"
"##;

/// Strong (St 40, To 40: a limit of 180 kg), so heavy loads still move.
fn world(place: Scene) -> World {
    (place.start("hp = 20\nstats = { strength = 40, toughness = 40 }"))
        .file("data/creatures/ox.toml", OX)
        .world()
}

/// A garden pond under the open sky at ten on the 20th of `month`, and a cellar to leave it for.
fn garden(month: u32) -> World {
    scene("#####\n#@..#\n#.~~#\n#####")
        .level("kind = \"outdoor\"")
        .legend('~', "terrain = \"water\"")
        .start(&format!(
            "start_date = [1444, {month}, 20]\nstart_time = \"10:00\""
        ))
        .also("cellar", scene("###\n#@#\n###"))
        .world()
}

/// A cell of [`garden`]'s pond.
const GARDEN: Pos = Pos::new(2, 2);

fn said(world: &World, text: &str) -> bool {
    texts(world).iter().any(|t| t == text)
}

fn mm(world: &World, p: Pos) -> u32 {
    world.state.current().ice_at(p).map_or(0, |i| i.mm())
}

/// The player carries `n` rocks (800 g each) and nothing else.
fn carry_rocks(world: &mut World, n: u32) {
    let rock = world.content().object_id("rock").expect("rock");
    let player = world.player_id();
    outfit(world, player, []);
    crate::test_support::gives_stack(world, Stack::new(rock, n));
}

/// The next plunge of actor `id` costs `hp`.
fn rig_plunge(world: &mut World, id: ActorId, hp: i32) {
    let label = format!("ice/plunge/{}", world.state.actors.key(id));
    let water = world.content().terrain_id("water").expect("water");
    let plunge = (world.content().terrain(water).freeze)
        .expect("freezes")
        .plunge;
    rig(world, &label, |r| plunge.roll(r) == hp);
}

const PLUNGE: &str = "The ice cracks beneath you and you plunge into the freezing water!";
const THIN: Pos = Pos::new(2, 3);
const ICE: Pos = Pos::new(3, 3);
const THICK: Pos = Pos::new(4, 3);

#[test]
fn a_level_has_its_own_temperature_or_the_undergrounds_and_the_player_feels_it() {
    let depths = CONTENT.dungeon("depths").expect("the depths");
    let first = depths.plan(1).and_then(|p| p.temperature).expect("set");
    let unnamed = scene("###\n#@#\n###").world();
    for (w, degrees) in [
        (world(pond()), Temperature::degrees(-5)),
        (
            unnamed,
            Temperature::degrees(temperature::UNDERGROUND.into()),
        ),
        (crate::test_support::world("depths"), first),
    ] {
        assert_eq!(w.temperature(), degrees);
        assert_eq!(w.perception().temperature(), degrees);
    }
}

#[test]
fn under_the_open_sky_the_temperature_is_the_weathers() {
    let mut w = garden(12);
    for actions in ["", "rest:dusk"] {
        run(&mut w, actions);
        let now = temperature::outdoors(w.seed(), w.time(), w.content().climate(), None);
        assert_eq!(w.temperature(), now, "{actions}");
        assert_eq!(w.perception().temperature(), now, "{actions}");
    }
}

#[test]
fn ice_looks_like_its_thickness_and_open_water_like_water() {
    let w = world(pond());
    assert_eq!(terrain_at(&w, THIN), "thin_ice");
    assert_eq!(terrain_at(&w, ICE), "ice");
    assert_eq!(terrain_at(&w, THICK), "thick_ice");
    assert_eq!(terrain_at(&w, Pos::new(2, 2)), "water");
    assert_eq!((mm(&w, THIN), mm(&w, ICE), mm(&w, THICK)), (20, 50, 200));
    // The player sees what it looks like, never how thick it is.
    let view = w.perception();
    let name = |p| match view.cell(p) {
        CellView::Visible(t) => CONTENT.terrain(t).name.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        [name(THIN), name(ICE), name(THICK)],
        ["thin ice", "ice", "thick ice"]
    );
}

/// The ice and the terrain it shows on the player's level.
fn ice_map(w: &World) -> (BTreeMap<Pos, crate::ice::Ice>, Vec<TerrainId>) {
    let level = w.state.current();
    (
        level.ice.clone(),
        level.terrain.iter().map(|(_, t)| *t).collect(),
    )
}

#[test]
fn water_freezes_and_thickens_up_to_the_last_tick() {
    let mut w = world(pond());
    run(&mut w, "rest:24h");
    let still = CONTENT.terrain(CONTENT.terrain_id("water").expect("water"));
    let freeze = still.freeze.expect("freezes");
    let day = |um: u32| (0..144).fold(um, |um, _| ice::tick(um, w.temperature(), &freeze));
    let um = |p: Pos| w.state.current().ice_at(p).map_or(0, |i| i.um);
    assert_eq!((um(Pos::new(2, 2)), um(THIN)), (day(0), day(20_000)));
    assert_eq!(terrain_at(&w, Pos::new(2, 2)), "ice");
    assert_eq!(w.state.here().ice_until, ice::tick_floor(w.time()));
}

#[test]
fn ice_melts_in_the_warmth() {
    let mut w = world(warm());
    run(&mut w, "rest:24h");
    // A tick melts `MELT` µm for each tenth of a degree.
    let melted = 24 * 6 * ice::MELT * 50 / 1000;
    assert_eq!(mm(&w, Pos::new(3, 1)), 200 - melted);
    assert_eq!(w.state.current().ice_at(Pos::new(3, 2)), None);
    assert_eq!(terrain_at(&w, Pos::new(3, 2)), "water");
    assert_eq!(terrain_at(&w, Pos::new(5, 1)), "water");
}

/// The player on the thick ice, `rocks` with them, and the percent by which the ice west of them
/// gives way under it all.
fn laden(rocks: u32) -> (World, u32) {
    let mut w = world(pond());
    carry_rocks(&mut w, rocks);
    stand_and_look(&mut w, THICK);
    let load = w.state.player().weight(w.content()).total();
    let um = w.state.current().ice_at(ICE).expect("ice").um;
    (w, ice::gives_way(um, load))
}

#[test]
fn ice_holds_or_breaks_for_sure_with_no_draw() {
    for (rocks, percent) in [(0, 0), (10, 0), (144, 100)] {
        let (mut w, chance) = laden(rocks);
        assert_eq!(chance, percent, "{rocks} rocks");
        let before = draws(&w);
        run(&mut w, "move:W");
        assert_eq!(w.player_pos(), ICE);
        let breaks = percent == 100;
        assert_eq!(said(&w, PLUNGE), breaks, "{rocks} rocks");
        assert_eq!(terrain_at(&w, ICE), if breaks { "water" } else { "ice" });
        // A plunge draws its harm alone.
        assert_eq!(draws(&w), before + u64::from(breaks), "{rocks} rocks");
    }
}

#[test]
fn ice_between_breaks_by_its_chance_and_creaks_when_it_holds() {
    let (w, chance) = laden(30);
    assert!((1..100).contains(&chance), "{chance}");
    let treads = |w: &mut World| {
        run(w, "move:W");
        let creaks = "The ice creaks under your weight.";
        (said(w, PLUNGE), said(w, creaks))
    };
    let (breaks, holds) = ((true, false), (false, true));
    at_the_edge(&w, "ice/tread/player", chance, treads, (breaks, holds));
}

/// The player's own body weighs what its height and build make it: a body past twice what the
/// 5 cm ice holds breaks it for sure, whatever it carries.
#[test]
fn the_ice_bears_the_players_own_body() {
    let mut w = pond().character("human,warrior").world();
    run(&mut w, "move:S move:E move:E move:SE");
    assert_eq!(w.player_pos(), THICK);
    let holds = ice::holds(mm(&w, ICE) * 1000);
    w.state.character.as_mut().expect("a character").height = 300;
    let c = w.state.character.as_ref().expect("a character");
    let mass = crate::body::of(w.content(), c, &w.state.player().stats);
    assert!(mass > 2 * holds, "{mass}");
    run(&mut w, "move:W");
    assert!(said(&w, PLUNGE));
}

#[test]
fn falling_through_hurts_and_leaves_a_hole() {
    let mut w = world(pond());
    let player = w.player_id();
    stand_and_look(&mut w, Pos::new(1, 2));
    rig_plunge(&mut w, player, 3);
    let hurt = hp_lost(&w, player);
    let out = run(&mut w, "move:SE").remove(0);
    assert_eq!(w.player_pos(), THIN);
    assert!(said(&w, PLUNGE));
    assert!(fell(&out, player));
    let there = |e: &Event| matches!(e, Event::FellThroughIce { at, .. } if *at == THIN);
    assert!(out.events.iter().any(there));
    assert_eq!(hp_lost(&w, player) - hurt, 3);
    // Open water, refreezing from nothing; the step was a step into the water.
    assert_eq!(terrain_at(&w, THIN), "water");
    assert_eq!(w.state.current().ice_at(THIN), None);
    assert_eq!(out.elapsed, seconds(step_price(&w, player, "water")));
}

/// Whether actor `id` fell through the ice in `out`.
fn fell(out: &Outcome, id: ActorId) -> bool {
    let fell = |e: &Event| matches!(e, Event::FellThroughIce { actor, .. } if *actor == id);
    out.events.iter().any(fell)
}

/// The price of actor `id`'s step onto terrain `to`.
fn step_price(w: &World, id: ActorId, to: &str) -> i64 {
    let to = w.content().terrain_id(to).expect(to);
    w.step_price(id, w.content().terrain(to), false)
}

/// The time an action priced `price` takes at normal speed.
fn seconds(price: i64) -> Duration {
    Duration::seconds(u64::try_from(price).expect("a price").div_ceil(1000))
}

#[test]
fn climbing_out_onto_ice_costs_the_climb_on_top_of_the_step() {
    let mut w = world(pond());
    let player = w.player_id();
    stand_and_look(&mut w, Pos::new(3, 2));
    let step = step_price(&w, player, "ice");
    let climb = w.price_of(player, ActionKind::Climb);
    assert!(climb > 0);
    let out = run(&mut w, "move:S").remove(0);
    assert_eq!(w.player_pos(), ICE);
    assert!(said(&w, "You climb out onto the ice."));
    assert_eq!(out.elapsed, seconds(step + climb));
    // Back into the water is wading, and out onto the floor an ordinary step.
    let out = run(&mut w, "move:N move:N");
    assert_eq!(out[1].elapsed, seconds(step_price(&w, player, "floor")));
}

#[test]
fn the_cold_never_takes_the_last_hit_point() {
    let mut w = world(pond());
    let player = w.player_id();
    w.state.actors.get_mut(&player).expect("player").hp = 1;
    run(&mut w, "move:S move:SE");
    assert!(said(&w, PLUNGE));
    assert_eq!(w.perception().own_hp().0, 1);
    assert!(w.death().is_none());
}

#[test]
fn what_lay_on_the_ice_sinks_to_the_bottom_and_can_be_fished_out() {
    let mut w = world(pond());
    let dagger_at = Pos::new(7, 3);
    run(&mut w, "move:E*7 move:S move:SW");
    assert_eq!(w.player_pos(), dagger_at);
    assert!(said(&w, PLUNGE));
    assert!(said(&w, "A dagger sinks into the water."));
    assert_eq!(terrain_at(&w, dagger_at), "water");
    let dagger = CONTENT.object_id("dagger").expect("dagger");
    assert_eq!(w.perception().objects(dagger_at)[0].object, dagger);
    run(&mut w, "pickup");
    assert_eq!(w.perception().inventory()[0].object, dagger);
}

#[test]
fn a_hole_refreezes_and_wading_breaks_a_skin_of_ice() {
    let mut w = world(pond());
    run(&mut w, "move:S move:SE");
    assert_eq!(mm(&w, THIN), 0);
    // Ten minutes at -5 °C: a skin too thin to look like ice, on all the open water.
    run(&mut w, "wait*100");
    let skin = mm(&w, THIN);
    assert!((1..10).contains(&skin), "{skin}");
    assert_eq!(terrain_at(&w, THIN), "water");
    assert_eq!(mm(&w, Pos::new(2, 2)), skin);
    // Wading into it breaks it.
    run(&mut w, "move:N");
    assert_eq!(w.player_pos(), Pos::new(2, 2));
    assert_eq!(mm(&w, Pos::new(2, 2)), 0);
    // A few hours on, the hole is thin ice again.
    run(&mut w, "move:N rest:4h");
    assert_eq!(terrain_at(&w, THIN), "thin_ice");
}

#[test]
fn creatures_fall_through_too() {
    let mut w = world(crossing());
    let deer = crate::test_support::actor_at(&w, 1, 3);
    w.state.actors.set_pos(deer, Pos::new(2, 3));
    run(&mut w, "wait");
    let (hurt, before) = (hp_lost(&w, deer), w.state.actors[&deer].pos);
    assert_eq!(before, Pos::new(3, 3), "out on the ice");
    assert!(hurt > 0);
    assert!(said(&w, "The deer falls through the ice!"));
    assert_eq!(terrain_at(&w, before), "water");
}

#[test]
fn one_who_makes_way_onto_the_ice_may_fall_through() {
    let mut w = world(ferry());
    let ox = crate::test_support::actor_at(&w, 3, 1);
    let out = run(&mut w, "move:E move:E");
    assert!(said(&w, "You swap places with the ox."));
    assert_eq!(w.state.actors[&ox].pos, Pos::new(2, 1));
    assert!(fell(&out[1], ox), "four hundred kilos break 5 cm of ice");
    assert_eq!(terrain_at(&w, Pos::new(2, 1)), "water");
}

#[test]
fn an_instant_frost_freezes_the_water_it_reaches() {
    let mut w = world(pond());
    let out = run(&mut w, "freeze:3,2,1");
    assert!(!out[0].took_turn && out[0].elapsed.is_zero());
    // It shows as a cold burst over the cells it reached (`frost_burst`, data/effects.toml).
    assert!(out[0].events.iter().any(|e| matches!(
        e,
        Event::Spell { effect, cells, .. } if effect == "frost_burst" && cells.contains(&ICE)
    )));
    // Open water within the burst is ice that holds a laden person; thick ice stays thick.
    for p in [Pos::new(2, 2), Pos::new(3, 2), Pos::new(4, 2), THIN, ICE] {
        assert_eq!(mm(&w, p), 100, "{p}");
        assert_eq!(terrain_at(&w, p), "ice");
    }
    assert_eq!(mm(&w, THICK), 200);
    assert_eq!(mm(&w, Pos::new(6, 2)), 0, "out of reach");
    // Walls stop it: the puddle behind one stays open.
    let mut w = world(pond());
    run(&mut w, "freeze:6,5,2");
    assert_eq!(mm(&w, Pos::new(6, 4)), 100);
    assert_eq!(mm(&w, Pos::new(8, 5)), 0, "behind the wall");
}

#[test]
fn heat_melts_the_ice_and_whoever_stood_on_it_falls_in() {
    let mut w = world(pond());
    run(&mut w, "move:S move:E move:E move:SE");
    assert_eq!(w.player_pos(), THICK);
    let (hp, _) = w.perception().own_hp();
    let out = run(&mut w, "thaw:4,3,1");
    assert!(said(&w, PLUNGE));
    assert!(w.perception().own_hp().0 < hp);
    assert!(
        out[0]
            .events
            .iter()
            .any(|e| matches!(e, Event::FellThroughIce { .. }))
    );
    for p in [ICE, THICK, Pos::new(5, 3)] {
        assert_eq!(terrain_at(&w, p), "water", "{p}");
    }
    assert_eq!(terrain_at(&w, THIN), "thin_ice", "beyond the burst");
}

#[test]
fn a_fireball_melts_the_ice_and_a_burst_of_frost_freezes_the_water() {
    let mut w = bursts().world();
    let (near, far) = (Pos::new(2, 2), Pos::new(3, 2));
    assert_eq!((mm(&w, near), mm(&w, far)), (200, 200));
    run(&mut w, "move:E");
    assert!(said(&w, "A fireball explodes!"));
    assert_eq!(
        (mm(&w, near), mm(&w, far)),
        (0, 0),
        "the heat melts thick ice"
    );
    assert_eq!(terrain_at(&w, near), "water");
    let water = [Pos::new(7, 2), Pos::new(8, 2), Pos::new(9, 2)];
    assert!(water.iter().all(|&p| mm(&w, p) < 10), "open water");
    run(&mut w, "move:E*6");
    assert!(said(&w, "Frost bursts from the floor!"));
    for p in water {
        assert!(mm(&w, p) >= 100, "{p:?} froze at once");
        assert_eq!(terrain_at(&w, p), "ice");
    }
}

#[test]
fn blasts_shatter_only_thin_enough_ice() {
    let mut w = world(pond());
    let mut events = Vec::new();
    let broke = w.shock(Pos::new(3, 3), 1, Shock::Blast(100_000), &mut events);
    assert_eq!(broke, 2, "the thin ice and the 6 cm ice");
    assert_eq!(terrain_at(&w, THIN), "water");
    assert_eq!(terrain_at(&w, ICE), "water");
    assert_eq!(terrain_at(&w, THICK), "thick_ice");
}

#[test]
fn ice_survives_a_save_and_replays_reproduce_it() {
    crate::test_support::replays_and_saves(
        world(pond()),
        "move:S move:SE move:E freeze:6,2,1 rest:3h move:W thaw:2,3,0 wait move:E*3",
    );
}

#[test]
fn a_long_absence_catches_up_exactly() {
    // A year away from the winter garden: its pond froze and thawed with every day of it, worked
    // out on the way back in.
    let away = |skips: &str| {
        let mut w = garden(12);
        run(&mut w, "freeze:2,2,1 travel:cellar");
        run(&mut w, skips);
        run(&mut w, "travel:scene");
        assert_eq!(w.state.here().ice_until, ice::tick_floor(w.time()));
        (ice_map(&w), w.time())
    };
    let once = away("skip:8640h");
    assert!(!once.0.0.is_empty(), "winter again");
    assert_eq!(once, away("skip:2880h*3"));
}

#[test]
fn a_pond_first_seen_has_had_the_weather_of_its_season() {
    let (winter, summer) = (garden(12), garden(6));
    assert!(mm(&winter, GARDEN) > 0);
    assert_eq!(mm(&summer, GARDEN), 0);
    assert_eq!(terrain_at(&summer, GARDEN), "water");
}

#[test]
fn the_loader_refuses_ice_with_a_blank_glyph_among_its_variants() {
    // A lone cell of ice (a frozen well) is drawn by one variant: a blank one leaves a bare box
    // of the ice's colour that reads as nothing, so every variant of ice is a mark.
    let rime = scene("").file(
        "data/terrain/999-rime.toml",
        "[[terrain]]\nid = \"rime\"\nform = \"ground\"\nname = \"rime\"\nglyph = \"·\"\nvariants = \"· ·\"\n\
         fg = \"#aec4da\"\nbg = \"#2a3e53\"\nice = 20\n",
    );
    let err = rime.refusal();
    assert!(err.contains("ice shows a mark on every cell"), "{err}");
}
