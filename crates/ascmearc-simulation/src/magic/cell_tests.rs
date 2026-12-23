//! A vault's loot cells (`LootCell`): what they roll, and what is refused.

use super::loot::{self, Finder};
use super::{LootCell, LootGrade, Rarity};
use crate::content::{Content, ContentFiles, MAX_ITEM_LEVEL};
use crate::geom::Pos;
use crate::object::Stack;
use crate::rng::Rng;
use std::collections::BTreeSet;

/// The built-in content without the exploding item level: these tests state what a
/// find is made of at the item level they name.
fn content() -> std::sync::Arc<Content> {
    crate::test_support::UNEXPLODED.clone()
}

fn cell(c: &Content, names: &[&str], grade: LootGrade) -> LootCell {
    let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    LootCell::named(c, &names, grade).expect("a cell")
}

fn roll_many(c: &Content, cell: &LootCell, level: u8, n: u64) -> Vec<Stack> {
    (0..n)
        .filter_map(|seed| {
            let mut rng = Rng::stream(seed, "pool");
            cell.roll(
                c.view(""),
                &mut rng,
                level,
                (&Finder::NONE, &mut crate::test_support::pool_found(c)),
            )
            .pop()
        })
        .collect()
}

fn classes(c: &Content, stacks: &[Stack]) -> BTreeSet<String> {
    (stacks.iter())
        .map(|s| c.item_class(c.object(s.object).class).id.clone())
        .collect()
}

/// A cell of a class group rolls each of the group's classes on its own draw of the class pick
/// (one even draw among them, the first of the cell's stream), at item level 12 where each
/// holds something.
#[test]
fn a_group_rolls_each_of_its_classes_on_its_draw() {
    let c = content();
    for group in ["weapons", "armour", "jewellery", "money"] {
        let cell = cell(&c, &[group], LootGrade::Any);
        let n = u32::try_from(cell.classes.len()).expect("few");
        for (i, &class) in cell.classes.iter().enumerate() {
            let mut rng = crate::test_support::drawing("cell", &[(n, i as u32)]);
            let found = (cell.roll(
                c.view(""),
                &mut rng,
                12,
                (&Finder::NONE, &mut BTreeSet::new()),
            ))
            .pop()
            .expect("a find");
            let got = c.object(found.object).class;
            assert_eq!(got, class, "{group} draw {i}");
        }
    }
}

#[test]
fn a_cell_names_classes_and_groups_together_each_class_once() {
    let c = content();
    let both = cell(&c, &["rings", "jewellery", "potions"], LootGrade::Any);
    let id = |name| c.item_class_id(name).expect(name);
    assert_eq!(both.classes, [id("rings"), id("amulets"), id("potions")]);
}

#[test]
fn a_shallow_floor_rolls_only_the_classes_found_there() {
    // Rods are first found at item level 3: alone a cell of them is empty above that, and beside
    // what is found everywhere only that is drawn.
    let c = content();
    let rods = cell(&c, &["rods"], LootGrade::Any);
    assert!(roll_many(&c, &rods, 2, 1).is_empty());
    assert_eq!(roll_many(&c, &rods, 3, 1).len(), 1);
    let beside = cell(&c, &["rods", "rings"], LootGrade::Any);
    let shallow = roll_many(&c, &beside, 2, 10);
    assert_eq!(shallow.len(), 10);
    assert_eq!(classes(&c, &shallow), BTreeSet::from(["rings".to_string()]));
}

/// A cell of coins holds the currency; one of a grade nothing less than it.
#[test]
fn a_cell_holds_what_its_class_and_grade_name() {
    let c = content();
    let coins = roll_many(&c, &cell(&c, &["coins"], LootGrade::Any), 1, 1);
    assert_eq!(coins[0].object, crate::wealth::currency(&c));
    for class in ["jewellery", "armour"] {
        let rare = roll_many(&c, &cell(&c, &[class], LootGrade::Rare), 12, 1);
        assert_eq!(rare[0].rarity(), Rarity::Rare, "{class}");
    }
}

/// A cell that names no class holds an item of its grade, and besides it, only when it may be
/// anything, the loose gem of its purse, never coins.
#[test]
fn a_cell_of_a_grade_alone_holds_an_item_and_perhaps_a_gem() {
    let c = content();
    let roll = |grade, rng: &mut Rng| {
        let found = &mut crate::test_support::pool_found(&c);
        LootCell::from(grade).roll(c.view(""), rng, 7, (&Finder::NONE, found))
    };
    let with_gem =
        crate::test_support::rigged_stream("cell", |r| roll(LootGrade::Any, r).len() > 1);
    let any = roll(LootGrade::Any, &mut with_gem.clone());
    assert_eq!(
        any[1..].iter().map(|s| s.object).collect::<Vec<_>>(),
        [c.gems().object]
    );
    for (grade, rarity) in [
        (LootGrade::Magic, Rarity::Magic),
        (LootGrade::Rare, Rarity::Rare),
    ] {
        let found = roll(grade, &mut with_gem.clone());
        assert_eq!(found.len(), 1, "{grade:?}");
        assert!(found[0].rarity() >= rarity, "{grade:?}");
    }
}

/// A level lays a cell's find on its marker, drawn from the run's own loot stream: each of the
/// cell's classes in the run whose stream draws it.
#[test]
fn a_level_lays_a_cells_find_on_its_marker_by_the_runs_stream() {
    let c = crate::test_support::scene("...\n.@.").content();
    let cell = cell(&c, &["rings", "amulets"], LootGrade::Any);
    for (draw, &class) in cell.classes.iter().enumerate() {
        let mut template = c.level("scene").expect("the scene").clone();
        let label = format!("loot/{}", template.id);
        let seed = crate::test_support::rig_seed(&label, |r| r.index(2) == draw);
        let visit = crate::mapgen::Visit::default();
        let mut loot = crate::mapgen::Loot::new(seed, &template.id, &visit);
        let markers = [(Pos::new(2, 0), cell.clone())];
        crate::mapgen::place_loot(&mut template, &c, &mut loot, &markers, (None, &visit));
        let laid: Vec<_> = (template.objects.iter())
            .map(|(&p, pile)| (p, c.object(pile[0].object).class))
            .collect();
        assert_eq!(laid, [(Pos::new(2, 0), class)]);
    }
}

fn vault_with(legend: &str) -> Result<Content, String> {
    let mut files = ContentFiles::builtin();
    files.insert(
        "vaults/pooled.toml",
        &format!("name = \"Pooled\"\nmap = '''\n##+##\n#.m.#\n#####\n'''\n[legend]\n{legend}\n"),
    );
    Content::load(&files).map_err(|e| e.message)
}

#[test]
fn a_vault_s_legend_takes_a_grade_or_classes() {
    for loot in [
        "\"magic\"",
        "{ pool = \"jewellery\" }",
        "{ pool = \"rings\", grade = \"rare\" }",
        "{ pool = [\"armour\", \"coins\"], grade = \"any\" }",
    ] {
        let legend = format!("\"m\" = {{ terrain = \"floor\", loot = {loot} }}");
        assert!(vault_with(&legend).is_ok(), "{loot}");
    }
}

#[test]
fn an_unknown_class_is_refused_and_an_empty_one_loads() {
    let legend = "\"m\" = { terrain = \"floor\", loot = { pool = \"swords\" } }";
    let err = vault_with(legend).expect_err("swords");
    assert!(err.contains("`swords` is no item class"), "{err}");
    // A cell that can hold nothing of its grade leaves its cell bare.
    for loot in ["{ pool = [] }", "{ pool = \"coins\", grade = \"rare\" }"] {
        let legend = format!("\"m\" = {{ terrain = \"floor\", loot = {loot} }}");
        assert!(vault_with(&legend).is_ok(), "{loot}");
    }
    let c = content();
    let coins = cell(&c, &["coins"], LootGrade::Rare);
    assert!(roll_many(&c, &coins, MAX_ITEM_LEVEL, 1).is_empty());
}

#[test]
fn a_level_file_may_not_roll_a_cell_of_classes() {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/pooled.toml",
        "name = \"Pooled\"\nmap = '''\n...m\n'''\n[legend]\n\
         \"m\" = { terrain = \"floor\", loot = { pool = \"rings\" } }\n",
    );
    let err = Content::load(&files)
        .expect_err("a level with a cell of classes")
        .message;
    assert!(err.contains("rolled only in vaults"), "{err}");
}

/// Full plate is among the bases of a cell of body armour, and of loot of any class, from its own
/// item level, and not below.
#[test]
fn full_plate_is_found_from_its_own_item_level_and_not_below() {
    let c = content();
    let plate = c.object_id("full_plate").expect("full plate");
    let own = c.object(plate).level;
    let body = cell(&c, &["body_armour"], LootGrade::Any).classes;
    for classes in [&body[..], &[]] {
        for (level, among) in [(own, true), (own - 1, false)] {
            let spec = loot::Spec::new(loot::Origin::Floor, level).classes(classes);
            let bases = loot::bases(&c, &spec);
            assert_eq!(
                bases.iter().any(|&(o, _)| o == plate),
                among,
                "{classes:?} at {level}"
            );
        }
    }
}
