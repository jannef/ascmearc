//! Worship (`world/faith/worship.rs`): the order (an ailment the standing can mend is the prayer,
//! nothing to mend is
//! worship), worship at 99, at 100, twice in a day and again after the dawn, from below 0 and
//! from the bottom, nothing taken and no strain; nothing changed away from an altar, at the
//! other side's or an old one; the Big Ones at both sides' altars; what Pray says; saves.

use super::test_chapel::{
    believer, chapel, devout, healed, hurt, own, piety, place_text, pray, side,
};
use crate::ability::Ability;
use crate::content::Standing;
use crate::test_support::{replays_and_saves, stand_at, times_said};
use crate::time::{DAWN, Duration};
use crate::world::*;

/// A cell two steps from the altar.
const AWAY: Pos = Pos::new(1, 4);

/// A warrior of `faith` at `altar`, with nothing to pray for.
fn at(altar: &str, faith: &str, piety: i32) -> World {
    believer(altar, "warrior", faith, piety)
}

/// The clock moved on to the next dawn.
fn next_dawn(w: &mut World) {
    w.state.time = w.state.time.next_at(DAWN);
}

fn rules(w: &World) -> crate::content::WorshipRules {
    w.content.piety().worship.expect("[worship]")
}

#[test]
fn nothing_to_mend_at_your_altar_is_worship_and_costs_nothing() {
    let mut w = at(&own("mynster"), "mynster", 0);
    let worship = rules(&w);
    assert!(pray(&mut w) > 0, "a prayer's time");
    assert!(times_said(&w, "You worship.") > 0);
    assert!(times_said(&w, "You have nothing to pray for.") == 0);
    assert_eq!(piety(&w), worship.piety);
    assert_eq!(w.state.progress.prayer, None, "no strain");
    // A dark faith at an unhallowed altar, in the dark's words.
    let mut w = at(&own("howl"), "howl", 0);
    pray(&mut w);
    assert!(times_said(&w, "You bow to the dark.") > 0);
    assert_eq!(piety(&w), worship.piety);
}

#[test]
fn an_ailment_your_standing_mends_is_the_prayer_not_worship() {
    let mut w = at(&own("mynster"), "mynster", 0);
    hurt(&mut w);
    pray(&mut w);
    assert!(healed(&w));
    assert!(times_said(&w, "You kneel and pray.") > 0);
    assert!(times_said(&w, "You worship.") == 0);
}

#[test]
fn worship_stops_at_the_cap_and_says_so() {
    let mut w = at(&own("mynster"), "mynster", 0);
    let worship = rules(&w);
    // At one below the cap: one point, never past it.
    devout(&mut w, worship.cap - 1);
    pray(&mut w);
    assert_eq!(piety(&w), worship.cap);
    assert!(times_said(&w, "Your god has all it wants of your worship.") == 0);
    // At the cap: the line, then the hint, and nothing more, the next day too.
    next_dawn(&mut w);
    assert!(pray(&mut w) > 0);
    assert!(times_said(&w, "Your god has all it wants of your worship.") > 0);
    assert_eq!(piety(&w), worship.cap);
    // Above it (deeds took it there): the same.
    let mut w = at(&own("mynster"), "mynster", worship.cap + 1);
    pray(&mut w);
    assert!(times_said(&w, "Your god has all it wants of your worship.") > 0);
    assert_eq!(piety(&w), worship.cap + 1);
}

#[test]
fn anointed_worship_stops_at_the_cap() {
    let mut w = believer(&own("mynster"), "paladin", "mynster", 0);
    let worship = rules(&w);
    let percent = w.state.player().talent_mods(&w.content).faith.piety_gain;
    assert!(percent > 0, "Anointed held");
    devout(&mut w, worship.cap - worship.piety);
    pray(&mut w);
    assert!(times_said(&w, "You worship.") > 0);
    assert_eq!(piety(&w), worship.cap);
}

#[test]
fn worship_counts_once_a_day_and_again_after_the_dawn() {
    let mut w = at(&own("mynster"), "mynster", 0);
    let worship = rules(&w);
    assert_eq!(worship.daily, 1, "the premise");
    pray(&mut w);
    assert_eq!(piety(&w), worship.piety);
    assert!(times_said(&w, "Your god has had your worship today.") == 0);
    // Again the same day: the hint, nothing more.
    pray(&mut w);
    assert!(times_said(&w, "Your god has had your worship today.") > 0);
    assert_eq!(piety(&w), worship.piety);
    // Just before the dawn, still the same day.
    let dawn = w.state.time.next_at(DAWN);
    w.state.time = GameTime::from_seconds(dawn.seconds() - 120);
    pray(&mut w);
    assert_eq!(piety(&w), worship.piety);
    // After it, a new day's worship.
    w.state.time = dawn;
    pray(&mut w);
    assert_eq!(piety(&w), 2 * worship.piety);
    // A whole day later too.
    w.state.time += Duration::hours(24);
    pray(&mut w);
    assert_eq!(piety(&w), 3 * worship.piety);
}

#[test]
fn a_god_that_does_not_hear_you_takes_your_worship_at_its_altar() {
    // Unheard and hurt: no silence at its altar, but worship, and a climb back.
    let mut w = at(&own("mynster"), "mynster", -15);
    let worship = rules(&w);
    hurt(&mut w);
    assert!(pray(&mut w) > 0);
    assert!(times_said(&w, "You worship.") > 0);
    assert!(times_said(&w, "You pray, but the Light does not know you.") == 0);
    assert!(!healed(&w), "nothing mended");
    assert_eq!(piety(&w), -15 + worship.piety);
    assert_eq!(w.state.progress.prayer, None);
    next_dawn(&mut w);
    pray(&mut w);
    assert_eq!(piety(&w), -15 + 2 * worship.piety);
    assert_eq!(
        w.standing(w.state.player().rare().faith.expect("faith")),
        Standing::Heard
    );
    assert!(
        times_said(&w, "The Light hears you.") > 0,
        "the band's note"
    );
    // From the bottom: Shunned, the same, a day at a time.
    let mut w = at(&own("mynster"), "mynster", -200);
    pray(&mut w);
    assert_eq!(piety(&w), -200 + worship.piety);
}

/// What a god that does not hear them says there: `pray_tests.rs`.
#[test]
fn away_from_an_altar_there_is_no_worship() {
    for piety_before in [0, -15] {
        let mut w = at(&own("mynster"), "mynster", piety_before);
        stand_at(&mut w, AWAY);
        assert_eq!(pray(&mut w), 0, "nothing to pray for");
        assert!(times_said(&w, "You have nothing to pray for.") > 0);
        assert_eq!(piety(&w), piety_before);
        assert_eq!(w.state.progress.worship, None);
    }
}

#[test]
fn the_other_sides_altar_and_an_old_one_take_no_worship() {
    // The other side's: heresy, as ever.
    let mut w = at(&own("dark"), "mynster", 400);
    pray(&mut w);
    assert!(times_said(&w, "You worship.") == 0);
    assert!(times_said(&w, "Your god sees where you kneel.") > 0);
    assert_eq!(w.state.progress.worship, None);
    // An old one: the gamble.
    let mut w = at(&side("unaligned"), "mynster", 0);
    pray(&mut w);
    assert!(times_said(&w, "You worship.") == 0);
    assert_eq!(w.state.progress.worship, None);
}

#[test]
fn the_big_ones_worship_only_at_their_own_altar() {
    // Their one prayer spent, below 0: worship at their own altar, in its kind's face (the alien
    // one; it was the dark's before).
    let mut w = at(&own("big_ones"), "big_ones", -50);
    let worship = rules(&w);
    hurt(&mut w);
    pray(&mut w);
    assert!(times_said(&w, "You hum with the stones.") > 0);
    assert_eq!(piety(&w), -50 + worship.piety);
    // Another faith's altar takes none.
    let mut w = at(&own("mynster"), "big_ones", -50);
    pray(&mut w);
    assert!(times_said(&w, "You worship.") == 0);
    assert_eq!((piety(&w), w.state.progress.worship), (-50, None));
}

#[test]
fn pray_says_you_may_worship_at_your_altar_while_your_god_does_not_hear() {
    let w = at(&own("mynster"), "mynster", 0);
    assert_eq!(place_text(&w).as_deref(), Some("Your god is near here."));
    let w = at(&own("mynster"), "mynster", -15);
    assert_eq!(place_text(&w).as_deref(), Some("You may worship here."));
    let w = at(&own("howl"), "howl", -15);
    assert_eq!(
        place_text(&w).as_deref(),
        Some("You may bow to the dark here.")
    );
    // Pray stays available there.
    let why = (w.perception().abilities().into_iter())
        .find(|o| o.ability == Ability::Pray)
        .and_then(|o| o.unavailable);
    assert_eq!(why, None);
}

#[test]
fn the_days_worship_replays_and_saves() {
    let hall = chapel(&own("mynster")).world();
    let (_, w) = replays_and_saves(hall, "profess:mynster pray pray");
    // The loaded run knows it has worshipped today.
    assert_eq!(times_said(&w, "Your god has had your worship today."), 1);
}
