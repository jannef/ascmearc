//! The faithless (#2810): every new character starts with no faith and no piety, a prayer away
//! from an altar is refused free, and praying at a living altar whose faith their race may hold
//! takes it up (`convert.rs`; no class plays a part, #2927). The holy powers ask no faith.

use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::alignment::Score;
use crate::content::{ClassActive, ContentFiles};
use crate::replay::Replay;
use crate::test_support::{CONTENT, english_of, said_text as said};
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

/// The built-in content with [`ROOM`], its altar written `altar`, and a `race` female `class`
/// as she starts (no faith set by the test), at Neutral, hurt to half her hit points.
fn at(altar: &str, race: &str, class: &str) -> World {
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
             character = {{ race = \"{race}\", gender = \"female\", class = \"{class}\" }}\n"
        ),
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content.clone(), "test_chapel", None).expect("world");
    let me = w.player_mut();
    me.rare_mut().alignment = Some(Score::new(0));
    me.edit(&content).hp_base = 1000;
    let max = w.state.player().max_hp();
    w.player_mut().hp = max / 2;
    w
}

/// An altar named for `faith`.
fn named(faith: &str) -> String {
    format!("{{ terrain = \"altar\", faith = \"{faith}\" }}")
}

fn faith(w: &World, id: &str) -> crate::content::FaithId {
    w.content.faiths().id(id).expect("a faith")
}

fn healed(w: &World) -> bool {
    let me = w.state.player();
    me.hp == me.max_hp()
}

/// Prays once; returns the seconds it took.
fn pray(w: &mut World) -> u64 {
    let before = w.state.time;
    w.apply(&Action::Pray);
    w.state.time.since(before).as_seconds()
}

fn pray_unavailable(w: &World) -> Option<Unavailable> {
    (w.perception().abilities().into_iter())
        .find(|o| o.ability == Ability::Pray)
        .and_then(|o| o.unavailable)
}

fn place_text(w: &World) -> Option<String> {
    (w.perception().pray_place()).map(|m| english_of(w.content(), &m))
}

#[test]
fn every_new_character_starts_with_no_faith_and_no_piety() {
    // The priest and the paladin too (the owner, 2026-12-04): no faith, no score with any god.
    for class in ["warrior", "priest", "paladin"] {
        let w = at(&named("mynster"), "human", class);
        assert_eq!(w.state.player().rare().faith, None, "{class}");
        assert!(w.state.progress.piety.is_empty(), "{class}: no vow");
        assert_eq!(w.perception().own_faith(), None, "{class}");
    }
}

#[test]
fn a_faithless_prayer_away_from_an_altar_is_refused_free() {
    let mut w = at("\"floor\"", "human", "warrior");
    assert_eq!(pray_unavailable(&w), Some(Unavailable::Faithless));
    assert_eq!(pray(&mut w), 0, "no time");
    assert!(said(&w, "You cannot: you have no god yet."));
    assert!(!healed(&w));
    assert_eq!(w.state.progress.prayer, None, "no strain");
}

#[test]
fn praying_at_an_altar_of_a_faith_open_to_them_takes_it_up() {
    let mut w = at(&named("mynster"), "human", "warrior");
    // The menu: Pray is open, and says what a prayer here does.
    assert_eq!(pray_unavailable(&w), None);
    assert_eq!(
        place_text(&w).as_deref(),
        Some("To pray here is to take up this god's faith.")
    );
    // A cast's time, the faith taken, its `taken` line; nothing mended, nothing else paid.
    assert!(pray(&mut w) > 0);
    let mynster = faith(&w, "mynster");
    assert_eq!(w.state.player().rare().faith, Some(mynster));
    assert!(said(
        &w,
        "The Light takes you in. You are the Mynster's now."
    ));
    assert!(!healed(&w));
    assert_eq!(w.state.progress.prayer, None, "no strain");
    assert_eq!(
        w.state.player().rare().alignment,
        Some(Score::new(0)),
        "no deed"
    );
    assert_eq!(w.piety_score(mynster), 0);
    // The next prayer there is the faithful's own, at half the price.
    assert_eq!(place_text(&w).as_deref(), Some("Your god is near here."));
    pray(&mut w);
    assert!(healed(&w));
    assert_eq!(w.piety_score(mynster), -25);
}

#[test]
fn a_priest_or_paladin_converts_with_no_head_start() {
    // No class `piety` (#2810; a head start is #2811's to decide): the score starts at 0.
    for class in ["priest", "paladin"] {
        let mut w = at(&named("mynster"), "human", class);
        pray(&mut w);
        let mynster = faith(&w, "mynster");
        assert_eq!(w.state.player().rare().faith, Some(mynster), "{class}");
        assert_eq!(w.piety_score(mynster), 0, "{class}");
    }
}

#[test]
fn an_altar_of_a_faith_closed_to_their_people_refuses_free() {
    // A human warrior at the Spark's altar (not among a human's faiths): refused, no time, still
    // faithless.
    let mut w = at(&named("spark"), "human", "warrior");
    assert_eq!(
        place_text(&w).as_deref(),
        Some("This god will not take you in.")
    );
    assert_eq!(pray(&mut w), 0, "no time");
    assert!(said(&w, "This god will not take you in."));
    assert_eq!(w.state.player().rare().faith, None);
}

#[test]
fn a_human_paladin_takes_up_the_dark() {
    // No class decides faith (#2927): the Dark is open to humans, so a paladin takes it up.
    let mut w = at(&named("dark"), "human", "paladin");
    assert!(pray(&mut w) > 0);
    assert_eq!(w.state.player().rare().faith, Some(faith(&w, "dark")));
}

#[test]
fn a_crude_altar_takes_its_people_in_its_altars_face() {
    // A goblin at the Big Ones' altar: the faith of her people, taken up; it has no face of its
    // own, so the crude altar's (the alien hum, #2887) says it.
    let mut w = at(&named("big_ones"), "goblin", "warrior");
    assert!(pray(&mut w) > 0);
    assert_eq!(w.state.player().rare().faith, Some(faith(&w, "big_ones")));
    assert!(said(&w, "Something hums in you now, and does not stop."));
}

#[test]
fn the_holy_powers_ask_no_faith() {
    // A faithless paladin leaning good, holding Smite and Lay on hands: listed, never
    // refused for want of a god, and Lay on hands heals (#2924).
    let mut w = at("\"floor\"", "human", "paladin");
    w.player_mut().rare_mut().alignment = Some(Score::new(1));
    assert_eq!(w.state.player().rare().faith, None);
    // Held as gifts of the Mynster (#3115) and kept on leaving it: no faith now.
    let mynster = faith(&w, "mynster");
    w.give_gifts(mynster, crate::content::Standing::Chosen);
    for active in [ClassActive::Smite, ClassActive::LayOnHands] {
        let why = (w.perception().abilities().into_iter())
            .find(|o| o.ability == Ability::Class(active))
            .map(|o| o.unavailable);
        assert!(why.is_some(), "{active:?} listed");
        assert_ne!(why, Some(Some(Unavailable::Faithless)), "{active:?}");
    }
    w.player_mut().mana = 1;
    w.player_mut().hp = 1;
    crate::test_support::run(&mut w, "use:lay_on_hands");
    assert!(said(&w, "Warmth flows from your hands."));
    assert!(w.state.player().hp > 1, "healed");
}

#[test]
fn a_replay_of_converting_then_praying_verifies() {
    // The showcase's shrine: a faithless priestess opens the door beside the Hearth's altar, prays there
    // to take up its faith, and prays again as its faithful.
    let content = CONTENT.clone();
    let mut w =
        World::start_run(content.clone(), "shrine", Some(1), None, None, true).expect("world");
    assert_eq!(w.state.player().rare().faith, None);
    let mut replay = Replay::new(&w);
    for action in parse_actions("move:S move:S pray pray").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(w.state.player().rare().faith, Some(faith(&w, "hearth")));
    Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
}
