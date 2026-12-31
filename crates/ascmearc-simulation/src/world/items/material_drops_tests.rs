//! Material drops: on fixture tags and creatures of the tests' own, every tag's rows apply in
//! path order; a creature without a corpse takes only bodiless files' rows, an animated one none;
//! each chance is scaled by its size's `drops`; the roll has its own stream, so loot and gems
//! never move; rows of one object join one stack; the loader refuses what would drop nothing.

use crate::object::Stack;
use crate::test_support::{object, refused_files, scene};
use crate::world::*;

const SIZES: &str = r#"
[[size]]
id = "zz_whole"
name = "Whole"
carry = 100
drops = 100

[[size]]
id = "zz_third"
name = "Third"
carry = 100
drops = 30

[[size]]
id = "zz_sliver"
name = "Sliver"
carry = 100
drops = 2

[[size]]
id = "zz_vast"
name = "Vast"
carry = 100
drops = 500
"#;

/// The rows `(object, count, chance)` of a tag's file.
fn rows(rows: &[(&str, &str, u32)]) -> String {
    let row = |(object, count, chance): &(&str, &str, u32)| {
        format!("[[drop]]\nobject = \"{object}\"\ncount = \"{count}\"\nchance = {chance}\n")
    };
    rows.iter().map(row).collect()
}

/// The built-in content with the tags `zz_early` (henbane at 30 %), `zz_late` (a glowcap at
/// 20 %), and `zz_ghostly` (moonwort at 40 %, bodiless), and a creature `zz_thing` of `size`
/// with the traits `traits`.
fn fixture(size: &str, traits: &str) -> Arc<Content> {
    let medium = "medium = { nutrition = 1000, turns = 6, keeps = \"8h\", lasts = \"36h\" }";
    let corpses = ["zz_whole", "zz_third", "zz_sliver", "zz_vast"]
        .map(|size| medium.replacen("medium", size, 1))
        .join("\n");
    let creature = format!(
        "[[creature]]\nid = \"zz_thing\"\nlevel = 1\nname = \"thing\"\nglyph = \"z\"\n\
         fg = \"#ddddcc\"\nfaction = \"vermin\"\ntraits = [{traits}]\nweight = 2000\n\
         stray = false\nsize = \"{size}\"\n"
    );
    let ghostly = format!("bodiless = true\n{}", rows(&[("moonwort", "1", 40)]));
    let mut fixture = scene("")
        .rewrite("sizes", |t| format!("{t}{SIZES}"))
        .edit("hunger", medium, &format!("{medium}\n{corpses}"))
        .file("data/creatures/zz_drops.toml", &creature);
    for (tag, text) in [
        ("zz_early", rows(&[("henbane", "1", 30)])),
        ("zz_ghostly", ghostly),
        ("zz_late", rows(&[("glowcap", "1", 20)])),
    ] {
        let declared = format!("[[trait]]\nid = \"{tag}\"\n");
        fixture = fixture
            .file(&format!("data/drops/{tag}.toml"), &text)
            .file(&format!("data/traits/{tag}.toml"), &declared);
    }
    fixture.content()
}

/// The rows of a `zz_thing` of `size` and `traits`, `(object, chance per mille)`.
fn resolved(size: &str, traits: &str) -> Vec<(String, u16)> {
    let content = fixture(size, traits);
    let thing = content.creature_id("zz_thing").expect("it");
    (content.creature(thing).drops.iter())
        .map(|r| (content.object(r.object).id.clone(), r.chance))
        .collect()
}

#[test]
fn a_creatures_rows_are_its_tags_in_path_order_scaled_by_its_size() {
    let early_late: &str = "\"zz_late\", \"zz_early\"";
    for (size, traits, rows) in [
        (
            "zz_whole",
            early_late,
            &[("henbane", 300), ("glowcap", 200)][..],
        ),
        ("zz_third", early_late, &[("henbane", 90), ("glowcap", 60)]),
        // 1500 and 1000 per mille: no more than sure.
        (
            "zz_vast",
            early_late,
            &[("henbane", 1000), ("glowcap", 1000)],
        ),
        // Without a corpse, only the bodiless file's.
        (
            "zz_whole",
            "\"zz_early\", \"zz_ghostly\", \"no-corpse\"",
            &[("moonwort", 400)],
        ),
        ("zz_whole", "\"zz_early\", \"no-corpse\"", &[]),
    ] {
        let rows: Vec<_> = rows.iter().map(|&(id, c)| (id.to_string(), c)).collect();
        assert_eq!(resolved(size, traits), rows, "{size}, {traits}");
    }
}

#[test]
fn an_animated_type_takes_no_rows() {
    let text = format!("bodiless = true\n{}", rows(&[("henbane", "1", 30)]));
    let content = scene("").file("data/drops/animated.toml", &text).content();
    let mut animated = content
        .creature_defs()
        .iter()
        .filter(|c| c.animated.is_some());
    assert!(animated.all(|def| def.drops.is_empty()));
}

/// Rows of one object join one stack; the drops have their own stream, so the loot is the same
/// with them and without.
#[test]
fn a_body_leaves_what_its_rows_draw_and_its_loot_stays() {
    let herbs = rows(&[("henbane", "1", 100), ("henbane", "2", 100)]);
    let mut w = (scene("").edit("sizes", "drops = 50", "drops = 100"))
        .file("data/drops/kobold.toml", &herbs)
        .world_of("arena");
    let kobold = (w.state().actors.values())
        .find(|a| w.content().creature(a.creature).id == "kobold")
        .cloned()
        .expect("a kobold");
    let henbane = [Stack::new(object(&w, "henbane"), 3)];
    assert_eq!(w.drops_of(&kobold), henbane);
    let mut plain = scene("").world_of("arena");
    plain.reseed(w.state.seed);
    assert!(plain.drops_of(&kobold).is_empty());
    assert_eq!(w.loot_of(&kobold), plain.loot_of(&kobold));
    // Killed, it leaves them where it died.
    let (player, now) = (w.state.player, w.state.time);
    w.dies(kobold.id, Some(player), None, now, &mut Vec::new());
    assert!(
        w.state
            .current()
            .objects_at(kobold.pos)
            .contains(&henbane[0])
    );
}

#[test]
fn the_loader_refuses_what_would_drop_nothing() {
    let at = "data/drops/beast.toml";
    refused_files(&[
        (
            at,
            rows(&[("no_such", "1", 50)]),
            "unknown object `no_such`",
        ),
        (at, rows(&[("henbane", "1d", 50)]), "dice"),
        (at, rows(&[("henbane", "1", 0)]), "not 1 to 100"),
        (at, rows(&[("henbane", "1", 101)]), "not 1 to 100"),
        (
            "data/drops/beasts.toml",
            rows(&[("henbane", "1", 50)]),
            "no trait `beasts`",
        ),
        (at, "bodiless = true\n".into(), "missing field `drop`"),
    ]);
}
