//! The thirteenth profane gift (`world/character/profane_taken.rs`): the twelfth leaves
//! the character be, the thirteenth ends them, and gifts lost since count.

use super::TAKEN_AT;
use crate::action::Action;
use crate::character::CharacterSpec;
use crate::content::TalentId;
use crate::test_support::{builtin, times_said};
use crate::world::{Cause, World};

fn world() -> World {
    let content = builtin();
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    World::start_run(content, "showcase", Some(1), Some(&spec), None, true).expect("world")
}

/// Gives the player drawn gifts, in the table's order, until they have ever received `n`.
fn receive_up_to(w: &mut World, n: usize) {
    let content = w.content.clone();
    let gifts: Vec<TalentId> = (content.profane().iter())
        .filter(|g| g.drawn())
        .map(|g| g.talent)
        .collect();
    for gift in gifts {
        if w.state.gifts_received.len() >= n {
            break;
        }
        let def = content.profane().gift(gift).expect("a gift");
        if w.may_take_gift(def) {
            let id = content.talents().get(gift).id.clone();
            w.apply(&Action::Profane(id));
        }
    }
    assert_eq!(
        w.state.gifts_received.len(),
        n,
        "the table holds enough gifts"
    );
}

/// The profane gifts the player holds now.
fn held(w: &World) -> Vec<TalentId> {
    let content = w.content.clone();
    (w.state.player().rare().boons.iter())
        .filter_map(|b| content.talents().id(&b.id))
        .filter(|&t| content.profane().gift(t).is_some())
        .collect()
}

#[test]
fn the_twelfth_gift_leaves_the_character_be() {
    let mut w = world();
    assert_eq!(TAKEN_AT, 13);
    receive_up_to(&mut w, TAKEN_AT - 1);
    assert!(w.death().is_none());
    assert!(times_said(&w, "The Profane takes you, and nothing of you is left...") == 0);
}

#[test]
fn the_thirteenth_gift_ends_the_character() {
    let mut w = world();
    receive_up_to(&mut w, TAKEN_AT - 1);
    let before = w.state.gifts_received.clone();
    receive_up_to(&mut w, TAKEN_AT);
    let last = (w.state.gifts_received.difference(&before).next().cloned()).expect("a 13th");
    let death = w.death().expect("taken");
    assert_eq!(death.cause, Some(Cause::Profane));
    assert_eq!((death.by, death.of), (None, None));
    assert_eq!(death.place, w.state.current().record.name);
    assert!(
        times_said(
            &w,
            "The flesh that was given is called back to the one that gave it."
        ) > 0
    );
    assert!(times_said(&w, "The Profane takes you, and nothing of you is left...") > 0);
    assert_eq!(
        crate::test_support::epitaph(w.content(), Cause::Profane),
        "Taken by the Profane"
    );
    // The gift itself took before the end.
    assert!(w.state.player().rare().boons.iter().any(|b| b.id == last));
}

#[test]
fn the_meal_that_ends_the_character_is_no_deed_of_theirs() {
    let mut w = world();
    let content = w.content.clone();
    let gnaegan = content.creature_id("gnaegan").expect("gnaegan");
    let on_eat = (content.creature(gnaegan).on_eat.as_ref()).expect("a profane corpse");
    // Its signature and its one roll are the twelfth and the thirteenth.
    receive_up_to(&mut w, TAKEN_AT - 2);
    let before = w.state.player().rare().alignment;
    w.profane_meal(on_eat);
    assert_eq!(w.state.gifts_received.len(), TAKEN_AT);
    assert!(w.death().is_some());
    assert_eq!(w.state.player().rare().alignment, before);
}

#[test]
fn gifts_lost_since_count_toward_the_thirteenth() {
    let mut w = world();
    receive_up_to(&mut w, TAKEN_AT - 1);
    for gift in held(&w).into_iter().take(3) {
        assert!(w.rescind(w.state.player, gift));
    }
    assert!(w.death().is_none());
    receive_up_to(&mut w, TAKEN_AT);
    assert!(held(&w).len() < TAKEN_AT, "some were lost");
    assert_eq!(w.death().and_then(|d| d.cause), Some(Cause::Profane));
}
