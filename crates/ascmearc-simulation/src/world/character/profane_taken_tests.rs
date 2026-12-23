//! The thirteenth profane gift (`world/character/profane_taken.rs`): it dooms, and thirteen days
//! later to the second the Profane takes the character, whatever they are doing and hold.

use super::{DOOM, TAKEN_AT};
use crate::content::QuestKind;
use crate::test_support::{
    builtin, english_of, epitaph, replays_and_saves, rest_to_dawn, run, times_said,
    times_said_part, world,
};
use crate::time::{DAY, Duration, HOUR};
use crate::world::character::craving_tests::pantry;
use crate::world::character::stars::PROFANE_RISEN;
use crate::world::{Cause, World};

const CALLED_BACK: &str = "The flesh that was given is called back to the one that gave it.";
const WAKES: &str = "Something old and hungry wakes behind your eyes, and it does not sleep again.";
const DAWN: &str = "What you were given stirs with the dawn.";
const LAST_DAWN: &str = "Your last dawn breaks, and already your jaw moves without you.";

fn eater() -> World {
    pantry().character("human,warrior").without_hunger().world()
}

/// Gives the player drawn gifts, in the table's order, until they have ever received `n`; the
/// actions that did.
fn receive_up_to(w: &mut World, n: usize) -> String {
    let content = w.content.clone();
    let mut actions = String::new();
    for gift in content.profane().iter().filter(|g| g.drawn()) {
        if w.state.gifts_received.len() < n && w.may_take_gift(gift) {
            let action = format!("gift:{} ", content.talents().get(gift.talent).id);
            run(w, &action);
            actions += &action;
        }
    }
    assert_eq!(w.state.gifts_received.len(), n, "the table holds enough");
    actions
}

/// The doom's entry in the quest log: its status.
fn logged(w: &World) -> Option<String> {
    let log = w.perception().quests();
    let doom = log.iter().find(|q| q.kind == QuestKind::Doom)?;
    assert!(doom.active && doom.giver.is_none());
    Some(english_of(w.content(), &doom.status))
}

/// The run ended with the Profane, `at` that moment.
fn assert_taken(w: &World, at: crate::time::GameTime, how: &str) {
    let death = w.death().unwrap_or_else(|| panic!("{how}: alive"));
    assert_eq!(death.cause, Some(Cause::Profane), "{how}");
    assert_eq!(death.time, at, "{how}: to the second");
    assert_eq!(times_said(w, WAKES), 1, "{how}");
}

#[test]
fn the_thirteenth_gift_dooms_and_no_later_one_moves_the_day() {
    let mut w = eater();
    receive_up_to(&mut w, TAKEN_AT - 1);
    assert_eq!((w.state.progress.doom, logged(&w)), (None, None));
    // One lost since still counts.
    let lost = w
        .state
        .player()
        .rare()
        .boons
        .last()
        .expect("a gift")
        .id
        .clone();
    run(&mut w, &format!("rescind:{lost}"));
    let start = w.state.time;
    receive_up_to(&mut w, TAKEN_AT);
    assert!(w.death().is_none());
    assert_eq!(times_said(&w, CALLED_BACK), 1);
    assert_eq!(times_said(&w, WAKES), 0);
    let doom = Some(start + DOOM);
    assert_eq!(w.state.progress.doom, doom);
    let status = "The Profane takes you in 13 days.";
    assert_eq!(logged(&w).as_deref(), Some(status));
    w.state.time += Duration::hours(30);
    let status = "The Profane takes you in 11 days and 18 hours.";
    assert_eq!(logged(&w).as_deref(), Some(status));
    receive_up_to(&mut w, TAKEN_AT + 1);
    assert_eq!(w.state.progress.doom, doom);
    assert_eq!(times_said(&w, CALLED_BACK), 1);
}

#[test]
fn the_meal_that_dooms_is_finished() {
    let mut w = eater();
    let content = builtin();
    let gnaegan = content.creature_id("gnaegan").expect("gnaegan");
    let on_eat = (content.creature(gnaegan).on_eat.as_ref()).expect("a profane corpse");
    receive_up_to(&mut w, TAKEN_AT - 1);
    let before = w.state.player().rare().alignment;
    // Its signature is the thirteenth, its roll the fourteenth.
    w.profane_meal(on_eat);
    assert_eq!(w.state.gifts_received.len(), TAKEN_AT + 1);
    assert!(w.death().is_none());
    assert!(w.state.player().rare().alignment < before);
}

#[test]
fn the_doom_comes_to_the_second_whatever_the_character_does() {
    // The scenario or none (the pantry), what they do first, how long they have left then, and
    // what they are doing as it runs out.
    for (scenario, first, left, doing) in [
        ("", "gift:twice_born", 9, "wait*4"),
        ("", "gift:deaths_debtor", 9, "wait*4"),
        ("", "gift:twice_born", 3 * HOUR + 1, "rest*8"),
        ("", "afflict:asleep wait", 9, "wait*2"),
        ("walk", "ascend move:E", 60, "move:E move:W move:E move:W"),
        // No moment of a dev skip is lived, so it comes with the first after it.
        ("", "skip:1h", 0, "wait"),
    ] {
        let mut w = match scenario {
            "" => eater(),
            id => world(id),
        };
        run(&mut w, first);
        let at = w.state.time + Duration::seconds(left);
        w.state.progress.doom = Some(at);
        run(&mut w, doing);
        let at = at + Duration::seconds(u64::from(left == 0));
        assert_taken(&w, at, doing);
        assert!(w.state.player().hp <= 0);
        assert!(!w.state.progress.happened(PROFANE_RISEN), "{doing}");
    }
    assert_eq!(epitaph(&builtin(), Cause::Profane), "Taken by the Profane");
}

#[test]
fn every_dawn_tells_the_days_left_and_the_last_more_starkly() {
    // A doom before, at, and after the second dawn from now, and which dawn is the last: the
    // one with no other before it.
    for (past, last) in [(DAY - 1, 1), (DAY, 1), (DAY + HOUR, 2)] {
        let mut w = eater();
        w.state.progress.doom = Some(w.state.next_dawn + Duration::seconds(past));
        rest_to_dawn(&mut w);
        assert_eq!(w.state.time.second_of_day(), 6 * 3600);
        assert!(crate::test_support::last(&w).contains("You stop resting"));
        assert_eq!(times_said_part(&w, DAWN), last - 1, "{past}");
        assert_eq!(times_said_part(&w, LAST_DAWN), 2 - last, "{past}");
        run(&mut w, "rest*24 rest*24");
        let at = w.state.progress.doom.expect("a doom");
        assert_taken(&w, at, "resting on");
        assert_eq!(times_said_part(&w, LAST_DAWN), 1, "{past}");
    }
}

#[test]
fn a_doomed_run_replays_and_saves_to_its_end() {
    let gifts = receive_up_to(&mut eater(), TAKEN_AT);
    let actions = gifts + &"rest*24 ".repeat(14);
    let (w, loaded) = replays_and_saves(eater(), &actions);
    for w in [w, loaded] {
        assert_taken(&w, w.state.progress.doom.expect("a doom"), "at last");
        assert_eq!(times_said_part(&w, "The Profane takes you in"), 13);
    }
}
