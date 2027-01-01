//! The plan of a campaign's world (`content/plan.rs`): the shipped one, and the load checks.

use super::{StairsDir, Turn, lies};
use crate::chunk::{CHUNK, Chunk, chunks_of};
use crate::test_support::{CONTENT, scene};

/// Every floor of the Ascmearc's bounded branches and every hand-made level under another place is
/// in the world, but for what lies outside it, and owns its chunks.
#[test]
fn the_shipped_worlds_places_each_own_their_chunks() {
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let mut outside = Vec::new();
    for def in CONTENT
        .dungeons()
        .filter(|d| d.campaign.as_deref() == Some("ascmearc"))
    {
        for depth in 1..=def.depth {
            let id = def.level_id(depth);
            let Some(place) = world.place(&id) else {
                outside.push(def.id.as_str());
                break;
            };
            assert_eq!(place.z, def.z(depth), "{id}");
            for c in chunks_of(place.cells) {
                assert_eq!(world.places().at(c, place.z), Some(id.as_str()));
            }
        }
    }
    assert_eq!(outside, ["deathwic", "meynbew"]);
}

/// Each crypt and cellar lies in one chunk, its `<` under the way down of the one above.
#[test]
fn every_hand_made_levels_stair_lies_under_the_one_above() {
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let mut under = 0;
    for level in CONTENT.levels() {
        for link in level.stairs.iter().filter(|s| s.dir == StairsDir::Up) {
            let above = link.to.as_deref().and_then(|to| CONTENT.level(to));
            let Some((above, down)) =
                above.and_then(|a| Some((a, a.way(StairsDir::Down, &level.id)?)))
            else {
                continue;
            };
            let Some(place) = world.place(&level.id) else {
                continue;
            };
            let above = world.place(&above.id).expect("placed");
            assert_eq!(place.cell(link.pos), above.cell(down), "{}", level.id);
            assert_eq!(chunks_of(place.cells).count(), 1, "{}", level.id);
            assert_eq!(place.z, above.z + 2);
            under += 1;
        }
    }
    assert!(under > 0);
}

#[test]
fn a_world_whose_places_do_not_fit_together_is_refused() {
    let cave = ("lytelscraef", "size = [60, 30]");
    let bottom = ("lytelscraef", "from = 3");
    let hir = ("skeul_hir", "chunk = [0, -1]");
    let out = ("wulfeshol", "size = [100, 40]");
    for ((file, from), to, refusal) in [
        (
            hir,
            "chunk = [0, 0]",
            "`skeul_hir:1` at chunk (6, 89), z = 24: `gimmwic` lies there",
        ),
        (hir, "chunk = [0, -2]", "they do not lie side by side"),
        (
            bottom,
            "from = 3\nchunk = [1, 0]",
            "floor 3 shares no chunk with the floor above it",
        ),
        (
            ("deathwic", "size = [80, 21]"),
            "size = [80, 21]\nz = 4",
            "lies outside the world",
        ),
        (bottom, "from = 3\nz = 7", "floors lie at even depths"),
        (out, "size = [100, 40]\nchunk = [-90, 0]", "off the map"),
        (
            bottom,
            "from = 3\nsize = [130, 130]",
            "covers 4 chunks of 120x120: at most 2 for Caves",
        ),
        (
            cave,
            "size = [60, 30]\nchunk = [-3, 29]",
            "entrance: lies on the land, no `chunk` or `z`",
        ),
        (
            out,
            "size = [100, 40]\nchunk = [8, -44]",
            "under the entrance of an endless branch",
        ),
        (
            out,
            "size = [100, 40]\nchunk = [1, 0]",
            "does not lie under its entrance's square",
        ),
    ] {
        let path = format!("campaigns/ascmearc/data/dungeons/{file}.toml");
        let scene = scene("").with_a_hidden_stair();
        let said = scene.edit(&path, from, to).refusal();
        assert!(said.contains(refusal), "{file}, {to}: {said}");
    }
    // A level with a special room stands as it is drawn, though it would fit turned.
    let world = CONTENT.world_of("ascmearc").expect("a world");
    let turned = |id: &str| world.place(id).is_some_and(|p| p.turn != Turn::NONE);
    let crypt = CONTENT.levels().find(|l| turned(&l.id)).expect("a crypt");
    let path = format!("campaigns/ascmearc/levels/{}.toml", crypt.id);
    let room = "[[room]]\neffect = \"hearth\"\narea = [2, 2, 8, 8]\n\n[burial]";
    let said = scene("").edit(&path, "[burial]", room).refusal();
    assert!(said.contains("turned any way it may be"), "{said}");
    // The stair to the second floor would pass through the third.
    let path = "campaigns/ascmearc/data/dungeons/lytelscraef.toml";
    let said = (scene("").edit(path, "from = 2", "from = 2\nz = 6"))
        .edit(path, "from = 3", "from = 3\nz = 4")
        .refusal();
    assert!(
        said.contains("at z = 4, where `lytelscraef:3` is"),
        "{said}"
    );
}

#[test]
fn a_large_floor_lies_centred_in_its_chunks() {
    let floor = lies(Chunk::new(-1, 0), (3 * CHUNK - 40, 60));
    assert_eq!((floor.x, floor.y), (20 - CHUNK, 30));
    let chunks: Vec<Chunk> = chunks_of(floor).collect();
    assert_eq!(chunks, [-1, 0, 1].map(|x| Chunk::new(x, 0)));
}
