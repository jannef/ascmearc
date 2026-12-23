//! Heresy (`world/faith/heresy.rs`):
//! the regard torn down to 0 and never below, the strain and one wrath roll on every
//! heretic prayer in the tier the strain gives, the alignment deed once a prayer, no conversion
//! while regard is left, conversion at 0 and from below on the first prayer, none for the dead,
//! none at a church closed to them or for a paladin, no refusal free of time on the way, no roll on a
//! fall into Shunned by sin, and a converted priest's rite swapped by side.

use super::test_chapel::{
    befell, believer, faith, faith_of, healed, hurt, next_wrath, own, pray, strained,
};
use crate::alignment::Score;
use crate::content::Standing;
use crate::piety::Deed;
use crate::test_support::{CONTENT as BUILTIN, draws, rig_trial, said, times_said};
use crate::world::*;

/// The Dark's own altar: a human may hold the Dark, so it takes a Mynster heretic in.
fn darks() -> String {
    own("dark")
}

/// An altar of the side `side` of a church no human may hold (the Weaver's, the Spark's): it takes
/// nobody in, so each prayer shows the hit alone. Every hallowed and unhallowed altar is a
/// church's.
fn closed(side: &str) -> String {
    own(if side == "evil" { "weaver" } else { "spark" })
}

fn piety(w: &World, id: &str) -> i32 {
    w.piety_score(faith(w, id))
}

/// What a heretic prayer tears from the regard.
fn torn() -> i32 {
    BUILTIN.piety().heresy
}

/// The strain a heretic prayer adds.
fn strain() -> u16 {
    BUILTIN.prayer().heresy_strain
}

fn alignment(w: &World) -> i32 {
    w.state.player().rare().alignment.map_or(0, Score::value)
}

/// No strain, and the player whole again: the next heretic prayer starts afresh.
fn rested(w: &mut World) {
    w.state.progress.prayer = None;
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
}

#[test]
fn the_regard_is_torn_down_to_0_and_never_below() {
    let torn = torn();
    assert!(torn > 1);
    for (from, to) in [
        (3 * torn, 2 * torn),
        (torn, 0),
        (torn / 2, 0),
        (0, 0),
        (-80, -80),
    ] {
        let mut w = believer(&closed("evil"), "warrior", "mynster", from);
        pray(&mut w);
        assert_eq!(piety(&w, "mynster"), to, "from {from}");
    }
}

#[test]
fn every_heretic_prayer_adds_its_strain_and_one_roll_in_the_tier_the_strain_gives() {
    let mut w = believer(&closed("evil"), "warrior", "mynster", 1000);
    let mut tiers = std::collections::BTreeSet::new();
    for n in 1..=4 {
        let after = strain() * n;
        let tier = BUILTIN.prayer().wrath.tier(after);
        tiers.insert(tier.id());
        let outcome = next_wrath(&w, "heresy", tier);
        let max = w.state.player().max_hp();
        w.player_mut().hp = max;
        pray(&mut w);
        assert_eq!(w.strain_now(), after, "prayer {n}");
        assert_eq!(w.state.progress.wrath, u32::from(n), "one roll each");
        assert!(times_said(&w, "Your god sees where you kneel.") > 0);
        assert!(befell(&w, &outcome), "{n}: {} {:?}", outcome.id, said(&w));
    }
    assert_eq!(tiers.len(), 3, "every tier");
}

#[test]
fn the_alignment_deed_follows_the_altar_once_a_prayer() {
    let mut w = believer(&closed("evil"), "warrior", "mynster", 1000);
    pray(&mut w);
    let once = alignment(&w);
    assert!(once < 0);
    rested(&mut w);
    pray(&mut w);
    let twice = alignment(&w);
    assert!(
        twice < once && twice > 2 * once,
        "diminishing: {once} {twice}"
    );
    // The tear alone, no prayer's price on top.
    assert_eq!(piety(&w, "mynster"), 1000 - 2 * torn());
    // A wicked heretic at a hallowed altar bends toward good.
    let mut w = believer(&closed("good"), "warrior", "dark", 50);
    pray(&mut w);
    assert!(alignment(&w) > 0);
    assert_eq!(piety(&w, "dark"), 0);
}

#[test]
fn nothing_converts_while_regard_is_left() {
    let mut w = believer(&darks(), "warrior", "mynster", 2 * torn() + 1);
    for left in [torn() + 1, 1] {
        rested(&mut w);
        pray(&mut w);
        assert_eq!(piety(&w, "mynster"), left);
        assert_eq!(faith_of(&w), Some("mynster"), "regard left: {left}");
        assert!(
            times_said(&w, "Something here notices you.") > 0,
            "the altar's stranger line"
        );
    }
    rested(&mut w);
    pray(&mut w);
    assert_eq!(faith_of(&w), Some("dark"), "none left");
    assert_eq!(piety(&w, "mynster"), 0);
    assert_eq!(w.state.progress.wrath, 3, "a roll each, all survived");
}

#[test]
fn at_0_the_altars_church_takes_you_in_and_judges_your_deeds_from_then() {
    let mut w = believer(&darks(), "warrior", "mynster", torn() - 1);
    pray(&mut w);
    assert_eq!(faith_of(&w), Some("dark"));
    assert!(times_said(&w, "You belong to the dark now.") > 0);
    assert_eq!(piety(&w, "dark"), 0, "a god never served: Heard");
    assert_eq!(
        piety(&w, "mynster"),
        0,
        "the old score is kept where it ended"
    );
    // The Dark's table judges the next deed: a fiend called up pleases it, and the Light's
    // score does not move.
    w.player_did(Deed::SummonedFiend);
    let pleased = piety(&w, "dark");
    assert!(pleased > 0);
    assert_eq!(piety(&w, "mynster"), 0);
    // The new god answers as one's own.
    hurt(&mut w);
    w.state.progress.prayer = None;
    pray(&mut w);
    assert!(healed(&w));
    assert!(piety(&w, "dark") < pleased, "and is paid");
}

#[test]
fn the_unheard_and_the_shunned_cross_with_one_prayer_and_one_roll() {
    for from in [-1, -600] {
        let mut w = believer(&darks(), "warrior", "mynster", from);
        assert!(pray(&mut w) > 0, "a cast's time");
        assert_eq!(faith_of(&w), Some("dark"), "from {from}");
        assert_eq!(piety(&w, "mynster"), from, "a score below 0 is left alone");
        assert_eq!(w.state.progress.wrath, 1);
    }
    // A Mynster priest converts from her start of 20, and the Dark starts at 0 for her, not at
    // her class's start.
    let mut w = believer(&darks(), "priest", "mynster", 20);
    pray(&mut w);
    assert_eq!(faith_of(&w), Some("dark"));
    assert_eq!(piety(&w, "dark"), 0);
}

#[test]
fn a_heretic_the_wrath_kills_is_not_converted() {
    // In a hurry: the wrath great, and a smiting one kills; the run seed rigged so it does.
    let mut w = believer(&darks(), "warrior", "mynster", 0);
    strained(&mut w, 500);
    w.player_mut().hp = 1;
    rig_trial(&mut w, pray, |w, _| w.state.death.is_some());
    pray(&mut w);
    assert_eq!(faith_of(&w), Some("mynster"), "the dead stay");
}

#[test]
fn a_church_takes_in_whom_their_people_may_hold_whatever_their_class() {
    for (altar, class, then) in [
        (closed("evil"), "warrior", "mynster"),
        (darks(), "warrior", "dark"),
        (darks(), "paladin", "dark"),
    ] {
        let mut w = believer(&altar, class, "mynster", torn());
        pray(&mut w);
        assert_eq!(faith_of(&w), Some(then), "{class} at {altar}");
        // The hit and the roll either way.
        let hit = (piety(&w, "mynster"), w.strain_now(), w.state.progress.wrath);
        assert_eq!(hit, (0, strain(), 1), "{class} at {altar}");
        let shut = times_said(&w, "The webbes here stiren, and wolde thee gone.") > 0;
        assert_eq!(shut, then == "mynster");
    }
}

#[test]
fn heresy_asks_nothing_and_is_never_refused_free() {
    // Unhurt (nothing to pray for), Unheard, or tired: each still the act, a cast's time.
    for (piety, before) in [(500, 0), (-20, 0), (500, 400)] {
        let mut w = believer(&closed("evil"), "warrior", "mynster", piety);
        if before > 0 {
            strained(&mut w, before);
        }
        assert!(pray(&mut w) > 0, "{piety}, {before}");
        assert_eq!(w.state.progress.wrath, 1);
        assert_eq!(w.strain_now(), before + strain());
    }
}

#[test]
fn a_fall_into_shunned_by_sin_rolls_nothing() {
    let unheard = BUILTIN.piety().band(Standing::Unheard).from;
    let mut w = believer(&darks(), "warrior", "mynster", unheard);
    let before = draws(&w);
    w.player_did(Deed::EatProfane);
    assert_eq!(w.standing(faith(&w, "mynster")), Standing::Shunned);
    assert_eq!((w.state.progress.wrath, draws(&w)), (0, before));
}
