//! A vault file's `danger = { from, to }`: what loads, what is refused, and that a vault
//! drawn at random is offered only on the floors of its range (`spaced_vaults`, which a floor's
//! random vaults come from).

use super::*;
use crate::content::{ContentFiles, DangerRange};

/// A small hall behind a door, its statue named so a test can find it on a floor.
fn vault_file(head: &str) -> String {
    format!(
        "name = \"Marked\"\n{head}\nmap = '''\n#####\n#.S.#\n#...#\n##+##\n'''\n\
         [legend]\n\"S\" = {{ terrain = \"statue\", name = \"the marker\" }}\n"
    )
}

/// The builtin content without its shared vaults (so the random vaults of the branch are the
/// test's), the vault `marked` from `head` and three plain ones (so the deal puts `marked` in any
/// of the four phases), and a rooms branch `graded` of twelve floors whose danger is its depth.
fn content_with(head: &str) -> Result<Content, String> {
    let mut files = ContentFiles::builtin();
    files.remove_shared_vaults();
    files.insert("vaults/marked.toml", &vault_file(head));
    for plain in ["plain_a", "plain_b", "plain_c"] {
        files.insert(
            &format!("vaults/{plain}.toml"),
            "name = \"Plain\"\nmap = '''\n##+##\n#...#\n#####\n'''\n",
        );
    }
    let branch = "\n[[dungeon]]\nid = \"graded\"\nname = \"Graded\"\ndepth = 12\n[dungeon.level]\ngenerator = { kind = \"voronoi\" }\n\
         size = [80, 30]\ndanger = { base = 1, per_depth = 1 }\n\
         population = [\"kobold\", \"rat\"]\npopulation_count = 10\n";
    let dungeons = format!(
        "{}{branch}",
        include_str!("../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    Content::load(&files).map_err(|e| e.message)
}

fn marked(content: &Content) -> &Vault {
    (content.vaults().iter())
        .find(|v| v.id() == "marked")
        .expect("the vault")
}

/// Whether the deal of seed `seed` offers the vault on floor `depth` (its danger the depth): the
/// random vaults a floor may stamp (`spaced_vaults`).
fn offered(content: &Content, seed: u64, depth: u32) -> bool {
    let def = content.dungeon("graded").expect("the branch");
    let danger = u8::try_from(depth).expect("a danger");
    (spaced_vaults(content, seed, (def, depth), danger).iter()).any(|v| v.id() == "marked")
}

/// The first seed whose deal puts the vault in the phase of floor `depth` (one floor in four),
/// as the vault without a range is dealt: the deal is made before the danger is asked.
fn dealt_to(depth: u32) -> u64 {
    let free = content_with("").expect("content");
    (0..100)
        .find(|&seed| offered(&free, seed, depth))
        .expect("a deal")
}

/// The floors, of twelve on each of eight seeds, whose deal offers the vault.
fn offered_dangers(content: &Content) -> Vec<u32> {
    (0..8)
        .flat_map(|seed| (1..=12).filter(move |&depth| offered(content, seed, depth)))
        .collect()
}

#[test]
fn the_field_parses_and_holds_its_ends() {
    let content = content_with("danger = { from = 2, to = 40 }").expect("content");
    let range = marked(&content).danger;
    assert_eq!(
        range,
        DangerRange {
            from: Some(2),
            to: Some(40)
        }
    );
    assert!(!range.holds(1));
    assert!(range.holds(2) && range.holds(40));
    assert!(!range.holds(41));
    let content = content_with("").expect("content");
    assert!(!marked(&content).danger.is_given(), "absent: every danger");
    assert!(marked(&content).suits(0) && marked(&content).suits(99));
}

#[test]
fn a_vault_from_a_danger_is_offered_only_at_or_above_it() {
    let content = content_with("danger = { from = 6 }").expect("content");
    let dangers = offered_dangers(&content);
    assert!(dangers.iter().all(|d| *d >= 6), "{dangers:?}");
}

#[test]
fn a_vault_from_a_danger_is_offered_at_it_where_the_deal_puts_it() {
    let content = content_with("danger = { from = 6 }").expect("content");
    assert!(offered(&content, dealt_to(6), 6));
}

#[test]
fn a_vault_to_a_danger_is_offered_only_at_or_below_it() {
    let content = content_with("danger = { to = 6 }").expect("content");
    let dangers = offered_dangers(&content);
    assert!(dangers.iter().all(|d| *d <= 6), "{dangers:?}");
}

#[test]
fn a_vault_to_a_danger_is_offered_at_it_where_the_deal_puts_it() {
    let content = content_with("danger = { to = 6 }").expect("content");
    assert!(offered(&content, dealt_to(6), 6));
}

#[test]
fn the_deal_is_made_before_the_danger_and_the_depth_are_asked() {
    // A vault's `danger` or `dungeons` takes it out of a floor's list; every other floor's list is
    // the deal's.
    let free = content_with("").expect("content");
    for (head, holds) in [
        ("danger = { from = 6 }", 6..=12),
        ("dungeons = [\"graded:6\"]", 6..=6),
    ] {
        let ranged = content_with(head).expect("content");
        for seed in 0..8 {
            for depth in 1..=12 {
                let ids = |content: &Content, danger: u8| -> Vec<String> {
                    let def = content.dungeon("graded").expect("the branch");
                    (spaced_vaults(content, seed, (def, depth), danger).iter())
                        .map(|v| v.id().to_string())
                        .collect()
                };
                let danger = u8::try_from(depth).expect("a danger");
                let mut want = ids(&free, danger);
                want.retain(|v| holds.contains(&danger) || v != "marked");
                assert_eq!(
                    ids(&ranged, danger),
                    want,
                    "{head} seed {seed} depth {depth}"
                );
            }
        }
    }
}

#[test]
fn what_the_field_refuses_is_refused_with_a_message() {
    let refused = |head: &str, says: &str| {
        let err = content_with(head).expect_err(head);
        assert!(err.contains(says), "{head}: {err}");
    };
    // A vault draws at the floor's danger: a level's rule is no vault's.
    refused(
        "danger = 3\npopulation = [\"kobold\"]",
        "no danger rule of its own",
    );
    // A typo or a number past a danger is no range: refused, not read as every danger.
    for (head, says) in [
        ("danger = { form = 8 }", "`danger`: unknown field `form`"),
        (
            "danger = { from = 300 }",
            "`danger`: invalid value: integer `300`",
        ),
        (
            "danger = { from = 2, too = 6 }",
            "`danger`: unknown field `too`",
        ),
        // A rule's keys alone are a bad rule, told as one: no `from` or `to` is asked for.
        (
            "danger = { base = 300 }",
            "`danger`: invalid value: integer `300`",
        ),
        (
            "danger = { base = 2, from = 3 }",
            "`danger`: unknown field `base`",
        ),
    ] {
        refused(head, says);
    }

    // An outdoor vault: a local area has no danger.
    let mut files = ContentFiles::builtin();
    files.insert(
        "vaults/open.toml",
        "name = \"Open\"\nkind = \"outdoor\"\ndanger = { from = 3 }\nmap = '''\n...\n.#.\n...\n'''\n",
    );
    let err = Content::load(&files).expect_err("outdoor").message;
    assert!(err.contains("an outdoor vault has no `danger`"), "{err}");

    // A level: only a vault keeps to a range.
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/ranged.toml",
        "name = \"Ranged\"\ndanger = { from = 3 }\nmap = '''\n###\n#.#\n###\n'''\n",
    );
    let err = Content::load(&files).expect_err("a level").message;
    assert!(err.contains("only a vault keeps to a range"), "{err}");
}

#[test]
fn a_vault_a_branch_level_names_takes_no_danger() {
    let mut files = ContentFiles::builtin();
    files.remove_shared_vaults();
    files.insert("vaults/marked.toml", &vault_file("danger = { from = 6 }"));
    let branch = "\n[[dungeon]]\nid = \"pinning\"\nname = \"Pinning\"\ndepth = 1\n[dungeon.level]\ngenerator = { kind = \"voronoi\" }\n\
         size = [80, 21]\ndanger = 1\npopulation = [\"rat\"]\n\
         [[dungeon.levels]]\nfrom = 1\nvaults = [\"marked\"]\n";
    let dungeons = format!(
        "{}{branch}",
        include_str!("../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    let err = Content::load(&files).expect_err("pinned").message;
    assert!(err.contains("stamped there for certain"), "{err}");
}
