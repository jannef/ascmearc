//! Seals' content (`seal.rs`, `data/seals.toml`) and a level plan's `walls` and `no_teleport`
//! (`dungeon.rs`; docs/design/level-generators.md §5.1, §5.2): what loads, what the loader
//! refuses, and the floors made with them, on the showcase's Depths.

use super::*;
use crate::mapgen::{Visit, generate_for};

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
    let seals = content.seals().expect("data/seals.toml");
    let ids: Vec<&str> = seals.marks.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["hand", "eye", "wheel", "tree", "serpent", "crown"]);
    let run: Vec<&str> = (seals.marks.iter())
        .filter(|m| m.scope == SealScope::Run)
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(run, ["crown"], "the showcase's pair's");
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
    let seals = content.seals().expect("seals");
    assert_eq!(seals.mark("hand").expect("hand").scope, SealScope::Run);
    let err = load_with(file, "id = \"eye\"", "id = \"hand\"").expect_err("twice");
    assert!(err.contains("mark `hand` is given twice"), "{err}");
    let err = load_with(file, "scope = \"level\"", "scope = \"floor\"").expect_err("scope");
    assert!(err.contains("data/seals.toml"), "{err}");
    // The gate a door: refused.
    let gate = "data/terrain/996-seal_gate.toml";
    let err = load_with(
        gate,
        "walkable = false\n",
        "walkable = false\nopens_to = \"seal_gate_open\"\n",
    )
    .expect_err("a door");
    assert!(err.contains("`seal_gate` is solid, no door"), "{err}");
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
    ] {
        let err = depths_with(walls).expect_err(walls);
        assert!(err.contains(wants), "{walls}: {err}");
    }
    let err =
        depths_with("walls = \"adamant\"\nroom_effects = { favoured = { great_treasury = 10 } }");
    let err = err.expect_err("a favoured sealed room");
    assert!(err.contains("no sealed room"), "{err}");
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

#[test]
fn a_floor_where_teleports_fail_has_no_teleport_trap() {
    let teleport = |content: &Content, level: &LevelTemplate| {
        (level.traps.values()).any(|t| content.trap(t.kind).effect == TrapEffect::Teleport)
    };
    let plain = Content::builtin().expect("content");
    let barred = depths_with("no_teleport = true").expect("loads");
    assert!(
        barred
            .dungeon("depths")
            .expect("depths")
            .plan(2)
            .expect("2")
            .no_teleport
    );
    let seeds = 0..40;
    let before = seeds
        .clone()
        .filter(|&s| teleport(&plain, &floor(&plain, s, 1)))
        .count();
    assert!(before > 0, "the Depths lay teleport traps");
    for seed in seeds {
        let level = floor(&barred, seed, 1);
        assert!(level.no_teleport);
        assert!(!level.traps.is_empty(), "the other traps still");
        assert!(!teleport(&barred, &level), "{seed}");
    }
}

const GRUNDLEAS: &str = "campaigns/ascmearc/data/dungeons/grundleas.toml";

#[test]
fn grundleas_fifth_floor_is_the_seal_puzzle() {
    let content = Content::builtin().expect("content");
    let def = content.dungeon("grundleas").expect("Grundlēas");
    let fifth = def.plan(5).expect("5");
    assert_eq!(fifth.seals, [2, 3]);
    assert_eq!(fifth.walls.as_deref(), Some("adamant"));
    assert!(fifth.no_teleport);
    assert!(def.pinned(5) && !def.pinned(4) && !def.pinned(6));
    assert_eq!(def.pinned_floors(), vec![5]);
    for depth in [1, 4, 6, 40] {
        let plan = def.plan(depth).expect("a floor");
        assert_eq!(plan.seals, [0, 0], "{depth}");
        assert!(!plan.no_teleport, "{depth}");
    }
    // An unstable room would only say each time that it cannot warp: none is drawn there.
    let unstable = (0..content.room_effects.defs().len())
        .map(|i| RoomEffectId(i as u8))
        .find(|&r| content.room_effect(r).id == "unstable")
        .expect("the unstable room");
    assert!(fifth.room_odds.banned.contains(&unstable));
    assert!(!def.plan(4).expect("4").room_odds.banned.contains(&unstable));
}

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
        let err = load_with(GRUNDLEAS, row, to).expect_err(to);
        assert!(err.contains(wants), "{to}: {err}");
    }
}
