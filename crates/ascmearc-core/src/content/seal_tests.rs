//! Seals' content (`seal.rs`, `data/seals.toml`) and a level plan's `walls` and `no_teleport`
//! (`dungeon.rs`): what loads, what the loader
//! refuses, and the floors made with them, on the showcase's Depths.

use super::*;
use crate::mapgen::{Visit, generate_for};
use crate::test_support::refused;

const DEPTHS: &str = "campaigns/showcase/data/dungeons/showcase.toml";
/// The last line of the Depths' template.
const TEMPLATE_END: &str = "temperature = 10\n";

/// The content with `path`'s text `from` replaced by `to`, loaded.
fn load_with(path: &str, from: &str, to: &str) -> Result<Content, String> {
    let mut files = ContentFiles::builtin();
    let text = files.get(path).expect("the file").to_string();
    assert!(text.contains(from), "{from}");
    files.insert(path, &text.replacen(from, to, 1));
    Content::load(&files).map_err(|e| e.to_string())
}

/// The Depths' template with `lines` added.
fn depths_with(lines: &str) -> Result<Content, String> {
    load_with(DEPTHS, TEMPLATE_END, &format!("{TEMPLATE_END}{lines}\n"))
}

#[test]
fn the_marks_and_the_three_terrains_load() {
    let content = Content::builtin().expect("content");
    let seals = content.seals();
    let gate = content.terrain(seals.gate);
    assert!(!gate.walkable && gate.transparent, "a grille, seen through");
    for t in [seals.gate, seals.gate_open, seals.stone] {
        let def = content.terrain(t);
        assert!(
            !def.is_closed_door() && !def.is_open_door(),
            "{}: no door",
            def.id
        );
        assert!(def.breaks.is_none() && def.burn.is_none(), "{}", def.id);
    }
    assert!(content.terrain(seals.gate_open).walkable);
    assert!(!content.terrain(seals.stone).walkable);
}

#[test]
fn a_run_mark_loads_and_a_broken_file_is_refused() {
    let file = "data/seals.toml";
    let hand = "id = \"hand\"\nname = \"hand\"\nfg = \"#d8b070\"\nscope = \"level\"";
    let content = load_with(file, hand, &hand.replace("\"level\"", "\"run\"")).expect("loads");
    let seals = content.seals();
    assert_eq!(seals.mark("hand").expect("hand").scope, SealScope::Run);
    refused(&[
        (
            file,
            "id = \"eye\"",
            "id = \"hand\"",
            "mark `hand` is given twice",
        ),
        (
            file,
            "scope = \"level\"",
            "scope = \"floor\"",
            "data/seals.toml",
        ),
        // The gate a door: refused.
        (
            "data/terrain/996-seal_gate.toml",
            "walkable = false\n",
            "walkable = false\nopens_to = \"seal_gate_open\"\n",
            "`seal_gate` is solid, no door",
        ),
    ]);
}

#[test]
fn walls_are_a_solid_terrain_nothing_breaks_with_no_veins_beside_them() {
    let content = depths_with("walls = \"adamant\"").expect("loads");
    let def = content.dungeon("depths").expect("depths");
    let plan = def.plan(1).expect("depth 1");
    assert_eq!(plan.walls.as_deref(), Some("adamant"));
    // Every sealed room is banned from its draws.
    let rooms = content.room_effects();
    let sealed: Vec<_> = (0..rooms.defs().len())
        .map(|i| RoomEffectId(i as u8))
        .filter(|&r| rooms.get(r).sealed.is_some())
        .collect();
    assert!(!sealed.is_empty());
    assert!(sealed.iter().all(|r| plan.room_odds.bans(*r)));
    for (walls, wants) in [
        ("walls = \"wall\"", "nothing breaks or burns"),
        ("walls = \"floor\"", "nothing breaks or burns"),
        ("walls = \"window\"", "nothing breaks or burns"),
        ("walls = \"nothing\"", "unknown terrain `nothing`"),
        (
            "walls = \"adamant\"\nores = [\"iron\"]",
            "not both `walls` and `ores`",
        ),
        (
            "walls = \"adamant\"\nroom_effects = { favoured = { great_treasury = 10 } }",
            "no sealed room",
        ),
    ] {
        let to = format!("{TEMPLATE_END}{walls}\n");
        refused(&[(DEPTHS, TEMPLATE_END, &to, wants)]);
    }
}

/// Floor `depth` of the Depths of `content` made from `seed`.
fn floor(content: &Content, seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("depths:{depth}");
    generate_for(content, ("showcase", seed), &id, None, &Visit::default()).expect("made")
}

#[test]
fn a_floor_with_walls_is_built_of_them_and_has_no_veins() {
    let content = depths_with("walls = \"adamant\"").expect("loads");
    let adamant = content.terrain_id("adamant").expect("adamant");
    let wall = content.terrain_id("wall").expect("wall");
    for seed in 0..6 {
        for depth in [1, 4] {
            let level = floor(&content, seed, depth);
            let ids: Vec<&str> = (level.terrain.iter())
                .map(|(_, t)| content.terrain(*t).id.as_str())
                .collect();
            assert!(level.terrain.iter().any(|(_, t)| *t == adamant));
            let walls: Vec<_> = (level.terrain.iter())
                .filter(|(_, t)| **t == wall)
                .map(|(p, _)| p)
                .collect();
            assert!(
                walls.is_empty(),
                "{seed}:{depth} {walls:?} {:?}",
                level.places
            );
            assert!(
                !ids.iter().any(|id| id.starts_with("vein_")),
                "{seed}:{depth}"
            );
        }
    }
}

const GRUNDLEAS: &str = "campaigns/ascmearc/data/dungeons/grundleas.toml";

#[test]
fn seals_are_refused_without_what_holds_the_puzzle() {
    let row = "walls = \"adamant\"\nno_teleport = true\nseals = [2, 3]\n";
    for (to, wants) in [
        ("no_teleport = true\nseals = [2, 3]\n", "needs `walls`"),
        (
            "walls = \"adamant\"\nseals = [2, 3]\n",
            "`no_teleport = true`",
        ),
        (
            "walls = \"adamant\"\nno_teleport = true\nseals = [0, 2]\n",
            "at least 1",
        ),
        (
            "walls = \"adamant\"\nno_teleport = true\nseals = [3, 2]\n",
            "[fewest, most]",
        ),
        (
            "walls = \"adamant\"\nno_teleport = true\nseals = [2, 9]\n",
            "9 gates, and data/seals.toml has 5 marks",
        ),
        (
            "walls = \"adamant\"\nno_teleport = true\nseals = [2, 3]\ngenerator = { kind = \"caves\" }\nsize = [100, 40]\n",
            "a `rooms` floor only",
        ),
    ] {
        refused(&[(GRUNDLEAS, row, to, wants)]);
    }
}

#[test]
fn a_branchs_ground_noise_reaches_its_floors_and_a_row_overrides_it() {
    let content = depths_with("ground_noise = 2.5").expect("loads");
    assert_eq!(floor(&content, 1, 1).ground_noise(), 2.5);
    let mut files = ContentFiles::builtin();
    let text = files.get(DEPTHS).expect("the file").to_string();
    let text = text.replacen(
        TEMPLATE_END,
        &format!("{TEMPLATE_END}ground_noise = 2.5\n"),
        1,
    );
    files.insert(
        DEPTHS,
        &text.replacen(
            "from = 3\nto = 4\n",
            "from = 3\nto = 4\nground_noise = 0.5\n",
            1,
        ),
    );
    let content = Content::load(&files).expect("loads");
    assert_eq!(floor(&content, 1, 3).ground_noise(), 0.5);
    assert_eq!(floor(&content, 1, 1).ground_noise(), 2.5);
    assert_eq!(
        floor(&Content::builtin().unwrap(), 1, 1).ground_noise(),
        1.0
    );
    for bad in ["-1", "10.5"] {
        let err = depths_with(&format!("ground_noise = {bad}"))
            .err()
            .expect("refused");
        assert!(err.contains("`ground_noise`"), "{err}");
    }
}
