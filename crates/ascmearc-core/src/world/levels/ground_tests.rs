//! The ground under features (`crate::ground`, docs/dev/rendering.md "Features and their
//! ground"): what a level file names, what every terrain change keeps, what the player sees and
//! remembers of it, and what the loader refuses.

use crate::content::{Content, ContentFiles, LevelTemplate, TerrainId};
use crate::dump::{Layer, layer_rows};
use crate::test_support::{builtin, run, world};
use crate::world::*;

/// Cēaptūn's Mynster: its altar, its door, a sconce beside the door, and a brazier out on the
/// square.
const ALTAR: Pos = Pos::new(26, 27);
const DOOR: Pos = Pos::new(26, 22);
const SCONCE: Pos = Pos::new(25, 22);
const BRAZIER: Pos = Pos::new(39, 18);
/// Grass north of the town's houses.
const GRASS: Pos = Pos::new(10, 1);
/// The player put before the Mynster's door, its torches in sight.
const BEFORE_THE_DOOR: &str = "goto:26,21";
/// The player put inside the Mynster, its door opened behind them, its altar in sight.
const INSIDE: &str = "goto:26,21 open:S goto:26,24";
/// Then out on the square, the altar out of sight.
const OUT_AGAIN: &str = "goto:32,19";

fn id(w: &World, name: &str) -> TerrainId {
    w.content().terrain_id(name).expect("a terrain")
}

/// The id of the ground under `p`, ground truth.
fn ground(w: &World, p: Pos) -> Option<String> {
    let level = w.state.current();
    (level.ground_at(w.content(), p)).map(|t| w.content().terrain(t).id.clone())
}

fn becomes(w: &mut World, p: Pos, name: &str) {
    let t = id(w, name);
    w.set_terrain(p, t);
}

#[test]
fn a_level_names_the_ground_its_features_stand_on() {
    let w = world("ceaptun");
    for (p, terrain) in [
        (ALTAR, "altar"),
        (DOOR, "door_closed"),
        (SCONCE, "wall_sconce"),
    ] {
        assert_eq!(w.state.current().terrain_at(p), Some(id(&w, terrain)));
        assert_eq!(ground(&w, p).as_deref(), Some("plank_floor"), "{terrain}");
    }
    // A legend entry's ground over the level's.
    assert_eq!(
        w.state.current().terrain_at(BRAZIER),
        Some(id(&w, "brazier"))
    );
    assert_eq!(ground(&w, BRAZIER).as_deref(), Some("flagstones"));
    // Plain ground is its own: the grass, in its season's phase (withered in the winter).
    let grass = w.state.current().terrain_at(GRASS).expect("on the level");
    assert_eq!(
        ground(&w, GRASS),
        Some(w.content().terrain(grass).id.clone())
    );
}

#[test]
fn a_terrain_change_keeps_the_ground() {
    let mut w = world("ceaptun");
    // A door opened, shut, and burning; an altar spent and consecrated again.
    for terrain in ["door_open", "door_closed", "burning_doorway"] {
        becomes(&mut w, DOOR, terrain);
        let level = w.state.current();
        let named = (level.ground.get(&DOOR)).or(level.record.floor.as_ref());
        assert_eq!(named, Some(&id(&w, "plank_floor")), "{terrain}");
    }
    for terrain in ["spent_altar", "altar"] {
        becomes(&mut w, ALTAR, terrain);
        assert_eq!(
            ground(&w, ALTAR).as_deref(),
            Some("plank_floor"),
            "{terrain}"
        );
    }
}

#[test]
fn a_feature_laid_on_plain_ground_stands_on_it() {
    let mut w = world("ceaptun");
    // A web spun on the grass (in its season's phase), though the level's floor is planks;
    // burning, it is still there.
    let grass = w.state.current().terrain_at(GRASS).expect("on the level");
    becomes(&mut w, GRASS, "web");
    assert_eq!(
        ground(&w, GRASS),
        Some(w.content().terrain(grass).id.clone())
    );
    becomes(&mut w, GRASS, "burning_web");
    assert_eq!(w.state.current().ground.get(&GRASS), Some(&grass));
    // Burnt out to bare floor, and another spun there: on that floor now.
    becomes(&mut w, GRASS, "floor");
    assert_eq!(ground(&w, GRASS).as_deref(), Some("floor"));
    becomes(&mut w, GRASS, "web");
    assert_eq!(ground(&w, GRASS).as_deref(), Some("floor"));
    // One laid on the level's own floor needs no entry: a statue on the Mynster's planks.
    let planks = Pos::new(ALTAR.x - 2, ALTAR.y);
    assert_eq!(ground(&w, planks).as_deref(), Some("plank_floor"));
    becomes(&mut w, planks, "statue");
    assert_eq!(w.state.current().ground.get(&planks), None);
    assert_eq!(ground(&w, planks).as_deref(), Some("plank_floor"));
    // A wall is no ground: a door let into one stands on the level's floor.
    let wall = Pos::new(DOOR.x - 3, DOOR.y);
    becomes(&mut w, wall, "door_open");
    assert_eq!(w.state.current().ground.get(&wall), None);
    // A lair's way down opened while the player is on another level stands on its grass too.
    let at = Pos::new(GRASS.x + 1, GRASS.y);
    let grass = w.state.current().terrain_at(at).expect("on the level");
    let lair = crate::content::HiddenLocation {
        id: "lair".into(),
        terrain: id(&w, "stairs_down"),
        to: None,
        name: "the lair".into(),
        opens: None,
    };
    w.state.current_mut().hidden.insert(at, lair);
    let here = std::mem::replace(&mut w.state.current_level, "elsewhere".into());
    w.open_lair(&here, "lair");
    assert_eq!(w.state.levels[&here].ground.get(&at), Some(&grass));
}

#[test]
fn a_wall_torch_draws_over_the_wall_it_is_set_in() {
    // Before the Mynster's door, its torches in sight: the west one stands in the stone wall
    // line, the door east of it, its planks under it.
    let mut w = world("ceaptun");
    run(&mut w, BEFORE_THE_DOOR);
    let content = builtin();
    let torch = id(&w, "wall_sconce");
    let colour = |name: &str| {
        content
            .terrain(content.terrain_id(name).expect("a terrain"))
            .bg
    };
    let bg = |w: &World| {
        let view = w.perception();
        assert!(view.is_visible(SCONCE), "the torch is in sight");
        view.bg(SCONCE, torch)
    };
    let (west, east, north) = (Pos::new(24, 22), DOOR, Pos::new(25, 21));
    assert_eq!(bg(&w), colour("wall"));
    // Its wall timber: timber's. The door beside it is no wall, shut or open.
    becomes(&mut w, west, "timber_wall");
    assert_eq!(bg(&w), colour("timber_wall"));
    becomes(&mut w, DOOR, "door_open");
    assert_eq!(bg(&w), colour("timber_wall"));
    // No wall beside it: the ground it stands on.
    becomes(&mut w, west, "grass");
    assert_eq!(bg(&w), colour("plank_floor"));
    // The line through it before a lone wall: walls north and south, timber east.
    becomes(&mut w, east, "timber_wall");
    assert_eq!(bg(&w), colour("timber_wall"));
    becomes(&mut w, north, "wall");
    let south = Pos::new(25, 23);
    let remembered = id(&w, "wall");
    w.state_mut()
        .current_mut()
        .terrain
        .remember(south, remembered);
    assert!(
        !w.perception().is_visible(south),
        "the inside is out of sight"
    );
    assert_eq!(bg(&w), colour("wall"));
}

#[test]
fn every_feature_has_its_default_grounds_colour() {
    let content = builtin();
    let def = |name: &str| content.terrain(content.terrain_id(name).expect("a terrain"));
    for feature in content.terrain_defs() {
        let Some(under) = feature.ground else {
            continue;
        };
        let under = content.terrain(under);
        assert_eq!(feature.bg, under.bg, "{}", feature.id);
        assert!(under.is_ground() && !feature.is_ground(), "{}", feature.id);
    }
    // A closed door fills its doorway: no feature, and it stands on ground all the same.
    assert_eq!(def("door_closed").ground, None);
    assert!(def("door_closed").stands_on_ground());
}

/// The content with a level `t` of `header` lines and `legend` entries: a room of planks with
/// `A` and `B` in it.
fn with_level(header: &str, legend: &str) -> Result<Arc<Content>, String> {
    let mut files = ContentFiles::builtin();
    let text = format!(
        "name = \"T\"\n{header}\nmap = '''\n#######\n#AB=+.#\n#@===.#\n#######\n'''\n[legend]\n\
         \"@\" = {{ terrain = \"plank_floor\", spawn = \"player\" }}\n\
         \"=\" = \"plank_floor\"\n{legend}\n"
    );
    files.insert("levels/t.toml", &text);
    (Content::load(&files).map(Arc::new)).map_err(|e| e.to_string())
}

#[test]
fn a_level_file_names_its_floor_and_a_legend_entry_its_own() {
    let content = with_level(
        "ground = \"plank_floor\"",
        "\"A\" = \"altar\"\n\"B\" = { terrain = \"sconce\", ground = \"grass\" }",
    )
    .expect("the level loads");
    let template = content.level("t").expect("the level");
    let t = |name: &str| content.terrain_id(name);
    assert_eq!(template.floor, t("plank_floor"));
    let named: Vec<_> = template
        .ground
        .iter()
        .map(|(p, g)| (*p, Some(*g)))
        .collect();
    assert_eq!(named, [(Pos::new(2, 1), t("grass"))]);
    // Without either, each feature stands on the plain ground beside it (#3623), not on its
    // own default (`floor`).
    let content = with_level("", "\"A\" = \"altar\"\n\"B\" = \"sconce\"").expect("it loads");
    let template = content.level("t").expect("the level");
    let planks = t("plank_floor").expect("planks");
    let beside: Vec<_> = template.ground.iter().map(|(p, g)| (*p, *g)).collect();
    assert_eq!(template.floor, None);
    assert_eq!(beside, [(Pos::new(1, 1), planks), (Pos::new(2, 1), planks)]);
}

#[test]
fn the_loader_refuses_a_ground_that_is_none() {
    let legend = "\"A\" = \"altar\"\n\"B\" = \"sconce\"";
    for (header, legend, want) in [
        ("ground = \"wall\"", legend, "names no plain ground"),
        ("ground = \"altar\"", legend, "names no plain ground"),
        ("ground = \"nothing\"", legend, "names no plain ground"),
        (
            "",
            "\"A\" = { terrain = \"altar\", ground = \"door_open\" }\n\"B\" = \"sconce\"",
            "names no plain ground",
        ),
        (
            "",
            "\"A\" = { terrain = \"wall\", ground = \"grass\" }\n\"B\" = \"sconce\"",
            "is no feature or door",
        ),
    ] {
        let err = with_level(header, legend).expect_err("refused");
        assert!(err.contains(want), "{header} {legend}: {err}");
    }
    // A feature with a `bg` of its own, and one whose ground is no plain ground.
    for (field, want) in [
        ("ground = \"floor\"\nbg = \"#101010\"", "it has no `bg`"),
        ("ground = \"wall\"", "names plain ground"),
        ("ground = \"altar\"", "names plain ground"),
    ] {
        let mut files = ContentFiles::builtin();
        let text = format!(
            "[[terrain]]\nid = \"plinth\"\nname = \"plinth\"\nglyph = \"n\"\nfg = \"#808080\"\n\
             {field}\n"
        );
        files.insert("data/terrain/999-plinth.toml", &text);
        let err = Content::load(&files).expect_err("refused").to_string();
        assert!(err.contains(want), "{field}: {err}");
    }
}

#[test]
fn a_generated_level_keeps_the_floor_under_what_it_lays() {
    // A stone dungeon's fittings stand on its floor: nothing to keep by cell but what a vault
    // names, and every entry is under a feature or a door, or where one was.
    let content = builtin();
    for depth in 1..=4 {
        let id = format!("depths:{depth}");
        let level = crate::mapgen::generate(&content, ("showcase", 7), &id, Some("vast"))
            .expect("generates");
        assert_eq!(level.floor, content.terrain_id("floor"));
        for (p, &g) in &level.ground {
            assert!(content.terrain(g).is_ground(), "{id} {p}");
            assert_ne!(Some(g), level.floor, "{id} {p}: the floor needs no entry");
        }
    }
}

/// Ceaptun with its Mynster's door broken, the count of its billets rigged to `n` if given.
fn broken(n: Option<i32>) -> World {
    let mut w = world("ceaptun");
    if let Some(n) = n {
        let door = id(&w, "door_closed");
        let pieces = w.content().terrain(door).pieces.expect("pieces");
        let label = format!("door/pieces/{},{}", DOOR.x, DOOR.y);
        crate::test_support::rig(&mut w, &label, |r| pieces.count.roll(r) == n);
    }
    w
}

#[test]
fn a_broken_door_is_gone_to_its_ground() {
    // The Mynster's door, on planks though the town's floor is not: the doorway is the planks.
    let mut w = broken(None);
    let mut events = Vec::new();
    w.break_door(DOOR, &mut events);
    let door = id(&w, "door_closed");
    assert_eq!(events, vec![Event::DoorBroken { pos: DOOR, door }]);
    assert_eq!(
        w.state.current().terrain_at(DOOR),
        Some(id(&w, "plank_floor"))
    );
}

#[test]
fn a_broken_door_leaves_the_billets_its_pieces_roll() {
    // `door_closed.toml`'s `pieces`: 1d3 billets of wood, each count rigged in turn.
    for n in 1..=3 {
        let mut w = broken(Some(n));
        w.break_door(DOOR, &mut Vec::new());
        let pile = &w.state.current().objects[&DOOR];
        let wood = w.content().material_id("wood").expect("wood");
        let billets = crate::piece::make(w.content(), wood, n as u32).expect("pieces");
        assert_eq!(pile, &vec![billets], "{n}");
    }
}

#[test]
fn unseen_the_player_knows_no_ground_there() {
    let w = world("ceaptun");
    assert_eq!(w.perception().ground(ALTAR), None);
}

#[test]
fn in_sight_the_view_shows_the_ground_under_a_feature() {
    let mut w = world("ceaptun");
    run(&mut w, INSIDE);
    let view = w.perception();
    assert!(view.is_visible(ALTAR), "the altar is in sight");
    assert_eq!(view.ground(ALTAR), Some(id(&w, "plank_floor")));
    let planks = builtin().terrain(id(&w, "plank_floor")).bg;
    assert_eq!(view.bg(ALTAR, id(&w, "altar")), planks);
}

#[test]
fn an_open_door_is_drawn_over_its_ground() {
    let mut w = world("ceaptun");
    run(&mut w, INSIDE);
    let planks = builtin().terrain(id(&w, "plank_floor")).bg;
    assert_eq!(w.perception().bg(DOOR, id(&w, "door_open")), planks);
}

#[test]
fn a_closed_door_keeps_its_own_colour() {
    let mut w = world("ceaptun");
    run(&mut w, INSIDE);
    let closed = id(&w, "door_closed");
    let own = builtin().terrain(closed).bg;
    assert_eq!(w.perception().bg(DOOR, closed), own);
}

#[test]
fn the_ground_dump_says_what_a_feature_seen_stands_on() {
    let mut w = world("ceaptun");
    run(&mut w, INSIDE);
    let rows = layer_rows(&w, Layer::Ground);
    assert!(
        rows.contains(&format!("{ALTAR} altar on plank_floor")),
        "{rows:?}"
    );
}

/// Ceaptun after the player saw the altar and went out of sight of it, its ground since made
/// grass.
fn seen_then_changed() -> World {
    let mut w = world("ceaptun");
    run(&mut w, INSIDE);
    run(&mut w, OUT_AGAIN);
    assert!(!w.perception().is_visible(ALTAR));
    let grass = id(&w, "grass");
    w.state_mut().current_mut().ground.insert(ALTAR, grass);
    w
}

#[test]
fn out_of_sight_the_ground_is_remembered_as_seen() {
    let w = seen_then_changed();
    let view = w.perception();
    assert_eq!(view.ground(ALTAR), Some(id(&w, "plank_floor")));
    let planks = builtin().terrain(id(&w, "plank_floor")).bg;
    assert_eq!(view.bg(ALTAR, id(&w, "altar")), planks);
}

#[test]
fn the_ground_dump_says_what_is_remembered() {
    let w = seen_then_changed();
    let rows = layer_rows(&w, Layer::Ground);
    assert!(
        rows.contains(&format!("{ALTAR} altar on plank_floor (remembered)")),
        "{rows:?}"
    );
}

#[test]
fn a_standing_stone_is_drawn_over_the_grass_it_stands_on() {
    // Cēaptūn's standing stone, on the grass south of the square (#3623).
    let stone = Pos::new(35, 23);
    let mut w = world("ceaptun");
    run(&mut w, "goto:37,23");
    let view = w.perception();
    assert!(view.is_visible(stone), "the stone is in sight");
    assert_eq!(
        view.bg(stone, id(&w, "standing_stone")),
        grass_beside(&view)
    );
}

#[test]
fn a_standing_stone_beside_a_wall_stands_on_its_ground() {
    // A wall torch is set in its wall; a stone by a wall is not (#3623).
    let stone = Pos::new(35, 23);
    let mut w = world("ceaptun");
    becomes(&mut w, Pos::new(35, 22), "wall");
    run(&mut w, "goto:37,23");
    let view = w.perception();
    assert!(view.is_visible(stone), "the stone is in sight");
    assert_eq!(
        view.bg(stone, id(&w, "standing_stone")),
        grass_beside(&view)
    );
}

/// The background of the grass east of Cēaptūn's standing stone as the player sees it: the
/// grass in its season's phase (#3599), withered in the winter.
fn grass_beside(view: &crate::perception::PerceptionView<'_>) -> crate::color::Rgb {
    let east = Pos::new(36, 23);
    match view.cell(east) {
        crate::perception::CellView::Visible(t) => view.bg(east, t),
        other => panic!("the grass is in sight: {other:?}"),
    }
}

/// The plain ground on the cells around `p` (the eight beside it) of `template`.
fn ground_around(content: &Content, template: &LevelTemplate, p: Pos) -> Vec<TerrainId> {
    let mut around = Vec::new();
    for (dx, dy) in [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ] {
        let q = Pos::new(p.x + dx, p.y + dy);
        if let Some(&t) = template.terrain.get(q)
            && content.terrain(t).is_ground()
        {
            around.push(t);
        }
    }
    around
}

#[test]
fn every_object_in_a_hand_made_level_stands_on_the_ground_beside_it() {
    // An object that stands on ground (not walkable, not set in a wall) is drawn over the ground
    // its cell keeps; in every built-in level and vault that is the plain ground beside it, where
    // there is any (#3623).
    let content = builtin();
    let vaults = content.vaults().iter().map(|v| &v.template);
    let mut wrong = Vec::new();
    for template in content.levels().chain(vaults) {
        for (p, &t) in template.terrain.iter() {
            let def = content.terrain(t);
            let at = |q: Pos| template.terrain.get(q).copied();
            let walled = crate::ground::wall_beside(&content, t, p, at).is_some();
            if def.walkable || !def.stands_on_ground() || def.is_door() || walled {
                continue;
            }
            let under = crate::ground::under(
                &content,
                t,
                template.ground.get(&p).copied(),
                template.floor,
            )
            .or(content.default_ground(t));
            let around = ground_around(&content, template, p);
            if !around.is_empty() && !under.is_some_and(|g| around.contains(&g)) {
                let name =
                    |g: Option<TerrainId>| g.map_or("none", |g| content.terrain(g).id.as_str());
                wrong.push(format!(
                    "{} {p} {} on {}, beside {}",
                    template.id,
                    def.id,
                    name(under),
                    name(around.first().copied())
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The content with an open grass field `f` of `map` rows (`g` grass, `#` wall, `@` the player
/// on grass) and `legend` entries, under the floor `header` names.
fn field(header: &str, map: &str, legend: &str) -> World {
    let mut files = ContentFiles::builtin();
    let text = format!(
        "name = \"F\"\nkind = \"outdoor\"\nambient = [255, 255, 255, 0]\n{header}\n\
         map = '''\n{map}\n'''\n[legend]\n\"#\" = \"wall\"\n\"g\" = \"grass\"\n\
         \"@\" = {{ terrain = \"grass\", spawn = \"player\" }}\n{legend}\n"
    );
    files.insert("levels/f.toml", &text);
    files.insert("scenarios/f.toml", "name = \"F\"\nstart_level = \"f\"\n");
    let content = Content::load(&files)
        .map(Arc::new)
        .expect("the level loads");
    World::new(content, "f", None).expect("the field")
}

#[test]
fn every_feature_laid_on_grass_is_drawn_over_the_grass() {
    // Whatever names a `ground`, laid in the open: the view draws it over the grass its cell
    // keeps, never over a colour of its own (#3626).
    let w = field("", "#######\n#gg@gg#\n#ggggg#\n#ggggg#\n#######", "");
    let p = Pos::new(3, 2);
    let grass = w
        .perception()
        .bg(p, w.state.current().terrain_at(p).expect("grass"));
    for def in builtin()
        .terrain_defs()
        .iter()
        .filter(|d| d.ground.is_some())
    {
        let mut w = w.clone();
        becomes(&mut w, p, &def.id);
        let view = w.perception();
        assert!(view.is_visible(p), "{} in sight", def.id);
        assert_eq!(view.bg(p, id(&w, &def.id)), grass, "{}", def.id);
    }
}

#[test]
fn a_tree_in_a_grove_stands_on_the_ground_beyond_it_not_the_level_s_floor() {
    // Its eight neighbours are trees: the nearest plain ground is the grass beyond them, not
    // the planks the level names for its houses (#3626).
    let w = field(
        "ground = \"plank_floor\"",
        "#######\n#g@ggg#\n#gTTTg#\n#gTTTg#\n#gTTTg#\n#ggggg#\n#######",
        "\"T\" = \"tree\"",
    );
    let level = w.state.current();
    assert_eq!(
        level.ground_at(w.content(), Pos::new(3, 3)),
        level.terrain_at(Pos::new(1, 1))
    );
}

#[test]
fn the_loader_refuses_a_terrain_that_is_neither_ground_nor_feature_nor_a_declared_form() {
    // A new tree written as the old ones were, a box of its own (#3626), and a shrub that
    // would pass for plain ground: each names the `ground` it stands on, or the loader stops.
    // What does fill its cell says so, and nothing says two things.
    let yew = "bg = \"#102010\"\nwalkable = false\ntransparent = false\nheight = 2";
    for (fields, want) in [
        (yew.to_string(), Some("name the `ground` it stands on")),
        (
            "bg = \"#102010\"\nheight = 1".to_string(),
            Some("plain ground has no `height`"),
        ),
        (format!("{yew}\nform = \"wall\""), None),
        (
            "ground = \"grass\"\nwalkable = false\nheight = 2".to_string(),
            None,
        ),
        (
            "ground = \"grass\"\nform = \"wall\"".to_string(),
            Some("a feature (`ground`) has no `form`"),
        ),
        (
            "bg = \"#102010\"\nform = \"land\"".to_string(),
            Some("plain ground has no `form`"),
        ),
    ] {
        let mut files = ContentFiles::builtin();
        let text = format!(
            "[[terrain]]\nid = \"yew\"\nname = \"yew\"\nglyph = \"Y\"\nfg = \"#305030\"\n\
             {fields}\n"
        );
        files.insert("data/terrain/999-yew.toml", &text);
        let loaded = Content::load(&files).map(|_| ()).map_err(|e| e.to_string());
        match want {
            None => assert_eq!(loaded, Ok(()), "{fields}"),
            Some(want) => {
                let err = loaded.expect_err(&fields);
                assert!(err.contains(want), "{fields}: {err}");
            }
        }
    }
}

#[test]
fn a_thing_beside_its_own_ground_stands_on_it_whatever_floor_the_level_names() {
    // A tree with a road to its west and grass on its other sides stands on the grass, its own
    // ground, though the level names planks for its houses (#3626: one of Cēaptūn's trees stood
    // in a road-coloured box).
    let w = field(
        "ground = \"plank_floor\"",
        "#####\n#g@g#\n#rTg#\n#ggg#\n#####",
        "\"T\" = \"tree\"\n\"r\" = \"road\"",
    );
    let level = w.state.current();
    assert_eq!(
        level.ground_at(w.content(), Pos::new(2, 2)),
        level.terrain_at(Pos::new(3, 2))
    );
}

/// A post, a shrub, a slab, steps under a roof, and a rock, by their ids.
fn standing_things() -> Content {
    let mut files = ContentFiles::builtin();
    let terrain = |id: &str, fields: &str| {
        format!(
            "[[terrain]]\nid = \"{id}\"\nname = \"{id}\"\nglyph = \"x\"\nfg = \"#808080\"\n{fields}\n"
        )
    };
    let text = [
        terrain("post", "ground = \"grass\"\nwalkable = false"),
        terrain("shrub", "ground = \"grass\"\nheight = 1"),
        terrain("slab", "ground = \"grass\""),
        terrain(
            "steps",
            "ground = \"plank_floor\"\nheight = 2\nroofed = true",
        ),
        terrain(
            "rock",
            "form = \"wall\"\nwalkable = false\ntransparent = false",
        ),
    ]
    .concat();
    files.insert("data/terrain/999-stands.toml", &text);
    Content::load(&files).expect("the terrain loads")
}

const STANDING: [&str; 5] = ["post", "shrub", "slab", "steps", "rock"];

#[test]
fn a_feature_nobody_walks_onto_or_with_a_height_of_its_own_stands_up() {
    // The one answer the snow's cap, the drop shadows, and the light's objects ask (#3626): a
    // post and a shrub stand up; a slab flat on its ground does not, nor steps under a roof
    // (their height is the roof's), nor a wall, which is no thing on a cell.
    let content = standing_things();
    let stands = |id: &str| {
        content
            .terrain(content.terrain_id(id).expect(id))
            .stands_up()
    };
    assert_eq!(STANDING.map(stands), [true, true, false, false, false]);
}

#[test]
fn a_glyph_casts_its_sky_shadow_by_its_height_alone() {
    // The drawn shadow and the game's sun read one height (#3650): a post with none casts
    // nothing, standing up or not; a box casts the game's own shade, never its glyph's.
    let content = standing_things();
    let casts = |id: &str| {
        let def = content.terrain(content.terrain_id(id).expect(id));
        (def.height, def.glyph_shadow_height())
    };
    assert_eq!(
        STANDING.map(casts),
        [(0, 0), (1, 1), (0, 0), (2, 2), (1, 0)]
    );
}

#[test]
fn what_is_lit_as_a_wall_casts_a_box() {
    // The light draws a wall's body dim, ink and all (`console.wgsl`, #3634): what it lights as
    // a wall (`form = "wall"`, or a feature set in one, `wall_beside`) casts its cell's square,
    // never its glyph's shadow, or its ink would go dim with the body.
    for def in builtin().terrain_defs() {
        let set_in_wall = def.ground.is_some() && !def.transparent && def.light.is_some();
        if def.form == Some(crate::content::Form::Wall) || set_in_wall {
            assert_eq!(def.shadow, crate::content::ShadowShape::Box, "{}", def.id);
        }
    }
}
