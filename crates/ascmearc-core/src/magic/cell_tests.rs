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

/// A magic cell of armour and weapons at item levels 1, 3, and 8, with the level.
fn fitting(c: &Content) -> Vec<(u8, Stack)> {
    let armour = cell(c, &["armour", "weapons"], LootGrade::Magic);
    [1, 3, 8]
        .into_iter()
        .flat_map(|level| {
            roll_many(c, &armour, level, 100)
                .into_iter()
                .map(move |s| (level, s))
        })
        .collect()
}

/// A cell's find is of a base found at its item level (an invariant of each).
#[test]
fn a_cell_s_base_is_of_its_item_level_or_below() {
    let c = content();
    for (level, stack) in fitting(&c) {
        let def = c.object(stack.object);
        assert!(def.level <= level, "{} at level {level}", def.id);
    }
}

/// A cell's magic find is made at its item level (an invariant of each).
#[test]
fn a_cell_s_magic_is_made_at_its_item_level() {
    let c = content();
    for (level, stack) in fitting(&c) {
        assert!(stack.magic().is_none_or(|m| m.level == level));
    }
}

/// Each affix of a cell's find is of a tier its item level rolls (an invariant of each).
#[test]
fn a_cell_s_affixes_are_of_tiers_its_item_level_rolls() {
    let c = content();
    for (level, stack) in fitting(&c) {
        for affix in stack.magic().into_iter().flat_map(|m| &m.affixes) {
            let def = c.affixes().get(&affix.id).expect("an affix");
            let tier = usize::from(affix.tier) - 1;
            assert!(
                loot::tiers_rolled(def, level).contains(&tier),
                "{} at level {level}",
                affix.id
            );
        }
    }
}

/// A cell of coins holds the currency (an invariant of each). How much it holds at an item
/// level is the purse's (`wealth/`).
#[test]
fn a_cell_of_coins_holds_the_currency() {
    let c = content();
    let money = cell(&c, &["coins"], LootGrade::Any);
    let currency = crate::wealth::currency(&c);
    assert!(
        roll_many(&c, &money, 1, 50)
            .iter()
            .all(|s| s.object == currency)
    );
}

#[test]
fn a_cell_s_grade_is_the_least_it_rolls() {
    let c = content();
    let rare = cell(&c, &["jewellery", "armour"], LootGrade::Rare);
    let rolled = roll_many(&c, &rare, 12, 200);
    assert!(!rolled.is_empty());
    for stack in rolled {
        let rarity = stack.magic().map(|m| m.rarity);
        assert_eq!(rarity, Some(Rarity::Rare), "{}", c.object(stack.object).id);
    }
}

#[test]
fn a_shallow_floor_rolls_only_the_classes_found_there() {
    // Rods are first found at item level 3: alone a cell of them is empty above that, and beside
    // what is found everywhere only that is drawn.
    let c = content();
    let rods = cell(&c, &["rods"], LootGrade::Any);
    assert!(roll_many(&c, &rods, 2, 50).is_empty());
    assert_eq!(roll_many(&c, &rods, 3, 50).len(), 50);
    let beside = cell(&c, &["rods", "rings"], LootGrade::Any);
    let shallow = roll_many(&c, &beside, 2, 50);
    assert_eq!(shallow.len(), 50);
    assert_eq!(classes(&c, &shallow), BTreeSet::from(["rings".to_string()]));
}

#[test]
fn a_grade_alone_rolls_as_it_always_did() {
    let c = content();
    for grade in [LootGrade::Any, LootGrade::Magic, LootGrade::Rare] {
        for seed in 0..100 {
            // The cell's find is a floor find on its fork's items' generator, its gems apart.
            let mut stream = Rng::stream(seed, "pool");
            let mut plain = stream.fork().items();
            let mut celled = Rng::stream(seed, "pool");
            let none = Finder::NONE;
            let gem = c.gems().object;
            let rolled = LootCell::from(grade).roll(
                c.view(""),
                &mut celled,
                7,
                (&none, &mut crate::test_support::pool_found(&c)),
            );
            let (gems, items): (Vec<Stack>, Vec<Stack>) =
                rolled.into_iter().partition(|s| s.object == gem);
            assert_eq!(
                crate::test_support::found_with(&c, &mut plain, 7, grade, none),
                items.into_iter().next(),
            );
            assert!(gems.len() <= usize::from(grade == LootGrade::Any));
            // The cell drew one fork of the stream and nothing more.
            assert_eq!(stream.below(1 << 30), celled.below(1 << 30));
        }
    }
}

/// The flooded cell's one loot cell rolled on a floor of `level` from the run seed.
fn flooded_cell(c: &Content, seed: u64, level: u8) -> Vec<Stack> {
    let vault = (c.vaults().iter())
        .find(|v| v.id() == "flooded_cell")
        .expect("flooded cell");
    let mut template = vault.template.clone();
    template.item_level = level;
    let markers = template.loot.clone();
    let visit = crate::mapgen::Visit::default();
    let mut loot = crate::mapgen::Loot::new(seed, &template.id, &visit);
    crate::mapgen::place_loot(
        &mut template,
        c,
        &mut loot,
        &markers,
        (None, &crate::mapgen::Visit::default()),
    );
    assert_eq!(markers.len(), 1);
    assert_eq!(markers[0].0, Pos::new(4, 2));
    assert_eq!(template.objects.len(), 1);
    template.objects[&markers[0].0].clone()
}

/// The flooded cell's loot cell, as its vault names it.
fn flooded_classes(c: &Content) -> BTreeSet<String> {
    let vault = (c.vaults().iter())
        .find(|v| v.id() == "flooded_cell")
        .expect("flooded cell");
    let cell = &vault.template.loot[0].1;
    (cell.classes.iter())
        .map(|&class| c.item_class(class).id.clone())
        .collect()
}

/// The flooded cell holds a find of its cell's classes (an invariant of each run).
#[test]
fn the_flooded_cell_holds_a_find_of_its_cells_classes() {
    let c = content();
    let want = flooded_classes(&c);
    for seed in 0..30 {
        let got = classes(&c, &flooded_cell(&c, seed, 4));
        assert!(got.is_subset(&want), "seed {seed}: {got:?} of {want:?}");
    }
}

/// The same seed makes the same find.
#[test]
fn the_flooded_cell_holds_the_same_from_the_same_seed() {
    let c = content();
    assert_eq!(flooded_cell(&c, 3, 4), flooded_cell(&c, 3, 4));
}

/// Another run may hold another class: some seed's find is of a class seed 0's is not.
#[test]
fn the_flooded_cell_differs_by_run() {
    let c = content();
    let first = classes(&c, &flooded_cell(&c, 0, 4));
    assert!((1..200).any(|seed| classes(&c, &flooded_cell(&c, seed, 4)) != first));
}

/// Its classes leave it bare on no floor, however shallow or deep.
#[test]
fn the_flooded_cell_is_never_bare() {
    let c = content();
    assert!(!flooded_cell(&c, 7, 1).is_empty());
    assert!(!flooded_cell(&c, 7, MAX_ITEM_LEVEL).is_empty());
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
    assert!(roll_many(&c, &coins, MAX_ITEM_LEVEL, 50).is_empty());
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

/// Whether full plate is among the bases of floor loot of `classes` at item level `level`.
fn plate_among(c: &Content, classes: &[crate::content::ItemClassId], level: u8) -> bool {
    let plate = c.object_id("full_plate").expect("full plate");
    let spec = loot::Spec::new(loot::Origin::Floor, level).classes(classes);
    loot::bases(c, &spec).iter().any(|&(o, _)| o == plate)
}

/// A cell of body armour may roll full plate from its own item level, and not below.
#[test]
fn full_plate_rolls_in_a_cell_from_its_own_item_level_and_not_below() {
    let c = content();
    let body = cell(&c, &["body_armour"], LootGrade::Any);
    let level = c
        .object(c.object_id("full_plate").expect("full plate"))
        .level;
    assert!(plate_among(&c, &body.classes, level));
    assert!(!plate_among(&c, &body.classes, level - 1));
}

/// Nor below it from loot of any class.
#[test]
fn full_plate_rolls_in_any_loot_from_its_own_item_level_and_not_below() {
    let c = content();
    let level = c
        .object(c.object_id("full_plate").expect("full plate"))
        .level;
    assert!(plate_among(&c, &[], level));
    assert!(!plate_among(&c, &[], level - 1));
}
