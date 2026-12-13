//! Whittling (`world/crafting/temper.rs`, `Craft::Whittle`; #1028): Temper's rules for wood, with a knife,
//! anywhere. Wood accepted and metal refused, the knife asked for and its reason, ten minutes
//! and the Woodcraft mark, an interruption, and the one table Temper and Whittle share, row by
//! row, by seed.

use super::rigged::rig_temper;
use super::temper::Craft;
use super::temper::{workable, workable_wood};
use crate::ability::{Ability, Unavailable};
use crate::content::ContentFiles;
use crate::magic::{Aspect, Worked};
use crate::object::Stack;
use crate::test_support::said_text as said;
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
    let mut files = ContentFiles::builtin();
    let k = if kobold {
        "{ terrain = \"floor\", creature = \"kobold\" }"
    } else {
        "\"floor\""
    };
    files.insert(
        "levels/test_whittle.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{ROOM}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\"k\" = {k}\n"
        ),
    );
    files.insert(
        "scenarios/test_whittle.toml",
        "name = \"T\"\nstart_level = \"test_whittle\"\n\
         character = { race = \"human\", gender = \"female\", class = \"ranger\" }\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content.clone(), "test_whittle", None).expect("world");
    let me = w.player_mut();
    me.edit(&content).hp_base = 1000;
    me.hp = 1000;
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    w
}

fn object(w: &World, id: &str) -> crate::content::ObjectId {
    w.content.object_id(id).expect(id)
}

/// One of `id` in the pack's first place.
fn give(w: &mut World, id: &str) {
    let content = w.content.clone();
    let stack = Stack::one(object(w, id));
    w.edit_player()
        .inventory
        .edit_stacks(&content, |v| v.insert(0, stack));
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
fn wood_is_accepted_and_metal_refused() {
    let mut w = world(false);
    give(&mut w, "knife");
    give(&mut w, "long_sword");
    give(&mut w, "turnip");
    give(&mut w, "short_bow");
    let before = w.state.time;
    w.apply(&Action::Whittle { item: 1 });
    assert!(said(&w, "Only a weapon of wood can be whittled."));
    w.apply(&Action::Whittle { item: 2 });
    assert!(said(&w, "Only a weapon of wood can be whittled."));
    w.apply(&Action::Whittle { item: 9 });
    assert!(said(&w, "You carry no such thing."));
    assert_eq!(w.state.time, before, "refused, no time");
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
    give(&mut w, "short_bow");
    let before = w.state.time;
    w.apply(&Action::Whittle { item: 0 });
    assert!(said(&w, "You have no knife."));
    assert_eq!(w.state.time, before, "refused, no time");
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
    give(&mut w, "knife");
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
    // Untrained, none of it (#1387): no screen, no row, and Whittle refused with no time.
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    *skills = skills.iter().filter(|(s, _)| *s != wood).collect();
    drop(edit);
    assert!(w.perception().recipes(wood).is_empty());
    assert!(!Ability::Profession(wood).had_by(w.state.player(), &w.content));
    give(&mut w, "knife");
    give(&mut w, "short_bow");
    let before = w.state.time;
    w.apply(&Action::Whittle { item: 0 });
    assert!(said(&w, "You are not trained in Woodcraft."));
    assert_eq!(w.state.time, before, "refused, no time");
    assert_eq!(worked_after(&w), None, "untouched");
}

/// A knife and a short bow (in the pack's first place), Woodcraft 10 with no marks, each mark
/// counted once.
fn bow() -> World {
    let mut w = world(false);
    crate::test_support::plain_marks(&mut w);
    give(&mut w, "knife");
    give(&mut w, "short_bow");
    let woodcraft = w.content.skill_id("woodcraft").expect("woodcraft");
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != woodcraft).collect();
    all.push((
        woodcraft,
        crate::skills::Trained {
            value: 10,
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    drop(edit);
    w
}

#[test]
fn an_attempt_takes_ten_minutes_and_names_the_item() {
    let mut w = bow();
    let start = w.state.time;
    whittle(&mut w, true);
    assert!(said(
        &w,
        "You set to whittling the short bow with your knife."
    ));
    assert_eq!(w.state.time.since(start).as_seconds(), 600);
}

#[test]
fn every_attempt_marks_woodcraft() {
    let mut w = bow();
    whittle(&mut w, false);
    let woodcraft = w.content.skill_id("woodcraft").expect("woodcraft");
    let marks = (w.state.player().skills.get(woodcraft)).map_or(0, |t| t.marks);
    assert_eq!(marks, 1);
}

#[test]
fn a_made_attempt_gives_a_bow_an_attack_aspect() {
    let mut w = bow();
    whittle(&mut w, true);
    assert!(said(&w, "The wood takes the knife well."));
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

#[test]
fn an_attempt_trains_dexterity() {
    let mut w = world(false);
    give(&mut w, "knife");
    give(&mut w, "short_bow");
    let woodcraft = w.content.skill_id("woodcraft").expect("woodcraft");
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != woodcraft).collect();
    all.push((
        woodcraft,
        crate::skills::Trained {
            value: 10,
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    drop(edit);
    let spent = w.start_whittle(0);
    assert_eq!(
        super::work::stat_of(&w, spent),
        Some(crate::stats::Stat::Dexterity)
    );
}

/// A knife and a club (in the pack's first place) worked to `worked`.
fn club(worked: Worked) -> World {
    let mut w = world(false);
    let content = w.content.clone();
    give(&mut w, "knife");
    give(&mut w, "club");
    w.edit_player()
        .inventory
        .change(0, &content, |s| s.set_worked(worked));
    w
}

/// The one table Temper and Whittle share, row by row: made, three times at most.
#[test]
fn made_it_improves_up_to_three_times_then_it_is_refused() {
    let mut w = club(Worked::default());
    for _ in 0..3 {
        whittle(&mut w, true);
    }
    assert_eq!(worked_after(&w).expect("worked").improved.len(), 3);
    let before = w.state.time;
    w.apply(&Action::Whittle { item: 0 });
    assert!(said(&w, "It can be made no finer."));
    assert_eq!(w.state.time, before, "refused, no time");
}

#[test]
fn failed_it_is_damaged_and_its_improvements_go() {
    let mut w = club(Worked {
        improved: vec![Aspect::Die, Aspect::ToHit],
        attempts: 3,
        ..Worked::default()
    });
    whittle(&mut w, false);
    let state = worked_after(&w).expect("worked");
    assert!(state.damaged && state.improved.is_empty() && state.attempts == 4);
    assert!(said(&w, "The knife slips and splits the wood."));
}

/// A club damaged with four attempts behind it.
fn damaged_club() -> World {
    club(Worked {
        attempts: 4,
        damaged: true,
        ..Worked::default()
    })
}

#[test]
fn damaged_a_made_attempt_mends_it() {
    let mut w = damaged_club();
    whittle(&mut w, true);
    assert!(said(&w, "You pare the damage away."));
    let state = worked_after(&w).expect("worked");
    assert!(!state.damaged && state.attempts == 5);
}

#[test]
fn damaged_a_failed_attempt_destroys_it() {
    let mut w = damaged_club();
    let before = w.state.player().inventory.len();
    whittle(&mut w, false);
    assert_eq!(w.state.player().inventory.len(), before - 1);
}

#[test]
fn something_coming_into_view_stops_it() {
    let mut w = world(true);
    give(&mut w, "knife");
    give(&mut w, "short_bow");
    let start = w.state.time;
    w.apply(&Action::Whittle { item: 0 });
    assert!(said(&w, "You put down the knife."));
    assert!(w.state.time.since(start).as_seconds() < 600);
    assert_eq!(worked_after(&w), None, "no attempt counted");
}

#[test]
fn the_action_text_round_trips() {
    let action: Action = "whittle:b".parse().expect("parses");
    assert_eq!(action, Action::Whittle { item: 1 });
    assert_eq!(action.to_string(), "whittle:b");
}
