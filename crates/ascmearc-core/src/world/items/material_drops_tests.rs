//! Material drops (#1341): every tag's rows apply in path order, then a
//! creature's own; bodiless rows reach the skeleton and the elementals, a spirit leaves nothing;
//! a small body rolls at half; the roll has its own stream, so loot and gems never move; rows of
//! one material join one stack; the loader refuses what would drop nothing or the wrong thing;
//! the newly tagged beasts count as beasts; the arena's dead litter stock.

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

/// Each row of `id` as `(from tag or "own", goods, chance per mille)`.
fn summary(content: &Content, id: &str) -> Vec<(String, String, u16)> {
    (rows(content, id).iter())
        .map(|r| {
            let from = match &r.from {
                DropFrom::Tag(t) => t.clone(),
                DropFrom::Own => "own".into(),
            };
            (from, material(content, r), r.chance)
        })
        .collect()
}

fn s(from: &str, what: &str, chance: u16) -> (String, String, u16) {
    (from.into(), what.into(), chance)
}

#[test]
fn every_tag_applies_in_path_order_then_the_creatures_own() {
    let content = builtin();
    // A hobgoblin carries goblin and hobgoblin: both files, goblin's first (path order).
    assert_eq!(
        summary(&content, "hobgoblin"),
        vec![
            s("goblin", "flint", 300),
            s("goblin", "iron", 200),
            s("goblin", "leather", 300),
            s("hobgoblin", "iron", 400),
            s("hobgoblin", "steel", 150),
            s("hobgoblin", "leather", 300),
        ]
    );
    // A wolf: the beast rows, then its own fur.
    assert_eq!(
        summary(&content, "wolf"),
        vec![
            s("beast", "leather", 600),
            s("beast", "sinew", 400),
            s("own", "fur", 500),
        ]
    );
}

#[test]
fn bodiless_rows_reach_the_bodiless_and_a_spirit_leaves_nothing() {
    let content = builtin();
    // A skeleton leaves no corpse: its skeleton row is bodiless.
    assert_eq!(
        summary(&content, "skeleton"),
        vec![s("skeleton", "bone", 800)]
    );
    assert_eq!(
        summary(&content, "fire_elemental"),
        vec![s("fire", "essence_of_fire", 600)]
    );
    assert!(rows(&content, "ghost").is_empty(), "a ghost leaves nothing");
    // The cinder elemental is a fire-thing too, but leaves no corpse: only its essence.
    assert_eq!(
        summary(&content, "cinder_elemental"),
        vec![s("fire", "essence_of_fire", 600)]
    );
}

#[test]
fn a_small_body_rolls_at_half_the_chance() {
    let content = builtin();
    assert_eq!(
        summary(&content, "kobold"),
        vec![s("kobold", "flint", 200), s("kobold", "wood", 125),]
    );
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

#[test]
fn the_untagged_beasts_are_beasts_now_and_the_gorgon_a_dragon() {
    let content = builtin();
    let beasts: Vec<&str> = (content.tagged("beast"))
        .map(|c| content.creature(c).id.as_str())
        .collect();
    for id in ["warg", "dire_warg", "deer", "bat"] {
        assert!(
            beasts.contains(&id),
            "{id} is a beast: a kill quest's tag:beast counts it"
        );
    }
    let gorgon = content.creature_id("gorgon").expect("gorgon");
    assert!(content.has_tag(gorgon, "dragon"));
    let target = crate::content::KillTarget::Tag("beast".into());
    let warg = content.creature_id("warg").expect("warg");
    assert!(target.has(&content, warg), "a warg counts for tag:beast");
    // Its dragon rows and its own.
    let from: Vec<String> = summary(&content, "gorgon")
        .into_iter()
        .map(|r| r.0)
        .collect();
    assert_eq!(from, ["dragon", "dragon", "dragon", "own"]);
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
    w.state.seed = crate::test_support::rig_seed(&label, |r| r.below(PER_MILLE) == drawn(chance));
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
    v.state.seed = w.state.seed;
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
