//! Heresy (`world/faith/heresy.rs`; the design `docs/design/prayer-streamlined.md` §2.4, its T4
//! tests): the regard torn down to 0 and never below, the strain and one wrath roll on every
//! heretic prayer in the tier the strain gives, the alignment deed once a prayer, no conversion
//! while regard is left, conversion at 0 and from below on the first prayer, none for the dead,
//! none at a church closed to them or for a paladin, no refusal free of time on the way, no roll on a
//! fall into Shunned by sin, and a converted priest's rite swapped by side (`docs/design/defile.md`
//! §3).

use crate::ability::Ability;
use crate::alignment::Score;
use crate::content::{ClassActive, ContentFiles, FaithId, OutcomeDef, OutcomeTier};
use crate::piety::{Deed, Piety};
use crate::test_support::{draws, peek, said, said_text};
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

/// The built-in content with [`ROOM`], its altar written `altar`, and a human female `class` of
/// faith `faith` at Neutral and `piety` with it, hard to kill, unhurt (nothing to pray for:
/// heresy asks nothing), with no strain.
fn at(altar: &str, class: &str, faith: &str, piety: i32) -> World {
    at_seeded(altar, class, faith, piety, None)
}

fn at_seeded(altar: &str, class: &str, faith: &str, piety: i32, seed: Option<u64>) -> World {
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
    let faith = id(&w, faith);
    let me = w.player_mut();
    me.faith = Some(faith);
    me.alignment = Some(Score::new(0));
    me.hp_base = 1000;
    let max = w.state.player().max_hp(&w.content);
    w.player_mut().hp = max;
    w.state.progress.piety.insert(faith, Piety::new(piety));
    w.state.progress.prayer = None;
    w
}

/// The Dark's own altar: a human may hold the Dark, so it takes a Mynster heretic in.
fn darks() -> String {
    "{ terrain = \"altar\", faith = \"dark\" }".into()
}

/// An altar of the side `side` of a church no human may hold (the Howl's, the Spark's): it takes
/// nobody in, so each prayer shows the hit alone. Every hallowed and unhallowed altar is a
/// church's (#2808).
fn closed(side: &str) -> String {
    let faith = if side == "evil" { "howl" } else { "spark" };
    format!("{{ terrain = \"altar\", faith = \"{faith}\" }}")
}

fn id(w: &World, faith: &str) -> FaithId {
    w.content.faiths().id(faith).expect("a faith")
}

fn piety(w: &World, faith: &str) -> i32 {
    w.piety_score(id(w, faith))
}

fn faith_of(w: &World) -> Option<&str> {
    (w.state.player().faith).map(|f| w.content.faith(f).id.as_str())
}

fn alignment(w: &World) -> i32 {
    w.state.player().alignment.map_or(0, Score::value)
}

/// Prays once; returns the seconds it took.
fn pray(w: &mut World) -> u64 {
    let before = w.state.time;
    w.apply(&Action::Pray);
    w.state.time.since(before).as_seconds()
}

/// No strain, and the player whole again: the next heretic prayer starts afresh.
fn rested(w: &mut World) {
    w.state.progress.prayer = None;
    let max = w.state.player().max_hp(&w.content);
    w.player_mut().hp = max;
}

#[test]
fn the_numbers_are_the_files() {
    let w = at(&darks(), "warrior", "mynster", 0);
    assert_eq!(w.content.piety().expect("piety").heresy, 300);
    assert_eq!(w.content.prayer().expect("prayer").heresy_strain, 200);
}

#[test]
fn the_regard_is_torn_by_300_down_to_0_and_never_below() {
    // At the Howl's altar nobody takes her in, so each prayer shows the hit alone.
    for (from, to) in [
        (1000, 700),
        (650, 350),
        (300, 0),
        (120, 0),
        (0, 0),
        (-80, -80),
    ] {
        let mut w = at(&closed("evil"), "warrior", "mynster", from);
        pray(&mut w);
        assert_eq!(piety(&w, "mynster"), to, "from {from}");
        assert_eq!(
            faith_of(&w),
            Some("mynster"),
            "a closed church takes nobody"
        );
    }
}

#[test]
fn every_heretic_prayer_adds_200_strain_and_one_roll_in_the_tier_the_strain_gives() {
    let mut w = at(&closed("evil"), "warrior", "mynster", 1000);
    let rows = |w: &World, tier: OutcomeTier| -> Vec<OutcomeDef> {
        let table = w.content.divine_wrath().expect("the wrath table");
        (table.outcomes.iter())
            .filter(|o| o.tier == tier)
            .cloned()
            .collect()
    };
    let tiers = [
        OutcomeTier::Minor,
        OutcomeTier::Minor,
        OutcomeTier::Moderate,
        OutcomeTier::Great,
    ];
    for (n, tier) in tiers.into_iter().enumerate() {
        let before = draws(&w);
        let mut mirror = peek(&w, &format!("wrath/heresy/{n}"));
        let rows = rows(&w, tier);
        let outcome = (mirror.weighted(&rows, |o| o.weight))
            .expect("a row")
            .clone();
        w.player_mut().hp = 1000;
        pray(&mut w);
        assert_eq!(w.strain_now(), 200 * (n as u16 + 1), "prayer {n}");
        assert_eq!(w.state.progress.wrath, n as u32 + 1, "one roll each");
        assert!(draws(&w) > before);
        let lines = said(&w);
        assert!(lines.iter().any(|l| l == "Your god sees where you kneel."));
        assert!(
            (outcome.messages.iter().chain(&outcome.otherwise)).any(|m| lines.contains(m)),
            "{n}: {} {lines:?}",
            outcome.id
        );
    }
}

#[test]
fn the_alignment_deed_follows_the_altar_once_a_prayer_and_no_price_is_taken() {
    let mut w = at(&closed("evil"), "warrior", "mynster", 1000);
    pray(&mut w);
    assert_eq!(alignment(&w), -10);
    rested(&mut w);
    pray(&mut w);
    assert!(alignment(&w) < -10, "again, diminishing: {}", alignment(&w));
    // Only the 300 a prayer: no prayer's price on top.
    assert_eq!(piety(&w, "mynster"), 400);
    // A wicked heretic at a hallowed altar bends a little toward good.
    let mut w = at(&closed("good"), "warrior", "dark", 50);
    pray(&mut w);
    assert_eq!(alignment(&w), 5);
    assert_eq!(piety(&w, "dark"), 0);
}

#[test]
fn nothing_converts_while_regard_is_left() {
    let mut w = at(&darks(), "warrior", "mynster", 1000);
    for left in [700, 400, 100] {
        rested(&mut w);
        pray(&mut w);
        assert_eq!(piety(&w, "mynster"), left);
        assert_eq!(faith_of(&w), Some("mynster"), "regard left: {left}");
        assert!(
            said_text(&w, "Something here notices you."),
            "the altar's stranger line"
        );
    }
    rested(&mut w);
    pray(&mut w);
    assert_eq!(piety(&w, "mynster"), 0);
    assert_eq!(
        faith_of(&w),
        Some("dark"),
        "the fourth prayer from 1000 converts"
    );
    assert_eq!(w.state.progress.wrath, 4, "four rolls survived");
}

#[test]
fn at_0_the_altars_church_takes_you_in_and_judges_your_deeds_from_then() {
    let mut w = at(&darks(), "warrior", "mynster", 250);
    pray(&mut w);
    assert_eq!(faith_of(&w), Some("dark"));
    assert!(said_text(&w, "You belong to the dark now."));
    assert_eq!(piety(&w, "dark"), 0, "a god never served: Heard");
    assert_eq!(
        piety(&w, "mynster"),
        0,
        "the old score is kept where it ended"
    );
    // The Dark's table judges the next deed: a fiend called up pleases it, and the Light's
    // score does not move.
    w.player_did(Deed::SummonedFiend);
    assert_eq!(piety(&w, "dark"), 10);
    assert_eq!(piety(&w, "mynster"), 0);
    // The new god answers as one's own, at its own altar at half price.
    let max = w.state.player().max_hp(&w.content);
    w.player_mut().hp = max / 2;
    rested_strain(&mut w);
    pray(&mut w);
    assert_eq!(piety(&w, "dark"), 10 - 25);
}

#[test]
fn a_converted_priest_keeps_the_rite_of_their_alignments_side() {
    let mut w = at(&darks(), "priest", "mynster", 0);
    let me = w.player_mut();
    me.alignment = Some(Score::new(1));
    me.talents.take("consecrate", None);
    me.talents.take("defile", None);
    let had = |w: &World, active| Ability::Class(active).had_by(w.state.player(), &w.content);
    let listed = |w: &World| -> Vec<String> {
        (w.perception().own_talents().iter())
            .map(|t| t.name.clone())
            .collect()
    };
    assert!(had(&w, ClassActive::Consecrate));
    assert!(!had(&w, ClassActive::Defile));
    pray(&mut w);
    assert_eq!(faith_of(&w), Some("dark"));
    // Still leaning good (the prayer's deed set aside).
    w.player_mut().alignment = Some(Score::new(1));
    // Nothing is written: both stay taken, and the faith hands over nothing (#2924): the sign of
    // the alignment does.
    let talents = &w.state.player().talents;
    assert!(talents.has("consecrate") && talents.has("defile"));
    assert!(had(&w, ClassActive::Consecrate));
    assert!(!had(&w, ClassActive::Defile));
    w.player_mut().alignment = Some(Score::new(-1));
    assert!(had(&w, ClassActive::Defile));
    assert!(!had(&w, ClassActive::Consecrate));
    let names = listed(&w);
    assert!(names.contains(&"Defile".to_string()), "{names:?}");
    assert!(!names.contains(&"Consecrate".to_string()), "{names:?}");
}

fn rested_strain(w: &mut World) {
    w.state.progress.prayer = None;
}

#[test]
fn the_unheard_and_the_shunned_cross_with_one_prayer_and_one_roll() {
    for from in [-1, -600] {
        let mut w = at(&darks(), "warrior", "mynster", from);
        assert!(pray(&mut w) > 0, "a cast's time");
        assert_eq!(faith_of(&w), Some("dark"), "from {from}");
        assert_eq!(piety(&w, "mynster"), from, "a score below 0 is left alone");
        assert_eq!(w.state.progress.wrath, 1);
    }
    // A Mynster priest converts from her start of 20, and the Dark starts at 0 for her, not at
    // her class's start.
    let mut w = at(&darks(), "priest", "mynster", 20);
    pray(&mut w);
    assert_eq!(faith_of(&w), Some("dark"));
    assert_eq!(piety(&w, "dark"), 0);
}

#[test]
fn a_heretic_the_wrath_kills_is_not_converted() {
    let mut died = 0;
    for seed in 0..40 {
        // In a hurry: the wrath great, and a smiting one kills.
        let mut w = at_seeded(&darks(), "warrior", "mynster", 0, Some(seed));
        let time = w.state.time;
        w.state.progress.prayer = Some(super::pray::Strain {
            value: 500,
            at: time,
            pace: None,
        });
        w.player_mut().hp = 1;
        pray(&mut w);
        if w.state.death.is_some() {
            died += 1;
            assert_eq!(faith_of(&w), Some("mynster"), "seed {seed}: the dead stay");
        }
    }
    assert!(died > 0, "some wrath kills");
}

#[test]
fn a_closed_church_or_a_paladin_is_never_taken_in_but_pays_the_hit_and_the_roll() {
    let mut w = at(&closed("evil"), "warrior", "mynster", 0);
    pray(&mut w);
    assert_eq!(faith_of(&w), Some("mynster"));
    assert_eq!((w.strain_now(), w.state.progress.wrath), (200, 1));
    assert!(said_text(&w, "Something here growls, and wants you gone."));
    // A paladin holds only a holy faith: the Dark's altar cannot have her.
    let mut w = at(&darks(), "paladin", "mynster", 300);
    pray(&mut w);
    assert_eq!(piety(&w, "mynster"), 0);
    assert_eq!(faith_of(&w), Some("mynster"));
    assert_eq!((w.strain_now(), w.state.progress.wrath), (200, 1));
}

#[test]
fn heresy_asks_nothing_and_is_never_refused_free() {
    // Unhurt (nothing to pray for), Unheard, or tired: each still the act, a cast's time.
    for (piety, strain) in [(500, 0), (-20, 0), (500, 400)] {
        let mut w = at(&closed("evil"), "warrior", "mynster", piety);
        if strain > 0 {
            let time = w.state.time;
            w.state.progress.prayer = Some(super::pray::Strain {
                value: strain,
                at: time,
                pace: None,
            });
        }
        assert!(pray(&mut w) > 0, "{piety}, {strain}");
        assert_eq!(w.state.progress.wrath, 1);
        assert_eq!(w.strain_now(), strain + 200);
    }
}

#[test]
fn a_fall_into_shunned_by_sin_rolls_nothing() {
    let mut w = at(&darks(), "warrior", "mynster", -46);
    let before = draws(&w);
    w.player_did(Deed::EatProfane);
    assert!(piety(&w, "mynster") < -50, "Shunned");
    assert_eq!((w.state.progress.wrath, draws(&w)), (0, before));
}
