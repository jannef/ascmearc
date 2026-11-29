//! Praying at an altar (`world/faith/altar.rs`; the design `docs/design/prayer-streamlined.md`
//! §2.2, §2.4): home and own by side, each faithful in their own words; the price at an altar of
//! one's side; the faiths that answer nothing and the faithless; the Big Ones at any living altar,
//! at the plain price; the standing at one's own altar; a spent altar; and what the abilities menu
//! says there. Heresy at the other side's altar: `heresy_tests.rs`.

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
/// "altar", side = "good" }`), and a human female `class` of faith `faith` (`None`: faithless)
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
fn an_altar_of_your_side_is_your_own_at_half_price_in_your_own_words() {
    // A Mynster sister and a Spark dwarf at one unnamed hallowed altar: each answered by their
    // own god, at half the price (25 of 50), the strain whole.
    let mut sister = at(&side("good"), "warrior", Some("mynster"));
    assert!(pray(&mut sister) > 0);
    assert!(healed(&sister));
    assert_eq!(strain(&sister), 100);
    assert_eq!(piety(&sister, "mynster"), -25);
    assert!(said(&sister, "You kneel and pray."));
    let mut dwarf = at(&side("good"), "warrior", Some("spark"));
    pray(&mut dwarf);
    assert!(healed(&dwarf));
    assert_eq!(strain(&dwarf), 100);
    assert_eq!(piety(&dwarf, "spark"), -25);
    assert!(said(
        &dwarf,
        "You strike the stone once, as on the anvil, and wait."
    ));
    // An orc of the Howl at an unhallowed one, in the Howl's words; never a deed at one's own.
    let mut orc = at(&side("evil"), "warrior", Some("howl"));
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
fn a_home_altar_is_its_sides_own_at_half_price_for_its_church_and_the_rest() {
    let mut sister = at(&named("mynster", true), "warrior", Some("mynster"));
    pray(&mut sister);
    assert!(healed(&sister));
    assert_eq!((strain(&sister), piety(&sister, "mynster")), (100, -25));
    let mut dwarf = at(&named("mynster", true), "warrior", Some("spark"));
    pray(&mut dwarf);
    assert!(healed(&dwarf));
    assert_eq!((strain(&dwarf), piety(&dwarf, "spark")), (100, -25));
    // A priest pays as anyone: from the start of 20, half of 50.
    let mut priest = at(&named("mynster", false), "priest", Some("mynster"));
    pray(&mut priest);
    assert_eq!((strain(&priest), piety(&priest, "mynster")), (100, -5));
}

#[test]
fn the_frogs_and_the_faithless_are_refused_at_a_living_altar_and_gamble_at_an_old_one() {
    for faith in [Some("frogs"), None] {
        let mut w = at(&side("good"), "warrior", faith);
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
fn the_big_ones_pray_at_any_living_altar_at_the_plain_price_and_never_commit_heresy() {
    // A goblin of the Big Ones at a hallowed altar, unnamed or a church's: the altar's face
    // answers, their own god is asked, the whole price of 50 is paid, and no alignment moves.
    for altar in [side("good"), named("mynster", false)] {
        let mut w = at(&altar, "warrior", Some("big_ones"));
        pray(&mut w);
        assert!(healed(&w), "{altar}");
        assert!(said(&w, "You kneel and pray."));
        assert_eq!(piety(&w, "big_ones"), -50, "{altar}: the plain price");
        assert_eq!(strain(&w), 100);
        assert_eq!(score(&w), 0, "no heresy, no deed");
        assert_eq!(
            w.state.player().faith,
            Some(faith(&w, "big_ones")),
            "never converted"
        );
    }
    let mut w = at(&side("evil"), "warrior", Some("big_ones"));
    pray(&mut w);
    assert!(healed(&w));
    assert!(said(&w, "You whisper to the dark."));
    // Their one prayer spent, the Big Ones are silent at the next altar.
    hurt(&mut w);
    rested(&mut w);
    pray(&mut w);
    assert!(!healed(&w));
    assert!(said(&w, "The dark does not know you."));
}

#[test]
fn your_standing_is_asked_at_your_own_altar() {
    // Unheard: the god is far, at its altar too: no strain, nothing answered.
    let mut w = at(&side("good"), "warrior", Some("mynster"));
    let mynster = faith(&w, "mynster");
    w.state.progress.piety.insert(mynster, Piety::new(-100));
    assert!(pray(&mut w) > 0);
    assert!(said(&w, "You pray, but the Light does not know you."));
    assert!(!healed(&w));
    assert_eq!(strain(&w), 0);
    // Shunned: the same silence, deeper.
    let mut w = at(&side("good"), "warrior", Some("mynster"));
    w.state.progress.piety.insert(mynster, Piety::new(-500));
    pray(&mut w);
    assert!(said(&w, "You pray, but the Light does not know you."));
    assert_eq!(piety(&w, "mynster"), -500, "nothing taken");
    assert!(!healed(&w));
}

#[test]
fn a_spent_altar_refuses_free_and_the_menu_names_the_prayer_by_the_altar() {
    let spent = "{ terrain = \"spent_altar\", side = \"good\" }";
    let mut w = at(spent, "warrior", Some("mynster"));
    assert_eq!(pray(&mut w), 0);
    assert!(said(&w, "Whatever listened here has stopped."));
    assert!(!healed(&w));
    // At one's own altar Pray is one's own prayer, by its title; at an old one, plain Pray.
    let w = at(&side("good"), "warrior", Some("mynster"));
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
    let w = at(&side("good"), "warrior", Some("mynster"));
    assert_eq!(text(&w).as_deref(), Some("Your god is near here."));
    let w = at(&side("evil"), "warrior", Some("mynster"));
    assert_eq!(
        text(&w).as_deref(),
        Some("This is not your god's altar. To pray here is to forsake your god.")
    );
    let w = at(&side("good"), "warrior", Some("dark"));
    assert_eq!(
        text(&w).as_deref(),
        Some("This is not the dark's altar. To pray here is to forsake the dark.")
    );
    // Nothing for a faith of no side, away from an altar, or at a spent one.
    let w = at(&side("good"), "warrior", Some("big_ones"));
    assert_eq!(text(&w), None);
    let spent = "{ terrain = \"spent_altar\", side = \"evil\" }";
    let w = at(spent, "warrior", Some("mynster"));
    assert_eq!(text(&w), None);
}
