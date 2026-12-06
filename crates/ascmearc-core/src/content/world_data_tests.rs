//! The world's data (`content/world_data.rs`): the surface's levels placed in their chunks, and
//! the load checks (docs/design/continuous-world.md §4).

use super::{Content, ContentFiles, SurfaceChunk};
use crate::chunk::Chunk;
use crate::test_support::builtin;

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

#[test]
fn a_world_level_121_columns_wide_is_refused() {
    let map = ".".repeat(121);
    let wide = format!("name = \"Wide\"\nkind = \"outdoor\"\nmap = '''\n{map}\n'''\n");
    let err = edited(
        |t| format!("{t}\n[[surface]]\nlevel = \"wide\"\nchunk = [60, 30]\n"),
        &[("campaigns/ascmearc/levels/wide.toml", &wide)],
    )
    .expect_err("a level wider than a chunk");
    assert!(err.contains("level `wide` is 121 × 1"), "{err}");
}

#[test]
fn two_levels_placed_in_one_chunk_are_refused() {
    // Holtwīc moved into Cēaptūn's square.
    let err = edited(|t| t.replace("chunk = [18, 17]", "chunk = [18, 28]"), &[])
        .expect_err("two levels in one chunk");
    assert!(
        err.contains("chunk (18, 28) holds `ceaptun` already"),
        "{err}"
    );
}

#[test]
fn a_level_placed_away_from_its_location_is_refused() {
    let err = edited(|t| t.replace("chunk = [18, 17]", "chunk = [60, 30]"), &[])
        .expect_err("Holtwīc away from its square");
    assert!(err.contains("`holtwic`"), "{err}");
    assert!(err.contains("(18, 17)"), "{err}");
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
fn every_square_of_the_map_is_a_surface_chunk_and_nothing_beyond() {
    let content = builtin();
    let world = content.world_of("ascmearc").expect("the Ascmearc's world");
    let map = content.overworld_of("ascmearc").expect("its map");
    let (w, h) = (map.terrain.width(), map.terrain.height());
    assert!(world.surface(Chunk::new(w - 1, h - 1)).is_some());
    for outside in [Chunk::new(w, 0), Chunk::new(0, h), Chunk::new(-1, 0)] {
        assert_eq!(world.surface(outside), None, "{outside:?}");
    }
}
