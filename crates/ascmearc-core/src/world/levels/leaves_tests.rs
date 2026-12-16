//! The leaves on the levels (`world/levels/leaves.rs`; the model `crate::leaves`): the plants
//! shown in their phase, sight through a bare wood, the sums kept up with the clock, and the
//! plants underground left as they are.

use crate::content::{Content, ContentFiles};
use crate::geom::Pos;
use crate::leaves::sums_at;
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
    // Four days after midwinter (noon of Deepwinter 21): bare.
    let start = "hp = 100\nstart_date = [1444, 12, 25]\nstart_time = \"12:00\"\n";
    for level in ["wood", "cellar"] {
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
    let ruska = ["yellow_tree", "orange_tree", "red_tree"];
    assert!(
        ruska.contains(&terrain(&w, TREE).as_str()),
        "{}",
        terrain(&w, TREE)
    );
    // Three days in: 12, the last are down.
    later(&mut w, 2);
    assert_eq!(terrain(&w, TREE), "bare_tree");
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
    let middle = crate::leaves::phase(shared, def, crate::leaves::LATENESS / 2);
    assert_eq!(middle, crate::leaves::Phase::Summer, "{shared:?}");
}
