//! The Ascmearc's overworld (#332; docs/design/campaign.md §5): the campaign and its map, its
//! regions, the start on Beorggeat (the way out, which ends the run) with its arrival line, the town five
//! road cells east, the named locations, the two hidden entrances (nothing of them reaches
//! perception before a reveal), the rivers crossed only at the bridge and the ford, the travel
//! budget, and the legend's `name` and `note`.

use crate::action::parse_actions;
use crate::content::{ContentFiles, LevelTemplate};
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::test_support::{run as act, texts};
use crate::weather::Weather;
use crate::world::*;
use std::collections::BinaryHeap;
use std::sync::LazyLock;

const LEVEL: &str = include_str!("../../../../../assets/campaigns/ascmearc/levels/ascmearc.toml");
const PASS: Pos = Pos::new(12, 28);
const TOWN: Pos = Pos::new(18, 28);
const BARROW: Pos = Pos::new(34, 25);
/// Holtwīc, the village at the north road's end (#1140).
const VILLAGE: Pos = Pos::new(18, 17);
/// Ælfhām's fairy mound, hidden in the wood beside the village (#1140; `holtwic_tests`).
const MOUND: Pos = Pos::new(25, 13);
/// Drȳtorr, Master Ordgar's tower, hidden in the wood north-west of the mound (#1784).
const DRYTORR: Pos = Pos::new(19, 11);
/// Wedertorr, Mistress Ælfswīð's tower, hidden on Hlāwdūn (#1786).
const WEDERTORR: Pos = Pos::new(42, 23);
/// Steorratorr, Master Sigeric's tower, hidden on the plain by the grey sea (#1787).
const STEORRATORR: Pos = Pos::new(103, 40);
/// Lytelscræf, the starter cave (#792): two cells from the pass, in sight of the start.
const CAVE: Pos = Pos::new(14, 27);
/// Līctūn, Cēaptūn's churchyard (#1258): beside the south road, four cells out of town.
const YARD: Pos = Pos::new(19, 32);
/// Grundlēas, the endless branch (#1010): open to anyone, far from the pass.
const GROUNDLESS: Pos = Pos::new(52, 52);
/// Dēopgang's way in, the south-west corner against Grægweall (#1434).
const DEOPGANG: Pos = Pos::new(18, 57);
const FENNMYNSTER: Pos = Pos::new(70, 48);
/// Heretogaburg, the last duke's seat (#2715): on its island in Grægsæ, the south-east corner.
const CASTLE: Pos = Pos::new(113, 56);
const FYRDELF: Pos = Pos::new(97, 21);
/// The four steadings, lone farms on the reserved farm sites (#2706): Hwætestede, Æppelstede,
/// Berewīc, Ēastede.
const STEADINGS: [(&str, Pos); 4] = [
    ("Hwætestede", Pos::new(12, 19)),
    ("Æppelstede", Pos::new(30, 36)),
    ("Berewīc", Pos::new(52, 29)),
    ("Ēastede", Pos::new(46, 44)),
];
/// The four lairs of the wanted (the guild design §8), hidden on reserved sites.
const LAIRS: [(&str, Pos); 4] = [
    ("wyrtholm", Pos::new(88, 46)),
    ("wulfeshol", Pos::new(18, 49)),
    ("banfeld", Pos::new(42, 31)),
    ("brocenburg", Pos::new(66, 12)),
];

/// Built-in content with nobody hungering (the journeys here take days).
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    Arc::new(Content::load(&files).expect("builtin content"))
});

fn overworld() -> &'static LevelTemplate {
    CONTENT
        .overworld_of("ascmearc")
        .expect("the Ascmearc's overworld")
}

fn start() -> World {
    World::new(CONTENT.clone(), "ascmearc", None).expect("a run of the Ascmearc")
}

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

fn terrain_at(at: Pos) -> &'static str {
    &CONTENT.terrain(overworld().terrain[at]).id
}

/// The quickest journey from `from` to every cell, in seconds at normal speed, without
/// stepping onto terrain `except` (the overworld's map steps; 8 directions).
fn journeys(from: Pos, except: &[&str]) -> BTreeMap<Pos, u64> {
    let map = &overworld().terrain;
    let seconds = |p: Pos| {
        let t = CONTENT.terrain(map[p]);
        (t.walkable && !except.contains(&t.id.as_str())).then_some(t.map_step?.as_seconds())
    };
    let mut best = BTreeMap::from([(from, 0)]);
    let mut queue = BinaryHeap::from([(std::cmp::Reverse(0u64), from)]);
    while let Some((std::cmp::Reverse(d), p)) = queue.pop() {
        if best.get(&p).is_some_and(|b| *b < d) {
            continue;
        }
        for dir in Dir::ALL {
            let n = p.step(dir);
            let Some(m) = map.in_bounds(n).then(|| seconds(n)).flatten() else {
                continue;
            };
            if best.get(&n).is_none_or(|b| *b > d + m) {
                best.insert(n, d + m);
                queue.push((std::cmp::Reverse(d + m), n));
            }
        }
    }
    best
}

#[test]
fn the_ascmearc_overworld_is_about_a_third_mountains_and_sea() {
    let map = overworld();
    let walkable = (map.terrain.cells().iter())
        .filter(|t| CONTENT.terrain(**t).walkable)
        .count();
    assert!(
        (4_500..=5_500).contains(&walkable),
        "about a third mountains and sea: {walkable} walkable cells"
    );
}

#[test]
fn every_walkable_cell_has_a_region_and_every_region_land() {
    let map = overworld();
    let mut used = BTreeSet::new();
    for y in 0..map.terrain.height() {
        for x in 0..map.terrain.width() {
            let p = Pos::new(x, y);
            if CONTENT.terrain(map.terrain[p]).walkable {
                used.insert(
                    map.region_at(p)
                        .unwrap_or_else(|| panic!("{p} has no region")),
                );
            }
        }
    }
    let names: BTreeSet<&str> = map.regions.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(used, names, "every region names some land");
}

#[test]
fn a_run_starts_on_beorggeat_with_its_arrival_line() {
    let w = start();
    assert_eq!(w.player_pos(), PASS);
    assert_eq!(w.perception().level_id(), "ascmearc");
    assert_eq!(terrain_at(PASS), "mountain_pass");
    assert_eq!(w.perception().region(), Some("Grægweall"));
    let lines = texts(&w);
    assert!(
        lines[0].starts_with("Welcome to the Ascmearc."),
        "{lines:?}"
    );
    assert_eq!(
        lines[1],
        "The pass opens on the Ascmearc. Far to the east, Fyrbeorg smokes. Somewhere in the \
         south-east the last duke keeps his ring."
    );
    let place = w.perception().place(PASS).expect("Beorggeat is named");
    assert_eq!(place.name, "Beorggeat");
    assert_eq!(
        place.note.as_deref(),
        Some("The way you came, and the way out. Snow lies on it, but it can be crossed.")
    );
    // The starter cave is in sight from the first turn (#792).
    assert!(w.perception().is_visible(CAVE));
    assert_eq!(
        crate::test_support::leads_to(&w, CAVE).as_deref(),
        Some("Lytelscræf")
    );
}

#[test]
fn beorggeat_leads_nowhere_but_out_of_the_march() {
    let map = overworld();
    assert!(map.stairs.iter().all(|s| s.pos != PASS), "no way out");
    let open: Vec<Pos> = (Dir::ALL.iter())
        .map(|d| PASS.step(*d))
        .filter(|p| CONTENT.terrain(map.terrain[*p]).walkable)
        .collect();
    assert_eq!(
        open,
        [PASS.step(Dir::E)],
        "the only way on is the road east"
    );
    let mut w = start();
    act(&mut w, "move:W move:NW move:SW");
    // `<` on it is leaving (`depart`), never a level behind it: `ending_tests` below; `>` comes
    // down onto the pass on the walk (`walk_live_tests.rs`).
    assert_eq!(w.player_pos(), PASS);
}

#[test]
fn the_town_lies_five_road_cells_east_of_the_pass() {
    for x in PASS.x + 1..TOWN.x {
        assert_eq!(terrain_at(Pos::new(x, PASS.y)), "road", "({x}, 28)");
    }
    assert_eq!(terrain_at(TOWN), "town");
    let mut w = start();
    act(&mut w, "move:E*6");
    assert_eq!(w.player_pos(), TOWN);
    // Said on arriving; the early snow slows the walk, so weather news may follow it.
    assert!(
        texts(&w)
            .iter()
            .any(|t| t == "The way into Cēaptūn is here.")
    );
    assert_eq!(
        crate::test_support::leads_to(&w, TOWN).as_deref(),
        Some("Cēaptūn")
    );
    // It leads into the town, its square of the walk (#336; `ceaptun_tests`).
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, crate::content::SURFACE);
}

#[test]
fn the_locations_are_named_and_six_cells_apart() {
    let map = overworld();
    let named: BTreeMap<Pos, (&str, String)> = (map.stairs.iter())
        .map(|s| {
            let terrain = CONTENT.terrain(map.terrain[s.pos]).id.as_str();
            let name = s.name.as_ref().expect("a name");
            let name = crate::messages::english_arg(&CONTENT, name, "bare");
            (s.pos, (terrain, name))
        })
        .collect();
    let mut expected = BTreeMap::from([
        (CAVE, ("cave_mouth", "Lytelscræf".to_string())),
        (BARROW, ("barrow", "Cealdhlāw".to_string())),
        (DEOPGANG, ("dungeon_entrance", "Dēopgang".to_string())),
        (GROUNDLESS, ("dungeon_entrance", "Grundlēas".to_string())),
        (CASTLE, ("dungeon_entrance", "Heretogaburg".to_string())),
        (TOWN, ("town", "Cēaptūn".to_string())),
        (YARD, ("graveyard", "Līctūn".to_string())),
        (VILLAGE, ("town", "Holtwīc".to_string())),
    ]);
    for (name, at) in STEADINGS {
        expected.insert(at, ("steading", name.to_string()));
    }
    assert_eq!(named, expected);
    assert_eq!(GROUNDLESS.chebyshev(PASS), 40, "not near the start");
    let (at, fen) = CONTENT
        .hidden_location("ascmearc", "fennmynster")
        .expect("Fennmynster");
    assert_eq!((at, terrain_at(at)), (FENNMYNSTER, "swamp"));
    assert_eq!(
        (CONTENT.terrain(fen.terrain).id.as_str(), fen.name.as_str()),
        ("dungeon_entrance", "Fennmynster")
    );
    let (at, fyr) = CONTENT
        .hidden_location("ascmearc", "fyrdelf")
        .expect("Fyrdelf");
    assert_eq!((at, terrain_at(at)), (FYRDELF, "hills"));
    assert_eq!(
        (CONTENT.terrain(fyr.terrain).id.as_str(), fyr.name.as_str()),
        ("mine", "Fyrdelf")
    );
    let mut all = vec![
        PASS,
        TOWN,
        BARROW,
        CASTLE,
        FENNMYNSTER,
        FYRDELF,
        VILLAGE,
        MOUND,
        DRYTORR,
        WEDERTORR,
        STEORRATORR,
    ];
    for (id, at) in LAIRS {
        let (pos, _) = CONTENT.hidden_location("ascmearc", id).expect(id);
        assert_eq!(pos, at, "{id}");
        all.push(at);
    }
    all.extend(STEADINGS.map(|(_, at)| at));
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert!(a.chebyshev(*b) >= 6, "{a} and {b} are too close");
        }
    }
    // The starter cave is the one put close on purpose: two cells from the pass, so the player
    // sees it on their first look round, and clear of every other place.
    assert_eq!(PASS.chebyshev(CAVE), 2);
    for at in &all[1..] {
        assert!(at.chebyshev(CAVE) >= 4, "{at} is too close to the cave");
    }
    // The churchyard is the other (#1258): four cells down the south road from the town, and
    // farther from every other place.
    assert_eq!(YARD.chebyshev(TOWN), 4);
    for at in all.iter().chain([&CAVE]).filter(|at| **at != TOWN) {
        assert!(
            at.chebyshev(YARD) >= 5,
            "{at} is too close to the churchyard"
        );
    }
    // No road leads to a hidden dungeon.
    for hidden in [FENNMYNSTER, FYRDELF, DRYTORR, WEDERTORR, STEORRATORR]
        .into_iter()
        .chain(LAIRS.map(|(_, at)| at))
    {
        for d in Dir::ALL {
            assert_ne!(terrain_at(hidden.step(d)), "road", "a road beside {hidden}");
        }
    }
}

#[test]
fn the_rivers_are_crossed_only_at_the_bridge_and_the_ford() {
    let all = journeys(PASS, &[]);
    let walkable = (overworld().terrain.cells().iter())
        .filter(|t| CONTENT.terrain(**t).walkable)
        .count();
    assert_eq!(all.len(), walkable, "all the land is one");
    let dry = journeys(TOWN, &["bridge", "ford"]);
    for beyond in [FENNMYNSTER, FYRDELF, Pos::new(62, 43), Pos::new(94, 28)] {
        assert!(!dry.contains_key(&beyond), "{beyond} lies over a river");
    }
    assert!(dry.contains_key(&BARROW), "the barrow is on this side");
}

/// The travel budget at the map's pace (docs/design/continuous-world.md §9.7): the pass, six
/// squares by road, within two hours; the barrow within half a day; the farthest of the first three
/// dungeons within a day.
#[test]
fn the_travel_budget_matches_the_design() {
    let from_town = journeys(TOWN, &[]);
    let hours = |p: Pos| from_town[&p] as f64 / 3600.0;
    assert!(
        (1.0..=2.0).contains(&hours(PASS)),
        "the pass within two hours: {}",
        hours(PASS)
    );
    assert!(
        (3.0..6.0).contains(&hours(BARROW)),
        "the barrow within half a day: {}",
        hours(BARROW)
    );
    for far in [FENNMYNSTER, FYRDELF] {
        assert!(
            (12.0..24.0).contains(&hours(far)),
            "{far}: within a day: {}",
            hours(far)
        );
    }
}

/// The start, the player two cells north of the hidden Fennmynster, which they see.
fn near_fennmynster() -> World {
    let mut w = start();
    put_player(&mut w, FENNMYNSTER.step(Dir::N).step(Dir::N));
    assert!(w.perception().is_visible(FENNMYNSTER), "the premise");
    w
}

#[test]
fn a_hidden_dungeon_is_seen_as_the_ground_it_stands_on() {
    let w = near_fennmynster();
    let swamp = CONTENT.terrain(CONTENT.terrain_id("swamp").unwrap()).glyph;
    let rows = dump::layer_rows(&w, Layer::View);
    let seen = rows[FENNMYNSTER.y as usize]
        .chars()
        .nth(FENNMYNSTER.x as usize);
    assert_eq!(seen, Some(swamp));
}

#[test]
fn no_hidden_dungeon_is_named_in_the_dumps() {
    let w = near_fennmynster();
    let json = dump::json(&w, &[Layer::View, Layer::Memory, Layer::Locations], false).to_string();
    let text = (dump::layer_rows(&w, Layer::Locations)).join("\n");
    for leak in [
        "ennmynster",
        "yrdelf",
        "yrtholm",
        "ulfeshol",
        "nfeld",
        "rocenburg",
        "lfhām",
    ] {
        assert!(!json.contains(leak), "{leak} in the JSON dump");
        assert!(!text.contains(leak), "{leak} in the locations");
    }
}

#[test]
fn a_hidden_dungeon_leads_nowhere() {
    let w = near_fennmynster();
    assert_eq!(w.perception().leads_to(FENNMYNSTER), None);
}

#[test]
fn revealed_a_hidden_dungeon_leads_to_it() {
    let mut w = near_fennmynster();
    act(&mut w, "reveal:fennmynster");
    assert_eq!(
        crate::test_support::leads_to(&w, FENNMYNSTER).as_deref(),
        Some("Fennmynster")
    );
}

#[test]
fn revealed_descending_on_it_enters_its_branchs_first_floor() {
    let mut w = start();
    act(&mut w, "reveal:fennmynster");
    put_player(&mut w, FENNMYNSTER);
    act(&mut w, "descend");
    assert_eq!(w.perception().level_id(), "fennmynster:1");
}

#[test]
fn a_run_of_the_ascmearc_replays_exactly() {
    let mut w = start();
    let mut replay = Replay::new(&w);
    for action in parse_actions("move:E*6 move:S*3 wait reveal:fyrdelf").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

#[test]
fn the_legend_names_places_and_a_note_needs_a_name() {
    let pass = r#""P" = { terrain = "mountain_pass", spawn = "player", name = "Beorggeat", note = "The way you came, and the way out. Snow lies on it, but it can be crossed." }"#;
    assert!(LEVEL.contains(pass), "the pass's legend line");
    let with = |line: &str| {
        let mut files = ContentFiles::builtin();
        files.insert(
            "campaigns/ascmearc/levels/ascmearc.toml",
            &LEVEL.replace(pass, line),
        );
        Content::load(&files).expect_err("refused").to_string()
    };
    let line = r#""P" = { terrain = "mountain_pass", spawn = "player", note = "A note." }"#;
    let error = with(line);
    assert!(error.contains("a `note` needs a `name`"), "{line}: {error}");
}

#[test]
fn the_dukes_castle_is_open_from_the_start_into_its_first_floor() {
    let mut w = start();
    put_player(&mut w, CASTLE);
    act(&mut w, "descend");
    assert_eq!(w.perception().level_id(), "heretogaburg:1");
}

#[test]
fn the_duke_keeps_his_hall_on_the_castles_last_floor() {
    let mut w = start();
    let branch = CONTENT
        .dungeon("heretogaburg")
        .expect("the castle's branch");
    let last = branch.level_id(branch.depth);
    w.travel(&last, None).expect("its last floor");
    let duke = CONTENT.creature_id("last_duke").expect("the duke");
    assert!((w.state.actors.values()).any(|a| a.level == last && a.creature == duke));
}

/// Heretogaburg climbs (#2695): the gate floor's way on is a `<` that climbs.
#[test]
fn heretogaburgs_gate_floor_climbs_to_the_next() {
    let mut w = start();
    put_player(&mut w, CASTLE);
    act(&mut w, "descend");
    let up = (w.state.current().record.stairs.iter())
        .find(|s| s.to.as_deref() == Some("heretogaburg:2"))
        .map(|s| s.pos)
        .expect("a way up");
    put_player(&mut w, up);
    // Arriving at the castle's danger brings a level-up, which holds the actions that follow.
    act(&mut w, "levelup:auto ascend");
    assert_eq!(w.perception().level_id(), "heretogaburg:2");
    let said = texts(&w);
    assert!(
        said.iter().any(|t| t.contains("You climb the stairs")),
        "{said:?}"
    );
}

/// The player on Heretogaburg's floor `depth`, perceiving it.
fn on_castle_floor(depth: u32) -> World {
    let mut w = start();
    w.travel(&format!("heretogaburg:{depth}"), None)
        .expect("the floor");
    w.perceive(&mut Vec::new());
    w
}

#[test]
fn heretogaburgs_floor_below_the_roof_has_no_weather() {
    let depth = CONTENT.dungeon("heretogaburg").expect("the castle").depth;
    assert_eq!(on_castle_floor(depth - 1).perception().weather(), None);
}

#[test]
fn heretogaburgs_roof_has_its_roof_weather() {
    let castle = CONTENT.dungeon("heretogaburg").expect("the castle");
    assert!(
        castle.roof_weather.is_some(),
        "the fixture has a roof weather"
    );
    assert_eq!(
        on_castle_floor(castle.depth).perception().weather(),
        castle.roof_weather
    );
}

#[test]
fn heretogaburgs_roof_stays_in_heavy_rain_as_the_day_goes_on() {
    let depth = CONTENT.dungeon("heretogaburg").expect("the castle").depth;
    let mut w = on_castle_floor(depth);
    act(&mut w, "skip:4h");
    assert_eq!(w.perception().weather(), Some(Weather::HeavyRain));
}

/// The rows Beorggeat offers, best first, with the player on it carrying the ring or not and the
/// duke slain or not.
fn offered(ring: bool, slain: bool) -> Vec<String> {
    let mut w = start();
    if ring {
        act(&mut w, "wish:unique:ducal_ring");
    }
    if slain {
        w.state.quests.slay("last_duke");
    }
    w.perceive(&mut Vec::new());
    assert_eq!(w.player_pos(), PASS);
    w.ending_here().iter().map(|e| e.id.clone()).collect()
}

#[test]
fn without_the_ring_beorggeat_offers_the_road_home() {
    assert_eq!(offered(false, false), ["the_road_home"]);
}

#[test]
fn the_duke_slain_but_no_ring_beorggeat_offers_the_road_home() {
    assert_eq!(offered(false, true), ["the_road_home"]);
}

#[test]
fn with_the_ring_and_the_duke_alive_beorggeat_offers_the_ring_in_exile_first() {
    assert_eq!(offered(true, false), ["the_ring_in_exile", "the_road_home"]);
}

#[test]
fn with_the_ring_and_the_duke_slain_beorggeat_offers_over_beorggeat_first() {
    assert_eq!(offered(true, true), ["over_beorggeat", "the_road_home"]);
}

#[test]
fn off_the_pass_no_ending_is_offered() {
    let mut w = start();
    act(&mut w, "move:E");
    assert!(w.ending_here().is_empty());
}

#[test]
fn departing_ends_the_run_with_the_best_row_met() {
    let mut w = start();
    act(&mut w, "wish:unique:ducal_ring depart");
    assert_eq!(w.ending().map(|e| e.id.as_str()), Some("the_ring_in_exile"));
}

#[test]
fn departing_ends_the_run_alive() {
    let mut w = start();
    act(&mut w, "depart");
    assert!(w.run_over() && w.death().is_none());
}

#[test]
fn every_epilogue_chapter_tells_something_for_each_beorggeat_row() {
    // Each chapter keeps a line that asks nothing but the way out (or nothing at all), so whoever
    // leaves by any row is told every chapter (design §7.3).
    let b = CONTENT.background().expect("stories");
    let chapters: Vec<_> = b.epilogue_for("ascmearc").collect();
    assert_eq!(
        chapters.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["crossing", "after", "remembered"]
    );
    let rows: Vec<_> = (CONTENT.endings().iter())
        .filter(|e| e.campaign == "ascmearc")
        .collect();
    assert_eq!(rows.len(), 3);
    for row in rows {
        for chapter in &chapters {
            assert!(chapter.when.deeds.is_empty(), "{}", chapter.id);
            let plain = chapter.lines.iter().any(|line| {
                let d = &line.when.deeds;
                let rest = crate::content::When {
                    deeds: Default::default(),
                    ..line.when.clone()
                };
                line.weight > 0
                    && rest.is_empty()
                    && d.slain.is_empty()
                    && d.faith.is_empty()
                    && (d.ending.is_empty() || d.ending.contains(&row.id))
                    && d.outcome.is_none_or(|o| o == row.outcome)
            });
            assert!(plain, "{} tells nothing for {}", chapter.id, row.id);
        }
        // The errand's tags are answered by `remembered` whichever way the character leaves.
        let remembered = chapters.iter().find(|c| c.id == "remembered").unwrap();
        for tag in ["pretender", "claimant"] {
            let answered = remembered.lines.iter().any(|line| {
                let d = &line.when.deeds;
                line.weight > 0
                    && line.when.tags == [tag]
                    && d.slain.is_empty()
                    && d.faith.is_empty()
                    && (d.ending.is_empty() || d.ending.contains(&row.id))
                    && d.outcome.is_none_or(|o| o == row.outcome)
            });
            assert!(answered, "nothing answers {tag} for {}", row.id);
        }
    }
}

/// A kitted run of `character` (a chosen one, with a story) on Beorggeat with `seed`, which
/// takes the ring (`ring`), sees the duke slain (`slain`), and departs: the ending's id and its
/// epilogue as the player reads it.
fn departed(character: &str, seed: u64, ring: bool, slain: bool) -> (String, Vec<String>) {
    let spec: crate::character::CharacterSpec = character.parse().expect("a character");
    let mut w = World::start_run(
        crate::test_support::CONTENT.clone(),
        "ascmearc",
        Some(seed),
        Some(&spec),
        Some("Wynn"),
        true,
    )
    .expect("a run");
    if ring {
        act(&mut w, "wish:unique:ducal_ring");
    }
    if slain {
        w.state.quests.slay("last_duke");
    }
    act(&mut w, "depart");
    let ending = w.ending().expect("ended");
    let c = w.state.character.as_ref().expect("a character");
    let told = crate::background::retell_epilogue(&w.content, w.campaign(), c, &ending.told);
    (ending.id.clone(), told)
}

/// A pinned epilogue: the character, the seed, the ring taken, the duke slain, the row, and the
/// three paragraphs.
type Sample = (
    &'static str,
    u64,
    bool,
    bool,
    &'static str,
    [&'static str; 3],
);

#[test]
fn the_epilogue_samples_read_as_written() {
    // A pinned sample per Beorggeat row, as the player reads it: a pool edit that moves a line
    // fails here (read the new epilogue before pinning it).
    let samples: [Sample; 3] = [
        // A loss, told to a pretender's agent.
        (
            "human,male,commoner",
            8,
            false,
            false,
            "the_road_home",
            [
                "You went up over Beorggeat with nothing of the duke's, and the march closed \
                 behind you like a door.",
                "You told the lowland towns you had been in the Ascmearc. Few believed you, and \
                 you did not much care: you had lived, which is more than many who went there \
                 can say.",
                "The man in the good coat wanted his money back. You told him the duke could keep \
                 it, ring and all, and went your way.",
            ],
        ),
        // The exile, told to a callous orphan.
        (
            "halfling,female,thief",
            5,
            true,
            false,
            "the_ring_in_exile",
            [
                "You went over Beorggeat by night with the ring under your shirt, and far behind \
                 you, in a dark hall in the south-east, something knew it.",
                "The duke's servants came for you at last, in a lowland inn, on a night of rain. \
                 You were not in your room. You never are.",
                "There was nobody to tell when you came out of the march, so you told the road \
                 instead, and it did not mind.",
            ],
        ),
        // The duke slain, told to a good paladin who served the pretender.
        (
            "human,female,paladin",
            9,
            true,
            true,
            "over_beorggeat",
            [
                "You crossed Beorggeat with the ring of a fallen line, and its last lord rests at \
                 last behind you.",
                "The towns beyond the mountains heard what you had done, and in time their \
                 council sent the ring back to you with a crown. You were the first duke of \
                 Ascmearc in living memory, and you meant to be a better one.",
                "The one you had served put on the ring and called himself duke. Some days you \
                 were sorry.",
            ],
        ),
    ];
    for (character, seed, ring, slain, row, want) in samples {
        let (ending, told) = departed(character, seed, ring, slain);
        assert_eq!(ending, row, "{character}");
        assert_eq!(told, want, "{character} {seed}");
    }
}
