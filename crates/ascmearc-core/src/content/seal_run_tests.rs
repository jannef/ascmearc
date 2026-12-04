//! Marks of the run placed by content (`seal_run.rs`; docs/design/level-generators.md §5.5): the
//! showcase's pair loads (the Crown cell's gate on the Depths, its stone on the test tower's top),
//! each load check refuses a file made to break it, and a turned vault's gate keeps its inner
//! side.

use super::*;
use crate::geom::{Dir, Pos};

const CELL: &str = "campaigns/showcase/vaults/crown_cell.toml";
const TOP: &str = "campaigns/showcase/levels/tower_climb_top.toml";
const DEPTHS: &str = "campaigns/showcase/data/dungeons/showcase.toml";
const STONE: &str = "\"S\" = { terrain = \"seal_stone\", mark = \"crown\" }";
const GATE: &str = "\"G\" = { terrain = \"seal_gate\", mark = \"crown\" }";
const LOOT: &str = "\"$\" = { terrain = \"floor\", loot = \"rare\" }";

/// The built-in content with each `(path, from, to)` replaced once and each `(path, text)` added,
/// loaded.
fn load(edits: &[(&str, &str, &str)], added: &[(&str, &str)]) -> Result<Content, String> {
    let mut files = ContentFiles::builtin();
    for (path, from, to) in edits {
        let text = files.get(path).expect("the file").to_string();
        assert!(text.contains(from), "{path}: {from}");
        files.insert(path, &text.replacen(from, to, 1));
    }
    for (path, text) in added {
        files.insert(path, text);
    }
    Content::load(&files).map_err(|e| e.to_string())
}

fn refused(edits: &[(&str, &str, &str)], added: &[(&str, &str)], wants: &str) {
    let err = load(edits, added).expect_err(wants);
    assert!(err.contains(wants), "wants {wants:?}: {err}");
}

fn cell(content: &Content) -> &Vault {
    (content.vaults().iter())
        .find(|v| v.id() == "crown_cell")
        .expect("the Crown cell")
}

#[test]
fn the_showcase_pair_loads() {
    let content = Content::builtin().expect("content");
    let seals = content.seals().expect("seals");
    assert_eq!(seals.mark("crown").expect("crown").scope, SealScope::Run);
    // The gate: between the antechamber and the cell, opening from the cell, to the east.
    let vault = cell(&content);
    assert!(vault.pinned, "the sixth floor of the Depths names it");
    let gates: Vec<_> = vault.template.seals.gates.iter().collect();
    let crown = SealGate {
        mark: "crown".into(),
        inner: Dir::E,
    };
    assert_eq!(gates, [(&Pos::new(5, 2), &crown)]);
    assert!(vault.template.seals.stones.is_empty());
    // The stone: on the test tower's top, two cells up and one west of its `>`.
    let top = content.level("tower_climb_top").expect("the top");
    let stone = SealStone {
        mark: "crown".into(),
        struck: false,
    };
    let stones: Vec<_> = top.seals.stones.iter().collect();
    assert_eq!(stones, [(&Pos::new(31, 12), &stone)]);
    assert!(top.seals.gates.is_empty());
}

#[test]
fn a_gate_must_shut_one_side_in_with_walls_nothing_breaks() {
    // Breakable walls: the cell leads out as the antechamber does.
    let breakable = [(CELL, "\"A\" = \"adamant\"", "\"A\" = \"wall\"")];
    refused(&breakable, &[], "keeps nothing");
    // A gate with walls before and behind it, not between two open cells.
    let sideways = [(
        CELL,
        "AAAAAAAAAAA\nA....A....A\nA..*.G",
        "AGAAAAAAAAA\nA....A....A\nA..*.A",
    )];
    refused(&sideways, &[], "stands between two open cells");
}

#[test]
fn a_seal_placed_by_hand_bears_a_mark_of_the_run() {
    refused(
        &[(CELL, GATE, "\"G\" = \"seal_gate\"")],
        &[],
        "needs its `mark`",
    );
    let level_mark = [(CELL, "mark = \"crown\"", "mark = \"hand\"")];
    refused(&level_mark, &[], "is a mark of the level");
    let unknown = [(CELL, "mark = \"crown\"", "mark = \"moon\"")];
    refused(&unknown, &[], "no mark `moon`");
    let floor = [(
        CELL,
        LOOT,
        "\"$\" = { terrain = \"floor\", mark = \"crown\" }",
    )];
    refused(&floor, &[], "a seal gate's or a seal-stone's");
}

#[test]
fn a_gate_needs_a_stone_every_run_keeps() {
    // No stone at all.
    refused(
        &[(TOP, STONE, "\"S\" = \"tower_floor\"")],
        &[],
        "has no stone",
    );
    // A stone in a vault drawn at random: some runs lack it.
    let loose = "name = \"Loose stone\"\nmap = '''\n#####\n#.S.#\n##+##\n'''\n\n[legend]\n";
    let loose = format!("{loose}{STONE}\n");
    let added = [("campaigns/showcase/vaults/loose_stone.toml", loose.as_str())];
    refused(&[], &added, "stands where some runs lack it");
    // A seal of the run outside every campaign.
    let shared = [("vaults/loose_stone.toml", loose.as_str())];
    refused(&[], &shared, "outside every campaign");
}

#[test]
fn marks_are_ordered() {
    // The crown's stone behind the crown's gate.
    let own = [(
        CELL,
        LOOT,
        "\"$\" = { terrain = \"seal_stone\", mark = \"crown\" }",
    )];
    refused(&own, &[], "behind its own gate");
    // The orb's stone behind the crown's gate, a crown stone behind the orb's: a ring.
    let orb = "\n[[mark]]\nid = \"orb\"\nname = \"orb\"\nfg = \"#ffffff\"\nscope = \"run\"\n";
    let files = ContentFiles::builtin();
    let orb_cell = (files.get(CELL).expect("the Crown cell"))
        .replace("mark = \"crown\"", "mark = \"orb\"")
        .replace(LOOT, STONE)
        .replace("..$.", "..S.");
    let seals = files.get("data/seals.toml").expect("seals").to_string();
    let ring = [
        ("data/seals.toml", seals.as_str(), &*format!("{seals}{orb}")),
        (
            CELL,
            LOOT,
            "\"$\" = { terrain = \"seal_stone\", mark = \"orb\" }",
        ),
        (
            DEPTHS,
            "to = 8\ntemperature = 6\n",
            "to = 8\ntemperature = 6\nvaults = [\"orb_cell\"]\n",
        ),
    ];
    let added = [("campaigns/showcase/vaults/orb_cell.toml", orb_cell.as_str())];
    refused(&ring, &added, "wait on each other");
    // The orb's stone in the Crown cell with no ring is in order.
    let ordered = [
        ("data/seals.toml", seals.as_str(), &*format!("{seals}{orb}")),
        (
            CELL,
            LOOT,
            "\"$\" = { terrain = \"seal_stone\", mark = \"orb\" }",
        ),
    ];
    load(&ordered, &[]).expect("the orb waits on the crown");
}

#[test]
fn a_turned_vault_keeps_its_gates_inner_side() {
    let content = Content::builtin().expect("content");
    let vault = cell(&content);
    for turn in Turn::ALL {
        let turned = vault.turned(turn);
        let seals = &turned.template.seals;
        let marked: Vec<(Pos, String)> = (seals.gates.iter())
            .map(|(p, g)| (*p, g.mark.clone()))
            .collect();
        let found = super::seal_run::place(&turned.template, &content, true, &marked);
        assert_eq!(found.as_ref(), Ok(seals), "{turn:?}");
        let (w, h) = (vault.width(), vault.height());
        let gate = &seals.gates[&turn.pos(Pos::new(5, 2), w, h)];
        assert_eq!(gate.inner, turn.dir(Dir::E), "{turn:?}");
    }
}
