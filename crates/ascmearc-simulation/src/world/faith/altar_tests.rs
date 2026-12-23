//! Praying at an altar (`world/faith/altar.rs`): own and home by faith, each
//! faithful in their own words; the price at one's own faith's altar; another faith's altar
//! refused; the faiths that answer nothing and the faithless; the Big Ones only at their own, at
//! the plain price; the standing at one's own altar; a spent altar; and what the abilities menu
//! says there. Heresy at the other side's altar: `heresy_tests.rs`.

use super::test_chapel::{
    ALTAR, believer, devout, faith, faith_of, healed, hurt, own, piety, place_text, pray, side,
};
use crate::ability::{Ability, Unavailable};
use crate::alignment::Score;
use crate::test_support::times_said;
use crate::world::*;

/// A human `class` of `faith` (`None`: faithless) in the chapel at `altar`, hurt (something to
/// pray for).
fn at(altar: &str, class: &str, faith: Option<&str>) -> World {
    let mut w = believer(altar, class, faith.unwrap_or("mynster"), 0);
    if faith.is_none() {
        w.player_mut().rare_mut().faith = None;
    }
    hurt(&mut w);
    w
}

fn score(w: &World) -> i32 {
    w.state.player().rare().alignment.map_or(0, Score::value)
}

/// Why Pray is refused, if it is.
fn refused(w: &World) -> Option<Unavailable> {
    (w.perception().abilities().into_iter())
        .find(|o| o.ability == Ability::Pray)
        .and_then(|o| o.unavailable)
}

/// The piety an answered prayer took from 0, and the strain it left.
fn paid(w: &World) -> (i32, u16) {
    assert!(healed(w), "answered");
    (-piety(w), w.strain_now())
}

/// A Mynster sister at the Mynster's altar.
fn sister() -> World {
    at(&own("mynster"), "warrior", Some("mynster"))
}

/// [`sister`] put away from the altar (at (1, 1)), praying with no altar beside her.
fn sister_away() -> World {
    let mut w = sister();
    crate::test_support::stand_at(&mut w, Pos::new(1, 1));
    w
}

#[test]
fn ones_own_altar_answers_the_prayer() {
    let mut w = sister();
    assert!(pray(&mut w) > 0);
    assert!(healed(&w));
}

#[test]
fn ones_own_altar_asks_half_the_price() {
    let (mut w, mut away) = (sister(), sister_away());
    pray(&mut w);
    pray(&mut away);
    let price = |w: &World| -piety(w);
    assert!(price(&away) > 0, "a price away from it");
    assert_eq!(price(&w), price(&away) / 2);
}

#[test]
fn ones_own_altar_takes_the_strain_whole() {
    let (mut w, mut away) = (sister(), sister_away());
    pray(&mut w);
    pray(&mut away);
    assert!(w.strain_now() > 0);
    assert_eq!(w.strain_now(), away.strain_now());
}

#[test]
fn the_mynster_faithful_kneel_at_their_altar() {
    let mut w = sister();
    pray(&mut w);
    assert!(times_said(&w, "You kneel and pray.") > 0);
}

#[test]
fn the_spark_faithful_strike_the_stone_at_theirs() {
    let mut w = at(&own("spark"), "warrior", Some("spark"));
    pray(&mut w);
    assert!(healed(&w));
    assert!(times_said(&w, "You strike the stone once, as on the anvil, and wait.") > 0);
}

#[test]
fn the_howl_faithful_howl_at_theirs() {
    let mut w = at(&own("howl"), "warrior", Some("howl"));
    pray(&mut w);
    assert!(healed(&w));
    assert!(times_said(&w, "You howl, and something howls back.") > 0);
}

#[test]
fn a_prayer_at_ones_own_altar_is_no_deed() {
    // The Howl's altar is unhallowed: a stranger's prayer there would bend toward evil.
    let mut w = at(&own("howl"), "warrior", Some("howl"));
    pray(&mut w);
    assert_eq!(score(&w), 0);
}

#[test]
fn a_prayer_at_ones_own_altar_never_spends_it() {
    let mut w = sister();
    pray(&mut w);
    let altar = w.state.current().terrain_at(ALTAR).expect("cell");
    assert_eq!(w.content.terrain(altar).id, "altar");
}

#[test]
fn a_prayer_at_a_home_altar_and_a_priests_cost_what_any_does_at_ones_own() {
    let mut w = sister();
    pray(&mut w);
    let mut home = at(
        &format!("{}, home = true", own("mynster")),
        "warrior",
        Some("mynster"),
    );
    pray(&mut home);
    assert_eq!(paid(&home), paid(&w));
    // Ordained aside: its own test, `pray_tests`.
    let mut priest = at(&own("mynster"), "priest", Some("mynster"));
    priest.player_forgets("ordained");
    pray(&mut priest);
    assert_eq!(paid(&priest), paid(&w));
}

#[test]
fn the_frogs_are_refused_at_a_living_altar() {
    // Their own too: the Frogs do not answer (the faith's rule).
    for altar in ["mynster", "frogs"] {
        let mut w = at(&own(altar), "warrior", Some("frogs"));
        assert_eq!(pray(&mut w), 0, "{altar}: refused, no time");
        assert!(!healed(&w), "{altar}");
        let frogs = faith(&w, "frogs");
        assert_eq!(refused(&w), Some(Unavailable::Unanswered(frogs)), "{altar}");
    }
}

#[test]
fn an_old_altars_gamble_is_open_to_the_frogs_and_the_faithless() {
    for faith in [Some("frogs"), None] {
        let mut w = at(&side("unaligned"), "warrior", faith);
        assert_eq!(pray(&mut w), 60, "a minute's prayer");
        assert_eq!(refused(&w), None);
        assert_eq!(w.perception().ability_name(Ability::Pray), "Pray");
    }
}

#[test]
fn your_standing_is_asked_at_your_own_altar() {
    // Unheard: the god is far, at its altar too: nothing answered, no strain, nothing taken; a
    // prayer there is worship (`worship_tests.rs`), never the silence.
    for start in [-100, -500] {
        let mut w = at(&own("mynster"), "warrior", Some("mynster"));
        devout(&mut w, start);
        assert!(pray(&mut w) > 0);
        assert!(times_said(&w, "You pray, but the Light does not know you.") == 0);
        assert!(times_said(&w, "You worship.") > 0);
        assert!(!healed(&w));
        assert_eq!(w.strain_now(), 0);
        assert!(piety(&w) > start, "nothing taken");
    }
}

#[test]
fn a_spent_altar_refuses_free_and_the_menu_names_the_prayer_by_the_altar() {
    let spent = "terrain = \"spent_altar\", faith = \"mynster\"";
    let mut w = at(spent, "warrior", Some("mynster"));
    assert_eq!(pray(&mut w), 0);
    assert!(times_said(&w, "Whatever listened here has stopped.") > 0);
    assert!(!healed(&w));
    // At one's own altar Pray is one's own prayer, by its title; at an old one, plain Pray.
    let w = at(&own("mynster"), "warrior", Some("mynster"));
    assert_eq!(w.perception().ability_name(Ability::Pray), "Bede");
    let w = at(&side("unaligned"), "warrior", Some("mynster"));
    assert_eq!(w.perception().ability_name(Ability::Pray), "Pray");
    assert!(w.perception().pray_clause().is_none());
    assert!(
        w.perception().pray_place().is_none(),
        "the gamble is not your god's"
    );
}

#[test]
fn pray_says_beside_a_living_altar_what_a_prayer_there_is() {
    let w = at(&own("mynster"), "warrior", Some("mynster"));
    assert_eq!(place_text(&w).as_deref(), Some("Your god is near here."));
    let w = at(&own("dark"), "warrior", Some("mynster"));
    assert_eq!(
        place_text(&w).as_deref(),
        Some("This is not your god's altar. To pray here is to forsake your god.")
    );
    let w = at(&own("mynster"), "warrior", Some("dark"));
    assert_eq!(
        place_text(&w).as_deref(),
        Some("This is not the dark's altar. To pray here is to forsake the dark.")
    );
    // Nothing at a spent one.
    let spent = "terrain = \"spent_altar\", faith = \"dark\"";
    let w = at(spent, "warrior", Some("mynster"));
    assert_eq!(place_text(&w), None);
}

#[test]
fn another_faiths_altar_that_is_not_the_other_sides_is_refused_free() {
    // Of their own side, or of a faith with no side: not their god's, and no heresy.
    for (altar, own_faith) in [
        ("mynster", "spark"),
        ("dark", "howl"),
        ("mynster", "big_ones"),
        ("howl", "big_ones"),
        ("big_ones", "mynster"),
    ] {
        let mut w = at(&own(altar), "warrior", Some(own_faith));
        let case = format!("{own_faith} at {altar}");
        let not_theirs = "This is not your god's altar.";
        assert_eq!(place_text(&w).as_deref(), Some(not_theirs), "{case}");
        assert_eq!(pray(&mut w), 0, "{case}: no time");
        assert!(times_said(&w, not_theirs) > 0, "{case}");
        assert!(!healed(&w), "{case}");
        assert_eq!((w.strain_now(), piety(&w), score(&w)), (0, 0, 0), "{case}");
        assert_eq!(faith_of(&w), Some(own_faith), "{case}");
    }
}

#[test]
fn the_big_ones_pray_at_their_own_altar_at_the_plain_price() {
    // The whole price, never half.
    let mut w = at(&own("big_ones"), "warrior", Some("big_ones"));
    pray(&mut w);
    let mut away = sister_away();
    pray(&mut away);
    assert_eq!(paid(&w), paid(&away));
    assert_eq!(score(&w), 0);
}

#[test]
fn the_big_ones_are_answered_at_their_crude_altar_in_the_alien_face() {
    // A goblin at the Big Ones' own crude altar: neither holy nor dark answers, but the crude
    // altar's alien face, in its words, with no dark twist.
    let mut w = at(&own("big_ones"), "warrior", Some("big_ones"));
    pray(&mut w);
    assert!(times_said(&w, "You kneel. The stones begin to hum.") > 0);
    assert!(times_said(&w, "Your wounds close, and the new skin hums.") > 0);
    assert!(times_said(&w, "You whisper to the dark.") == 0);
    assert!(times_said(&w, "Your wounds close, cold to the touch.") == 0);
}
