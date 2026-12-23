//! Seals' content (`seal.rs`, `data/seals.toml`) and a level plan's `walls` and `no_teleport`
//! (`dungeon.rs`): what loads, what the loader
//! refuses, and the floors made with them, on the showcase's Depths.

use super::table::tests::{edited, in_builtin, refused_edits, refused_rules};
use super::*;
use crate::mapgen::{Visit, generate_for};
use crate::test_support::{builtin, refused, scene};

const DEPTHS: &str = "campaigns/showcase/data/dungeons/showcase.toml";
/// The last line of the Depths' template.
const TEMPLATE_END: &str = "temperature = 10\n";

/// The branches of the dungeon file `text`, read alone.
fn branches(text: &str) -> Result<Vec<DungeonDef>, ContentError> {
    let content = builtin();
    in_builtin(|| {
        let file: dungeon::DungeonFile =
            toml::from_str(text).map_err(|e| ContentError::new("", e.to_string()))?;
        let mut branches = file.resolve("", &content)?;
        for branch in &mut branches {
            let walls = branch.check_walls(&content);
            walls.map_err(|m| ContentError::new(&branch.id, m))?;
        }
        Ok(branches)
    })
}

/// The Depths' template with `lines` added.
fn depths_with(lines: &str) -> String {
    format!("{TEMPLATE_END}{lines}\n")
}

#[test]
fn a_broken_seals_file_is_refused() {
    refused_rules::<SealRules>(&[
        (
            "id = \"eye\"",
            "id = \"hand\"",
            "duplicate seal mark id `hand`",
        ),
        (
            "scope = \"level\"",
            "scope = \"floor\"",
            "unknown variant `floor`",
        ),
    ]);
    // The gate a door, or of a stuff that burns.
    let solid = "walkable = false\n";
    let burn = "burn = { burns = 60, burning = \"burning_tree\", \
                catch = { clear = 1, overcast = 1, rain = 1, heavy_rain = 1 } }\n";
    for field in ["opens_to = \"seal_gate_open\"\n", burn] {
        refused(&[(
            "data/terrain/996-seal_gate.toml",
            solid,
            &format!("{solid}{field}"),
            "`seal_gate` is solid, no door",
        )]);
    }
}

#[test]
fn walls_are_a_solid_terrain_nothing_breaks_with_no_veins_beside_them() {
    let content = builtin();
    let text = edited(DEPTHS, TEMPLATE_END, &depths_with("walls = \"adamant\""));
    let defs = branches(&text).expect("reads");
    let depths = defs.iter().find(|d| d.id == "depths").expect("depths");
    let plan = depths.plan(1).expect("depth 1");
    assert_eq!(plan.walls, content.terrain_id("adamant"));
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
        let to = depths_with(walls);
        refused_edits(DEPTHS, branches, &[(TEMPLATE_END, &to, wants)]);
    }
}

/// Floor `depth` of the Depths of `content` made from `seed`.
fn floor(content: &Content, seed: u64, depth: u32) -> LevelTemplate {
    let id = format!("depths:{depth}");
    generate_for(content, ("showcase", seed), &id, None, &Visit::default()).expect("made")
}

#[test]
fn a_floor_with_walls_is_built_of_them_and_has_no_veins() {
    let walls = depths_with("walls = \"adamant\"");
    let content = scene("").edit(DEPTHS, TEMPLATE_END, &walls).content();
    let adamant = content.terrain_id("adamant").expect("adamant");
    let wall = content.terrain_id("wall").expect("wall");
    // Rooms, then caves.
    for depth in [1, 4] {
        let level = floor(&content, 1, depth);
        assert!(level.terrain.iter().any(|(_, t)| *t == adamant));
        for (p, &t) in level.terrain.iter() {
            let id = &content.terrain(t).id;
            assert!(
                t != wall && !id.starts_with("vein_"),
                "{depth}: {id} at {p}"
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
            "a floor of rooms only",
        ),
    ] {
        refused_edits(GRUNDLEAS, branches, &[(row, to, wants)]);
    }
}

#[test]
fn a_branchs_ground_noise_reaches_its_floors_and_a_rows_own_wins() {
    let row = "from = 3\nto = 4\n";
    let content = scene("")
        .edit(DEPTHS, TEMPLATE_END, &depths_with("ground_noise = 2.5"))
        .edit(DEPTHS, row, &format!("{row}ground_noise = 0.5\n"))
        .content();
    let pct = |content: &Content, depth| floor(content, 1, depth).ground_noise_pct;
    assert_eq!([pct(&content, 1), pct(&content, 3)], [250, 50]);
    assert_eq!(pct(&builtin(), 1), 100);
    let (low, high) = (
        depths_with("ground_noise = -1"),
        depths_with("ground_noise = 10.5"),
    );
    refused_edits(
        DEPTHS,
        branches,
        &[
            (TEMPLATE_END, &low, "`ground_noise`"),
            (TEMPLATE_END, &high, "`ground_noise`"),
        ],
    );
}
