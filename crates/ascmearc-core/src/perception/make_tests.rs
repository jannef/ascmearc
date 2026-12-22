//! What an item's description reads of its make (#2805 §3): the
//! make lines show to one trained in the profession of the item's main material
//! (`PerceptionView::describe_item`, `magic::describe::make_lines`).

use crate::character::CharacterSpec;
use crate::content::Rarity;
use crate::magic::describe::Line;
use crate::magic::{Affix, Magic};
use crate::object::Stack;
use crate::test_support::CONTENT;
use crate::world::{Actor, World};

fn me(w: &mut World) -> &mut Actor {
    let player = w.state().player;
    w.state_mut().actors.get_mut(&player).expect("the player")
}

/// A human warrior in the showcase, trained in nothing, carrying a long sword.
fn world() -> World {
    let content = crate::test_support::builtin();
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(CONTENT.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    let sword = CONTENT.object_id("long_sword").expect("a long sword");
    me(&mut w).edit(&content).skills = Default::default();
    me(&mut w)
        .edit(&content)
        .inventory
        .push(Stack::one(sword), &content);
    w
}

/// The English lines of the long sword's description, as the player sees it.
fn sword_lines(w: &World) -> Vec<String> {
    let view = w.perception();
    let stack = view.inventory().last().expect("the sword");
    (view.describe_item(stack).into_iter())
        .map(|l| l.english(view.content()))
        .collect()
}

fn reads_its_make(w: &World) -> bool {
    (sword_lines(w).iter()).any(|l| l.starts_with("Taken apart, it would give"))
}

fn train(w: &mut World, skill: &str) {
    let content = w.content().clone();
    let id = CONTENT.skill_id(skill).expect(skill);
    me(w).edit(&content).skills.add(id, 10);
}

#[test]
fn make_lines_show_to_one_trained_in_the_materials_profession() {
    let mut w = world();
    assert!(!reads_its_make(&w), "untrained: {:?}", sword_lines(&w));
    train(&mut w, "woodcraft");
    assert!(
        !reads_its_make(&w),
        "another profession: {:?}",
        sword_lines(&w)
    );
    train(&mut w, "metalcraft");
    assert!(reads_its_make(&w), "{:?}", sword_lines(&w));
}

#[test]
fn the_make_lines_tell_the_improvements_left() {
    let mut w = world();
    train(&mut w, "metalcraft");
    let lines = sword_lines(&w);
    let left = "It will take three more improvements at the anvil.";
    assert!(lines.contains(&left.to_string()), "{lines:?}");
}

/// Salvage takes a magic stack whole, however few: the line says so, not "enough of them".
#[test]
fn the_make_line_of_a_magic_stack_is_of_all_of_it() {
    let mut w = world();
    train(&mut w, "woodcraft");
    train(&mut w, "metalcraft");
    let arrow = CONTENT.object_id("arrow").expect("arrow");
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: vec![Affix {
            id: "sharp".into(),
            tier: 1,
            value: 1,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let view = w.perception();
    let lines = view.describe_item(&Stack::with_magic(arrow, 3, magic));
    let whole = "Taken apart, all of them would give";
    let said = |l: &Line| l.english(view.content()).starts_with(whole);
    assert!(lines.iter().any(said), "{lines:?}");
}
