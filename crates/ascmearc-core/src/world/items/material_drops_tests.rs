//! Material drops (#1341): on fixture tags and creatures of the tests' own (#3443), every tag's
//! rows apply in path order, then a creature's own; a creature without a corpse takes only
//! bodiless rows; each chance is scaled by its size's `drops`; the roll has its own stream, so
//! loot and gems never move; rows of one material join one stack; the loader refuses what would
//! drop nothing or the wrong thing; the arena's dead litter stock.

use crate::content::{ContentFiles, CreatureId, Drop, DropFrom, DropGoods, PER_MILLE};
use crate::object::Stack;
use crate::test_support::builtin;
use crate::world::*;

fn rows<'c>(content: &'c Content, id: &str) -> &'c [Drop] {
    let c = content.creature_id(id).unwrap_or_else(|| panic!("{id}"));
    &content.creature(c).drops
}

fn material(content: &Content, row: &Drop) -> String {
    match row.goods {
        DropGoods::Material(m) => content.material(m).id.clone(),
        DropGoods::Object(o) => content.object(o).id.clone(),
    }
}

/// Fixture sizes: `zz_whole` rolls at the chance written, `zz_third` at 30 percent, `zz_sliver`
/// at 4, `zz_vast` at 500.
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
drops = 4

[[size]]
id = "zz_vast"
name = "Vast"
carry = 100
drops = 500
"#;

/// A fixture creature `id` of `size` carrying `tags`, with `extra` lines (its own rows, `corpse`,
/// `drops_from_tags`).
fn creature(id: &str, size: &str, tags: &str, extra: &str) -> String {
    format!(
        "[[creature]]\nid = \"{id}\"\nlevel = 1\nname = \"{id}\"\nglyph = \"z\"\n\
         fg = \"#ddddcc\"\nfaction = \"vermin\"\ntags = [{tags}]\nweight = 2000\n\
         stray = false\nsize = \"{size}\"\n{extra}\n"
    )
}

/// An own row of `material`, `count`, `chance` percent.
fn own(material: &str, count: &str, chance: u32) -> String {
    format!(
        "[[creature.drops]]\nmaterial = \"{material}\"\ncount = \"{count}\"\nchance = {chance}\n"
    )
}

/// The built-in content with the fixture sizes (each a medium corpse), the tag files `tags`
/// (`(tag, text)`, each at `data/drops/<tag>.toml`), and the creatures `creatures` (one file, if
/// any).
fn fixture(tags: &[(&str, String)], creatures: &[String]) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.edit_table("sizes", |t| format!("{t}{SIZES}"));
    let medium = "medium = { nutrition = 1000, turns = 6, keeps = \"8h\", lasts = \"36h\" }";
    let corpses: String = ["zz_whole", "zz_third", "zz_sliver", "zz_vast"]
        .map(|size| format!("\n{}", medium.replacen("medium", size, 1)))
        .concat();
    files.replace_in_table("hunger", medium, &format!("{medium}{corpses}"));
    for (tag, text) in tags {
        files.insert(&format!("data/drops/{tag}.toml"), text);
    }
    if !creatures.is_empty() {
        files.insert("data/creatures/zz_drops.toml", &creatures.concat());
    }
    Arc::new(Content::load(&files).expect("fixture content"))
}

/// Each resolved row of `id` as `(where from, chance per mille)`.
fn summary(content: &Content, id: &str) -> Vec<(DropFrom, u16)> {
    (rows(content, id).iter())
        .map(|r| (r.from.clone(), r.chance))
        .collect()
}

fn tag(t: &str) -> DropFrom {
    DropFrom::Tag(t.into())
}

/// Two tag files, `zz_early` (one row at 30 %) and `zz_late` (one at 20 %), neither bodiless.
fn early_and_late() -> Vec<(&'static str, String)> {
    vec![
        ("zz_early", row("material = \"flint\"", "1", 30)),
        ("zz_late", row("material = \"bone\"", "1", 20)),
    ]
}

#[test]
fn tag_rows_come_in_the_files_path_order_then_the_creatures_own() {
    // The creature names its tags late first: the files' path order decides, not the list's.
    let content = fixture(
        &early_and_late(),
        &[creature(
            "zz_tagged",
            "zz_whole",
            "\"zz_late\", \"zz_early\"",
            &own("leather", "1", 10),
        )],
    );
    assert_eq!(
        summary(&content, "zz_tagged"),
        [
            (tag("zz_early"), 300),
            (tag("zz_late"), 200),
            (DropFrom::Own, 100)
        ]
    );
}

#[test]
fn drops_from_tags_false_keeps_only_the_creatures_own_rows() {
    let extra = format!("drops_from_tags = false\n{}", own("leather", "1", 10));
    let content = fixture(
        &early_and_late(),
        &[creature(
            "zz_untagged",
            "zz_whole",
            "\"zz_early\", \"zz_late\"",
            &extra,
        )],
    );
    assert_eq!(summary(&content, "zz_untagged"), [(DropFrom::Own, 100)]);
}

#[test]
fn an_animated_type_takes_no_tag_rows() {
    // A bodiless file of a tag every animated type carries, so neither the corpse nor the file
    // keeps its rows out: only being animated does.
    let builtin = builtin();
    let animated = (builtin.creature_defs().iter())
        .find(|c| c.animated.is_some())
        .expect("an animated type");
    let carried = animated.tags[0].clone();
    let file = format!("bodiless = true\n{}", row("material = \"flint\"", "1", 30));
    let content = fixture(&[(carried.as_str(), file)], &[]);
    let loaded = (content.tag_drops().iter())
        .find(|t| t.tag == carried)
        .expect("the fixture file");
    assert_eq!(loaded.rows.len(), 1);
    for def in content
        .creature_defs()
        .iter()
        .filter(|c| c.animated.is_some())
    {
        assert!(
            !def.drops.iter().any(|r| r.from == tag(&carried)),
            "{}",
            def.id
        );
    }
}

#[test]
fn a_creature_without_a_corpse_takes_only_bodiless_files_rows() {
    let mut tags = early_and_late();
    let ghostly = format!("bodiless = true\n{}", row("material = \"flint\"", "1", 40));
    tags.push(("zz_ghostly", ghostly));
    let content = fixture(
        &tags,
        &[creature(
            "zz_spirit",
            "zz_whole",
            "\"zz_early\", \"zz_ghostly\", \"zz_late\"",
            "corpse = false",
        )],
    );
    assert_eq!(summary(&content, "zz_spirit"), [(tag("zz_ghostly"), 400)]);
}

#[test]
fn a_creature_without_a_corpse_and_no_bodiless_file_drops_nothing() {
    let content = fixture(
        &early_and_late(),
        &[creature(
            "zz_wisp",
            "zz_whole",
            "\"zz_early\", \"zz_late\"",
            "corpse = false",
        )],
    );
    assert_eq!(summary(&content, "zz_wisp"), []);
}

#[test]
fn each_chance_is_scaled_by_the_sizes_drops_percent() {
    // 30 % and 20 % at 30 percent: 90 and 60 per mille; its own 10 % at 30: 30.
    let content = fixture(
        &early_and_late(),
        &[creature(
            "zz_small",
            "zz_third",
            "\"zz_early\", \"zz_late\"",
            &own("leather", "1", 10),
        )],
    );
    assert_eq!(
        summary(&content, "zz_small"),
        [
            (tag("zz_early"), 90),
            (tag("zz_late"), 60),
            (DropFrom::Own, 30)
        ]
    );
}

#[test]
fn a_scaled_chance_stops_at_a_thousand_per_mille() {
    // 30 % at 500 percent is 1500 per mille: 1000; 10 % is 500.
    let content = fixture(
        &early_and_late()[..1],
        &[creature(
            "zz_huge",
            "zz_vast",
            "\"zz_early\"",
            &own("leather", "1", 10),
        )],
    );
    assert_eq!(
        summary(&content, "zz_huge"),
        [(tag("zz_early"), 1000), (DropFrom::Own, 500)]
    );
}

#[test]
fn a_row_scaled_to_nothing_is_dropped() {
    // 30 % at 4 percent: 12 per mille; 2 % at 4 percent: 20 × 4 / 100, 0, so gone.
    let content = fixture(
        &early_and_late()[..1],
        &[creature(
            "zz_tiny",
            "zz_sliver",
            "\"zz_early\"",
            &own("leather", "1", 2),
        )],
    );
    assert_eq!(summary(&content, "zz_tiny"), [(tag("zz_early"), 12)]);
}

#[test]
fn only_skeletons_drop_bone() {
    // #1792: bone everywhere was clutter; the walking bones are its one source among the drops.
    let content = builtin();
    assert!(rows(&content, "rat").is_empty(), "a rat leaves nothing");
    for (i, creature) in content.creature_defs().iter().enumerate() {
        let bone = (creature.drops.iter()).any(|r| material(&content, r) == "bone");
        let skeleton = content.has_tag(CreatureId(i as u16), "skeleton");
        assert_eq!(bone, skeleton, "{}", creature.id);
    }
}

/// The arena, its first kobold, and the chance per mille of the kobold's first row (its
/// flint), the run seed rigged so that row's draw (`materials/<id>`, a `below(PER_MILLE)`) is
/// `drawn(chance)`.
fn kobold_drawing(drawn: impl Fn(u32) -> u32) -> (World, Actor, u32) {
    let content = builtin();
    let mut w = World::new(content.clone(), "arena", None).expect("world");
    let kobold = (w.state().actors.values())
        .find(|a| content.creature(a.creature).id == "kobold")
        .cloned()
        .expect("a kobold");
    let flint = &rows(&content, "kobold")[0];
    assert_eq!(material(&content, flint), "flint");
    let chance = u32::from(flint.chance);
    let label = format!("materials/{}", kobold.id.0);
    w.reseed(crate::test_support::rig_seed(&label, |r| {
        r.below(PER_MILLE) == drawn(chance)
    }));
    (w, kobold, chance)
}

fn has_flint(content: &Content, drops: &[Stack]) -> bool {
    drops.iter().any(|s| names(content, s).contains("flint"))
}

#[test]
fn a_kobolds_body_leaves_flint_on_a_draw_under_its_rows_chance() {
    let (w, kobold, _) = kobold_drawing(|chance| chance - 1);
    assert!(has_flint(w.content(), &w.drops_of(&kobold)));
}

#[test]
fn a_kobolds_body_leaves_no_flint_on_a_draw_of_its_rows_chance() {
    let (w, kobold, _) = kobold_drawing(|chance| chance);
    assert!(!has_flint(w.content(), &w.drops_of(&kobold)));
}

#[test]
fn the_same_body_drops_the_same() {
    let (w, kobold, _) = kobold_drawing(|chance| chance - 1);
    assert_eq!(w.drops_of(&kobold), w.drops_of(&kobold));
}

/// [`kobold_drawing`] (its flint left) in the arena with and without the drop files.
fn with_and_without_drops() -> (World, World, Actor) {
    let (w, kobold, _) = kobold_drawing(|chance| chance - 1);
    let mut bare = ContentFiles::builtin();
    bare.remove("data/drops");
    let bare = Arc::new(Content::load(&bare).expect("content without drops"));
    let mut v = World::new(bare, "arena", None).expect("world");
    v.reseed(w.state.seed);
    (w, v, kobold)
}

#[test]
fn a_bodys_drops_leave_its_loot_and_gems_as_they_were() {
    // The drops have their own stream: with them or without, the loot is the same.
    let (w, v, kobold) = with_and_without_drops();
    assert!(!w.drops_of(&kobold).is_empty());
    assert_eq!(w.loot_of(&kobold), v.loot_of(&kobold));
}

#[test]
fn without_the_drop_files_a_kobold_leaves_nothing() {
    let (_, v, kobold) = with_and_without_drops();
    assert!(v.drops_of(&kobold).is_empty());
}

fn names(content: &Content, stack: &Stack) -> String {
    stack.names(content).0
}

const BONES: &str = r##"
[[creature]]
id = "zz_bones"
level = 1
name = "bone heap"
glyph = "b"
fg = "#ddddcc"
faction = "vermin"
tags = ["kobold"]
weight = 2000
stray = false
drops_from_tags = false
[[creature.drops]]
material = "bone"
count = "1"
chance = 100
[[creature.drops]]
material = "bone"
count = "2"
chance = 100
[[creature.drops]]
object = "essence_of_earth"
count = "1"
chance = 100
"##;

#[test]
fn rows_of_one_material_join_one_stack_and_tags_can_be_switched_off() {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/zz_bones.toml", BONES);
    let content = Arc::new(Content::load(&files).expect("content"));
    assert_eq!(rows(&content, "zz_bones").len(), 3, "no kobold rows");
    let w = World::new(content.clone(), "arena", None).expect("world");
    let mut a = w.state().player().clone();
    a.edit(&content).creature = content.creature_id("zz_bones").expect("bones");
    a.id = ActorId(77);
    let drops = w.drops_of(&a);
    let told: Vec<(String, u32)> = (drops.iter())
        .map(|s| (names(&content, s), s.count))
        .collect();
    assert_eq!(
        told,
        [
            ("bone shard".to_string(), 3),
            ("essence of earth".to_string(), 1)
        ]
    );
}

fn refused(path: &str, text: &str) -> String {
    let mut files = ContentFiles::builtin();
    files.insert(path, text);
    Content::load(&files).expect_err(text).to_string()
}

fn row(what: &str, count: &str, chance: u32) -> String {
    format!("[[drop]]\n{what}\ncount = \"{count}\"\nchance = {chance}\n")
}

#[test]
fn the_loader_refuses_what_would_drop_nothing_or_the_wrong_thing() {
    let at = "data/drops/beast.toml";
    let bone = "material = \"bone\"";
    assert!(refused(at, &row("material = \"ruby\"", "1", 50)).contains("is a gem"));
    assert!(refused(at, &row("object = \"no_such\"", "1", 50)).contains("no object"));
    assert!(refused(at, &row("material = \"no_such\"", "1", 50)).contains("no material"));
    assert!(refused(at, &row("material = \"paper\"", "1", 50)).contains("no group"));
    assert!(refused(at, &row(bone, "1d", 50)).contains("dice"));
    assert!(refused(at, &row(bone, "1", 0)).contains("not 1 to 100"));
    assert!(refused(at, &row(bone, "1", 101)).contains("not 1 to 100"));
    let both = format!("{bone}\nobject = \"henbane\"");
    assert!(refused(at, &row(&both, "1", 50)).contains("one of them"));
    let typo = refused("data/drops/beasts.toml", &row(bone, "1", 50));
    assert!(
        typo.contains("no creature carries the tag `beasts`"),
        "{typo}"
    );
    let own = BONES.replace("\"bone\"\ncount = \"2\"", "\"ruby\"\ncount = \"2\"");
    assert!(refused("data/creatures/zz_bones.toml", &own).contains("zz_bones"));
}

#[test]
fn every_tag_file_loads_with_rows() {
    let content = builtin();
    let tags = content.tag_drops();
    assert!(tags.len() >= 20, "{} files", tags.len());
    for file in tags {
        assert!(!file.rows.is_empty(), "{}", file.tag);
        for row in &file.rows {
            assert!(
                (10..=PER_MILLE as u16).contains(&row.chance),
                "{}",
                file.tag
            );
        }
    }
}

#[test]
fn the_arenas_dead_litter_stock() {
    // A kobold of the arena killed outright (no fight played out), its flint's draw rigged to
    // leave it: the stock lies where it died.
    let (mut w, kobold, _) = kobold_drawing(|chance| chance - 1);
    let (player, now) = (w.state.player, w.state.time);
    w.dies(kobold.id, Some(player), None, now, &mut Vec::new());
    let piece = w.content().object_id(crate::piece::ID).expect("piece");
    let level = &w.state().levels[&w.state().current_level];
    assert!(
        (level.objects_at(kobold.pos).iter()).any(|s| s.object == piece),
        "the arena's dead leave stock"
    );
}
