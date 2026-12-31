//! The Ascmearc's overworld: the campaign and its map, its
//! regions, the start on Beorggeat (the way out, which ends the run) with its arrival line, the town five
//! road cells south, the hidden entrances (nothing of them reaches perception before a reveal), the
//! rivers crossed only at the bridges and the fords, every place reached on foot and none crowding another, the castle, and the endings and epilogues.

use crate::content::{LevelTemplate, SURFACE};
use crate::dump::{self, Layer};
use crate::test_support::{
    QUIET as CONTENT, leads_to, quiet, refused, replays_and_saves, run as act, stand_and_look,
    texts,
};
use crate::weather::Weather;
use crate::world::*;

const PASS: Pos = Pos::new(22, 4);
const TOWN: Pos = Pos::new(22, 10);
const BARROW: Pos = Pos::new(41, 20);
/// Lytelscræf, the starter cave: two cells from the pass, in sight of the start.
const CAVE: Pos = Pos::new(21, 6);
const FENNMYNSTER: Pos = Pos::new(33, 57);
/// Heretogaburg, the last duke's seat: on its island in Grægsæ, far to the south.
const CASTLE: Pos = Pos::new(35, 102);
const FYRDELF: Pos = Pos::new(41, 80);

fn overworld() -> &'static LevelTemplate {
    CONTENT
        .overworld_of("ascmearc")
        .expect("the Ascmearc's overworld")
}

fn terrain_at(at: Pos) -> &'static str {
    &CONTENT.terrain(overworld().terrain[at]).id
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
    let w = quiet("ascmearc");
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
        "The pass opens on the Ascmearc. Far to the south, Fyrbeorg smokes. Somewhere beyond \
         it the last duke keeps his ring."
    );
    let place = w.perception().place(PASS).expect("Beorggeat is named");
    assert_eq!(place.name, "Beorggeat");
    assert_eq!(
        place.note.as_deref(),
        Some("The way you came, and the way out. Snow lies on it, but it can be crossed.")
    );
    // The starter cave is in sight from the first turn.
    assert!(w.perception().is_visible(CAVE));
    assert_eq!(leads_to(&w, CAVE).as_deref(), Some("Lytelscræf"));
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
        [PASS.step(Dir::S)],
        "the only way on is the road south"
    );
    let mut w = quiet("ascmearc");
    act(&mut w, "move:N move:NW move:NE");
    // `<` on it is leaving (`depart`), never a level behind it: `ending_tests` below; `>` comes
    // down onto the pass on the walk (`walk_live_tests.rs`).
    assert_eq!(w.player_pos(), PASS);
}

#[test]
fn the_town_lies_five_road_cells_south_of_the_pass() {
    for y in PASS.y + 1..TOWN.y {
        assert_eq!(terrain_at(Pos::new(PASS.x, y)), "road", "row {y}");
    }
    assert_eq!(terrain_at(TOWN), "town");
    let mut w = quiet("ascmearc");
    act(&mut w, "move:S*6");
    assert_eq!(w.player_pos(), TOWN);
    // Said on arriving; the early snow slows the walk, so weather news may follow it.
    assert!(
        texts(&w)
            .iter()
            .any(|t| t == "The way into Cēaptūn is here.")
    );
    assert_eq!(leads_to(&w, TOWN).as_deref(), Some("Cēaptūn"));
    // It leads into the town, its square of the walk (`ceaptun_tests`).
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, crate::content::SURFACE);
}

/// The overworld's cells reached on foot from `from`, never stepping onto terrain `except`.
fn reached(from: Pos, except: &[&str]) -> Vec<Pos> {
    let map = &overworld().terrain;
    let on = |p: Pos| {
        let t = CONTENT.terrain(map[p]);
        t.walkable && !except.contains(&t.id.as_str())
    };
    let seen = ascmearc_floors::search::reach(map.width(), map.height(), [from], on);
    seen.iter().filter(|(_, s)| **s).map(|(p, _)| p).collect()
}

/// Every way in, hidden or not, leads to the place it is named for, a branch at its entrance
/// or first floor;
/// a steading into its own square.
#[test]
fn every_way_in_leads_to_the_place_it_is_named_for() {
    let map = overworld();
    let open = (map.stairs.iter()).map(|s| {
        let name = s.name.as_ref().expect("a name");
        let name = crate::messages::english_arg(&CONTENT, name, "bare");
        (s.pos, name, s.to.as_deref())
    });
    let hidden = (map.hidden.iter()).map(|(p, h)| (*p, h.name.clone(), h.to.as_deref()));
    let mut places = BTreeSet::new();
    for (at, name, to) in open.chain(hidden) {
        let to = to.unwrap_or_else(|| panic!("{name} leads nowhere"));
        if to != crate::content::local_area_id(at) {
            let branch = (CONTENT.dungeons()).find(|d| d.first_id() == to);
            let level = CONTENT.level(to).map(|l| &l.name);
            let place = branch.map(|b| &b.name).or(level);
            assert_eq!(place, Some(&name), "{to}");
        }
        assert!(places.insert(name), "one way into each");
    }
    for needed in [
        "Cēaptūn",
        "Cealdhlāw",
        "Fennmynster",
        "Fyrdelf",
        "Heretogaburg",
    ] {
        assert!(places.contains(needed), "{needed}");
    }
}

#[test]
fn the_rivers_are_crossed_only_at_the_bridges_and_the_fords() {
    let walkable = (overworld().terrain.cells().iter())
        .filter(|t| CONTENT.terrain(**t).walkable)
        .count();
    assert_eq!(reached(PASS, &[]).len(), walkable, "all the land is one");
    let dry = reached(TOWN, &["bridge", "ford"]);
    for beyond in [BARROW, FENNMYNSTER, FYRDELF, CASTLE] {
        assert!(!dry.contains(&beyond), "{beyond} lies over a river");
    }
    assert!(dry.contains(&PASS), "the pass is on this side");
}

/// Every place of the map: its name, its cell, and whether its entrance is hidden.
fn places() -> Vec<(String, Pos)> {
    let map = overworld();
    let open = (map.stairs.iter()).map(|s| {
        let name = s.name.as_ref().expect("a name");
        (crate::messages::english_arg(&CONTENT, name, "bare"), s.pos)
    });
    let hidden = (map.hidden.iter()).map(|(p, h)| (h.name.clone(), *p));
    open.chain(hidden).collect()
}

#[test]
fn every_place_and_every_road_is_reached_on_foot_from_the_pass() {
    let on_foot: BTreeSet<Pos> = reached(PASS, &[]).into_iter().collect();
    let places = places();
    assert!(places.len() > 20, "{} places", places.len());
    for (name, at) in places {
        assert!(on_foot.contains(&at), "{name} at {at}");
    }
    let ways = ["road", "bridge", "ford", "steading", "town", "village"];
    for (at, _) in overworld().terrain.iter() {
        if ways.contains(&terrain_at(at)) {
            assert!(on_foot.contains(&at), "{} at {at}", terrain_at(at));
        }
    }
}

/// Six cells or more lie between any two places, so that each has land of its own; those that
/// lie closer are meant to (the map's comment says which and why).
#[test]
fn no_place_crowds_another_but_those_meant_to() {
    let meant = [
        ("Beorggeat", "Lytelscræf"),
        ("Cēaptūn", "Lytelscræf"),
        ("Cēaptūn", "Līctūn"),
        ("Fyrdelf", "Ūtgang"),
    ];
    let places = places();
    for (i, (a, at)) in places.iter().enumerate() {
        for (b, to) in &places[i + 1..] {
            let pair = |(x, y): &(&str, &str)| (a == x && b == y) || (a == y && b == x);
            if !meant.iter().any(pair) {
                let apart = (at.x - to.x).abs().max((at.y - to.y).abs());
                assert!(apart >= 6, "{a} at {at} and {b} at {to}: {apart} cells");
            }
        }
    }
}

/// The start, the player two cells north of the hidden Fennmynster, which they see.
fn near_fennmynster() -> World {
    let mut w = quiet("ascmearc");
    stand_and_look(&mut w, FENNMYNSTER.step(Dir::N).step(Dir::N));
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
    assert_eq!(leads_to(&w, FENNMYNSTER).as_deref(), Some("Fennmynster"));
}

#[test]
fn revealed_descending_on_it_enters_its_branchs_first_floor() {
    let mut w = quiet("ascmearc");
    act(&mut w, "reveal:fennmynster");
    stand_and_look(&mut w, FENNMYNSTER);
    act(&mut w, "descend");
    assert_eq!(w.state.here().id, "fennmynster:1");
}

#[test]
fn a_run_of_the_ascmearc_replays_and_saves() {
    replays_and_saves(quiet("ascmearc"), "move:S*9 wait reveal:fyrdelf");
}

#[test]
fn a_note_needs_a_name() {
    refused(&[(
        "campaigns/ascmearc/levels/ascmearc.toml",
        "name = \"Beorggeat\", ",
        "",
        "a `note` needs a `name`",
    )]);
}

#[test]
fn the_dukes_castle_is_open_from_the_start_into_its_first_floor() {
    let mut w = quiet("ascmearc");
    stand_and_look(&mut w, CASTLE);
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.state.here().id, "heretogaburg:1");
    // Outside its walls, though no step on the map says from which side.
    let level = w.state.current();
    assert!(!level.roofed_at(&w.content, w.player_pos()));
}

#[test]
fn the_duke_keeps_his_hall_on_the_castles_last_floor() {
    let mut w = quiet("ascmearc");
    let branch = CONTENT
        .dungeon("heretogaburg")
        .expect("the castle's branch");
    let last = branch.level_id(branch.depth);
    w.travel(&last, None).expect("its last floor");
    let duke = CONTENT.creature_id("last_duke").expect("the duke");
    assert!((w.state.actors.values()).any(|a| a.creature == duke));
}

/// Heretogaburg climbs: the gate floor's way on is a `<` that climbs.
#[test]
fn heretogaburgs_gate_floor_climbs_to_the_next() {
    let mut w = quiet("ascmearc");
    stand_and_look(&mut w, CASTLE);
    act(&mut w, "descend");
    let up = (w.state.current().stairs())
        .find(|s| s.to.as_deref() == Some("heretogaburg:2"))
        .map(|s| s.pos)
        .expect("a way up");
    stand_and_look(&mut w, up);
    // Arriving at the castle's danger brings a level-up, which holds the actions that follow.
    act(&mut w, "levelup:auto ascend");
    assert_eq!(w.state.here().id, "heretogaburg:2");
    let said = texts(&w);
    assert!(
        said.iter().any(|t| t.contains("You climb the stairs")),
        "{said:?}"
    );
}

/// The player on Heretogaburg's floor `depth`, perceiving it.
fn on_castle_floor(depth: u32) -> World {
    let mut w = quiet("ascmearc");
    w.travel(&format!("heretogaburg:{depth}"), None)
        .expect("the floor");
    w.perceive(&mut Vec::new());
    w
}

#[test]
fn heretogaburgs_floor_below_the_roof_has_the_lands_weather() {
    let depth = CONTENT.dungeon("heretogaburg").expect("the castle").depth;
    let on = |floor| on_castle_floor(floor).perception().weather();
    assert_eq!((on(depth - 1), on(1)), (on(1), Some(Weather::Clear)));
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
    let mut w = quiet("ascmearc");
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
    let mut w = quiet("ascmearc");
    act(&mut w, "move:S");
    assert!(w.ending_here().is_empty());
}

#[test]
fn departing_ends_the_run_with_the_best_row_met() {
    let mut w = quiet("ascmearc");
    act(&mut w, "wish:unique:ducal_ring depart");
    assert_eq!(w.ending().map(|e| e.id.as_str()), Some("the_ring_in_exile"));
}

/// No bargain of the old altars bars the way to the victory.
#[test]
fn the_run_is_won_under_every_bargain() {
    let book = CONTENT.talents();
    let bargains = (book.iter()).filter(|(_, t)| book.tree(t.tree).id == "bargain");
    let mut won = 0;
    for (_, bargain) in bargains {
        let mut w = quiet("ascmearc");
        act(&mut w, &format!("gift:{}", bargain.id));
        act(&mut w, "wish:unique:ducal_ring depart");
        let ending = w.ending().map(|e| e.id.as_str());
        assert_eq!(ending, Some("the_ring_in_exile"), "{}", bargain.id);
        won += 1;
    }
    assert!(won > 0);
}

#[test]
fn departing_ends_the_run_alive() {
    let mut w = quiet("ascmearc");
    act(&mut w, "depart");
    assert!(w.run_over() && w.death().is_none());
}

#[test]
fn every_epilogue_chapter_tells_something_for_each_beorggeat_row() {
    // Each chapter keeps a line that asks nothing but the way out (or nothing at all), so whoever
    // leaves by any row is told every chapter (design §7.3).
    let chapters: Vec<_> = CONTENT.view("ascmearc").epilogue().collect();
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
                    && !d.doomed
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
        crate::test_support::builtin(),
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
    let told = crate::background::retell_epilogue(w.view(), c, &ending.told);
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
            "human,commoner",
            10,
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
            "halfling,thief",
            2,
            true,
            false,
            "the_ring_in_exile",
            [
                "You went over Beorggeat by night with the ring under your shirt, and far behind \
                 you, in a dark hall in the south, something knew it.",
                "The duke's servants came for you at last, in a lowland inn, on a night of rain. \
                 You were not in your room. You never are.",
                "There was nobody to tell when you came out of the march, so you told the road \
                 instead, and it did not mind.",
            ],
        ),
        // The duke slain, told to a good paladin who served the pretender.
        (
            "human,paladin",
            29,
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
