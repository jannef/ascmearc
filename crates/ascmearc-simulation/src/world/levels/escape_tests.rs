//! Escape artist (`hold.rs`, `trap.rs`): the automatic check when bonds stop or slow what
//! the player tries, what it adds up to, what it costs, its marks, and a pit's shorter climb.

use crate::ability::Ability;
use crate::geom::Dir;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    Scene, draws, refused_files, rig_check, rig_each, said, scene, severity, skill_marks, status,
    trained,
};
use crate::time::Duration;
use crate::world::*;

/// A marked status that only slows, as the data may one day hold.
const SNARED: &str = "[[status]]\nid = \"zz_snared\"\nname = \"Snared\"\nseen = \"snared\"\n\
                      max = 3\neases = 60\ncost = 200\nescape = 13\nend = \"You kick free.\"\n";

/// The player, room to step west, and a pit east.
fn room() -> Scene {
    scene("#########\n#...@p..#\n#.......#\n#########\n")
        .legend('p', "trap = \"pit\"")
        .file("data/status/zz_snared.toml", SNARED)
}

/// The player in the [`room`] with every score at 10 (+0), trained in Escape artist at `skill`.
fn world(skill: Option<u8>) -> World {
    let mut w = room().world();
    trained(&mut w, "escape_artist", skill);
    scores(&mut w, 10, 10);
    w
}

/// The player's Strength and Dexterity at these scores, the rest at 10.
fn scores(w: &mut World, strength: u8, dexterity: u8) {
    let mut scores = PerStat::splat(10);
    scores[Stat::Strength] = strength;
    scores[Stat::Dexterity] = dexterity;
    w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
}

fn suffer(w: &mut World, id: &str) {
    crate::test_support::afflict(w, w.state.player, id, 3);
}

fn suffers(w: &World, id: &str) -> bool {
    severity(w, w.state.player, id).is_some()
}

/// The modifier and difficulty of the player's check against `id`.
fn odds(w: &World, id: &str) -> (i32, i32) {
    let odds = w.struggle_odds(w.state.player(), status(w, id));
    odds.unwrap_or_else(|| panic!("{id} is a struggle"))
}

fn told(w: &World, line: &str) {
    assert!(said(w).iter().any(|m| m == line), "{line}: {:?}", said(w));
}

/// The bonds, the draw of their check, and the lines of one made and of one failed.
const BONDS: [(&str, &str, &str, &str); 3] = [
    (
        "webbed",
        "hold/slip/player",
        "You tear free of the web.",
        "You struggle, but you are still caught in a web.",
    ),
    (
        "pinned",
        "hold/slip/player",
        "You can move again.",
        "You struggle, but you are still pinned.",
    ),
    (
        "held",
        "hold/struggle/player",
        "You break free.",
        "You struggle, but cannot break free.",
    ),
];

/// The player at `skill` under the bonds `id`, the check against them made at its edge or failed
/// by one.
fn struggling(id: &str, skill: Option<u8>, made: bool) -> World {
    let mut w = world(skill);
    suffer(&mut w, id);
    let label = (BONDS.iter())
        .find(|b| b.0 == id)
        .map_or("hold/slip/player", |b| b.1);
    let (modifier, difficulty) = odds(&w, id);
    rig_check(&mut w, label, modifier, difficulty, made);
    w
}

#[test]
fn trained_or_not_the_menu_has_no_row() {
    for skill in [None, Some(100)] {
        let mut w = world(skill);
        w.apply(&Action::Wait);
        let id = w.content().skill_id("escape_artist").expect("skill");
        let abilities = w.perception().abilities();
        assert!(
            !abilities.iter().any(|a| a.ability == Ability::Skill(id)),
            "{skill:?}"
        );
    }
}

#[test]
fn a_struggle_made_takes_the_step_and_one_failed_only_its_time() {
    for (id, _, freed, caught) in BONDS {
        for (skill, made) in [
            (None, true),
            (None, false),
            (Some(100), true),
            (Some(100), false),
        ] {
            let mut w = struggling(id, skill, made);
            let (start, before) = (w.player_pos(), draws(&w));
            let out = w.apply(&Action::Move(Dir::W));
            let row = format!("{id}, {skill:?}, {made}");
            let at = if made { start.step(Dir::W) } else { start };
            assert_eq!(w.player_pos(), at, "{row}");
            assert_eq!(suffers(&w, id), !made, "{row}");
            assert_eq!(out.elapsed, Duration::seconds(6), "{row}: a step's price");
            assert_eq!(draws(&w), before + 1, "{row}: one check");
            told(&w, if made { freed } else { caught });
        }
    }
}

#[test]
fn a_struggle_reads_strength_and_trained_the_better_of_it_and_dexterity() {
    let plus =
        |score: u8| Stats::new(PerStat::splat(score), PerStat::splat(40)).modifier(Stat::Strength);
    let points = {
        let w = world(Some(100));
        (w.state.player()).skill_effect(w.content(), crate::skills::Effect::Escape)
    };
    assert!(points > 0);
    for (id, skill, strength, dexterity, modifier) in [
        ("webbed", None, 12, 40, plus(12)),
        ("webbed", Some(100), 30, 10, plus(30) + points),
        ("webbed", Some(100), 10, 30, plus(30) + points),
        ("held", None, 1, 40, plus(1)),
        ("held", Some(100), 1, 40, plus(40) + points),
    ] {
        let mut w = world(skill);
        scores(&mut w, strength, dexterity);
        suffer(&mut w, id);
        assert_eq!(
            odds(&w, id).0,
            modifier,
            "{id}, {skill:?}, {strength}, {dexterity}"
        );
    }
}

#[test]
fn what_is_no_struggle_draws_and_marks_nothing() {
    for (id, skill, action) in [
        ("webbed", None, Action::Wait),
        ("webbed", Some(100), Action::Wait),
        // Slowed by what no struggle ends, and untrained by what one would.
        ("staggered", Some(100), Action::Move(Dir::W)),
        ("zz_snared", None, Action::Move(Dir::W)),
    ] {
        let mut w = world(skill);
        suffer(&mut w, id);
        let before = draws(&w);
        assert_eq!(
            w.struggle(&action, &mut Vec::new()),
            None,
            "{id}, {skill:?}"
        );
        assert_eq!(draws(&w), before, "{id}, {skill:?}");
        assert_eq!(skill_marks(&w, "escape_artist"), skill.map(|_| 0), "{id}");
        assert!(suffers(&w, id), "{id}, {skill:?}");
    }
}

#[test]
fn a_web_wears_off_one_who_holds_still() {
    let mut w = world(None);
    suffer(&mut w, "webbed");
    crate::test_support::run(&mut w, "wait*3");
    assert!(!suffers(&w, "webbed"));
}

#[test]
fn a_failed_struggle_against_a_pin_spends_the_action_that_eases_it() {
    let mut w = struggling("pinned", Some(1), false);
    // Given before this action, as a creature's or a trap's is.
    w.fresh.clear();
    w.apply(&Action::Move(Dir::W));
    assert_eq!(severity(&w, w.state.player, "pinned"), Some(2));
}

#[test]
fn a_status_that_only_slows_never_stops_the_step_and_made_costs_it_nothing() {
    for (made, took, line) in [
        (true, 6, "You kick free."),
        (false, 12, "You struggle, but you are still snared."),
    ] {
        let mut w = struggling("zz_snared", Some(10), made);
        let start = w.player_pos();
        let out = w.apply(&Action::Move(Dir::W));
        assert_eq!(w.player_pos(), start.step(Dir::W), "{made}");
        assert_eq!(suffers(&w, "zz_snared"), !made);
        assert_eq!(out.elapsed, Duration::seconds(took), "{made}");
        told(&w, line);
    }
}

#[test]
fn a_check_made_or_not_marks_escape_artist_of_the_trained_and_the_stats() {
    for (skill, made, marks) in [
        (Some(10), true, Some(5)),
        (Some(10), false, Some(5)),
        (None, true, None),
        (None, false, None),
    ] {
        let mut w = struggling("webbed", skill, made);
        let training = w.state.training.clone();
        let spent = w.struggle(&Action::Move(Dir::W), &mut Vec::new());
        assert_eq!(spent.is_none(), made);
        assert_eq!(skill_marks(&w, "escape_artist"), marks, "{skill:?}, {made}");
        assert_ne!(w.state.training, training, "the stats' chances draw");
    }
}

/// Webbed and held at once, barely trained (+0), each struggle's first draw rigged to a natural
/// 24: the first attempt frees the player of one of them.
fn doubly_bound() -> World {
    let mut w = world(Some(1));
    suffer(&mut w, "webbed");
    suffer(&mut w, "held");
    let made = |r: &mut crate::rng::Rng| crate::combat::roll_natural(r) == crate::combat::HIGHEST;
    rig_each(
        &mut w,
        &[("hold/slip/player", &made), ("hold/struggle/player", &made)],
    );
    w
}

#[test]
fn freed_of_one_bond_the_other_refuses_the_step_for_no_time() {
    let mut w = doubly_bound();
    let start = w.player_pos();
    let out = w.apply(&Action::Move(Dir::W));
    assert!(!out.took_turn, "refused");
    assert_eq!(w.player_pos(), start);
    assert!(!suffers(&w, "webbed") && suffers(&w, "held"));
    told(&w, "You tear free of the web.");
    assert_eq!(skill_marks(&w, "escape_artist"), Some(5), "one check");
}

#[test]
fn the_next_attempt_struggles_against_the_other_bond() {
    let mut w = doubly_bound();
    let start = w.player_pos();
    crate::test_support::run(&mut w, "move:W*2");
    assert!(!suffers(&w, "webbed") && !suffers(&w, "held"));
    assert_eq!(skill_marks(&w, "escape_artist"), Some(10), "a check each");
    assert_eq!(w.player_pos(), start.step(Dir::W), "the step taken");
}

#[test]
fn freed_and_refused_by_a_wall_the_player_is_told_and_shown_free() {
    for (bond, _, line, _) in BONDS.into_iter().filter(|b| b.0 != "pinned") {
        let mut w = struggling(bond, Some(1), true);
        w.perceive(&mut Vec::new());
        assert_eq!(w.perception().own_effects().count(), 1, "{bond} shows");
        let start = w.player_pos();
        let out = w.apply(&Action::Move(Dir::N));
        assert!(!out.took_turn && w.player_pos() == start, "a wall");
        told(&w, line);
        assert_eq!(w.perception().own_effects().count(), 0, "{bond} is over");
    }
}

#[test]
fn a_bad_escape_is_refused() {
    let file = |fields: &str| {
        format!("[[status]]\nid = \"zz_bad\"\nname = \"Bad\"\nseen = \"x\"\nmax = 3\n{fields}")
    };
    let path = "data/status/zz_bad.toml";
    let hold = "escape = 13\nstacking = \"highest\"\neases = 6\nblocks = [\"step\"]\n\
                hold = { difficulty = 13, turns = \"1d2\" }\n";
    refused_files(&[
        (path, file("escape = 13\n"), "must block"),
        (path, file("cost = 75\nescape = 13\n"), "must block"),
        (path, file(hold), "grip"),
    ]);
}

#[test]
fn a_pits_climb_is_whole_then_halved_then_skipped_by_escape_artist() {
    for (skill, took) in [
        (None, 12),
        (Some(9), 12),
        (Some(10), 9),
        (Some(19), 9),
        (Some(20), 6),
    ] {
        let mut w = room()
            .edit("skills", "steps = [50, 100]", "steps = [10, 20]")
            .world();
        trained(&mut w, "escape_artist", skill);
        let out = w.apply(&Action::Move(Dir::E));
        told(&w, "You fall into a pit.");
        assert_eq!(out.elapsed, Duration::seconds(took), "{skill:?}");
    }
}

#[test]
fn a_climb_marks_escape_artist_and_athletics() {
    let mut w = world(Some(1));
    trained(&mut w, "athletics", Some(1));
    w.apply(&Action::Move(Dir::E));
    assert_eq!(skill_marks(&w, "escape_artist"), Some(5));
    assert!(skill_marks(&w, "athletics") > Some(0));
}

#[test]
fn athletics_quickens_a_climb_only_as_it_does_everything() {
    // Half as quick again: a step and a climb of 6 seconds each take 8, and with any of the climb
    // itself cut, fewer.
    let mut w = room()
        .edit(
            "skills",
            "curve = [[0, 0], [100, 5], [200, 10]]",
            "curve = [[0, 0], [100, 50]]",
        )
        .world();
    trained(&mut w, "escape_artist", None);
    trained(&mut w, "athletics", Some(100));
    scores(&mut w, 10, 10);
    w.perceive(&mut Vec::new());
    assert_eq!(w.state.player().speed(), 1500);
    let out = w.apply(&Action::Move(Dir::E));
    assert_eq!(out.elapsed, Duration::seconds(8));
}
