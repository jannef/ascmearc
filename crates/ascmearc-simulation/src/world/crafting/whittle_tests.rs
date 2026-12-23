//! Whittling (`world/crafting/temper.rs`, `Craft::Whittle`): Temper's rules for wood, with a knife,
//! anywhere. Wood accepted and metal refused, the knife asked for and its reason, ten minutes
//! and the Woodcraft mark, an interruption, and what the knife's work is said to come to (the
//! table Temper and Whittle share is held by `temper_tests.rs`).

use super::rigged::{bare, rig_temper};
use super::temper::Craft;
use super::temper::{workable, workable_wood};
use crate::ability::{Ability, Unavailable};
use crate::magic::{Aspect, Worked};
use crate::object::Stack;
use crate::test_support::{gives, refuses, scene, times_said, trained};
use crate::world::*;

/// A plain room, the player at (4, 3), and at `k` a kobold, when asked for. No anvil.
const ROOM: &str = "\
###########
#.........#
#.........#
#...@k....#
#.........#
###########
";

/// The built-in content with [`ROOM`]; the kobold only with `kobold`. The player carries only
/// what a test gives them.
fn world(kobold: bool) -> World {
    let k = if kobold {
        "creature = \"kobold\""
    } else {
        "terrain = \"floor\""
    };
    let mut w = scene(ROOM)
        .level("ambient = [120, 120, 120, 0]")
        .legend('k', k)
        .start("character = { race = \"human\", class = \"ranger\" }")
        .world();
    bare(&mut w);
    w
}

/// The state of the stack in the pack's first place, if there is one worked.
fn worked_after(w: &World) -> Option<Worked> {
    (w.state.player().inventory.first()).and_then(|s| s.worked().cloned())
}

/// Whittles stack 0, its check rigged to be `made` at its edge, or failed by one.
fn whittle(w: &mut World, made: bool) {
    rig_temper(w, Craft::Whittle, 0, made);
    w.apply(&Action::Whittle { item: 0 });
}

#[test]
fn waste_not_spares_the_wood_a_failure_would_spoil() {
    let mut w = world(false);
    crate::test_support::take(&mut w, "waste_not");
    gives(&mut w, "short_bow", 1);
    gives(&mut w, "knife", 1);
    whittle(&mut w, false);
    let line = "The work goes wrong, but you know when to stop before the wood spoils.";
    assert_eq!(times_said(&w, line), 1);
    let after = worked_after(&w).expect("worked");
    assert_eq!((after.damaged, after.attempts), (false, 1));
}

#[test]
fn wood_is_accepted_and_metal_refused() {
    let mut w = world(false);
    gives(&mut w, "short_bow", 1);
    gives(&mut w, "turnip", 1);
    gives(&mut w, "long_sword", 1);
    gives(&mut w, "knife", 1);
    refuses(
        &mut w,
        &Action::Whittle { item: 1 },
        "Only a weapon of wood can be whittled.",
    );
    refuses(
        &mut w,
        &Action::Whittle { item: 2 },
        "Only a weapon of wood can be whittled.",
    );
    refuses(
        &mut w,
        &Action::Whittle { item: 9 },
        "You carry no such thing.",
    );
    let content = w.content.clone();
    let wood = |id: &str| workable_wood(&content, &Stack::one(content.object_id(id).expect(id)));
    let metal = |id: &str| workable(&content, &Stack::one(content.object_id(id).expect(id)));
    assert!(wood("short_bow") && wood("quarterstaff") && wood("club"));
    assert!(!wood("long_sword") && !wood("chain_mail") && !wood("turnip"));
    assert!(
        !metal("short_bow") && !metal("club"),
        "the anvil keeps to metal"
    );
    assert!(metal("long_sword"));
}

#[test]
fn without_a_knife_it_is_refused_with_its_reason() {
    let mut w = world(false);
    gives(&mut w, "short_bow", 1);
    refuses(&mut w, &Action::Whittle { item: 0 }, "You have no knife.");
    let content = w.content.clone();
    let wood = content.skill_id("woodcraft").expect("woodcraft");
    let reason = |w: &World| {
        (w.perception().recipes(wood).into_iter())
            .find(|r| r.name == "Whittle")
            .and_then(|r| r.unavailable)
    };
    assert_eq!(reason(&w), Some(crate::world::RecipeLack::Knife));
    assert_eq!(
        crate::test_support::english_of(&content, &Unavailable::NoKnife.reason(&content)),
        "you have no knife"
    );
    gives(&mut w, "knife", 1);
    assert_eq!(reason(&w), None);
}

#[test]
fn the_trained_have_it_beside_the_missiles_on_woodcrafts_screen() {
    let mut w = world(false);
    let wood = w.content.skill_id("woodcraft").expect("woodcraft");
    let names: Vec<String> = (w.perception().recipes(wood).into_iter())
        .map(|r| r.name)
        .collect();
    for name in ["Arrows", "Crossbow bolts", "Sling stones", "Whittle"] {
        assert!(names.contains(&name.to_string()), "{name}: {names:?}");
    }
    assert!(!names.contains(&"Fletch".to_string()), "{names:?}");
    assert!(Ability::Profession(wood).had_by(w.state.player(), &w.content));
    // Untrained, none of it: no screen, no row, and Whittle refused with no time.
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    *skills = skills.iter().filter(|(s, _)| *s != wood).collect();
    drop(edit);
    assert!(w.perception().recipes(wood).is_empty());
    assert!(!Ability::Profession(wood).had_by(w.state.player(), &w.content));
    gives(&mut w, "short_bow", 1);
    gives(&mut w, "knife", 1);
    refuses(
        &mut w,
        &Action::Whittle { item: 0 },
        "You are not trained in Woodcraft.",
    );
    assert_eq!(worked_after(&w), None, "untouched");
}

/// A knife and a short bow (in the pack's first place), Woodcraft 10 with no marks, each mark
/// counted once.
fn bow() -> World {
    let mut w = world(false);
    crate::test_support::plain_marks(&mut w);
    gives(&mut w, "short_bow", 1);
    gives(&mut w, "knife", 1);
    trained(&mut w, "woodcraft", Some(10));
    w
}

#[test]
fn an_attempt_takes_ten_minutes_and_names_the_item() {
    let mut w = bow();
    let start = w.state.time;
    whittle(&mut w, true);
    assert!(times_said(&w, "You set to whittling the short bow with your knife.") > 0);
    assert_eq!(w.state.time.since(start).as_seconds(), 600);
}

#[test]
fn every_attempt_marks_woodcraft() {
    let mut w = bow();
    whittle(&mut w, false);
    let woodcraft = w.content.skill_id("woodcraft").expect("woodcraft");
    let marks = (w.state.player().skills.get(woodcraft)).map_or(0, |t| t.marks);
    assert!(marks > 0);
}

#[test]
fn a_made_attempt_gives_a_bow_an_attack_aspect() {
    let mut w = bow();
    whittle(&mut w, true);
    assert!(times_said(&w, "The wood takes the knife well.") > 0);
    let after = worked_after(&w).expect("worked");
    assert_eq!(
        (after.improved.len(), after.attempts, after.damaged),
        (1, 1, false)
    );
    assert!(
        after.improved[0] != Aspect::Defence,
        "a bow has attack aspects only"
    );
    let name = w.lore().title(&w.state.player().inventory[0]);
    assert!(name.contains("Fine short bow"), "{name}");
}

/// A knife and a club (in the pack's first place) worked to `worked`.
fn club(worked: Worked) -> World {
    let mut w = world(false);
    let content = w.content.clone();
    gives(&mut w, "club", 1);
    gives(&mut w, "knife", 1);
    w.edit_player()
        .inventory
        .change(0, &content, |s| s.set_worked(worked));
    w
}

/// Each row of the table Temper and Whittle share, in the knife's words.
#[test]
fn what_comes_of_the_knifes_work_is_said_in_its_own_words() {
    for (damaged, made, says) in [
        (false, true, "The wood takes the knife well."),
        (false, false, "The knife slips and splits the wood."),
        (true, true, "You pare the damage away."),
        (true, false, "It splinters under the knife!"),
    ] {
        let mut w = club(Worked {
            attempts: 1,
            damaged,
            ..Worked::default()
        });
        whittle(&mut w, made);
        assert_eq!(times_said(&w, says), 1, "{says}");
        // One attempt more behind it, damaged by a failure; damaged already, it is lost.
        let left = worked_after(&w).map(|state| (state.attempts, state.damaged));
        assert_eq!(left, (made || !damaged).then_some((2, !made)), "{says}");
    }
}

#[test]
fn something_coming_into_view_stops_it() {
    let mut w = world(true);
    gives(&mut w, "short_bow", 1);
    gives(&mut w, "knife", 1);
    let start = w.state.time;
    w.apply(&Action::Whittle { item: 0 });
    assert!(times_said(&w, "You put down the knife.") > 0);
    assert!(w.state.time.since(start).as_seconds() < 600);
    assert_eq!(worked_after(&w), None, "no attempt counted");
}

#[test]
fn the_action_text_round_trips() {
    let action: Action = "whittle:b".parse().expect("parses");
    assert_eq!(action, Action::Whittle { item: 1 });
    assert_eq!(action.to_string(), "whittle:b");
}
