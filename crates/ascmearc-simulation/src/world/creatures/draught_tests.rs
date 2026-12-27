//! A creature drinks the potions it carries (`draught.rs`), by the player's own code
//! (`health/potion.rs`): when hurt, as a fight begins, or to get away; the player who sees it
//! work learns the potion.

use crate::action::Meal;
use crate::geom::Pos;
use crate::object::Stack;
use crate::test_support::{afflict, first_of, object, run, said, scene, severity};
use crate::world::turn::plan::Plan;
use crate::world::*;

/// The player at `@`, a creature of type `kind` four cells off, lit at `light`, carrying `pack`
/// alone, at `hp` in a hundred of its hit points.
fn drinker(kind: &str, pack: &[&str], hp: i32, light: u8) -> (World, ActorId) {
    let map = "############\n#..........#\n#..@...k...#\n#..........#\n############\n";
    let mut w = scene(map)
        .level(&format!("ambient = [{light}, {light}, {light}, 0]"))
        .legend('k', &format!("creature = \"{kind}\""))
        .without_noticing()
        .character("human,warrior")
        .start("hp = 400")
        .world();
    let id = first_of(&w, kind);
    let content = w.content.clone();
    let stacks = (pack.iter()).map(|p| Stack::one(object(&w, p))).collect();
    let me = w.state.actors.get_mut(&id).expect("there");
    let mut edit = me.edit(&content);
    edit.inventory.set_equipment(Default::default(), &content);
    edit.inventory.set_stacks(stacks, &content);
    edit.hp_base = 100;
    drop(edit);
    me.hp = me.max_hp() * hp / 100;
    *w.perception = w.computed_perception();
    (w, id)
}

fn carries(w: &World, id: ActorId) -> usize {
    w.state.actors[&id].inventory.len()
}

fn known(w: &World, potion: &str) -> bool {
    w.state.known_scrolls.contains(&object(w, potion))
}

#[test]
fn a_hurt_goblin_drinks_and_the_player_learns_what_it_was() {
    let (mut w, goblin) = drinker("goblin", &["potion_of_full_healing"], 20, 255);
    let hurt = w.state.actors[&goblin].hp;
    run(&mut w, "wait");
    assert!(w.state.actors[&goblin].hp > hurt);
    assert_eq!(carries(&w, goblin), 0, "it leaves none where it dies");
    let lines = said(&w);
    let told = |part: &str| lines.iter().any(|l| l.contains(part));
    assert!(told("The goblin drinks a"), "{lines:?}");
    assert!(told("The goblin looks better."), "{lines:?}");
    assert!(told("It was a potion of full healing."), "{lines:?}");
    assert!(known(&w, "potion_of_full_healing"));
}

/// What it carries, its hit points in a hundred, how far its foe is, and which it drinks.
#[test]
fn it_drinks_what_the_moment_asks_for() {
    let (heal, blink) = ("potion_of_healing", "potion_of_blinking");
    let (might, frost) = ("potion_of_might", "potion_of_frost");
    let rows: &[(&[&str], i32, i32, Option<usize>)] = &[
        (&[heal], 100, 4, None),
        (&[blink, might, heal], 40, 4, Some(2)),
        (&[might, blink], 40, 1, Some(1)),
        (&[heal, frost, might], 100, 4, Some(2)),
        (&[might], 100, 1, None),
        (&["potion_of_antidote"], 40, 1, None),
        (&["murky_draught", "draught_of_chance"], 40, 1, None),
        (&["murky_draught", "draught_of_chance"], 100, 4, None),
        (&["greater_potion_of_might"], 40, 1, None),
    ];
    for &(pack, hp, far, drinks) in rows {
        let (w, goblin) = drinker("goblin", pack, hp, 255);
        let at = w.state.actors[&goblin].pos;
        let foe = Pos::new(at.x - far, at.y);
        assert_eq!(w.draught_for(goblin, foe), drinks, "{pack:?} at {hp}");
    }
}

#[test]
fn it_takes_no_second_draught_of_what_it_has_and_a_cure_only_when_ill() {
    let (mut w, goblin) = drinker("goblin", &["potion_of_might"], 100, 255);
    let foe = w.player_pos();
    afflict(&mut w, goblin, "fortified", 1);
    assert_eq!(w.draught_for(goblin, foe), None);
    let (mut w, goblin) = drinker("goblin", &["potion_of_antidote"], 40, 255);
    afflict(&mut w, goblin, "poisoned", 3);
    assert_eq!(w.draught_for(goblin, foe), Some(0));
}

#[test]
fn a_beast_and_the_dead_leave_potions_be() {
    for kind in ["wolf", "skeleton"] {
        let (w, id) = drinker(kind, &["potion_of_healing"], 20, 255);
        assert_eq!(w.draught_for(id, w.player_pos()), None, "{kind}");
    }
}

#[test]
fn a_drink_in_the_dark_tells_and_teaches_nothing() {
    let (mut w, goblin) = drinker("goblin", &["potion_of_healing"], 20, 0);
    let (hurt, lines) = (w.state.actors[&goblin].hp, said(&w).len());
    w.carry_out(goblin, Plan::Drink(Meal::Pack(0)), &mut Vec::new());
    assert!(w.state.actors[&goblin].hp > hurt);
    assert_eq!(said(&w).len(), lines, "{:?}", said(&w));
    assert!(!known(&w, "potion_of_healing"));
}

#[test]
fn a_blink_and_the_unseen_take_it_from_view() {
    for potion in ["potion_of_blinking", "potion_of_the_unseen"] {
        let (mut w, goblin) = drinker("goblin", &[potion], 20, 255);
        w.carry_out(goblin, Plan::Drink(Meal::Pack(0)), &mut Vec::new());
        let lines = said(&w);
        assert!(
            lines.iter().any(|l| l == "The goblin vanishes!"),
            "{lines:?}"
        );
        assert!(known(&w, potion), "{potion}");
    }
}

#[test]
fn quickness_shows_on_it() {
    let (mut w, goblin) = drinker("goblin", &["potion_of_quickness"], 100, 255);
    run(&mut w, "wait");
    assert!(severity(&w, goblin, "hasted").is_some());
    let lines = said(&w);
    assert!(
        lines.iter().any(|l| l == "The goblin is quickened."),
        "{lines:?}"
    );
    assert!(known(&w, "potion_of_quickness"));
}

/// What has nothing to work on in a creature's body yet is drunk and gone, and no more.
#[test]
fn a_feast_a_change_and_a_gamble_do_nothing_to_a_creature() {
    for potion in [
        "potion_of_sustenance",
        "potion_of_polymorph",
        "draught_of_chance",
    ] {
        let (mut w, goblin) = drinker("goblin", &[potion], 100, 255);
        let (people, lines) = (w.state.player().people, said(&w).len());
        w.carry_out(goblin, Plan::Drink(Meal::Pack(0)), &mut Vec::new());
        assert_eq!(carries(&w, goblin), 0, "{potion}");
        assert_eq!(w.state.player().people, people, "{potion}");
        assert_eq!(
            said(&w).len(),
            lines + 1,
            "its drinking alone: {:?}",
            said(&w)
        );
        assert!(!known(&w, potion), "{potion}");
    }
}
