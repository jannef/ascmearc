//! The tower kind's fields and what the loader refuses (`tower.rs`), on the showcase's test tower;
//! and the towers' terrain and level fields (docs/dev/world.md): the six terrain types,
//! their flags (nothing of the shell breaks; air and windows pass sight), the two-storey test
//! tower's shape, and what the loader refuses of `below` and `storey`.

use super::tower::far_corner;
use super::*;
use crate::geom::Pos;
use crate::test_support::refused;
use std::sync::Arc;

const BRANCH: &str = "campaigns/showcase/data/dungeons/tower_climb.toml";
const CLEARING: &str = "campaigns/showcase/levels/tower_climb.toml";
const TOP: &str = "campaigns/showcase/levels/tower_climb_top.toml";

#[test]
fn a_tower_refuses_what_belongs_to_a_dungeon() {
    let no = |from: &str, to: &str, field: &str| {
        refused(&[(BRANCH, from, to, &format!("a tower has no `{field}`"))]);
    };
    // The branch fields, after `kind`.
    let kind = "kind = \"tower\"\n";
    for (field, line) in [
        ("depth", "depth = 2"),
        ("bottom", "bottom = \"tower_climb_top\""),
        ("below", "below = \"depths:3\""),
    ] {
        no(kind, &format!("{kind}{line}\n"), field);
    }
    // The level fields, in the template.
    let generator = "generator = { kind = \"tower\" }\n";
    for (field, line) in [
        ("size", "size = [48, 20]"),
        ("secret_doors", "secret_doors = [1, 2]"),
        ("key", "key = \"rusty_key\""),
        ("ores", "ores = []"),
        ("temperature", "temperature = 9"),
    ] {
        no(generator, &format!("{generator}{line}\n"), field);
    }
    // And in a row of the floors' own, after the template's fields.
    let last = "room_effects = { chance = 0 }\n";
    let row = |text: &str| format!("{last}[[dungeon.levels]]\nfrom = 1\n{text}\n");
    no(last, &row("vaults = [\"barrow_chamber\"]"), "vaults");
    no(last, &row("temperature = 9"), "temperature");
    refused(&[(
        BRANCH,
        last,
        &row("generator = { kind = \"voronoi\" }"),
        "a tower's `generator` is \"tower\"",
    )]);
}

#[test]
fn a_tower_takes_the_tower_generator_and_only_a_tower_does() {
    refused(&[
        (
            BRANCH,
            "generator = { kind = \"tower\" }",
            "generator = { kind = \"voronoi\" }",
            "a tower's `generator` is \"tower\"",
        ),
        (
            BRANCH,
            "kind = \"tower\"\n",
            "",
            "belong to `kind = \"tower\"`",
        ),
        (
            BRANCH,
            "floors = 4",
            "floors = 2",
            "no floor between its ground and its top",
        ),
        (
            BRANCH,
            "top = \"tower_climb_top\"\n",
            "",
            "needs `floors`, `clearing`, and `top`",
        ),
        // The Depths are no tower.
        (
            "campaigns/showcase/data/dungeons/showcase.toml",
            "generator = { kind = \"voronoi\" }",
            "generator = { kind = \"tower\" }",
            "only `kind = \"tower\"` takes",
        ),
    ]);
}

#[test]
fn the_clearing_and_the_top_must_fit() {
    refused(&[
        (
            BRANCH,
            "clearing = \"tower_climb\"",
            "clearing = \"hub\"",
            "is no outdoor level of its campaign",
        ),
        // The clearing's `<` must climb to the first floor from inside the tower.
        (
            CLEARING,
            "to = \"tower_climb_floors:1\"",
            "to = \"hub\"",
            "no `<` to `tower_climb_floors:1` inside",
        ),
        // The top's `>` must lead back to the highest floor where its `<` stands.
        (
            TOP,
            "pppppp>W",
            "ppppp>pW",
            "with a `>` back to `tower_climb_floors:2` at (32, 14)",
        ),
        (
            TOP,
            "to = \"tower_climb_floors:2\"",
            "to = \"tower_climb_floors:1\"",
            "`top = \"tower_climb_top\"`",
        ),
    ]);
}

#[test]
fn the_far_corner_is_the_farthest_walk_ties_clockwise() {
    let inside = (Pos::new(1, 1), Pos::new(10, 5));
    assert_eq!(far_corner(inside, Pos::new(1, 1)), Pos::new(10, 5));
    assert_eq!(far_corner(inside, Pos::new(10, 5)), Pos::new(1, 1));
    assert_eq!(far_corner(inside, Pos::new(9, 2)), Pos::new(1, 5));
    // The middle of a square: every corner as far; the first clockwise from the top left.
    let square = (Pos::new(0, 0), Pos::new(4, 4));
    assert_eq!(far_corner(square, Pos::new(2, 2)), Pos::new(0, 0));
}

fn content() -> Arc<Content> {
    crate::test_support::builtin()
}

fn terrain<'a>(content: &'a Content, id: &str) -> &'a TerrainDef {
    content.terrain(content.terrain_id(id).expect(id))
}

#[test]
fn the_towers_air_passes_sound_and_its_wall_blocks_it() {
    let content = content();
    // The air and the window pass sound (`muffle` is `None` only on solid terrain), the wall
    // blocks it.
    assert!(terrain(&content, "air").muffle.is_some());
    assert!(terrain(&content, "window").muffle.is_some());
    assert!(terrain(&content, "tower_wall").muffle.is_none());
    assert_eq!(content.air(), content.terrain_id("air"));
}

/// The test tower: the upper floor names the clearing, one storey below, and both are the same
/// size with the footprint on the same cells.
#[test]
fn the_showcase_tower_top_stands_over_the_clearing() {
    let content = content();
    let top = content.level("tower_top").expect("the tower top");
    let clearing = content.level("clearing").expect("the clearing");
    assert_eq!((top.below.as_deref(), top.storey), (Some("clearing"), 1));
    assert_eq!((clearing.below.as_deref(), clearing.storey), (None, 0));
    assert_eq!(
        (top.terrain.width(), top.terrain.height()),
        (clearing.terrain.width(), clearing.terrain.height())
    );
    let wall = content.terrain_id("tower_wall").expect("tower wall");
    let air = content.air().expect("air");
    for (p, &t) in top.terrain.iter() {
        let (x, y) = (p.x, p.y);
        let footprint = (22..=36).contains(&x) && (5..=13).contains(&y);
        assert_eq!(t == air, !footprint, "air at {p} iff outside the footprint");
        // The shell below carries the floor above: no air over a wall of the ground floor.
        if clearing.terrain[p] == wall {
            assert!(footprint, "the wall at {p} is outside the footprint");
        }
    }
    // The stair runs through the tower: the `>` above over the `<` below.
    let up = (clearing.stairs.iter())
        .find(|s| s.dir == StairsDir::Up)
        .expect("the stair up");
    let down = (top.stairs.iter())
        .find(|s| s.dir == StairsDir::Down)
        .expect("the stair down");
    assert_eq!(up.pos, down.pos);
    assert_eq!(down.to.as_deref(), Some("clearing"));
    assert_eq!(up.to.as_deref(), Some("tower_top"));
}

/// A level with a `below` is refused unless it names a hand-made outdoor level of its size.
fn with_top(level: &str) -> Result<Content, ContentError> {
    let mut files = ContentFiles::builtin();
    files.insert("campaigns/showcase/levels/tower_top.toml", level);
    Content::load(&files)
}

#[test]
fn storey_without_below_and_a_below_of_the_wrong_shape_are_refused() {
    let map = |below: &str, storey: u8| {
        let mut text = String::from("name = \"T\"\nkind = \"outdoor\"\n");
        if !below.is_empty() {
            text.push_str(&format!("below = \"{below}\"\n"));
        }
        if storey > 0 {
            text.push_str(&format!("storey = {storey}\n"));
        }
        text.push_str("map = '''\n");
        for _ in 0..22 {
            text.push_str(&"_".repeat(60));
            text.push('\n');
        }
        text.push_str("'''\n[legend]\n\"_\" = \"air\"\n");
        text
    };
    let err = with_top(&map("", 1)).unwrap_err().to_string();
    assert!(
        err.contains("`storey`") && err.contains("needs a `below`"),
        "{err}"
    );
    let err = with_top(&map("tower_top", 1)).unwrap_err().to_string();
    assert!(err.contains("names the level itself"), "{err}");
    // A level of another size (the hub), a dungeon (the trap hall), a branch level, and an
    // unknown level are no `below`.
    for below in ["hub", "trap_hall", "depths:1", "nowhere"] {
        let err = with_top(&map(below, 1)).unwrap_err().to_string();
        assert!(err.contains(&format!("`below = \"{below}\"`")), "{err}");
        assert!(
            err.contains("outdoor level of its campaign and size (60×22)"),
            "{err}"
        );
    }
    // The courtyard is outdoor but another size.
    let err = with_top(&map("courtyard", 1)).unwrap_err().to_string();
    assert!(err.contains("`below = \"courtyard\"`"), "{err}");
    // The clearing fits; the stair down goes with the level file here, so the clearing's `<`
    // leads to a level with no way back, which is allowed.
    with_top(&map("clearing", 3)).expect("a third storey over the clearing");
}

#[test]
fn a_levels_ground_noise_defaults_to_one_and_a_negative_is_refused() {
    let level = |extra: &str| {
        let mut text = format!("name = \"T\"\nkind = \"outdoor\"\n{extra}map = '''\n");
        for _ in 0..22 {
            text.push_str(&"_".repeat(60));
            text.push('\n');
        }
        text.push_str("'''\n[legend]\n\"_\" = \"air\"\n");
        text
    };
    let strength = |extra: &str| {
        let content = with_top(&level(extra)).expect("loads");
        content.level("tower_top").unwrap().ground_noise_pct
    };
    assert_eq!((strength(""), strength("ground_noise = 2.5\n")), (100, 250));
    assert_eq!(strength("ground_noise = 0\n"), 0);
    let err = with_top(&level("ground_noise = -1.0\n")).unwrap_err();
    assert!(err.to_string().contains("`ground_noise`"), "{err}");
}
