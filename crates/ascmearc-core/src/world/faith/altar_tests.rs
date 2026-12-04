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
    me.faith = faith;
    me.alignment = Some(Score::new(0));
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
    w.state.player().alignment.map_or(0, Score::value)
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

#[test]
fn an_altar_of_your_faith_is_your_own_at_half_price_in_your_own_words() {
    // A Mynster sister at the Mynster's altar and a Spark dwarf at the Spark's: each answered by
    // their own god, at half the price (25 of 50), the strain whole.
    let mut sister = at(&named("mynster", false), "warrior", Some("mynster"));
    assert!(pray(&mut sister) > 0);
    assert!(healed(&sister));
    assert_eq!(strain(&sister), 100);
    assert_eq!(piety(&sister, "mynster"), -25);
    assert!(said(&sister, "You kneel and pray."));
    let mut dwarf = at(&named("spark", false), "warrior", Some("spark"));
    pray(&mut dwarf);
    assert!(healed(&dwarf));
    assert_eq!(strain(&dwarf), 100);
    assert_eq!(piety(&dwarf, "spark"), -25);
    assert!(said(
        &dwarf,
        "You strike the stone once, as on the anvil, and wait."
    ));
    // An orc of the Howl at the Howl's, in the Howl's words; never a deed at one's own.
    let mut orc = at(&named("howl", false), "warrior", Some("howl"));
    pray(&mut orc);
    assert!(healed(&orc));
    assert_eq!(strain(&orc), 100);
    assert!(said(&orc, "You howl, and something howls back."));
    assert_eq!(score(&orc), 0);
    // The altar is never spent by such a prayer.
    for _ in 0..20 {
        hurt(&mut sister);
        rested(&mut sister);
        pray(&mut sister);
    }
    let altar = sister.state.current().terrain_at(ALTAR).expect("cell");
    assert_eq!(sister.content.terrain(altar).id, "altar");
}

fn rested(w: &mut World) {
    w.state.progress.prayer = None;
}

#[test]
fn a_home_altar_is_its_churchs_own_at_half_price() {
    let mut sister = at(&named("mynster", true), "warrior", Some("mynster"));
    pray(&mut sister);
    assert!(healed(&sister));
    assert_eq!((strain(&sister), piety(&sister, "mynster")), (100, -25));
    // A priest pays as anyone: from the start of 20, half of 50.
    let mut priest = at(&named("mynster", false), "priest", Some("mynster"));
    pray(&mut priest);
    assert_eq!((strain(&priest), piety(&priest, "mynster")), (100, -5));
}

#[test]
fn the_frogs_and_the_faithless_are_refused_at_a_living_altar_and_gamble_at_an_old_one() {
    for faith in [Some("frogs"), None] {
        let mut w = at(&named("mynster", false), "warrior", faith);
        assert_eq!(pray(&mut w), 0, "{faith:?}: refused, no time");
        assert!(!healed(&w));
        let why = (w.perception().abilities().into_iter())
            .find(|o| o.ability == Ability::Pray)
            .and_then(|o| o.unavailable);
        let want = match faith {
            Some(f) => Unavailable::Unanswered(w.content.faiths().id(f).expect("faith")),
            None => Unavailable::Faithless,
        };
        assert_eq!(why, Some(want));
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
    assert_eq!(dwarf.state.player().faith, Some(faith(&dwarf, "spark")));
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
        assert_eq!(w.state.player().faith, Some(faith(&w, "big_ones")));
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
