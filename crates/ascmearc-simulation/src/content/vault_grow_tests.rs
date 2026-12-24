//! Rooms told their size and their doors (`[grow]`, `doors`).

use super::*;
use crate::content::Turn;
use crate::geom::Pos;
use crate::test_support::{builtin, drawings, refused_files, scene};
use ascmearc_floors::search;

/// Every size of every vault that is told its size or its doors, with any of its doors and lying
/// any way: a valid vault, its doors lead to all of its inside, and at most two thirds of the
/// cells a pool marks are taken, but for a lone foe's one cell.
#[test]
fn a_growing_vault_stands_at_every_size_with_any_doors() {
    let content = builtin();
    let told = |v: &&Vault| !v.grown.is_empty() || v.doors < v.entrances.len();
    let mut ran = 0;
    for v in content.vaults().iter().filter(told) {
        for v in (drawings(v).iter()).flat_map(|v| Turn::ALL.map(|t| v.turned(t))) {
            let (w, h) = (v.width(), v.height());
            let name = format!("{} {w}x{h} {:?}", v.id(), v.entrances);
            let again = Vault::new(v.template.clone(), &content);
            let again = again.unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(again.entrances, v.entrances, "{name}");
            assert_eq!(v.entrances.len(), v.doors, "{name}");
            let way = |p: Pos| content.terrain(v.template.terrain[p]).is_way();
            let reached = search::flood(w, h, [v.entrances[0].0], way);
            assert!(reached.iter().all(|(p, r)| *r == way(p)), "{name}");
            for pool in &v.template.monsters {
                let (count, cells) = (pool.count as usize, pool.cells.len());
                assert!(cells == 1 || count * 3 <= cells * 2, "{name}");
            }
            ran += 1;
        }
    }
    assert!(ran > 0);
}

/// `head`, a room whose middle column may stand three times over, then its creatures and finds.
fn growing(head: &str, legend: &str) -> String {
    format!(
        "name = \"G\"\n{head}\nmap = '''\n#####\n#$g.#\n#.g.#\n##+##\n'''\n\
         [grow]\ncolumns = {{ from = 2, to = 2, most = 3 }}\n[legend]\n{legend}"
    )
}

const CROWD: &str = "g = { terrain = \"floor\", monsters = { pool = \"level\", count = 1 } }\n";
const FIND: &str = "\"$\" = { terrain = \"floor\", loot = \"any\" }\n";

/// A larger room holds as large a share of creatures for its cells, no more finds than its file
/// repeats, and no more doors than the drawing, though its strip holds one.
#[test]
fn a_larger_room_holds_its_share_of_creatures() {
    let text = growing("", &format!("{CROWD}{FIND}"));
    let content = scene("").file("vaults/g.toml", &text).content();
    let v = (content.vaults().iter()).find(|v| v.id() == "g");
    let counts: Vec<_> = (drawings(v.expect("it")).iter())
        .map(|v| {
            (
                v.width(),
                v.template.monsters[0].count,
                v.template.loot.len(),
            )
        })
        .collect();
    assert_eq!(counts[0], (5, 1, 1));
    assert_eq!(counts[1..3], [(6, 2, 1), (6, 2, 1)], "either door");
    assert_eq!(counts[3..], [(7, 3, 1); 3]);
}

#[test]
fn a_room_that_could_fail_or_give_loot_for_free_is_refused() {
    let good = growing("doors = 1", &format!("{CROWD}{FIND}"));
    let edit = |from: &str, to: &str| {
        assert!(good.contains(from), "{from}");
        good.replace(from, to)
    };
    let refused = |text, why| refused_files(&[("vaults/g.toml", text, why)]);
    refused(
        edit("from = 2, to = 2", "from = 0, to = 0"),
        "1 to 3 (inside the map's outer wall",
    );
    refused(edit("most = 3", "most = 1"), "2 times or more at `most`");
    refused(
        edit("most = 3", "most = 16"),
        "`columns` 16 times over make it 20 long, and a room grows to 19 at most",
    );
    refused(
        edit("doors = 1", "doors = 2"),
        "`doors` is 1 to 1, the doors on the map's edge",
    );
    let bare = "g = { terrain = \"floor\" }\n\"$\" = { terrain = \"floor\" }\n";
    refused(
        growing("kind = \"outdoor\"", bare),
        "an outdoor vault takes neither",
    );
    refused(
        edit("#.g.#", "#.#.#"),
        "at 5x4 no way leads from the door at (2, 3) to (2, 2)",
    );
    refused(
        edit("#$g.#\n#.g.#", "#.$.#\n#g..#"),
        "2 times across, 1 down: `grow`: 2 finds, where its creatures' cells pay for 1",
    );
    let laid =
        format!("\"+\" = {{ terrain = \"door_closed\", ground = \"floor\" }}\n{CROWD}{FIND}");
    refused(
        growing("", &laid),
        "the door at (2, 3) may become wall, so it has no lock",
    );
    refused(
        edit(
            "[grow]",
            "[[pile]]\nat = [1, 1]\nobjects = [\"dagger\"]\n[grow]",
        ),
        "by its legend",
    );
    let level = "name = \"L\"\ndoors = 1\nmap = '''\n###\n#.#\n###\n'''\n".to_string();
    refused_files(&[("levels/g.toml", level, "only a vault is told")]);
}
