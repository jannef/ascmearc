//! Snow on the levels (`world/levels/snow.rs`; the model `crate::snow`): the pack and its tally
//! kept up with the clock, a cell's share, steps priced by the depth
//! band, what the player perceives, the marks, and blood buried.

use crate::action::{Breach, Event};
use crate::chunk::Chunk;
use crate::content::Content;
use crate::geom::Pos;
use crate::ice::{TICK, season_start, tick_moment};
use crate::snow::{Cover, Mark, Pack, falls};
use crate::test_support::{
    Noticed, Scene, chunked_world, lay_terrain, replays_and_saves, run, scene, spawn_at, trained,
};
use crate::time::{DAY, GameTime, HOUR, MONTH, YEAR};
use crate::weather::{Weather, snowfall};
use crate::world::levels::ice_curve::IceCurves;
use crate::world::{ActorId, World};

/// An open field under the sky: grass, forest floor, marsh, and a roofed floor,
/// walled in by stone that digging breaks.
fn field_level() -> Scene {
    scene("##########\n#gggfmgrb#\n#g@ggggga#\n##########")
        // Lit as by day whatever the sky: what is seen is the subject, not the light.
        .level("kind = \"outdoor\"")
        .legend('g', "terrain = \"grass\"")
        .legend('f', "terrain = \"forest_floor\"")
        .legend('m', "terrain = \"marsh\"")
        .legend('r', "terrain = \"flagged_floor\"")
        .legend('b', "terrain = \"bare_tree\"")
        .legend('a', "terrain = \"altar\", ground = \"plank_floor\"")
        .legend('@', "terrain = \"grass\"")
}

/// A cellar: no sky.
fn cellar() -> Scene {
    scene("###\n#@#\n###").level("ambient = [0, 0, 0, 0]")
}

/// A climate that is −10 °C at every moment and always pours: it snows heavily from the middle
/// of the first month (the season's start, every month being as warm) on.
pub(super) const SNOWY: &str = r##"
[overcast]
direct = 50
sky = 80
[rain]
direct = 30
sky = 70
damp = 100
[heavy_rain]
direct = 20
sky = 60
[snow]
snow_below = 1
light = 150
heavy = 600
fresh = 100
settled = 350
settle = 1
packed = 450
tread = 40
melt = 3000
buries = 3
color = "#e8eef4"
shade = "#b4c4dc"
[[snow.band]]
id = "dusting"
word = "snow-dusted"
from = 1
step = 0
[[snow.band]]
id = "snow"
word = "snow-covered"
from = 10
step = 15
[[snow.band]]
id = "deep"
word = "snow-buried"
from = 30
step = 40
"##;

/// `place` in the middle of a month of heavy snow (four and a half days into the season).
fn snowed(place: Scene) -> Scene {
    let month =
        "[[month]]\ntemperature = -10\nclear = 0\novercast = 0\nrain = 0\nheavy_rain = 100\n";
    place
        .start("hp = 100\nstart_date = [1444, 1, 20]\nstart_time = \"12:00\"")
        .file(
            "data/creatures/kite.toml",
            "[[creature]]\nid = \"kite\"\nname = \"kite\"\nglyph = \"k\"\nfg = \"#a08060\"\n\
             weight = 500\nfaction = \"peaceful\"\ntraits = [\"airborne\"]\n",
        )
        .file(
            "data/weather.toml",
            &format!("swing = 0\n{}{SNOWY}", month.repeat(12)),
        )
        .seed(1)
}

fn field() -> World {
    snowed(field_level()).world()
}

const PLAYER: Pos = Pos::new(2, 2);
const GRASS: Pos = Pos::new(3, 2);
const FOREST: Pos = Pos::new(4, 1);
const MARSH: Pos = Pos::new(5, 1);
const ROOFED: Pos = Pos::new(7, 1);
const BARE: Pos = Pos::new(8, 1);
const ALTAR: Pos = Pos::new(8, 2);
const WALL: Pos = Pos::new(1, 3);

/// The clock's tick now.
fn tick(w: &World) -> u64 {
    w.state.time.seconds() / TICK
}

/// A pack `cm` deep, settled.
fn pack(cm: u32) -> Pack {
    let density = 300_000;
    Pack {
        water: cm * 10_000 * 300 / 1000,
        density,
    }
}

/// The snow cover laid `cm` deep by hand now.
fn lay(w: &mut World, cm: u32) {
    let k = tick(w);
    w.ice_curves.lay_snow(k, pack(cm));
}

/// The water that fell as snow, by the weather alone, in ticks `from` to `to` (both included),
/// in the run with `seed`: summed tick by tick, apart from the curve.
fn fell(content: &Content, seed: u64, from: u64, to: u64) -> u64 {
    let def = content.climate().snow().expect("snow");
    (from..=to)
        .map(|j| {
            let moment = GameTime::from_seconds(tick_moment(j));
            snowfall(seed, moment, content.climate(), None).map_or(0, |w| u64::from(falls(w, def)))
        })
        .sum()
}

#[test]
fn the_pack_after_a_skip_is_the_pack_ticked_tick_by_tick() {
    let content = crate::test_support::builtin();
    // A month of the second winter, from Deepwinter 1.
    let from = (YEAR + 11 * MONTH) / TICK;
    let to = from + MONTH / TICK;
    let (mut ticked, mut skipped) = (IceCurves::default(), IceCurves::default());
    for k in from..=to {
        ticked.snow_to(content.climate(), 1, k);
    }
    skipped.snow_to(content.climate(), 1, to);
    let (a, b) = (
        ticked.cover().expect("cover"),
        skipped.cover().expect("cover"),
    );
    assert!(a.pack.water > 0, "it snowed that winter");
    assert_eq!((a.pack, a.total), (b.pack, b.total));
    for back in [0, HOUR / 2, 7 * HOUR, 3 * DAY, 2 * MONTH] {
        let t = GameTime::from_seconds(to * TICK - back);
        assert_eq!(a.fallen_since(t), b.fallen_since(t), "{back}");
    }
}

#[test]
fn the_pack_starts_bare_at_the_seasons_start() {
    let content = crate::test_support::builtin();
    let start = season_start(2 * YEAR, content.climate()) / TICK;
    let mut curves = IceCurves::default();
    // Brought into the next season, it starts over from bare ground.
    curves.snow_to(content.climate(), 1, start - 1);
    curves.snow_to(content.climate(), 1, start);
    let cover = curves.cover().expect("cover");
    assert_eq!((cover.pack, cover.total), (Pack::default(), 0));
}

#[test]
fn the_tally_is_the_snow_fallen_since_a_moment() {
    let content = crate::test_support::builtin();
    let to = (YEAR + 13 * MONTH) / TICK;
    let start = season_start(to * TICK, content.climate()) / TICK;
    let mut curves = IceCurves::default();
    curves.snow_to(content.climate(), 1, to);
    let cover = curves.cover().expect("cover");
    assert!(cover.total > 0);
    for back in [0, HOUR / 3, 5 * HOUR, 10 * DAY] {
        let t = to * TICK - back;
        // From the start of the hour `t` falls in.
        let hour = (t / TICK - start) / crate::snow::TICKS_PER_HOUR;
        let first = start + hour * crate::snow::TICKS_PER_HOUR + 1;
        let since = cover.fallen_since(GameTime::from_seconds(t));
        assert_eq!(since, fell(&content, 1, first, to), "{back}");
    }
    // Before the season, all of it.
    let before = GameTime::from_seconds(start * TICK - DAY);
    assert_eq!(cover.fallen_since(before), cover.total);
    // In a summer's hour no snow fell.
    let summer = start + 2 * DAY / TICK;
    curves.snow_to(content.climate(), 1, summer);
    let cover = curves.cover().expect("cover");
    assert_eq!(cover.fallen_since(GameTime::from_seconds(summer * TICK)), 0);
}

#[test]
fn a_cell_holds_its_terrains_share_under_the_open_sky() {
    let mut w = field();
    lay(&mut w, 20);
    let deep = pack(20).depth();
    assert_eq!(w.snow_at(GRASS), deep);
    assert_eq!(w.snow_at(FOREST), deep * 60 / 100);
    crate::test_support::lay_terrain(&mut w, GRASS, "acid_pit");
    for p in [MARSH, ROOFED, GRASS] {
        assert_eq!(w.snow_at(p), 0, "{p:?}");
    }
    let mut cellar = snowed(cellar()).world();
    lay(&mut cellar, 20);
    assert_eq!(cellar.snow_at(Pos::new(1, 1)), 0, "underground");
}

#[test]
fn a_step_costs_its_bands_percent_more() {
    let mut w = field();
    trained(&mut w, "balance", None);
    let player = w.state.player;
    let grass = w
        .content()
        .terrain(w.state.current().terrain[GRASS])
        .clone();
    let plain = w.step_price(player, &grass, false);
    for (cm, step) in [(0, 100), (5, 100), (15, 115), (35, 140)] {
        lay(&mut w, cm);
        let price = w.step_price_at(player, GRASS, false);
        assert_eq!(price, crate::content::percent_of(plain, step), "{cm} cm");
    }
}

#[test]
fn a_weightless_step_costs_nothing_more_in_the_snow() {
    for kind in ["kite", "ghost"] {
        let mut w = field();
        let id = creature_at(&mut w, Pos::new(6, 2), kind);
        lay(&mut w, 0);
        let bare = w.step_price_at(id, GRASS, false);
        lay(&mut w, 35);
        assert!(w.snow_step(GRASS) > 0, "deep enough to slow a walker");
        assert_eq!(w.step_price_at(id, GRASS, false), bare, "{kind}");
    }
}

#[test]
fn balance_spares_a_part_of_snows_surcharge() {
    let mut w = field();
    lay(&mut w, 35);
    let player = w.state.player;
    trained(&mut w, "balance", None);
    let unspared = w.step_price_at(player, GRASS, false);
    trained(&mut w, "balance", Some(150));
    let spared = w.step_price_at(player, GRASS, false);
    lay(&mut w, 0);
    let plain = w.step_price_at(player, GRASS, false);
    assert!(
        plain < spared && spared < unspared,
        "{plain} {spared} {unspared}"
    );
}

#[test]
fn snow_lengthens_a_journey_on_the_map() {
    let mut w = snowed(cellar()).world_of("world");
    let player = w.state.player;
    let here = w.state.player().pos;
    let to = (crate::geom::Dir::ALL.into_iter())
        .map(|d| here.step(d))
        .find(|&p| {
            let level = w.state.current();
            level.is_walkable(w.content(), p)
                && crate::snow::share(
                    level,
                    w.content(),
                    p,
                    (level.terrain[p], level.ground_at(w.content(), p)),
                ) == 100
        })
        .expect("open ground beside the start");
    lay(&mut w, 0);
    let bare = w.step_price_at(player, to, false);
    lay(&mut w, 35);
    assert!(w.step_price_at(player, to, false) > bare);
}

#[test]
fn the_player_perceives_the_snow_only_under_the_sky() {
    let w = field();
    let cover = w.ice_curves.cover().expect("cover");
    assert!(cover.pack.water > 0);
    let view = w.perception();
    let mm = cover.pack.mm();
    assert!(view.snows());
    assert_eq!(view.snow_pack(), Some(mm));
    assert_eq!(view.snow(GRASS), mm);
    // As the rules reckon it (`look_mode_names_the_band_a_step_is_priced_by_at_its_edge`).
    assert_eq!(view.snow(FOREST), w.snow_at(FOREST) / 1000);
    assert_eq!((view.snow(MARSH), view.snow(ROOFED)), (0, 0));
    let cellar = snowed(cellar()).world();
    let view = cellar.perception();
    assert_eq!((view.snows(), view.snow_pack()), (false, None));
    assert_eq!(view.snow(Pos::new(1, 1)), 0);
}

/// Rain leaves the ground damp wherever snow would lie: under the open sky, not on water or
/// under a roof.
#[test]
fn rain_dampens_the_ground_that_would_hold_snow() {
    let mut w = field_level().world();
    run(&mut w, "skip:200d weather:heavy skip:2h wait");
    let view = w.perception();
    for p in [GRASS, FOREST, BARE] {
        assert_eq!(view.damp(p), 255, "{p:?}");
    }
    for p in [MARSH, ROOFED, ALTAR, WALL] {
        assert_eq!(view.damp(p), 0, "{p:?}");
    }
}

/// Snow that melts dampens the ground as rain does, though none falls, until it dries.
#[test]
fn a_thaw_dampens_the_ground_until_it_dries() {
    let month = |t: i8, sky: &str| format!("[[month]]\ntemperature = {t}\n{sky}\n");
    let snows = month(-10, "clear = 0\novercast = 0\nrain = 0\nheavy_rain = 100");
    let dry = |t| month(t, "clear = 100\novercast = 0\nrain = 0\nheavy_rain = 0");
    // The snow is reckoned anew in the warmest month: July, long after it has melted.
    let (spring, rest) = (dry(10).repeat(5), dry(10).repeat(5));
    let weather = format!("swing = 0\n{snows}{spring}{}{rest}{SNOWY}", dry(12));
    let mut w = snowed(field_level())
        .file("data/weather.toml", &weather)
        .world();
    run(&mut w, "skip:11d");
    assert!(w.perception().snow_pack() > Some(0));
    while w.perception().snow_pack() > Some(0) {
        assert_eq!(w.weather_over(PLAYER), Weather::Clear);
        run(&mut w, "skip:1h");
    }
    let damp = |w: &World| [GRASS, ROOFED].map(|p| w.perception().damp(p));
    let [open, roofed] = damp(&w);
    assert!(open > 200, "{open}");
    assert_eq!(roofed, 0);
    run(&mut w, "skip:9h");
    assert_eq!(damp(&w), [0, 0]);
}

#[test]
fn a_bare_tree_stands_on_the_snow_of_the_ground_around_it() {
    let w = field();
    assert_eq!(w.perception().snow(BARE), w.perception().snow(GRASS));
}

#[test]
fn a_feature_holds_the_snow_of_the_ground_it_stands_on() {
    let w = field();
    // An altar on a roofed floor: no snow, as the floor has none.
    assert_eq!(w.perception().snow(ALTAR), 0);
}

#[test]
fn each_step_compacts_the_snow_and_never_clears_it() {
    let mut w = field();
    lay(&mut w, 35);
    let (mut deep, mut packed) = (w.snow_at(GRASS), 0);
    for _ in 0..12 {
        run(&mut w, "move:E move:W");
        let trodden = w.snow_at(GRASS);
        assert!(0 < trodden && trodden < deep, "{trodden} after {deep}");
        // The player sees it packed, never less than before (a byte: near `packed` it may stay).
        let seen = w.perception().trodden(GRASS);
        assert!(0 < seen && packed <= seen, "{seen} after {packed}");
        (deep, packed) = (trodden, seen);
    }
    let beside = Pos::new(4, 2);
    assert_eq!(
        w.perception().trodden(beside),
        0,
        "the field beside it as it fell"
    );
    assert_eq!(
        w.snow_at(beside),
        pack(35).depth(),
        "the field beside it as it lay"
    );
}

#[test]
fn water_frozen_mid_season_holds_only_the_snow_fallen_since() {
    let mut w = field();
    let pond = Pos::new(6, 1);
    lay_terrain(&mut w, pond, "water");
    run(&mut w, "skip:1h");
    assert!(w.state.current().ice_at(pond).is_some(), "the pond froze");
    // At most two hours of heavy snow (12 mm as it falls) on it, the field beside it all of it.
    let view = w.perception();
    let (on_ice, field) = (view.snow(pond), view.snow(GRASS));
    assert!(
        on_ice > 0 && on_ice <= 12 && field > 100,
        "{on_ice} {field}"
    );
}

#[test]
fn ice_formed_out_of_the_sky_leaves_no_mark() {
    let mut cellar = snowed(cellar()).world();
    let p = Pos::new(1, 1);
    lay_terrain(&mut cellar, p, "water");
    assert_eq!(cellar.frost(p, 0, 1000), 1);
    assert!(cellar.state.current().snow_marks.is_empty());
}

#[test]
fn heat_and_digging_reset_the_snow() {
    let mut w = field();
    run(&mut w, "thaw:4,2,1");
    let marks = &w.state.current().snow_marks;
    assert!(marks.contains_key(&Pos::new(4, 2)) && marks.contains_key(&FOREST));
    assert!(!marks.contains_key(&MARSH), "no snow on the marsh to melt");
    let mut events: Vec<Event> = Vec::new();
    w.break_wall(WALL, Breach::Dug, &mut events);
    assert!(w.state.current().snow_marks.contains_key(&WALL));
}

#[test]
fn a_marked_cell_holds_the_snow_since_never_more() {
    let w = field();
    let (level, content) = (w.state.current().clone(), w.content().clone());
    let mut level = level;
    let hours = [0, 1000, 3000];
    let cover = Cover {
        pack: Pack {
            water: 3000,
            density: 200_000,
        },
        start: 0,
        total: 5000,
        hours: &hours,
        ..Cover::NONE
    };
    level
        .snow_marks
        .insert(GRASS, Mark::cleared(GameTime::from_seconds(HOUR + 60)));
    level
        .snow_marks
        .insert(FOREST, Mark::cleared(GameTime::from_seconds(2 * HOUR)));
    let on = |p| crate::snow::on_cell(&level, &content, &cover, p);
    // 4 mm of water fell since the second hour, 20 mm of snow at the pack's density, more than
    // the pack's 15 mm now: the pack.
    assert_eq!(on(GRASS), cover.pack.depth());
    // 2 mm since the third: 10 mm at the pack's density, 60 % of it.
    assert_eq!(on(FOREST), crate::snow::depth(2000, 200_000) * 60 / 100);
    assert_eq!(on(PLAYER), cover.pack.depth());
}

#[test]
fn a_mark_is_dropped_once_fresh_snow_fills_it() {
    let mut level = field().state.current().clone();
    let hours = [0, 1000, 3000];
    let cover = |water| Cover {
        pack: Pack {
            water,
            density: 200_000,
        },
        start: 0,
        total: 5000,
        hours: &hours,
        ..Cover::NONE
    };
    let (full, filling) = (
        GameTime::from_seconds(HOUR),
        GameTime::from_seconds(2 * HOUR),
    );
    level.snow_marks.insert(GRASS, Mark::cleared(full));
    level.snow_marks.insert(FOREST, Mark::cleared(filling));
    level.drop_filled_marks(&cover(3000));
    assert_eq!(
        level.snow_marks.keys().copied().collect::<Vec<_>>(),
        vec![FOREST]
    );
    level.drop_filled_marks(&cover(0));
    assert!(level.snow_marks.is_empty(), "the pack has melted");
}

#[test]
fn a_stored_squares_marks_are_gone() {
    let (home, away) = (Chunk::new(0, 0), Chunk::new(1, 0));
    let mut level = chunked_world(&[home, away]);
    let (here, there) = (home.origin(), away.origin());
    let mark = Mark::cleared(GameTime::from_seconds(0));
    level.snow_marks.insert(here, mark);
    level.snow_marks.insert(there, mark);
    assert!(level.store(away, None) && level.unstore(away, None));
    assert_eq!(
        level.snow_marks.keys().copied().collect::<Vec<_>>(),
        vec![here]
    );
}

#[test]
fn a_trodden_cell_is_priced_by_its_compacted_depth() {
    let mut w = field();
    lay(&mut w, 35);
    let player = w.state.player;
    let untrodden = w.step_price_at(player, GRASS, false);
    run(&mut w, "move:E move:W");
    let def = w.content().climate().snow().expect("snow").clone();
    let band = def.band(w.snow_at(GRASS) / 1000).expect("snow lies");
    assert_eq!(w.snow_step(GRASS), u32::from(band.step));
    assert!(w.step_price_at(player, GRASS, false) < untrodden);
}

#[test]
fn blood_is_buried_once_enough_snow_has_fallen_on_it() {
    let w = field();
    let (level, content) = (w.state.current().clone(), w.content().clone());
    // 3 cm as it falls is 3 mm of water at 100 kg/m³.
    let hours = [0, 2000, 3000, 6000];
    let cover = Cover {
        pack: Pack {
            water: 6000,
            density: 300_000,
        },
        start: 0,
        total: 6000,
        hours: &hours,
        ..Cover::NONE
    };
    let at = |h| GameTime::from_seconds(h * HOUR);
    let buries = |p, h| crate::snow::buries(&level, &content, &cover, p, at(h));
    // 4 mm of water since the second hour: 4 cm; 3 mm since the third: 3 cm, not deeper.
    assert!(buries(GRASS, 1));
    assert!(!buries(GRASS, 2));
    // On the forest floor 60 % of it: 2.4 cm.
    assert!(!buries(FOREST, 1));
    // Nothing lies on the marsh or under the roof.
    assert!(!buries(MARSH, 0) && !buries(ROOFED, 0));
}

#[test]
fn the_player_sees_no_buried_blood() {
    let mut w = field();
    let now = w.state.time;
    let stain =
        |spilled| crate::blood::Stain::new(20, crate::color::Rgb::new(150, 0, 0), spilled, None);
    let old = GameTime::from_seconds(now.seconds() - 2 * DAY);
    let level = w.state.current_mut();
    level.blood.insert(GRASS, stain(old));
    level.blood.insert(Pos::new(4, 2), stain(now));
    run(&mut w, "wait");
    let view = w.perception();
    assert!(view.blood(GRASS).is_none(), "buried under two days of snow");
    assert!(view.blood(Pos::new(4, 2)).is_some(), "fresh");
}

/// A creature of type `kind` at `p` on the field.
fn creature_at(w: &mut World, p: Pos, kind: &str) -> ActorId {
    spawn_at(w, kind, p, 10, Noticed::ByPlayer)
}

/// Whether a creature of type `kind`, stepping east across the field, leaves a mark in the snow.
fn marks_the_snow(kind: &str) -> bool {
    let mut w = field();
    lay(&mut w, 20);
    let (from, to) = (Pos::new(6, 2), Pos::new(7, 2));
    let id = creature_at(&mut w, from, kind);
    let stepped = w.creature_steps(id, crate::geom::Dir::E, &mut Vec::new());
    assert!(matches!(
        stepped,
        crate::world::creatures::ai::Stepped::Moved(_)
    ));
    assert_eq!(w.state.actors[&id].pos, to);
    w.state.current().snow_marks.contains_key(&to)
}

#[test]
fn only_what_walks_leaves_a_footprint() {
    // A kobold walks, a kite flies, a ghost is incorporeal.
    for (kind, marks) in [("kobold", true), ("kite", false), ("ghost", false)] {
        assert_eq!(marks_the_snow(kind), marks, "{kind}");
    }
}

#[test]
fn look_mode_names_the_band_a_step_is_priced_by_at_its_edge() {
    let mut w = field();
    let def = w.content().climate().snow().expect("snow").clone();
    let level = w.state.current();
    let share = crate::snow::share(
        level,
        w.content(),
        FOREST,
        (level.terrain[FOREST], level.ground_at(w.content(), FOREST)),
    );
    assert!(0 < share && share < 100, "the forest floor holds a part");
    // A pack whose part on the forest floor reaches a band's lower edge in µm, though its whole
    // mm times the part fall short of it.
    let edge = u32::from(def.band[1].from) * 10 * 1000;
    let depth = (edge * 100).div_ceil(share);
    assert!(
        depth / 1000 * share / 100 < edge / 1000,
        "{depth}: the edge is between"
    );
    // At 1000 kg/m³ the depth is the water.
    let k = tick(&w);
    w.ice_curves.lay_snow(
        k,
        Pack {
            water: depth,
            density: 1_000_000,
        },
    );
    *w.perception = w.computed_perception();
    let rules = w.snow_at(FOREST) / 1000;
    assert_eq!(rules, edge / 1000, "the rules reach the edge");
    assert_eq!(w.perception().snow(FOREST), rules);
}

/// A campaign's span snows on a climate that never does (always 5 °C and clear): two days of
/// heavy snow under a cap of −5 °C lie whole, none melting, and once the span is over the warmth
/// melts them all within two days.
#[test]
fn a_spans_snow_lies_through_it_and_melts_after() {
    let month = "[[month]]\ntemperature = 5\nclear = 100\novercast = 0\nrain = 0\nheavy_rain = 0\n";
    let mut files = scene("")
        .file(
            "data/weather.toml",
            &format!("swing = 0\n{}{SNOWY}", month.repeat(12)),
        )
        .files();
    crate::test_support::weather_overrides(
        &mut files,
        "[[weather_override]]\nfrom = \"Darkening 9\"\nuntil = \"Darkening 11\"\n\
         year = \"start\"\nsky = \"heavy_rain\"\nair = { max = -5 }\n",
    );
    let content = Content::load(&files).expect("content");
    let climate = content.climate_for("ascmearc");
    let def = climate.snow().expect("snow");
    let mut curves = IceCurves::default();
    let mut water = |day: u32| {
        let at = GameTime::from_calendar(1444, 11, day, 0, 0).expect("a date");
        curves.snow_to(climate, 1, at.seconds() / TICK);
        curves.cover().expect("cover").pack.water
    };
    assert_eq!(water(9), 0, "bare before it");
    let heavy = falls(crate::weather::Weather::HeavyRain, def);
    assert_eq!(water(11), heavy * (2 * DAY / TICK) as u32);
    assert_eq!(water(13), 0, "melted after it");
}

#[test]
fn a_floor_below_the_snow_replays_and_saves() {
    // The kobold waits on the field, ready to step as the player comes up again.
    let field = (scene("#########\n#@ggggkg#\n#########").level("kind = \"outdoor\""))
        .legend('@', "terrain = \"stairs_down\", to = \"test_below\"")
        .legend('g', "terrain = \"grass\"")
        .legend('k', "creature = \"kobold\", terrain = \"grass\"");
    let below = cellar().legend('@', "terrain = \"stairs_up\", to = \"scene\"");
    let w = snowed(field.also("test_below", below)).world();
    for below in ["", "skip:2d"] {
        let (w, _) = replays_and_saves(w.clone(), &format!("descend {below} ascend"));
        assert!(
            !w.state.current().snow_marks.is_empty(),
            "it walked in snow"
        );
    }
}
