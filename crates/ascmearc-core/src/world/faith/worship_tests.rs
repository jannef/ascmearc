//! Worship (`world/faith/worship.rs`; the design `docs/design/sacrifice.md` §2.1 step 3, §2.5,
//! its K1 tests): the order (an ailment the standing can mend is the prayer, nothing to mend is
//! worship), worship at 99, at 100, twice in a day and again after the dawn, from below 0 and
//! from the bottom, nothing taken and no strain; nothing changed away from an altar, at the
//! other side's or an old one; the Big Ones at both sides' altars; what Pray says; saves.

use crate::ability::Ability;
use crate::alignment::Score;
use crate::content::{ContentFiles, Standing};
use crate::piety::Piety;
use crate::test_support::{english_of, said_text as said};
use crate::time::{DAWN, Duration};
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

/// A cell two steps from the altar.
const AWAY: Pos = Pos::new(1, 4);

/// The built-in content with [`ROOM`], its altar written `altar`, and a human female warrior of
/// faith `faith` at Neutral with `piety` with it, unhurt and at full mana (nothing to pray for),
/// no strain.
fn at(altar: &str, faith: &str, piety: i32) -> World {
    at_as("warrior", altar, faith, piety)
}

/// [`at`], the player of class `class`.
fn at_as(class: &str, altar: &str, faith: &str, piety: i32) -> World {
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
    let mut w = World::new(content, "test_chapel", None).expect("world");
    let faith = w.content.faiths().id(faith).expect("a faith");
    let me = w.player_mut();
    me.rare_mut().faith = Some(faith);
    me.rare_mut().alignment = Some(Score::new(0));
    me.hp_base = 1000;
    let (max, mana) = (
        w.state.player().max_hp(&w.content),
        w.state.player().max_mana(&w.content),
    );
    w.player_mut().hp = max;
    w.player_mut().mana = mana;
    w.state.progress.prayer = None;
    w.state.progress.piety.insert(faith, Piety::new(piety));
    w
}

/// An altar of `side`, unnamed (`unaligned`: an old altar).
fn side(side: &str) -> String {
    format!("{{ terrain = \"altar\", side = \"{side}\" }}")
}

/// An altar of faith `faith`.
fn own(faith: &str) -> String {
    format!("{{ terrain = \"altar\", faith = \"{faith}\" }}")
}

/// The player's piety with their own faith now.
fn piety(w: &World) -> i32 {
    w.piety_score(w.state.player().rare().faith.expect("a faith"))
}

/// Prays once; returns the seconds it took.
fn pray(w: &mut World) -> u64 {
    let before = w.state.time;
    w.apply(&Action::Pray);
    w.state.time.since(before).as_seconds()
}

fn hurt(w: &mut World) {
    let max = w.state.player().max_hp(&w.content);
    w.player_mut().hp = max / 2;
}

fn healed(w: &World) -> bool {
    let me = w.state.player();
    me.hp == me.max_hp(&w.content)
}

/// The clock moved on to the next dawn.
fn next_dawn(w: &mut World) {
    w.state.time = w.state.time.next_at(DAWN);
}

fn rules(w: &World) -> crate::content::WorshipRules {
    (w.content.piety())
        .and_then(|p| p.worship)
        .expect("[worship]")
}

#[test]
fn nothing_to_mend_at_your_altar_is_worship_and_costs_nothing() {
    let mut w = at(&own("mynster"), "mynster", 0);
    let worship = rules(&w);
    assert!(pray(&mut w) > 0, "a prayer's time");
    assert!(said(&w, "You worship."));
    assert!(!said(&w, "You have nothing to pray for."));
    assert_eq!(piety(&w), worship.piety);
    assert_eq!(w.state.progress.prayer, None, "no strain");
    // A dark faith at an unhallowed altar, in the dark's words.
    let mut w = at(&own("howl"), "howl", 0);
    pray(&mut w);
    assert!(said(&w, "You bow to the dark."));
    assert_eq!(piety(&w), worship.piety);
}

#[test]
fn an_ailment_your_standing_mends_is_the_prayer_not_worship() {
    let mut w = at(&own("mynster"), "mynster", 0);
    hurt(&mut w);
    pray(&mut w);
    assert!(healed(&w));
    assert!(said(&w, "You kneel and pray."));
    assert!(!said(&w, "You worship."));
    assert_eq!(piety(&w), -25, "the half price");
}

#[test]
fn worship_stops_at_the_cap_and_says_so() {
    let mut w = at(&own("mynster"), "mynster", 0);
    let worship = rules(&w);
    // At one below the cap: one point, never past it.
    w.state.progress.piety.clear();
    let faith = w.state.player().rare().faith.expect("a faith");
    w.state
        .progress
        .piety
        .insert(faith, Piety::new(worship.cap - 1));
    pray(&mut w);
    assert_eq!(piety(&w), worship.cap);
    assert!(!said(&w, "Your god has all it wants of your worship."));
    // At the cap: the line, then the hint, and nothing more, the next day too.
    next_dawn(&mut w);
    assert!(pray(&mut w) > 0);
    assert!(said(&w, "Your god has all it wants of your worship."));
    assert_eq!(piety(&w), worship.cap);
    // Above it (deeds took it there): the same.
    let mut w = at(&own("mynster"), "mynster", 300);
    pray(&mut w);
    assert!(said(&w, "Your god has all it wants of your worship."));
    assert_eq!(piety(&w), 300);
}

#[test]
fn anointed_worship_stops_at_the_cap() {
    let mut w = at_as("paladin", &own("mynster"), "mynster", 0);
    let worship = rules(&w);
    let percent = w.state.player().talent_mods(&w.content).faith.piety_gain;
    assert!(percent > 0, "Anointed held");
    let faith = w.state.player().rare().faith.expect("a faith");
    (w.state.progress.piety).insert(faith, Piety::new(worship.cap - worship.piety));
    pray(&mut w);
    assert!(said(&w, "You worship."));
    assert_eq!(piety(&w), worship.cap);
}

#[test]
fn worship_counts_once_a_day_and_again_after_the_dawn() {
    let mut w = at(&own("mynster"), "mynster", 0);
    let worship = rules(&w);
    assert_eq!(worship.daily, 1);
    pray(&mut w);
    assert_eq!(piety(&w), worship.piety);
    assert!(!said(&w, "Your god has had your worship today."));
    // Again the same day: the hint, nothing more.
    pray(&mut w);
    assert!(said(&w, "Your god has had your worship today."));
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
    assert!(said(&w, "You worship."));
    assert!(!said(&w, "You pray, but the Light does not know you."));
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
    assert!(said(&w, "The Light hears you."), "the band's note");
    // From the bottom: Shunned, the same, a day at a time.
    let mut w = at(&own("mynster"), "mynster", -200);
    pray(&mut w);
    assert_eq!(piety(&w), -200 + worship.piety);
}

#[test]
fn away_from_an_altar_nothing_changes() {
    // Nothing to pray for: refused free.
    let mut w = at(&own("mynster"), "mynster", 0);
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("player").pos = AWAY;
    assert_eq!(pray(&mut w), 0);
    assert!(said(&w, "You have nothing to pray for."));
    assert_eq!(piety(&w), 0);
    // Unheard and hurt: silence.
    let mut w = at(&own("mynster"), "mynster", -15);
    w.state.actors.get_mut(&player).expect("player").pos = AWAY;
    hurt(&mut w);
    assert!(pray(&mut w) > 0);
    assert!(said(&w, "You pray, but the Light does not know you."));
    assert_eq!(piety(&w), -15);
    assert_eq!(w.state.progress.worship, None);
}

#[test]
fn the_other_sides_altar_and_an_old_one_take_no_worship() {
    // The other side's: heresy, as ever.
    let mut w = at(&own("dark"), "mynster", 400);
    pray(&mut w);
    assert!(!said(&w, "You worship."));
    assert!(said(&w, "Your god sees where you kneel."));
    assert_eq!(w.state.progress.worship, None);
    // An old one: the gamble.
    let mut w = at(&side("unaligned"), "mynster", 0);
    pray(&mut w);
    assert!(!said(&w, "You worship."));
    assert_eq!(w.state.progress.worship, None);
}

#[test]
fn the_big_ones_worship_only_at_their_own_altar() {
    // Their one prayer spent, below 0: worship at their own altar, in its kind's face (the alien
    // one, #2887; it was the dark's before).
    let mut w = at(&own("big_ones"), "big_ones", -50);
    let worship = rules(&w);
    hurt(&mut w);
    pray(&mut w);
    assert!(said(&w, "You hum with the stones."));
    assert_eq!(piety(&w), -50 + worship.piety);
    // Another faith's altar takes none (#2808).
    let mut w = at(&own("mynster"), "big_ones", -50);
    pray(&mut w);
    assert!(!said(&w, "You worship."));
    assert_eq!((piety(&w), w.state.progress.worship), (-50, None));
}

#[test]
fn pray_says_you_may_worship_at_your_altar_while_your_god_does_not_hear() {
    let text = |w: &World| (w.perception().pray_place()).map(|m| english_of(w.content(), &m));
    let w = at(&own("mynster"), "mynster", 0);
    assert_eq!(text(&w).as_deref(), Some("Your god is near here."));
    let w = at(&own("mynster"), "mynster", -15);
    assert_eq!(text(&w).as_deref(), Some("You may worship here."));
    let w = at(&own("howl"), "howl", -15);
    assert_eq!(text(&w).as_deref(), Some("You may bow to the dark here."));
    // Pray stays available there.
    let why = (w.perception().abilities().into_iter())
        .find(|o| o.ability == Ability::Pray)
        .and_then(|o| o.unavailable);
    assert_eq!(why, None);
}

#[test]
fn the_days_worship_saves_and_loads() {
    let mut w = at(&own("mynster"), "mynster", 0);
    assert!(w.state.progress.is_empty() || w.state.progress.worship.is_none());
    pray(&mut w);
    assert!(w.state.progress.worship.is_some());
    let json = serde_json::to_string(w.state()).expect("serializes");
    let state = serde_json::from_str(&json).expect("loads");
    let mut back = World::from_state(w.content.clone(), state).expect("restores");
    assert_eq!(back.state.progress.worship, w.state.progress.worship);
    assert_eq!(back.state_hash(), w.state_hash());
    // The loaded run knows it has worshipped today.
    pray(&mut back);
    assert!(said(&back, "Your god has had your worship today."));
}
