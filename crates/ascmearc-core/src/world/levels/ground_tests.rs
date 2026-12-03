//! The ground under features (`crate::ground`, docs/dev/rendering.md "Features and their
//! ground"): what a level file names, what every terrain change keeps, what the player sees and
//! remembers of it, and what the loader refuses.

use crate::content::{ContentFiles, TerrainId};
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
    // Plain ground is its own.
    assert_eq!(ground(&w, GRASS).as_deref(), Some("grass"));
}

#[test]
fn a_terrain_change_keeps_the_ground() {
    let mut w = world("ceaptun");
    // A door opened, shut, and burning; an altar spent and consecrated again.
    for terrain in ["door_open", "door_closed", "burning_doorway"] {
        becomes(&mut w, DOOR, terrain);
        let level = w.state.current();
        let named = (level.ground.get(&DOOR)).or(level.floor.as_ref());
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
fn a_broken_door_is_gone_to_its_ground_and_leaves_its_wood() {
    // The Mynster's door, on planks though the town's floor is not, broken: the doorway is the
    // planks, and its wood lies there, 1d3 billets (`door_closed.toml`'s `pieces`).
    let mut counts = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let mut w = World::new(builtin(), "ceaptun", Some(seed)).expect("world");
        let mut events = Vec::new();
        w.break_door(DOOR, &mut events);
        let door = id(&w, "door_closed");
        assert_eq!(events, vec![Event::DoorBroken { pos: DOOR, door }]);
        assert_eq!(
            w.state.current().terrain_at(DOOR),
            Some(id(&w, "plank_floor"))
        );
        let pile = &w.state.current().objects[&DOOR];
        let [stack] = &pile[..] else {
            panic!("one stack of pieces: {pile:?}");
        };
        let wood = w.content().material_id("wood").expect("wood");
        let billets = crate::piece::make(w.content(), wood, stack.count).expect("pieces");
        assert_eq!(*stack, billets);
        counts.insert(stack.count);
    }
    assert_eq!(counts, (1..=3).collect(), "1d3, each count by chance");
}

#[test]
fn a_feature_laid_on_plain_ground_stands_on_it() {
    let mut w = world("ceaptun");
    // A web spun on the grass, though the level's floor is planks; burning, it is still there.
    becomes(&mut w, GRASS, "web");
    assert_eq!(ground(&w, GRASS).as_deref(), Some("grass"));
    becomes(&mut w, GRASS, "burning_web");
    assert_eq!(w.state.current().ground.get(&GRASS), Some(&id(&w, "grass")));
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
}

#[test]
fn the_view_shows_the_ground_seen_and_remembers_it() {
    let mut w = world("ceaptun");
    let content = builtin();
    let planks = content.terrain(id(&w, "plank_floor")).bg;
    let altar = id(&w, "altar");
    // Unseen, the player knows no ground there.
    assert_eq!(w.perception().ground(ALTAR), None);
    // Into the Mynster, as far as its altar is in sight.
    run(&mut w, "move:W*20 move:S*4 open:S move:S*3");
    let view = w.perception();
    assert!(view.is_visible(ALTAR), "the altar is in sight");
    assert_eq!(view.ground(ALTAR), Some(id(&w, "plank_floor")));
    assert_eq!(view.bg(ALTAR, altar), planks);
    // The open door behind, a feature over the same planks.
    assert_eq!(view.bg(DOOR, id(&w, "door_open")), planks);
    // Plain ground and a closed door keep their own colour.
    let closed = id(&w, "door_closed");
    assert_eq!(view.bg(DOOR, closed), content.terrain(closed).bg);
    let rows = layer_rows(&w, Layer::Ground);
    assert!(
        rows.contains(&format!("{ALTAR} altar on plank_floor")),
        "{rows:?}"
    );
    // Out again and out of sight: remembered as seen, whatever the ground is now.
    run(&mut w, "move:N*5 move:E*6");
    assert!(!w.perception().is_visible(ALTAR));
    let grass = id(&w, "grass");
    w.state_mut().current_mut().ground.insert(ALTAR, grass);
    let view = w.perception();
    assert_eq!(view.ground(ALTAR), Some(id(&w, "plank_floor")));
    assert_eq!(view.bg(ALTAR, altar), planks);
    let rows = layer_rows(&w, Layer::Ground);
    assert!(
        rows.contains(&format!("{ALTAR} altar on plank_floor (remembered)")),
        "{rows:?}"
    );
}

#[test]
fn a_wall_torch_draws_over_the_wall_it_is_set_in() {
    // Before the Mynster's door, its torches in sight: the west one stands in the stone wall
    // line, the door east of it, its planks under it.
    let mut w = world("ceaptun");
    run(&mut w, "move:W*20 move:S*4");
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
        .memory
        .set(south, Some(remembered));
    assert!(
        !w.perception().is_visible(south),
        "the inside is out of sight"
    );
    assert_eq!(bg(&w), colour("wall"));
}

#[test]
fn a_feature_has_its_default_grounds_colour() {
    let content = builtin();
    let def = |name: &str| content.terrain(content.terrain_id(name).expect("a terrain"));
    for (feature, under) in [
        ("altar", "floor"),
        ("door_open", "floor"),
        ("sconce", "floor"),
        ("stairs_down", "floor"),
        ("table", "plank_floor"),
        ("gravestone", "grass"),
    ] {
        assert_eq!(def(feature).ground, content.terrain_id(under), "{feature}");
        assert_eq!(def(feature).bg, def(under).bg, "{feature}");
        assert!(def(under).is_ground() && !def(feature).is_ground());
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
    // Without either, each feature stands on its own default.
    let content = with_level("", "\"A\" = \"altar\"\n\"B\" = \"sconce\"").expect("it loads");
    let template = content.level("t").expect("the level");
    assert_eq!((template.floor, template.ground.len()), (None, 0));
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
