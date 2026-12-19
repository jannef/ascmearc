//! The leaves on the levels (`world/levels/leaves.rs`; the model `crate::leaves`): the plants
//! shown in their phase, sight through a bare wood, the sums kept up with the clock, and the
//! plants underground left as they are.

use crate::action::{Action, Rest, parse_actions};
use crate::content::{Content, ContentFiles};
use crate::geom::Pos;
use crate::leaves::{Sums, advance, autumn_from, year_start};
use crate::replay::Replay;
use crate::test_support::run;
use crate::time::{DAY, GameTime, HOUR, MONTH, YEAR};
use crate::world::World;
use crate::world::levels::ice_curve::IceCurves;
use std::sync::{Arc, LazyLock};

/// A row of trees under the open sky, the player west of it, open grass east of it.
const WOOD: &str = r##"
name = "Wood"
kind = "outdoor"
# Lit as by day whatever the sky: what is seen is the subject, not the light.
ambient = [255, 255, 255, 0]
map = '''
############
#@.TTTT...g#
############
'''
[legend]
"#" = "wall"
"." = "grass"
"g" = "grass"
"T" = "tree"
"@" = { terrain = "grass", spawn = "player" }
"##;

/// [`WOOD`] with a lane below the trees, a kobold far east on it walking west toward the player.
const GLADE: &str = r##"
name = "Glade"
kind = "outdoor"
ambient = [255, 255, 255, 0]
map = '''
############
#@.TTTT...g#
#.........r#
############
'''
[legend]
"#" = "wall"
"." = "grass"
"g" = "grass"
"T" = "tree"
"@" = { terrain = "grass", spawn = "player" }
"r" = { terrain = "grass", creature = "kobold", route = "W8 E8" }
"##;

/// A meadow: grass, wildflowers, and tall grass under the open sky.
const MEADOW: &str = r##"
name = "Meadow"
kind = "outdoor"
ambient = [255, 255, 255, 0]
map = '''
#######
#@.*"O#
#######
#..O..#
#######
'''
[legend]
"#" = "wall"
"." = "grass"
"*" = "flowers"
'"' = "tall_grass"
"O" = "standing_stone"
"@" = { terrain = "grass", spawn = "player" }
"##;

/// A cellar with a tree in it: no sky.
const CELLAR: &str = r##"
name = "Cellar"
ambient = [255, 255, 255, 0]
map = '''
#####
#@.T#
#####
'''
[legend]
"#" = "wall"
"." = "floor"
"T" = "tree"
"@" = { terrain = "floor", spawn = "player" }
"##;

/// A climate 6 °C at every moment under a clear sky: a degree-day of warmth a day above 5 °C,
/// and in the autumn four of cold a day below 10 °C. No plant strays from the sums.
const STEADY: &str = r##"
[overcast]
direct = 50
sky = 80
[rain]
direct = 30
sky = 70
[heavy_rain]
direct = 20
sky = 60
[leaves]
warm_above = 5
buds = 10
mouse_ear = 20
fresh = 40
summer = 80
ruska_day = 600
cool_below = 10
ruska = 4
thinning = 8
bare = 12
spread = 0
"##;

fn files() -> ContentFiles {
    let month = "[[month]]\ntemperature = 6\nclear = 100\novercast = 0\nrain = 0\nheavy_rain = 0\n";
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/weather.toml",
        &format!("swing = 0\n{}{STEADY}", month.repeat(12)),
    );
    files.insert("levels/wood.toml", WOOD);
    files.insert("levels/cellar.toml", CELLAR);
    files.insert("levels/glade.toml", GLADE);
    files.insert("levels/meadow.toml", MEADOW);
    // Four days after midwinter (noon of Deepwinter 21): bare.
    let start = "hp = 100\nstart_date = [1444, 12, 25]\nstart_time = \"12:00\"\n";
    for level in ["wood", "cellar", "glade", "meadow"] {
        files.insert(
            &format!("scenarios/{level}.toml"),
            &format!("name = \"{level}\"\nstart_level = \"{level}\"\n{start}"),
        );
    }
    files
}

static CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&files()).expect("test content is valid")));

fn world(scenario: &str) -> World {
    World::new(CONTENT.clone(), scenario, Some(1)).expect("world")
}

const TREE: Pos = Pos::new(3, 1);
const BEYOND: Pos = Pos::new(10, 1);

/// The id of the terrain at `p` on the player's level.
fn terrain(w: &World, p: Pos) -> String {
    let t = *w.state.current().terrain.get(p).expect("on the level");
    w.content().terrain(t).id.clone()
}

/// The clock moved on `days` days by hand, and a turn waited so the world catches up.
fn later(w: &mut World, days: u64) {
    w.state.time = GameTime::from_seconds(w.state.time.seconds() + days * DAY);
    run(w, "wait");
}

#[test]
fn a_bare_tree_lets_sight_through_and_one_in_leaf_blocks_it() {
    let mut w = world("wood");
    assert_eq!(terrain(&w, TREE), "bare_tree");
    assert!(!w.state.current().is_opaque(w.content(), TREE));
    // 44 degree-days: the leaves are out in full.
    later(&mut w, 40);
    assert_eq!(terrain(&w, TREE), "fresh_tree");
    assert!(w.state.current().is_opaque(w.content(), TREE));
}

#[test]
fn the_player_sees_through_a_bare_wood_and_not_through_one_in_leaf() {
    let mut w = world("wood");
    assert!(w.perception().is_visible(BEYOND), "through the bare trees");
    later(&mut w, 40);
    assert!(!w.perception().is_visible(BEYOND), "the leaves hide it");
}

#[test]
fn the_autumn_turns_the_leaves_and_brings_them_down() {
    let mut w = world("wood");
    // Midsummer's day of the next year: summer's green.
    later(&mut w, 178);
    assert_eq!(terrain(&w, TREE), "tree");
    let def = w.content().climate().leaves().expect("leaves").clone();
    let start = crate::leaves::year_start(w.state.time.seconds(), w.content().sky());
    let autumn = crate::leaves::autumn_from(start, w.content().sky(), &def);
    // A day and a half into the autumn: 6 degree-days of cold, the ruska.
    w.state.time = GameTime::from_seconds(autumn + DAY + DAY / 2);
    run(&mut w, "wait");
    assert_eq!(terrain(&w, TREE), "autumn_tree");
    // Three days in: 12, the last are down.
    later(&mut w, 2);
    assert_eq!(terrain(&w, TREE), "bare_tree");
}

/// The ground plants keep the trees' year (#3599): the grass, the wildflowers, and the tall
/// grass of the meadow show their winter's terrain at midwinter, themselves (in bloom, in
/// green) at midsummer, and their winter's again once the leaves are down.
#[test]
fn the_grass_and_the_flowers_follow_the_trees_year() {
    let mut w = world("meadow");
    let plants = [Pos::new(2, 1), Pos::new(3, 1), Pos::new(4, 1)];
    let own = ["grass", "flowers", "tall_grass"];
    // The terrain each plant shows in `phase`.
    let looks = |w: &World, phase: crate::leaves::Phase| {
        own.map(|id| {
            let t = w.content().terrain_id(id).expect("built in");
            let year = w
                .content()
                .terrain(t)
                .leaves
                .clone()
                .expect("a plant's year");
            w.content().terrain(year.look(phase)).id.clone()
        })
    };
    let shown = |w: &World| plants.map(|p| terrain(w, p));
    let winter = looks(&w, crate::leaves::Phase::Bare);
    assert!(winter.iter().zip(own).all(|(w, o)| w != o), "{winter:?}");
    assert_eq!(shown(&w), winter);
    later(&mut w, 178);
    assert_eq!(shown(&w), own);
    later(&mut w, 150);
    assert_eq!(shown(&w), winter);
}

/// What stands on the grass stands on it as the year has it (#3599): the meadow's standing
/// stone, on the tall grass beside it, on the withered grass at midwinter and on the green at
/// midsummer, in the world and in what the player sees.
#[test]
fn a_feature_stands_on_the_grass_as_the_year_has_it() {
    let mut w = world("meadow");
    let stone = Pos::new(5, 1);
    let under = |w: &World| {
        w.state
            .current()
            .ground_at(w.content(), stone)
            .expect("a ground")
    };
    let tall = w.content().terrain_id("tall_grass").expect("built in");
    let year = w
        .content()
        .terrain(tall)
        .leaves
        .clone()
        .expect("a plant's year");
    let winter = year.look(crate::leaves::Phase::Bare);
    assert_eq!(under(&w), winter);
    assert_eq!(w.perception().ground(stone), Some(winter));
    later(&mut w, 178);
    assert_eq!(under(&w), tall);
}

/// A feature that stands on its own default ground, the level having no floor and its cell no
/// entry, follows the year too (#3599): the meadow's second stone, in the grass it names as
/// its default (Līctūn's graves are such), on the withered grass at midwinter and on the
/// green again at midsummer, with no entry of its own then.
#[test]
fn a_feature_on_its_default_ground_follows_the_year() {
    let mut w = world("meadow");
    let stone = Pos::new(3, 3);
    let grass = w.content().terrain_id("grass").expect("built in");
    let year = (w.content().terrain(grass).leaves.clone()).expect("a plant's year");
    let ground = |w: &World| w.state.current().ground_at(w.content(), stone);
    assert_eq!(ground(&w), Some(year.look(crate::leaves::Phase::Bare)));
    later(&mut w, 178);
    assert_eq!(ground(&w), None, "its default again: no entry");
}

#[test]
fn a_tree_under_no_sky_keeps_its_leaves() {
    let w = world("cellar");
    assert_eq!(terrain(&w, Pos::new(3, 1)), "tree");
}

#[test]
fn the_sums_after_a_skip_are_the_sums_hour_by_hour() {
    let content = crate::test_support::builtin();
    // A month of the second spring, from Greenleaf 1.
    let from = (YEAR + 4 * MONTH) / HOUR;
    let to = from + MONTH / HOUR;
    let (mut hourly, mut skipped) = (IceCurves::default(), IceCurves::default());
    let mut last = None;
    for h in from..=to {
        last = hourly.leaves_to((content.climate(), content.sky()), 1, h);
    }
    let jumped = skipped.leaves_to((content.climate(), content.sky()), 1, to);
    assert_eq!(last, jumped);
    let fresh = sums_at(1, GameTime::from_seconds(to * HOUR), &content);
    assert_eq!(jumped, Some(fresh));
    assert!(fresh.warm > 0, "it was warm that spring");
}

/// The leaves follow the run's climate, its campaign's weather overrides included (#3542): a
/// span holding the air at 0 °C from Frostmere until Greenleaf of 1450 keeps a run of it out of
/// leaf on Greenleaf 1 (at most budding: the warmth from midwinter to Frostmere), when the
/// shared climate has the leaves in summer's green.
#[test]
fn a_campaigns_cold_span_holds_the_leaves_back() {
    let mut files = files();
    crate::test_support::weather_overrides(
        &mut files,
        "[[weather_override]]\nfrom = \"Frostmere 1\"\nuntil = \"Greenleaf 1\"\nyear = 1450\n\
         air = { max = 0 }\n",
    );
    files.insert(
        "campaigns/ascmearc/scenarios/later.toml",
        "name = \"Later\"\nstart_level = \"wood\"\nstart_date = [1450, 5, 1]\n\
         start_time = \"12:00\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    let w = World::new(content.clone(), "later", Some(1)).expect("world");
    assert!(
        ["bare_tree", "budding_tree"].contains(&terrain(&w, TREE).as_str()),
        "{}",
        terrain(&w, TREE)
    );
    assert!(!w.state.current().is_opaque(w.content(), TREE));
    let def = content.climate().leaves().expect("leaves");
    let h = w.state.time.seconds() / HOUR;
    let shared =
        (IceCurves::default().leaves_to((content.climate(), content.sky()), 1, h)).expect("sums");
    let middle = crate::leaves::phase(shared, def, 0);
    assert_eq!(middle, crate::leaves::Phase::Summer, "{shared:?}");
}

#[test]
fn the_prototypes_are_worked_out_once_a_game_hour() {
    let mut w = world("wood");
    let h = w.state.time.seconds() / HOUR;
    let kept = w.leaf_hour.expect("the hour's leaves");
    assert_eq!(kept.0, h);
    // Within the hour the kept leaves stand, though the sums would move: the next hour's
    // differ, and a turn in this one leaves the kept ones as they were.
    w.leaf_hour = Some((h, crate::leaves::Seen { salt: 7, ..kept.1 }));
    run(&mut w, "wait");
    assert_eq!(w.leaf_hour.map(|(h, s)| (h, s.salt)), Some((h, 7)));
    w.state.time = GameTime::from_seconds((h + 1) * HOUR);
    run(&mut w, "wait");
    let next = w.leaf_hour.expect("the next hour's");
    assert_eq!(
        (next.0, next.1.salt),
        (h + 1, crate::leaves::salt(w.state.seed))
    );
}

#[test]
fn a_tree_seen_takes_its_prototype_s_colour_and_one_remembered_in_another_phase_its_own() {
    let w = world("wood");
    let view = w.perception();
    let t = *w.state.current().terrain.get(TREE).expect("on the level");
    let year = w
        .content()
        .terrain(t)
        .leaves
        .clone()
        .expect("a plant's year");
    let seen = w.seen_leaves().expect("under the open sky");
    assert_eq!(view.leaf_colour(TREE, t), Some(year.colour(seen.at(TREE))));
    // A plant remembered as summer's tree while the year has it bare keeps the tree's colour.
    let summer = year.look(crate::leaves::Phase::Summer);
    assert_eq!(view.leaf_colour(TREE, summer), None);
}

/// The skip from the start of a run of [`CONTENT`] to 2 seconds before the hour its trees go
/// from half-bare to bare: the 72nd of the autumn (12 degree-days of cold at 4 a day).
fn skip_to_the_fall(w: &World) -> String {
    let def = w.content().climate().leaves().expect("leaves").clone();
    let next = GameTime::from_seconds(w.state.time.seconds() + YEAR / 2);
    let start = crate::leaves::year_start(next.seconds(), w.content().sky());
    let autumn = crate::leaves::autumn_from(start, w.content().sky(), &def);
    let at = autumn + 72 * HOUR - 2;
    format!("skip:{}s", at - w.state.time.seconds())
}

#[test]
fn a_rest_stopped_partway_leaves_the_trees_of_its_hour() {
    let mut w = world("glade");
    let skip = skip_to_the_fall(&w);
    run(&mut w, &skip);
    assert_eq!(terrain(&w, TREE), "half_bare_tree");
    // The kobold comes close soon into a long rest and stops it: the hour has turned, and the
    // trees with it, though the rest was to go on for hours.
    let before = w.state.time;
    w.apply(&Action::Rest(Rest::For(crate::time::Duration::hours(6))));
    let after = w.state.time;
    let said = crate::test_support::said(&w);
    assert!(said.iter().any(|l| l.contains("comes close")), "{said:?}");
    assert!(
        after.since(before) < crate::time::Duration::hours(1),
        "it was stopped"
    );
    assert!(
        after.seconds() / HOUR > before.seconds() / HOUR,
        "a new hour"
    );
    assert_eq!(terrain(&w, TREE), "bare_tree");
    assert_eq!(w.leaf_hour.map(|(h, _)| h), Some(after.seconds() / HOUR));
    assert!(!w.state.current().is_opaque(w.content(), TREE));
}

#[test]
fn a_rest_across_the_leaves_fall_replays() {
    let mut w = world("glade");
    let mut replay = Replay::new(&w);
    let text = format!("{} rest:6h wait rest:2h", skip_to_the_fall(&w));
    for action in parse_actions(&text).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

/// The sums at `time` in the run with `seed` under the shared climate (no campaign's
/// overrides), reckoned from the year's start.
fn sums_at(seed: u64, time: GameTime, content: &Content) -> Sums {
    let Some(def) = content.climate().leaves() else {
        return Sums::default();
    };
    let start = year_start(time.seconds(), content.sky());
    let autumn = autumn_from(start, content.sky(), def);
    advance(
        Sums::default(),
        start / HOUR + 1..=time.seconds() / HOUR,
        seed,
        content.climate(),
        autumn,
    )
}
