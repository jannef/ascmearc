//! Waste not (the craftsperson design §7.3): the craftsperson's at level 6, and its three
//! reads: salvage's yield (`world/crafting/salvage.rs::salvage_percent`), a failed recipe's stock and
//! inputs all back (`world/crafting/craft_make.rs::failed_percent`), and a failed Temper or Whittle that
//! damages nothing (`world/crafting/temper_tests.rs`, `whittle_tests.rs`).

use crate::character::CharacterSpec;
use crate::object::Stack;
use crate::test_support::{Scene, builtin, level_to_spent, scene, times_said, trained};
use crate::world::crafting::craft_make::make_out_for_test;
use crate::world::*;

/// A forge with its anvil at (5, 2), the player beside it at (4, 3).
const ROOM: &str = "\
###########
#.........#
#....A....#
#...@.....#
#.........#
###########
";

/// The built-in content with [`ROOM`], a forge, and a dwarf craftsperson.
fn waste() -> Scene {
    scene(ROOM)
        .level("ambient = [120, 120, 120, 0]\n[[room]]\neffect = \"forge\"\narea = [0, 0, 10, 5]")
        .legend('A', "terrain = \"anvil\"")
        .start("character = { race = \"dwarf\", class = \"craftsperson\" }")
}

/// The forge, the player carrying nothing, trained in Metalcraft and Woodcraft at 50, holding
/// Waste not when `waste_not`.
fn world(waste_not: bool) -> World {
    let mut w = waste().world();
    let content = w.content.clone();
    let me = w.player_mut();
    me.edit(&content).hp_base = 1000;
    me.hp = 1000;
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    for id in ["metalcraft", "woodcraft"] {
        trained(&mut w, id, Some(50));
    }
    if waste_not {
        w.player_takes("waste_not", None);
    }
    w
}

fn one(w: &World, id: &str) -> Stack {
    Stack::one(w.content.object_id(id).expect(id))
}

fn pack(w: &World) -> Vec<String> {
    (w.state.player().inventory.iter())
        .map(|s| w.lore().describe(s))
        .collect()
}

#[test]
fn the_craftsperson_takes_waste_not_at_level_six() {
    let spec: CharacterSpec = "human,craftsperson".parse().expect("a character");
    let content = builtin();
    let mut w =
        World::with_character(content.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    let held = |w: &World| w.state.player().rare().talents.holds("waste_not", None);
    level_to_spent(&mut w, 5);
    assert!(!held(&w), "not before level 6");
    level_to_spent(&mut w, 6);
    assert_eq!(w.player_level(), 6);
    assert!(held(&w), "at level 6");
}

#[test]
fn the_thrifty_salvage_half_again_as_much() {
    let percent = |w: &World| u32::from(salvage_percent(&w.content, w.state.player()));
    assert_eq!(percent(&world(true)), percent(&world(false)) * 3 / 2);
}

#[test]
fn a_salvage_by_the_thrifty_gives_back_three_quarters() {
    // A quarterstaff taken apart. Its check is made on any roll: this woodworker's margin holds
    // even at a natural 2 (a rig of the salvage's draw to a 2 or a 24 gives the same), so no
    // draw decides it.
    let mut w = world(true);
    let content = w.content.clone();
    let staff = one(&w, "quarterstaff");
    w.edit_player()
        .inventory
        .edit_stacks(&content, |v| v.insert(0, staff));
    w.apply(&Action::Salvage { item: 0 });
    assert_eq!(pack(&w), ["8 wood billets"]);
}

#[test]
fn a_failed_recipe_gives_back_all_its_stock_and_the_gem() {
    let mut w = world(true);
    let content = w.content.clone();
    let steel = w.content.material_id("steel").expect("steel");
    let ingots = crate::piece::make(&w.content, steel, 7).expect("ingots");
    w.edit_player().inventory.push(ingots, &content);
    let content = w.content.clone();
    let gems = content.gems();
    let mut cutting = gems.plain();
    cutting.cut = gems.cut_id("fair").expect("fair");
    let ruby = content.material_id("ruby").expect("ruby");
    let part = crate::item_parts::ItemPart::gem(&content, None, ruby, cutting);
    (w.edit_player().inventory).push(Stack::one(gems.object).with_parts(vec![part]), &content);
    make_out_for_test(&mut w, "great_sword", &[Some(0), Some(1)], -1);
    assert!(
        times_said(
            &w,
            "The blade comes out brittle and you break it up for the metal, every ounce."
        ) > 0
    );
    // Without it, four of the seven (a_failure_makes_nothing_and_gives_half_the_stock_back...).
    assert_eq!(pack(&w), ["7 steel ingots", "a ruby"]);
    // A failure by far the same.
    let mut w = world(true);
    let ingots = crate::piece::make(&w.content, steel, 2).expect("ingots");
    w.edit_player().inventory.push(ingots, &content);
    make_out_for_test(&mut w, "short_sword", &[Some(0), None], -30);
    assert_eq!(pack(&w), ["2 steel ingots"]);
}
