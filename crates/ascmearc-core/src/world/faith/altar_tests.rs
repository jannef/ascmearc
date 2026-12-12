//! Praying at an altar (`world/faith/altar.rs`; the design `docs/design/prayer-streamlined.md`
//! §2.2, §2.4, narrowed by #2808): own and home by faith, each faithful in their own words; the
//! price at one's own faith's altar; another faith's altar refused; the faiths that answer nothing
//! and the faithless; the Big Ones only at their own, at the plain price; the standing at one's own
//! altar; a spent altar; and what the abilities menu says there. Heresy at the other side's altar:
//! `heresy_tests.rs`.

use crate::ability::{Ability, Unavailable};
use crate::alignment::Score;
use crate::content::ContentFiles;
use crate::piety::Piety;
use crate::test_support::{english_of, said_text as said};
use crate::world::*;

/// A chapel with one altar at (5, 2), the player beside it at (4, 3).
const ROOM: &str = "\
###########
#.........#
#....A....#
#...@.....#
#.........#
###########
";

/// The altar.
const ALTAR: Pos = Pos::new(5, 2);

/// The built-in content with [`ROOM`], its altar written `altar` (a legend entry, `{ terrain =
/// "altar", faith = "mynster" }`), and a human female `class` of faith `faith` (`None`: faithless)
/// at Neutral, hurt to half her hit points (something to pray for), with no strain.
fn at(altar: &str, class: &str, faith: Option<&str>) -> World {
    at_seeded(altar, class, faith, None)
}

/// [`at`], on the run of `seed`.
fn at_seeded(altar: &str, class: &str, faith: Option<&str>, seed: Option<u64>) -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_chapel.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{ROOM}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\"A\" = {altar}\n"
        ),
    );
    files.insert(
        "scenarios/test_chapel.toml",
        &format!(
            "name = \"T\"\nstart_level = \"test_chapel\"\n\
             character = {{ race = \"human\", gender = \"female\", class = \"{class}\" }}\n"
        ),
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_chapel", seed).expect("world");
    let faith = faith.map(|f| w.content.faiths().id(f).expect("a faith"));
    let me = w.player_mut();
    me.rare_mut().faith = faith;
    me.rare_mut().alignment = Some(Score::new(0));
    me.hp_base = 1000;
    hurt(&mut w);
    w.state.progress.prayer = None;
    w
}

/// An altar of `side`, unnamed.
fn side(side: &str) -> String {
    format!("{{ terrain = \"altar\", side = \"{side}\" }}")
}

/// An altar named for `faith`, its church's home altar with `home`.
fn named(faith: &str, home: bool) -> String {
    format!("{{ terrain = \"altar\", faith = \"{faith}\", home = {home} }}")
}

fn hurt(w: &mut World) {
    let max = w.state.player().max_hp(&w.content);
    w.player_mut().hp = max / 2;
}

fn healed(w: &World) -> bool {
    let me = w.state.player();
    me.hp == me.max_hp(&w.content)
}

/// The strain now (0 without any).
fn strain(w: &World) -> u16 {
    w.state.progress.prayer.map_or(0, |s| s.value)
}

fn score(w: &World) -> i32 {
    w.state.player().rare().alignment.map_or(0, Score::value)
}

fn faith(w: &World, id: &str) -> crate::content::FaithId {
    w.content.faiths().id(id).expect("a faith")
}

/// The player's piety with faith `id` now.
fn piety(w: &World, id: &str) -> i32 {
    w.piety_score(faith(w, id))
}

/// Prays once; returns the seconds it took.
fn pray(w: &mut World) -> u64 {
    let before = w.state.time;
    w.apply(&Action::Pray);
    w.state.time.since(before).as_seconds()
}

/// A Mynster sister at the Mynster's altar.
fn sister() -> World {
    at(&named("mynster", false), "warrior", Some("mynster"))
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
    let price = |w: &World| -piety(w, "mynster");
    assert!(price(&away) > 0, "a price away from it");
    assert_eq!(price(&w), price(&away) / 2);
}

#[test]
fn ones_own_altar_takes_the_strain_whole() {
    let (mut w, mut away) = (sister(), sister_away());
    pray(&mut w);
    pray(&mut away);
    assert!(strain(&w) > 0);
    assert_eq!(strain(&w), strain(&away));
}

#[test]
fn the_mynster_faithful_kneel_at_their_altar() {
    let mut w = sister();
    pray(&mut w);
    assert!(said(&w, "You kneel and pray."));
}

#[test]
fn the_spark_faithful_strike_the_stone_at_theirs() {
    let mut w = at(&named("spark", false), "warrior", Some("spark"));
    pray(&mut w);
    assert!(healed(&w));
    assert!(said(
        &w,
        "You strike the stone once, as on the anvil, and wait."
    ));
}

#[test]
fn the_howl_faithful_howl_at_theirs() {
    let mut w = at(&named("howl", false), "warrior", Some("howl"));
    pray(&mut w);
    assert!(healed(&w));
    assert!(said(&w, "You howl, and something howls back."));
}

#[test]
fn a_prayer_at_ones_own_altar_is_no_deed() {
    // The Howl's altar is unhallowed: a stranger's prayer there would bend toward evil.
    let mut w = at(&named("howl", false), "warrior", Some("howl"));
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
fn a_home_altar_is_its_churchs_own_at_half_price() {
    let mut sister = at(&named("mynster", true), "warrior", Some("mynster"));
    pray(&mut sister);
    assert!(healed(&sister));
    assert_eq!((strain(&sister), piety(&sister, "mynster")), (100, -25));
    // A priest pays as anyone, from 0 as anyone (#2810: no class starts with a vow): half of 50
    // (Ordained aside: its own test, `pray_tests`).
    let mut priest = at(&named("mynster", false), "priest", Some("mynster"));
    priest.player_mut().rare_mut().talents.forget("ordained");
    pray(&mut priest);
    assert_eq!((strain(&priest), piety(&priest, "mynster")), (100, -25));
}

#[test]
fn the_frogs_are_refused_at_a_living_altar_and_they_and_the_faithless_gamble_at_an_old_one() {
    // The Frogs refused at a living altar; the faithless take up its faith there instead
    // (#2810, `convert_tests.rs`).
    let mut w = at(&named("mynster", false), "warrior", Some("frogs"));
    assert_eq!(pray(&mut w), 0, "refused, no time");
    assert!(!healed(&w));
    let why = (w.perception().abilities().into_iter())
        .find(|o| o.ability == Ability::Pray)
        .and_then(|o| o.unavailable);
    assert_eq!(why, Some(Unavailable::Unanswered(faith(&w, "frogs"))));
    for faith in [Some("frogs"), None] {
        // An old altar's gamble is open to them: a minute's prayer.
        let mut w = at(&side("unaligned"), "warrior", faith);
        assert_eq!(pray(&mut w), 60);
        let why = (w.perception().abilities().into_iter())
            .find(|o| o.ability == Ability::Pray)
            .and_then(|o| o.unavailable);
        assert_eq!(why, None);
        assert_eq!(w.perception().ability_name(Ability::Pray), "Pray");
    }
}

#[test]
fn your_standing_is_asked_at_your_own_altar() {
    // Unheard: the god is far, at its altar too: nothing answered, no strain, nothing taken; a
    // prayer there is worship (`worship_tests.rs`), never the silence.
    for start in [-100, -500] {
        let mut w = at(&named("mynster", false), "warrior", Some("mynster"));
        let mynster = faith(&w, "mynster");
        w.state.progress.piety.insert(mynster, Piety::new(start));
        assert!(pray(&mut w) > 0);
        assert!(!said(&w, "You pray, but the Light does not know you."));
        assert!(said(&w, "You worship."));
        assert!(!healed(&w));
        assert_eq!(strain(&w), 0);
        assert!(piety(&w, "mynster") > start, "nothing taken");
    }
}

#[test]
fn a_spent_altar_refuses_free_and_the_menu_names_the_prayer_by_the_altar() {
    let spent = "{ terrain = \"spent_altar\", faith = \"mynster\" }";
    let mut w = at(spent, "warrior", Some("mynster"));
    assert_eq!(pray(&mut w), 0);
    assert!(said(&w, "Whatever listened here has stopped."));
    assert!(!healed(&w));
    // At one's own altar Pray is one's own prayer, by its title; at an old one, plain Pray.
    let w = at(&named("mynster", false), "warrior", Some("mynster"));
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
    let text = |w: &World| (w.perception().pray_place()).map(|m| english_of(w.content(), &m));
    let w = at(&named("mynster", false), "warrior", Some("mynster"));
    assert_eq!(text(&w).as_deref(), Some("Your god is near here."));
    let w = at(&named("dark", false), "warrior", Some("mynster"));
    assert_eq!(
        text(&w).as_deref(),
        Some("This is not your god's altar. To pray here is to forsake your god.")
    );
    let w = at(&named("mynster", false), "warrior", Some("dark"));
    assert_eq!(
        text(&w).as_deref(),
        Some("This is not the dark's altar. To pray here is to forsake the dark.")
    );
    // Another faith's altar is not theirs, for a faith of no side too (#2808).
    let w = at(&named("mynster", false), "warrior", Some("big_ones"));
    assert_eq!(text(&w).as_deref(), Some("This is not your god's altar."));
    // Nothing at a spent one.
    let spent = "{ terrain = \"spent_altar\", faith = \"dark\" }";
    let w = at(spent, "warrior", Some("mynster"));
    assert_eq!(text(&w), None);
}

#[test]
fn a_holy_believer_prays_only_at_their_own_faiths_altar() {
    // A dwarf of the Spark at the Mynster's altar, of their own side: not their god's. Refused,
    // no time, nothing mended, nothing taken, no heresy.
    let mut dwarf = at(&named("mynster", false), "warrior", Some("spark"));
    assert_eq!(pray(&mut dwarf), 0, "refused, no time");
    assert!(said(&dwarf, "This is not your god's altar."));
    assert!(!healed(&dwarf));
    assert_eq!(
        (strain(&dwarf), piety(&dwarf, "spark"), score(&dwarf)),
        (0, 0, 0)
    );
    assert_eq!(
        dwarf.state.player().rare().faith,
        Some(faith(&dwarf, "spark"))
    );
    let text = |w: &World| (w.perception().pray_place()).map(|m| english_of(w.content(), &m));
    assert_eq!(
        text(&dwarf).as_deref(),
        Some("This is not your god's altar.")
    );
    // At the Spark's own, the prayer at half price.
    let mut dwarf = at(&named("spark", false), "warrior", Some("spark"));
    pray(&mut dwarf);
    assert!(healed(&dwarf));
    assert_eq!((strain(&dwarf), piety(&dwarf, "spark")), (100, -25));
    // A wicked faith at another wicked faith's altar: the same.
    let mut orc = at(&named("dark", false), "warrior", Some("howl"));
    assert_eq!(pray(&mut orc), 0);
    assert!(said(&orc, "This is not your god's altar."));
}

#[test]
fn the_big_ones_pray_only_at_their_own_altar_at_the_plain_price() {
    // A goblin at the Big Ones' own altar: the whole price of 50, never half.
    let mut w = at(&named("big_ones", false), "warrior", Some("big_ones"));
    assert!(pray(&mut w) > 0);
    assert!(healed(&w));
    assert_eq!((strain(&w), piety(&w, "big_ones")), (100, -50));
    assert_eq!(score(&w), 0);
    // At any church's altar, hallowed or unhallowed: not theirs, refused, and never heresy.
    for altar in [named("mynster", false), named("howl", false)] {
        let mut w = at(&altar, "warrior", Some("big_ones"));
        assert_eq!(pray(&mut w), 0, "{altar}");
        assert!(said(&w, "This is not your god's altar."), "{altar}");
        assert!(!healed(&w));
        assert_eq!(w.state.player().rare().faith, Some(faith(&w, "big_ones")));
    }
    // And a Mynster sister at the Big Ones' altar: not hers either, and no heresy.
    let mut sister = at(&named("big_ones", false), "warrior", Some("mynster"));
    assert_eq!(pray(&mut sister), 0);
    assert!(said(&sister, "This is not your god's altar."));
    assert_eq!(score(&sister), 0);
}

#[test]
fn the_big_ones_are_answered_at_their_crude_altar_in_the_alien_face() {
    // A goblin at the Big Ones' own crude altar: neither holy nor dark answers, but the crude
    // altar's alien face (#2887), in its words, with no dark twist.
    let mut w = at(&named("big_ones", false), "warrior", Some("big_ones"));
    assert!(pray(&mut w) > 0);
    assert!(healed(&w));
    assert!(said(&w, "You kneel. The stones begin to hum."));
    assert!(said(&w, "Your wounds close, and the new skin hums."));
    assert!(!said(&w, "You whisper to the dark."));
    assert!(!said(&w, "Your wounds close, cold to the touch."));
}

#[test]
fn the_frogs_altar_takes_no_prayer_not_even_a_frogs_believers() {
    // Their own altar: the Frogs do not answer (the faith's rule), refused free.
    let mut w = at(&named("frogs", false), "warrior", Some("frogs"));
    assert_eq!(pray(&mut w), 0);
    let why = (w.perception().abilities().into_iter())
        .find(|o| o.ability == Ability::Pray)
        .and_then(|o| o.unavailable);
    assert_eq!(why, Some(Unavailable::Unanswered(faith(&w, "frogs"))));
}
