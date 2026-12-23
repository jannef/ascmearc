//! The Fyrwit: a unique amulet whose Sense power marks the objects near its wearer
//! through stone (`perception/sensed.rs`), and identifies what they carry long enough
//! (`World::appraise_carried`).

use crate::object::Stack;
use crate::perception::Sensed;
use crate::test_support::{CONTENT, Scene, scene};
use crate::world::*;

/// A lit room, and past its east wall: a plain dagger, Gorb, a chest, a kobold wielding the
/// Dierne, a kobold with nothing, a mimic, and far off another dagger.
fn curio() -> Scene {
    scene("######################\n#@..#dmckKM.........o#\n######################")
        .legend('d', "objects = [\"dagger\"]")
        .legend('o', "objects = [\"dagger\"]")
        .legend('m', "objects = [\"unique:gorb\"]")
        .legend('c', "terrain = \"chest\", objects = [\"gold_coin*5\"]")
        .legend(
            'k',
            "creature = \"kobold\", carry = [\"unique:dierne\"], wield = [\"unique:dierne\"]",
        )
        .legend('K', "creature = \"kobold\"")
        .legend('M', "chest = 3, mimic = true, objects = [\"dagger\"]")
        .start("hp = 30")
}

fn fyrwit() -> Stack {
    CONTENT.unique("fyrwit").expect("the Fyrwit").stack.clone()
}

/// The curio room, the player wearing the Fyrwit or not, and carrying `more` besides.
fn world(worn: bool, more: Vec<Stack>) -> World {
    let mut w = curio().seed(1).world();
    let content = w.content.clone();
    let neck = CONTENT.slot_id("neck").expect("the neck");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content)
        .inventory
        .set_stacks(vec![fyrwit()], &content);
    me.edit(&content)
        .inventory
        .edit_stacks(&content, |v| v.extend(more));
    if worn {
        me.edit(&content).inventory.put_on(&[neck], 0, &content);
    }
    *w.perception = w.computed_perception();
    w
}

fn mark(x: i32, chest: bool, magic: bool) -> (i32, bool, bool) {
    (x, chest, magic)
}

fn marks(w: &World) -> Vec<(i32, bool, bool)> {
    let sensed: &[Sensed] = w.perception().sensed();
    (sensed.iter())
        .map(|s| (s.pos.x, s.chest.is_some(), s.magic))
        .collect()
}

#[test]
fn its_wearer_senses_piles_chests_and_magic_gear_through_the_wall() {
    let w = world(true, Vec::new());
    assert_eq!(
        marks(&w),
        vec![
            // The plain dagger, Gorb glinting, the chest, the Dierne in a kobold's hand (never
            // the kobold itself: the one with nothing shows nothing), the mimic as a chest; the
            // far dagger is out of reach.
            mark(5, false, false),
            mark(6, false, true),
            mark(7, true, false),
            mark(8, false, true),
            mark(10, true, false),
        ]
    );
    // The chests show as the chest they seem.
    let chest = CONTENT.terrain_id("chest").expect("chest");
    let sensed = w.perception().sensed();
    assert_eq!(sensed[2].chest, Some(chest));
}

#[test]
fn without_it_nothing_is_sensed() {
    let w = world(false, Vec::new());
    assert!(w.perception().sensed().is_empty());
}

#[test]
fn what_its_wearer_carries_two_hundred_turns_is_known() {
    let dierne = CONTENT.unique("dierne").expect("the Dierne").stack.clone();
    let mut w = world(true, vec![dierne.clone()]);
    w.appraise_carried(199 * 6);
    assert!(w.state.player().inventory[1].known_magic().is_none());
    w.appraise_carried(6);
    assert!(w.state.player().inventory[1].known_magic().is_some());
    // Carried, not worn: nothing learned.
    let mut w = world(false, vec![dierne]);
    w.appraise_carried(400 * 6);
    assert!(w.state.player().inventory[1].known_magic().is_none());
}
