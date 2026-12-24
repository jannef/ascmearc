//! The ground under features (`crate::ground`, docs/dev/rendering.md "Features and their
//! ground"): what a level file names, what every terrain change keeps, what the player sees and
//! remembers of it, and what the loader refuses.

use crate::content::{Content, LevelTemplate, TerrainId};
use crate::dump::{Layer, layer_rows};
use crate::test_support::{Scene, builtin, lay_terrain, refused_files, run, scene, terrain_at};
use crate::world::*;

/// A chapel of planks on a square of grass: its altar, its door with the sconce beside it, and a
/// brazier set on flagstones outside. The level's floor is the planks.
fn chapel() -> World {
    scene(
        "
#########
#,,,,,,,#
#,b,,@,,#
####S+###
#=======#
#===A===#
#########",
    )
    .level("kind = \"outdoor\"\nground = \"plank_floor\"")
    .legend(',', "terrain = \"grass\"")
    .legend('@', "terrain = \"grass\"")
    .legend('=', "terrain = \"plank_floor\"")
    .legend('+', "terrain = \"door_closed\"")
    .legend('A', "terrain = \"altar\"")
    .legend('b', "terrain = \"brazier\", ground = \"flagstones\"")
    .legend('S', "terrain = \"wall_sconce\"")
    .world()
}

const ALTAR: Pos = Pos::new(4, 5);
const DOOR: Pos = Pos::new(5, 3);
const SCONCE: Pos = Pos::new(4, 3);
const BRAZIER: Pos = Pos::new(2, 2);
const GRASS: Pos = Pos::new(1, 1);
/// The player put inside the chapel, its door opened behind them, its altar in sight.
const INSIDE: &str = "open:S goto:5,4";
/// Then out on the grass, the altar out of sight.
const OUT_AGAIN: &str = "goto:1,1";

fn id(w: &World, name: &str) -> TerrainId {
    w.content().terrain_id(name).expect("a terrain")
}

/// The id of the ground under `p`, ground truth.
fn ground(w: &World, p: Pos) -> Option<String> {
    let level = w.state.current();
    (level.ground_at(w.content(), p)).map(|t| w.content().terrain(t).id.clone())
}

#[test]
fn a_level_names_the_ground_its_features_stand_on() {
    let w = chapel();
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
    let mut w = chapel();
    // A door opened, shut, and burning; an altar spent and consecrated again.
    for terrain in ["door_open", "door_closed", "burning_doorway"] {
        lay_terrain(&mut w, DOOR, terrain);
        let level = w.state.current();
        let named = (level.ground.get(&DOOR)).or(level.record_at(Pos::new(0, 0)).floor.as_ref());
        assert_eq!(named, Some(&id(&w, "plank_floor")), "{terrain}");
    }
    for terrain in ["spent_altar", "altar"] {
        lay_terrain(&mut w, ALTAR, terrain);
        assert_eq!(
            ground(&w, ALTAR).as_deref(),
            Some("plank_floor"),
            "{terrain}"
        );
    }
}

#[test]
fn a_feature_laid_on_plain_ground_stands_on_it() {
    let mut w = chapel();
    // The grass in its season's phase, though the level's floor is planks.
    let grass = w.state.current().terrain_at(GRASS).expect("on the level");
    for web in ["web", "burning_web"] {
        lay_terrain(&mut w, GRASS, web);
        assert_eq!(w.state.current().ground.get(&GRASS), Some(&grass), "{web}");
    }
    // Burnt out to bare floor, and another spun there: on that floor now.
    for terrain in ["floor", "web"] {
        lay_terrain(&mut w, GRASS, terrain);
        assert_eq!(ground(&w, GRASS).as_deref(), Some("floor"), "{terrain}");
    }
}

#[test]
fn a_feature_on_the_levels_own_floor_needs_no_entry() {
    let mut w = chapel();
    let planks = Pos::new(ALTAR.x - 2, ALTAR.y);
    lay_terrain(&mut w, planks, "statue");
    assert_eq!(w.state.current().ground.get(&planks), None);
    assert_eq!(ground(&w, planks).as_deref(), Some("plank_floor"));
}

#[test]
fn a_door_let_into_a_wall_stands_on_the_levels_floor() {
    let mut w = chapel();
    let wall = Pos::new(DOOR.x + 2, DOOR.y);
    lay_terrain(&mut w, wall, "door_open");
    assert_eq!(w.state.current().ground.get(&wall), None, "a wall is none");
    assert_eq!(ground(&w, wall).as_deref(), Some("plank_floor"));
}

#[test]
fn a_way_down_opened_on_another_level_stands_on_its_grass() {
    let mut w = chapel();
    let grass = w.state.current().terrain_at(GRASS).expect("on the level");
    let lair = crate::content::HiddenLocation {
        id: "lair".into(),
        terrain: id(&w, "stairs_down"),
        to: None,
        name: "the lair".into(),
        opens: None,
    };
    w.state.current_mut().hidden.insert(GRASS, lair);
    let here = std::mem::replace(&mut w.state.current_level, "elsewhere".into());
    w.open_lair(&here, "lair");
    assert_eq!(w.state.levels[&here].ground.get(&GRASS), Some(&grass));
}

#[test]
fn a_wall_torch_is_set_in_the_wall_beside_it() {
    let content = builtin();
    let id = |name: &str| content.terrain_id(name).expect(name);
    let torch = Pos::new(1, 1);
    // What is west, east, north, and south of it (none: unknown), and the wall it is set in.
    for (beside, wall) in [
        // A door beside it is no wall, shut or open.
        (["wall", "door_closed", "", ""], Some("wall")),
        (["timber_wall", "door_open", "", ""], Some("timber_wall")),
        (["grass", "door_open", "floor", ""], None),
        // One lone wall, whichever side.
        (
            ["grass", "timber_wall", "grass", "grass"],
            Some("timber_wall"),
        ),
        // The line through it before a lone wall.
        (["grass", "timber_wall", "wall", "wall"], Some("wall")),
        (
            ["timber_wall", "timber_wall", "wall", "wall"],
            Some("timber_wall"),
        ),
    ] {
        let at = |p: Pos| {
            let side = [Dir::W, Dir::E, Dir::N, Dir::S].map(|d| torch.step(d));
            let known = beside[side.iter().position(|&q| q == p).expect("beside it")];
            (!known.is_empty()).then(|| id(known))
        };
        let set_in = |t: &str| crate::ground::wall_beside(&content, id(t), torch, at);
        assert_eq!(set_in("wall_sconce"), wall.map(id), "{beside:?}");
        assert_eq!(set_in("standing_stone"), None, "no thing of a wall's");
    }
}

#[test]
fn a_wall_torch_with_no_wall_stands_on_its_ground() {
    let mut w = chapel();
    for side in [Dir::W, Dir::E] {
        lay_terrain(&mut w, SCONCE.step(side), "grass");
    }
    w.perceive(&mut Vec::new());
    assert!(w.perception().is_visible(SCONCE));
    assert_eq!(w.perception().ground(SCONCE), Some(id(&w, "plank_floor")));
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

/// A room of planks with `a` at `A` and `b` at `B`, the level's header `header`.
fn planks(header: &str, a: &str, b: &str) -> Scene {
    (scene("#######\n#AB=+.#\n#@===.#\n#######").level(header))
        .legend('@', "terrain = \"plank_floor\"")
        .legend('=', "terrain = \"plank_floor\"")
        .legend('A', a)
        .legend('B', b)
}

#[test]
fn a_level_file_names_its_floor_and_a_legend_entry_its_own() {
    let (altar, sconce) = ("terrain = \"altar\"", "terrain = \"sconce\"");
    let on_grass = "terrain = \"sconce\", ground = \"grass\"";
    let content = planks("ground = \"plank_floor\"", altar, on_grass).content();
    let template = content.level("scene").expect("the level");
    let t = |name: &str| content.terrain_id(name);
    assert_eq!(template.floor, t("plank_floor"));
    let named: Vec<_> = template
        .ground
        .iter()
        .map(|(p, g)| (*p, Some(*g)))
        .collect();
    assert_eq!(named, [(Pos::new(2, 1), t("grass"))]);
    // Without either, each feature stands on the plain ground beside it, not on its
    // own default (`floor`).
    let content = planks("", altar, sconce).content();
    let template = content.level("scene").expect("the level");
    let planks = t("plank_floor").expect("planks");
    let beside: Vec<_> = template.ground.iter().map(|(p, g)| (*p, *g)).collect();
    assert_eq!(template.floor, None);
    assert_eq!(beside, [(Pos::new(1, 1), planks), (Pos::new(2, 1), planks)]);
}

#[test]
fn a_ground_that_is_none_is_refused() {
    let altar = "terrain = \"altar\"";
    for (header, a, want) in [
        ("ground = \"wall\"", altar, "names no plain ground"),
        ("ground = \"altar\"", altar, "names no plain ground"),
        ("ground = \"nothing\"", altar, "unknown terrain `nothing`"),
        (
            "",
            "terrain = \"altar\", ground = \"door_open\"",
            "names no plain ground",
        ),
        (
            "",
            "terrain = \"wall\", ground = \"grass\"",
            "is no feature or door",
        ),
    ] {
        let err = planks(header, a, "terrain = \"sconce\"").refusal();
        assert!(err.contains(want), "{header} {a}: {err}");
    }
}

/// A terrain's file: `id` with `fields`.
fn terrain_file(id: &str, fields: &str) -> String {
    format!(
        "[[terrain]]\nid = \"{id}\"\nname = \"{id}\"\nglyph = \"n\"\nfg = \"#808080\"\n{fields}\n"
    )
}

/// The file of the one terrain a test adds.
const ADDED: &str = "data/terrain/999-added.toml";

#[test]
fn a_generated_level_keeps_only_the_ground_its_vault_names() {
    // The last floor of a Pit with its hall, stamped for certain, made small: a statue on
    // flagstones, one on the floor all the level's fittings stand on.
    let hall = "name = \"Hall\"\ndungeons = [\"hellegeat\"]\nmap = '''\n#######\n#.....#\n\
                +.SWs.#\n#.....#\n#######\n'''\n[legend]\n\
                \"S\" = { terrain = \"statue\", ground = \"flagstones\" }\n\
                \"s\" = \"statue\"\n\
                \"W\" = { terrain = \"floor\", creature = \"gatewarden\" }\n";
    let content = (scene("").file("vaults/wardens_hall.toml", hall).load()).expect("content");
    let level = crate::mapgen::generate(&content, ("showcase", 7), "hellegeat@1:5", None)
        .expect("generates");
    let kept: Vec<_> = level.ground.iter().map(|(p, &g)| (*p, g)).collect();
    let [(p, g)] = kept[..] else {
        panic!("one entry: {kept:?}")
    };
    assert_eq!(content.terrain(g).id, "flagstones");
    assert_eq!(content.terrain(level.terrain[p]).id, "statue");
}

#[test]
fn a_broken_door_is_gone_to_its_ground_and_leaves_its_pieces() {
    let mut w = chapel();
    let door = id(&w, "door_closed");
    let pieces = w.content().terrain(door).pieces.expect("pieces");
    let label = format!("door/pieces/{},{}", DOOR.x, DOOR.y);
    let count = pieces
        .count
        .roll(&mut crate::test_support::peek(&w, &label));
    let mut events = Vec::new();
    w.break_door(DOOR, &mut events);
    assert_eq!(events, vec![Event::DoorBroken { pos: DOOR, door }]);
    assert_eq!(terrain_at(&w, DOOR), "plank_floor");
    let count = u32::try_from(count).expect("a count");
    let billets = crate::piece::make(w.content(), pieces.material, count);
    assert_eq!(
        w.state.current().objects_at(DOOR),
        [billets.expect("pieces")]
    );
}

#[test]
fn unseen_the_player_knows_no_ground_there() {
    let w = chapel();
    assert_eq!(w.perception().ground(ALTAR), None);
}

#[test]
fn in_sight_the_view_shows_the_ground_under_a_feature() {
    let mut w = chapel();
    run(&mut w, INSIDE);
    let view = w.perception();
    assert!(view.is_visible(ALTAR), "the altar is in sight");
    assert_eq!(view.ground(ALTAR), Some(id(&w, "plank_floor")));
}

#[test]
fn an_open_door_stands_on_its_ground() {
    let mut w = chapel();
    run(&mut w, INSIDE);
    assert_eq!(w.perception().ground(DOOR), Some(id(&w, "plank_floor")));
}

#[test]
fn the_ground_dump_says_what_a_feature_seen_stands_on() {
    let mut w = chapel();
    run(&mut w, INSIDE);
    let rows = layer_rows(&w, Layer::Ground);
    assert!(
        rows.contains(&format!("{ALTAR} altar on plank_floor")),
        "{rows:?}"
    );
}

#[test]
fn a_shut_door_seen_is_remembered_on_its_ground() {
    let w = chapel();
    assert!(w.perception().is_visible(DOOR));
    let memory = &w.state.current().ground_memory;
    assert_eq!(memory.get(&DOOR), Some(&id(&w, "plank_floor")));
}

#[test]
fn acid_pitted_floor_is_bare_ground_still() {
    let mut w = chapel();
    lay_terrain(&mut w, ALTAR, "acid_pit");
    let (content, level) = (w.content(), w.state.current());
    let pits = level.terrain[ALTAR];
    assert!(crate::ground::bare(content, level, pits, ALTAR));
}

/// The chapel after the player saw the altar and went out of sight of it, its ground since made
/// grass.
fn seen_then_changed() -> World {
    let mut w = chapel();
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
fn a_standing_stone_stands_on_the_grass_beside_it_and_in_no_wall() {
    // A wall torch is set in its wall; a stone by a wall is not.
    for north in ["grass", "wall"] {
        let w = field(
            "ground = \"plank_floor\"",
            "#####\n#gNg#\n#gSg#\n#g@g#\n#####",
        )
        .legend('N', &format!("terrain = \"{north}\""))
        .world();
        let (stone, beside) = (Pos::new(2, 2), Pos::new(3, 2));
        let view = w.perception();
        assert!(view.is_visible(stone), "in sight");
        assert_eq!(
            view.ground(stone),
            w.state.current().terrain_at(beside),
            "{north}"
        );
    }
}

/// The plain ground on the cells around `p` (the eight beside it) of `template`.
fn ground_around(content: &Content, template: &LevelTemplate, p: Pos) -> Vec<TerrainId> {
    (Dir::ALL.iter())
        .filter_map(|&d| template.terrain.get(p.step(d)).copied())
        .filter(|&t| content.terrain(t).is_ground())
        .collect()
}

#[test]
fn every_object_in_a_hand_made_level_stands_on_the_ground_beside_it() {
    // An object that stands on ground (not walkable, not set in a wall) is drawn over the ground
    // its cell keeps; in every built-in level and vault that is the plain ground beside it, where
    // there is any.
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
                || template.ground.get(&p).copied(),
                || template.floor,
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

/// An open grass field of `map` rows (`g` grass, `T` a tree, `S` a standing stone, `r` a road,
/// `@` the player on grass), under the floor `header` names.
fn field(header: &str, map: &str) -> Scene {
    (scene(map).level(&format!("kind = \"outdoor\"\n{header}")))
        .legend('g', "terrain = \"grass\"")
        .legend('T', "terrain = \"tree\"")
        .legend('S', "terrain = \"standing_stone\"")
        .legend('r', "terrain = \"road\"")
        .legend('@', "terrain = \"grass\"")
}

#[test]
fn every_feature_laid_on_grass_stands_on_the_grass() {
    // Whatever names a `ground`, laid in the open: the view shows it over the grass its cell
    // keeps, never over a ground of its own.
    let w = field("", "#######\n#gg@gg#\n#ggggg#\n#ggggg#\n#######").world();
    let p = Pos::new(3, 2);
    let grass = w.state.current().terrain_at(p);
    for def in builtin()
        .terrain_defs()
        .iter()
        .filter(|d| d.ground.is_some())
    {
        let mut w = w.clone();
        lay_terrain(&mut w, p, &def.id);
        let view = w.perception();
        assert!(view.is_visible(p), "{} in sight", def.id);
        assert_eq!(view.ground(p), grass, "{}", def.id);
    }
}

#[test]
fn a_tree_in_a_grove_stands_on_the_ground_beyond_it_not_the_level_s_floor() {
    // Its eight neighbours are trees: the nearest plain ground is the grass beyond them, not
    // the planks the level names for its houses.
    let w = field(
        "ground = \"plank_floor\"",
        "#######\n#g@ggg#\n#gTTTg#\n#gTTTg#\n#gTTTg#\n#ggggg#\n#######",
    )
    .world();
    let level = w.state.current();
    assert_eq!(
        level.ground_at(w.content(), Pos::new(3, 3)),
        level.terrain_at(Pos::new(1, 1))
    );
}

/// A tree written with a box of its own says what it is, and plain ground is no shrub, wall, or
/// light: each says its `form`. A feature names the ground it stands on, has no `bg` of its own,
/// and stands a whole number of quarter cells tall.
#[test]
fn a_terrain_whose_fields_belie_its_form_is_refused() {
    let tree = "bg = \"#102010\"\nwalkable = false\ntransparent = false\nheight = 2";
    let shrub = "form = { stands = \"grass\" }\nwalkable = false\nheight = ";
    let rows = [
        (tree.to_owned(), "missing field `form`"),
        (
            format!("{tree}\nform = \"ground\""),
            "plain ground is walkable",
        ),
        (
            "form = \"ground\"\nbg = \"#102010\"\nheight = 1".to_owned(),
            "plain ground has no `height`",
        ),
        ("form = \"stands\"".to_owned(), "form"),
        (format!("{shrub}0.3"), "quarter cells"),
        (format!("{shrub}8"), "quarter cells"),
        (
            "form = { lies = \"floor\" }\nbg = \"#101010\"".to_owned(),
            "it has no `bg`",
        ),
        (
            "form = { lies = \"wall\" }".to_owned(),
            "ground is plain ground",
        ),
        (
            "form = { lies = \"altar\" }".to_owned(),
            "ground is plain ground",
        ),
    ];
    let rows = rows.map(|(fields, why)| (ADDED, terrain_file("yew", &fields), why));
    refused_files(&rows);
    for fields in [
        format!("{tree}\nform = \"wall\""),
        format!("{shrub}2"),
        format!("{shrub}0.5"),
    ] {
        let loaded = scene("").file(ADDED, &terrain_file("yew", &fields)).load();
        assert!(loaded.is_ok(), "{fields}: {:?}", loaded.err());
    }
}

#[test]
fn a_thing_beside_its_own_ground_stands_on_it_whatever_floor_the_level_names() {
    // A tree with a road to its west and grass on its other sides stands on the grass, its own
    // ground, though the level names planks for its houses (one of Cēaptūn's trees stood
    // in a road-coloured box).
    let w = field(
        "ground = \"plank_floor\"",
        "#####\n#g@g#\n#rTg#\n#ggg#\n#####",
    )
    .world();
    let level = w.state.current();
    assert_eq!(
        level.ground_at(w.content(), Pos::new(2, 2)),
        level.terrain_at(Pos::new(3, 2))
    );
}

/// A post, a shrub, a slab, steps under a roof, and a rock, by their ids.
fn standing_things() -> Arc<Content> {
    let terrain = terrain_file;
    let text = [
        terrain("post", "form = { stands = \"grass\" }\nwalkable = false"),
        terrain("shrub", "form = { stands = \"grass\" }\nheight = 1"),
        terrain("slab", "form = { lies = \"grass\" }"),
        terrain(
            "steps",
            "form = { lies = \"plank_floor\" }\nheight = 2\nroofed = true",
        ),
        terrain(
            "rock",
            "form = \"wall\"\nwalkable = false\ntransparent = false",
        ),
    ]
    .concat();
    scene("").file(ADDED, &text).content()
}

const STANDING: [&str; 5] = ["post", "shrub", "slab", "steps", "rock"];

#[test]
fn a_glyph_casts_its_sky_shadow_by_its_height_alone() {
    // The drawn shadow and the game's sun read one height: a post with none casts
    // nothing, standing up or not; a box casts the game's own shade, never its glyph's.
    let content = standing_things();
    let casts = |id: &str| {
        let def = content.terrain(content.terrain_id(id).expect(id));
        (def.height, def.glyph_shadow_height())
    };
    assert_eq!(
        STANDING.map(casts),
        [(0, 0), (4, 4), (0, 0), (8, 8), (4, 0)]
    );
}

#[test]
fn what_is_lit_as_a_wall_casts_a_box() {
    // The light draws a wall's body dim, ink and all (`console.wgsl`): what it lights as
    // a wall (`form = "wall"`, or a feature set in one) casts its cell's square,
    // never its glyph's shadow, or its ink would go dim with the body.
    for def in builtin().terrain_defs() {
        use crate::content::Form;
        if matches!(def.form, Form::Wall | Form::InWall) {
            assert_eq!(def.shadow, crate::content::ShadowShape::Box, "{}", def.id);
        }
    }
}
