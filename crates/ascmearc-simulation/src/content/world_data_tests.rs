//! The world's data (`content/world_data.rs`): the surface's levels placed in their chunks, and
//! the load checks (docs/design/continuous-world.md §4).

use super::{Content, ContentFiles, MARGIN, Placed, SurfaceChunk, local_area_id};
use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::mapgen::local::CRAG;
use crate::test_support::{CONTENT, builtin};

const WORLD: &str = "campaigns/ascmearc/data/world.toml";

/// The built-in content with `edit` made to the Ascmearc's `data/world.toml`, and `levels`
/// (path, text) added.
fn edited(edit: impl FnOnce(&str) -> String, levels: &[(&str, &str)]) -> Result<(), String> {
    let mut files = ContentFiles::builtin();
    let text = edit(files.get(WORLD).expect(WORLD));
    files.insert(WORLD, &text);
    for (path, text) in levels {
        files.insert(path, text);
    }
    Content::load(&files).map(|_| ()).map_err(|e| e.to_string())
}

/// What is met by arriving on a level is refused on the surface where no such arrival is told.
#[test]
fn a_quest_never_met_on_the_surface_is_refused() {
    // An explorable square of the map.
    let content = builtin();
    let map = content.overworld_of("ascmearc").expect("the map");
    let square = (0..map.terrain.width())
        .map(|x| local_area_id(Pos::new(x, map.terrain.height() / 2)))
        .find(|id| content.has_level("ascmearc", id))
        .expect("open country");
    for (file, from, to, refusal) in [
        (
            "ysella",
            "level = \"meynbew:4\", at = \"the crystal hollow\"",
            "level = \"ceaptun\", at = \"the altar step\"",
            "lure quest `crystal_guardian` names level `ceaptun`",
        ),
        (
            "hild",
            "target = \"fennmynster:3\"",
            format!("target = \"{square}\"").as_str(),
            format!("unknown level `{square}`").as_str(),
        ),
    ] {
        let path = format!("campaigns/ascmearc/data/quests/{file}.toml");
        let files = ContentFiles::builtin();
        let there = files.get(&path).expect(file).replace(from, to);
        let err = edited(str::to_owned, &[(&path, &there)]).expect_err(refusal);
        assert!(err.contains(refusal), "{err}");
    }
}

/// A castle that climbs is entered over the land, by its gate: one the map leads nowhere to is
/// refused, and one that leaves too little land round its walls for the road. A branch's entrance
/// is held to the same, with room for its rock.
#[test]
fn a_climbing_castle_or_an_entrance_off_the_land_or_too_wide_for_it_is_refused() {
    let files = ContentFiles::builtin();
    let own = "campaigns/ascmearc/data/dungeons/heretogaburg.toml";
    let cave = "campaigns/ascmearc/data/dungeons/lytelscraef.toml";
    let deep = "campaigns/ascmearc/data/dungeons/deopgang.toml";
    let other = "campaigns/ascmearc/data/dungeons/other.toml";
    let most = CHUNK - 2 * (MARGIN + CRAG);
    let wide = format!("[dungeon.entrance]\nsize = [{}, 40]", most + 1);
    let too_wide = format!("a floor on the land is at most {most} × {most}");
    for (of, path, from, to, refusal) in [
        // The map leads to its first floor, not to its entrance.
        (
            deep,
            deep,
            "[dungeon.level]",
            "[dungeon.entrance]\n[dungeon.level]",
            "`[dungeon.entrance]` needs a place on the land",
        ),
        (cave, cave, "[dungeon.entrance]", &wide, &too_wide),
        (
            own,
            other,
            "id = \"heretogaburg\"",
            "id = \"burg\"",
            "`climbs` needs a place on the land",
        ),
        (
            own,
            own,
            "size = [104,",
            "size = [105,",
            "a floor on the land is at most 104 × 104",
        ),
    ] {
        let branch = files.get(of).expect("the branch");
        assert!(branch.contains(from), "{from}");
        let err = edited(str::to_owned, &[(path, &branch.replace(from, to))]);
        let err = err.expect_err(refusal);
        assert!(err.contains(refusal), "{err}");
    }
}

/// A hidden entrance is hidden on the map alone: its square holds it from the start.
#[test]
fn a_hidden_location_that_leads_to_an_entrance_holds_it() {
    let map = CONTENT.overworld_of("ascmearc").expect("a map");
    let entrances = (map.hidden.iter()).filter_map(|(at, h)| Some((at, h.to.as_deref()?)));
    let mut held = 0;
    for (at, to) in entrances.filter(|(_, to)| CONTENT.is_entrance(to)) {
        let holds = CONTENT.placed_at("ascmearc", Chunk::new(at.x, at.y));
        assert!(
            matches!(holds, Some(Placed::Floor(id)) if id == to),
            "{to}: {holds:?}"
        );
        held += 1;
    }
    assert!(held > 0, "no hidden entrance");
}

#[test]
fn an_entrances_map_that_is_none_is_refused() {
    let files = ContentFiles::builtin();
    let path = "campaigns/ascmearc/levels/fennmynster_ruin.toml";
    let own = files.get(path).expect(path);
    for (from, to, why) in [
        (r#"kind = "outdoor""#, "", "is not `outdoor`"),
        (r#"ground = "flagstones""#, "", "names no `ground`"),
        (r#", spawn = "player""#, "", "has no player start"),
        ("offff>", "offfff", "has not one `>`"),
        (
            "[legend]",
            "[legend]\n\">\" = { terrain = \"stairs_down\", to = \"holtwic\" }",
            "without `to`",
        ),
        (
            "map = ",
            "danger = 3\npopulation = [\"rat\"]\nmap = ",
            "is the branch's",
        ),
    ] {
        let text = own.replacen(from, to, 1);
        assert_ne!(text, own, "{from}");
        let err = edited(str::to_owned, &[(path, &text)]).expect_err(why);
        assert!(err.contains(why), "{why}: {err}");
    }
}

#[test]
fn a_world_level_121_columns_wide_is_refused() {
    let map = ".".repeat(121);
    let wide = format!("name = \"Wide\"\nkind = \"outdoor\"\nmap = '''\n{map}\n'''\n");
    let err = edited(
        |t| format!("{t}\n[[surface]]\nlevel = \"wide\"\nchunk = [30, 60]\n"),
        &[("campaigns/ascmearc/levels/wide.toml", &wide)],
    )
    .expect_err("a level wider than a chunk");
    assert!(err.contains("level `wide` is 121 × 1"), "{err}");
}

#[test]
fn two_levels_placed_in_one_chunk_are_refused() {
    // Holtwīc moved into Cēaptūn's square.
    let err = edited(|t| t.replace("chunk = [12, 24]", "chunk = [22, 10]"), &[])
        .expect_err("two levels in one chunk");
    assert!(
        err.contains("chunk (22, 10) holds `ceaptun` already"),
        "{err}"
    );
}

#[test]
fn a_level_placed_away_from_its_location_is_refused() {
    let err = edited(|t| t.replace("chunk = [12, 24]", "chunk = [30, 60]"), &[])
        .expect_err("Holtwīc away from its square");
    assert!(err.contains("`holtwic`"), "{err}");
    assert!(err.contains("(12, 24)"), "{err}");
}

#[test]
fn every_location_square_holds_its_level_or_names_its_entrance() {
    let content = builtin();
    let world = content.world_of("ascmearc").expect("the Ascmearc's world");
    let map = content.overworld_of("ascmearc").expect("its map");
    let stairs = (map.stairs.iter()).filter_map(|s| Some((s.pos, s.to.as_deref()?)));
    let hidden = (map.hidden.iter()).filter_map(|(p, h)| Some((*p, h.to.as_deref()?)));
    for (p, to) in stairs.chain(hidden) {
        let here = world.surface(Chunk::new(p.x, p.y));
        assert!(
            matches!(here, Some(SurfaceChunk::Level(l) | SurfaceChunk::Location(l)) if l == to),
            "{p}: {here:?}, not {to}"
        );
    }
}

#[test]
fn nothing_is_beyond_the_map() {
    let content = builtin();
    let world = content.world_of("ascmearc").expect("the Ascmearc's world");
    let map = content.overworld_of("ascmearc").expect("its map");
    let (w, h) = (map.terrain.width(), map.terrain.height());
    assert!(world.surface(Chunk::new(w - 1, h - 1)).is_some());
    for outside in [Chunk::new(w, 0), Chunk::new(0, h), Chunk::new(-1, 0)] {
        assert_eq!(world.surface(outside), None, "{outside:?}");
    }
}

const HOLTWIC: &str = "campaigns/ascmearc/levels/holtwic.toml";

/// Holtwīc's level file with `edit` made to its map's first row (its north edge).
fn holtwic_north_edge(edit: impl FnOnce(&mut Vec<char>)) -> String {
    let text = ContentFiles::builtin()
        .get(HOLTWIC)
        .expect(HOLTWIC)
        .to_string();
    let start = text.find("map = '''\n").expect("the map") + "map = '''\n".len();
    let end = start + text[start..].find('\n').expect("the first row");
    let mut row: Vec<char> = text[start..end].chars().collect();
    edit(&mut row);
    let row: String = row.into_iter().collect();
    format!("{}{row}{}", &text[..start], &text[end..])
}

#[test]
fn a_placed_level_on_a_road_square_with_no_road_end_is_refused() {
    // Holtwīc's square has a road to the north; its north edge loses its road.
    let level = holtwic_north_edge(|row| {
        for c in row.iter_mut().filter(|c| **c == ',') {
            *c = '.';
        }
    });
    let err = edited(|t| t.to_string(), &[(HOLTWIC, &level)]).expect_err("no road end");
    assert!(err.contains("`holtwic`"), "{err}");
    assert!(err.contains("no road end"), "{err}");
}

#[test]
fn a_run_of_three_dirt_road_cells_on_a_placed_maps_edge_is_refused() {
    let level = holtwic_north_edge(|row| row[39..42].fill(','));
    let err = edited(|t| t.to_string(), &[(HOLTWIC, &level)]).expect_err("a three-cell run");
    assert!(err.contains("`holtwic`"), "{err}");
    assert!(err.contains("3 cells of `dirt_road`"), "{err}");
}

#[test]
fn a_placed_level_without_eight_cells_of_land_round_it_is_refused() {
    // 105 columns: inside a chunk, but leaving 7 cells of land on a side.
    let map = ".".repeat(105);
    let wide = format!("name = \"Wide\"\nkind = \"outdoor\"\nmap = '''\n{map}\n'''\n");
    let err = edited(
        |t| format!("{t}\n[[surface]]\nlevel = \"wide\"\nchunk = [30, 60]\n"),
        &[("campaigns/ascmearc/levels/wide.toml", &wide)],
    )
    .expect_err("a level with too little land round it");
    assert!(err.contains("level `wide` is 105 × 1"), "{err}");
    assert!(err.contains("104 × 104"), "{err}");
}

#[test]
fn a_placed_level_with_water_on_its_edge_is_refused() {
    // Water off Holtwīc's north edge: the land beyond knows nothing of it.
    let level = holtwic_north_edge(|row| row[5] = '~');
    let err = edited(|t| t.to_string(), &[(HOLTWIC, &level)]).expect_err("water on the edge");
    assert!(err.contains("`holtwic`"), "{err}");
    assert!(err.contains("water"), "{err}");
    assert!(err.contains("(5, 0)"), "{err}");
}

#[test]
fn a_placed_levels_watercourse_with_no_way_in_is_refused() {
    // Cēaptūn's race no longer runs in across its south edge: it would rise from nothing.
    const CEAPTUN: &str = "campaigns/ascmearc/levels/ceaptun.toml";
    let text = ContentFiles::builtin()
        .get(CEAPTUN)
        .expect(CEAPTUN)
        .to_string();
    let race = "↑↑TT\n";
    let last = text.rfind(race).expect("the race on the last row");
    let level = format!("{}TTTT\n{}", &text[..last], &text[last + race.len()..]);
    let err = edited(|t| t.to_string(), &[(CEAPTUN, &level)]).expect_err("a race with no way in");
    assert!(err.contains("`ceaptun`"), "{err}");
    assert!(err.contains("0 cells in and 2 out"), "{err}");
}

#[test]
fn a_placed_levels_watercourse_in_and_out_on_one_side_is_refused() {
    // Running water into and out of Holtwīc across its north edge: the fall could feed neither.
    let legend = "[legend]\n\"↑\" = { terrain = \"running_water\", flow = \"N\" }\n\
                  \"↓\" = { terrain = \"running_water\", flow = \"S\" }\n";
    let level = holtwic_north_edge(|row| {
        row[3] = '↑';
        row[8] = '↓';
    })
    .replacen("[legend]\n", legend, 1);
    let err = edited(|t| t.to_string(), &[(HOLTWIC, &level)]).expect_err("in and out on one side");
    assert!(err.contains("`holtwic`"), "{err}");
    assert!(err.contains("on two sides"), "{err}");
}

/// Outskirts added to the Ascmearc's world: `chunk`
/// of Cēaptūn's, holding `vault`.
fn outskirts(chunk: [i32; 2], vault: &str) -> impl FnOnce(&str) -> String {
    let [x, y] = chunk;
    move |t| {
        format!(
            "{t}\n[[outskirts]]\ntown = \"ceaptun\"\nchunk = [{x}, {y}]\nvaults = [\"{vault}\"]\n"
        )
    }
}

/// A house vault `w` cells wide.
fn house(w: usize) -> String {
    let wall = "W".repeat(w);
    let inner = format!("W{}+", ".".repeat(w - 2));
    format!(
        "name = \"House\"\nkind = \"outdoor\"\nturns = false\nmap = '''\n{wall}\n{inner}\n{wall}\n'''\n\n[legend]\n\"W\" = \"timber_wall\"\n\".\" = \"plank_floor\"\n\"+\" = {{ terrain = \"door_closed\", ground = \"plank_floor\" }}\n"
    )
}

#[test]
fn outskirts_not_beside_their_town_are_refused() {
    let path = "campaigns/ascmearc/vaults/house.toml";
    let err = edited(outskirts([22, 7], "house"), &[(path, &house(8))])
        .expect_err("outskirts three squares off");
    assert!(err.contains("not beside"), "{err}");
}

#[test]
fn an_outskirts_house_too_wide_for_its_square_is_refused() {
    let path = "campaigns/ascmearc/vaults/house.toml";
    let err = edited(outskirts([21, 9], "house"), &[(path, &house(110))])
        .expect_err("a house as wide as the square");
    assert!(err.contains("does not fit"), "{err}");
}
