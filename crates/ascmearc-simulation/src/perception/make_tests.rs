//! What an item's description reads of its make (#2805 §3): the
//! make lines show to one trained in the profession of the item's main material
//! (`PerceptionView::describe_item`, `magic::describe::make_lines`).

use crate::character::CharacterSpec;
use crate::content::Rarity;
use crate::magic::Aspect;
use crate::magic::describe::Line;
use crate::magic::worked::Worked;
use crate::object::Stack;
use crate::test_support::{CONTENT, magic_item, trained};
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

#[test]
fn make_lines_show_to_one_trained_in_the_materials_profession() {
    let mut w = world();
    assert!(!reads_its_make(&w), "untrained: {:?}", sword_lines(&w));
    trained(&mut w, "woodcraft", Some(10));
    assert!(
        !reads_its_make(&w),
        "another profession: {:?}",
        sword_lines(&w)
    );
    trained(&mut w, "metalcraft", Some(10));
    assert!(reads_its_make(&w), "{:?}", sword_lines(&w));
}

#[test]
fn the_make_lines_tell_the_improvements_left() {
    let content = crate::test_support::builtin();
    let mut w = world();
    trained(&mut w, "metalcraft", Some(10));
    let most = usize::from(content.temper().most);
    let sword = w.state().player().inventory.len() - 1;
    for (improved, damaged, said) in [
        (
            most - 2,
            false,
            "It will take two more improvements at the anvil.",
        ),
        (
            most - 1,
            false,
            "It will take one more improvement at the anvil.",
        ),
        (most, false, "It can be made no finer."),
        (0, true, "It is damaged: work at the anvil"),
    ] {
        let worked = Worked {
            improved: vec![Aspect::ToHit; improved],
            damaged,
            ..Worked::default()
        };
        me(&mut w)
            .edit(&content)
            .inventory
            .change(sword, &content, |s| s.set_worked(worked.clone()));
        let lines = sword_lines(&w);
        assert!(
            lines.iter().any(|l| l.starts_with(said)),
            "{said}: {lines:?}"
        );
    }
}

/// Salvage takes a magic stack whole, however few: the line says so, not "enough of them".
#[test]
fn the_make_line_of_a_magic_stack_is_of_all_of_it() {
    let mut w = world();
    trained(&mut w, "woodcraft", Some(10));
    trained(&mut w, "metalcraft", Some(10));
    let mut arrows = magic_item(&w, "arrow", (Rarity::Magic, 1), &[("sharp", 1)], false);
    arrows.count = 3;
    let view = w.perception();
    let lines = view.describe_item(&arrows);
    let whole = "Taken apart, all of them would give";
    let said = |l: &Line| l.english(view.content()).starts_with(whole);
    assert!(lines.iter().any(said), "{lines:?}");
}
