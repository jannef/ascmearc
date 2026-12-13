//! Escape artist (#1015, `hold.rs`, `trap.rs`): the automatic check when bonds stop or slow what
//! the player tries, what it adds up to, what it costs, its marks, and a pit's shorter climb.

use crate::ability::Ability;
use crate::content::{ContentFiles, StatusId};
use crate::geom::{Dir, Pos};
use crate::skills::{Effect as SkillEffect, SkillId, Trained};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::draws;
use crate::time::Duration;
use crate::world::*;

/// A marked status that only slows, as the data may one day hold.
const SNARED: &str = "[[status]]\nid = \"zz_snared\"\nname = \"Snared\"\nseen = \"snared\"\n\
                      max = 3\neases = 60\ncost = 200\nescape = 13\nend = \"You kick free.\"\n";

/// The player, room to step west, and a pit east.
const ROOM: &str = "#########\n#...@p..#\n#.......#\n#########\n";

fn files() -> ContentFiles {
    let mut files = ContentFiles::builtin();
    let statuses = files.table_text("status");
    let statuses = format!("{statuses}{SNARED}");
    files.replace_table("status", &statuses);
    files.insert(
        "levels/escape.toml",
        &format!(
            "name = \"Escape\"\nambient = [255, 255, 255, 0]\nmap = '''\n{ROOM}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"p\" = {{ terrain = \"floor\", trap = \"pit\" }}\n"
        ),
    );
    files.insert(
        "scenarios/escape.toml",
        "name = \"Escape\"\nstart_level = \"escape\"\n",
    );
    files
}

fn world() -> World {
    let content = Arc::new(Content::load(&files()).expect("test content is valid"));
    let mut w = World::new(content.clone(), "escape", Some(3)).expect("world");
    let me = w.player_mut();
    me.edit(&content).hp_base = 500;
    me.hp = 500;
    w
}

fn status(w: &World, id: &str) -> StatusId {
    w.content().status_id(id).expect("status")
}

fn skill(w: &World, id: &str) -> SkillId {
    w.content().skill_id(id).expect("skill")
}

/// The player trained in `id` at `value`, marks gone.
fn train(w: &mut World, id: &str, value: u16) {
    let id = skill(w, id);
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let mut all: Vec<(SkillId, Trained)> = skills.iter().filter(|(s, _)| *s != id).collect();
    all.push((
        id,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    drop(edit);
}

fn marks(w: &World, id: &str) -> u8 {
    (w.state.player().skills.get(skill(w, id))).map_or(0, |t| t.marks)
}

/// The player's Strength and Dexterity at these scores, the rest at 10.
fn strong_and_quick(w: &mut World, strength: u8, dexterity: u8) {
    let mut scores = PerStat::splat(10);
    scores[Stat::Strength] = strength;
    scores[Stat::Dexterity] = dexterity;
    w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
}

fn suffer(w: &mut World, id: &str, degrees: u16) {
    let status = status(w, id);
    let player = w.state.player;
    w.edit_player().effects.remove(status);
    w.afflict(player, status, degrees, None, &mut Vec::new());
}

fn said(w: &World, turn: u64) -> Vec<String> {
    (w.messages().iter())
        .filter(|m| m.turn >= turn)
        .map(|m| m.text.clone())
        .collect()
}

/// A step west from the start under a fresh `id`: whether the player got away, with what it cost
/// and what was said.
fn step_under(w: &mut World, start: Pos, id: &str) -> (bool, Duration, Vec<String>) {
    w.player_mut().pos = start;
    suffer(w, id, 3);
    let turn = w.state.turn;
    let out = w.apply(&Action::Move(Dir::W));
    (w.player_pos() != start, out.elapsed, said(w, turn))
}

#[test]
fn the_skill_gives_what_the_design_says_and_no_ability() {
    let w = world();
    let def = w.content().skill(skill(&w, "escape_artist"));
    let at = |effect: SkillEffect, value: u16| {
        (def.benefits.iter())
            .find(|b| b.effect == effect)
            .expect("benefit")
            .at(value)
    };
    assert_eq!(
        [0, 50, 100, 150, 200, 999].map(|v| at(SkillEffect::Escape, v)),
        [0, 4, 8, 10, 12, 12]
    );
    assert_eq!(
        [0, 49, 50, 99, 100, 999].map(|v| at(SkillEffect::Climb, v)),
        [0, 0, 1, 1, 2, 2]
    );
    // What is bonds and what is not.
    for id in ["webbed", "pinned"] {
        assert_eq!(w.content().status(status(&w, id)).escape, Some(13), "{id}");
    }
    assert!(w.content().status(status(&w, "held")).hold.is_some());
    for id in ["staggered", "stunned", "transfixed", "sluggish", "drowsy"] {
        assert_eq!(w.content().status(status(&w, id)).escape, None, "{id}");
    }
}

#[test]
fn trained_or_not_the_menu_has_no_row() {
    let mut w = world();
    train(&mut w, "escape_artist", 100);
    w.apply(&Action::Wait);
    let abilities = w.perception().abilities();
    let id = skill(&w, "escape_artist");
    assert!(!abilities.iter().any(|a| a.ability == Ability::Skill(id)));
}

#[test]
fn untrained_a_failed_struggle_spends_the_turn_and_a_made_one_frees_you() {
    use crate::combat::{FUMBLE, HIGHEST, roll_natural};
    use crate::test_support::rig;
    let mut w = world();
    let webbed = status(&w, "webbed");
    let start = w.player_pos();
    suffer(&mut w, "webbed", 3);
    rig(&mut w, "hold/slip/player", |r| roll_natural(r) == FUMBLE);
    let turn = w.state.turn;
    let out = w.apply(&Action::Move(Dir::W));
    assert!(out.took_turn, "the turn is spent");
    assert_eq!(w.player_pos(), start, "still caught");
    assert!(w.state.player().effects.get(webbed).is_some());
    assert!(
        said(&w, turn).contains(&"You struggle, but you are still caught in a web.".to_string()),
        "{:?}",
        said(&w, turn)
    );
    rig(&mut w, "hold/slip/player", |r| roll_natural(r) == HIGHEST);
    let turn = w.state.turn;
    let out = w.apply(&Action::Move(Dir::W));
    assert!(out.took_turn);
    assert_eq!(
        w.player_pos(),
        start.step(Dir::W),
        "free, and the step taken"
    );
    assert!(w.state.player().effects.get(webbed).is_none());
    assert!(
        said(&w, turn).contains(&"You tear free of the web.".to_string()),
        "{:?}",
        said(&w, turn)
    );
}

#[test]
fn holding_still_under_a_web_is_no_struggle_and_it_wears_off() {
    let mut w = world();
    suffer(&mut w, "webbed", 3);
    let gameplay = draws(&w);
    assert_eq!(w.struggle(&Action::Wait, &mut Vec::new()), None);
    assert_eq!(draws(&w), gameplay);
    for _ in 0..3 {
        w.apply(&Action::Wait);
    }
    assert!(w.state.player().effects.get(status(&w, "webbed")).is_none());
}

#[test]
fn no_check_for_a_status_with_no_mark_nor_for_the_untrained_slowed() {
    let mut w = world();
    train(&mut w, "escape_artist", 100);
    suffer(&mut w, "staggered", 1);
    let gameplay = draws(&w);
    assert_eq!(w.struggle(&Action::Move(Dir::W), &mut Vec::new()), None);
    assert_eq!(draws(&w), gameplay);
    assert_eq!(marks(&w, "escape_artist"), 0);

    let mut w = world();
    suffer(&mut w, "zz_snared", 1);
    let gameplay = draws(&w);
    assert_eq!(w.struggle(&Action::Move(Dir::W), &mut Vec::new()), None);
    assert_eq!(draws(&w), gameplay);
    assert!(
        w.state
            .player()
            .effects
            .get(status(&w, "zz_snared"))
            .is_some()
    );
}

#[test]
fn what_bonds_do_not_stop_is_no_struggle() {
    let mut w = world();
    train(&mut w, "escape_artist", 100);
    suffer(&mut w, "webbed", 3);
    let gameplay = draws(&w);
    assert_eq!(w.struggle(&Action::Wait, &mut Vec::new()), None);
    assert_eq!(draws(&w), gameplay);
    assert_eq!(marks(&w, "escape_artist"), 0);
}

#[test]
fn a_pits_climb_is_halved_from_50_and_skipped_from_100() {
    for (value, took) in [
        (None, 12),
        (Some(49), 12),
        (Some(50), 9),
        (Some(99), 9),
        (Some(100), 6),
        (Some(300), 6),
    ] {
        let mut w = world();
        if let Some(value) = value {
            train(&mut w, "escape_artist", value);
        }
        let out = w.apply(&Action::Move(Dir::E));
        assert!(
            w.messages()
                .iter()
                .any(|m| m.text == "You fall into a pit."),
            "{value:?}"
        );
        assert_eq!(out.elapsed, Duration::seconds(took), "{value:?}");
    }
}

#[test]
fn the_data_checks_refuse_a_bad_escape() {
    for (fields, why) in [
        ("seen = \"x\"\nescape = 13\n", "must block"),
        ("seen = \"x\"\ncost = 75\nescape = 13\n", "must block"),
        (
            "seen = \"x\"\nescape = 13\nstacking = \"highest\"\neases = 6\nblocks = [\"step\"]\n\
             hold = { difficulty = 13, turns = \"1d2\" }\n",
            "grip",
        ),
    ] {
        let mut files = ContentFiles::builtin();
        let statuses = files.table_text("status");
        let text =
            format!("{statuses}[[status]]\nid = \"zz_bad\"\nname = \"Bad\"\nmax = 3\n{fields}");
        files.replace_table("status", &text);
        let error = Content::load(&files).expect_err(why).to_string();
        assert!(error.contains(why), "{why}: {error}");
    }
}

/// The next check against bonds that are no hold (`hold/slip/player`) rolls natural `n`.
fn slip_rolls(w: &mut World, n: i32) {
    crate::test_support::rig(w, "hold/slip/player", |r| {
        crate::combat::roll_natural(r) == n
    });
}

/// The next struggle against a hold (`hold/struggle/player`) rolls natural `n`.
fn struggle_rolls(w: &mut World, n: i32) {
    crate::test_support::rig(w, "hold/struggle/player", |r| {
        crate::combat::roll_natural(r) == n
    });
}

/// The bonds the issue names, with the line a made struggle ends them with and the line a failed
/// one says.
const BONDS: [(&str, &str, &str); 2] = [
    (
        "webbed",
        "You tear free of the web.",
        "You struggle, but you are still caught in a web.",
    ),
    (
        "pinned",
        "You can move again.",
        "You struggle, but you are still pinned.",
    ),
];

/// A natural 24 at Strength 10 (+0) makes 13; a natural 2 fails it.
const MADE: i32 = crate::combat::HIGHEST;
const FAILED: i32 = crate::combat::FUMBLE;

#[test]
fn untrained_a_struggle_made_frees_the_player_and_takes_the_step_at_its_price() {
    for (id, end, _) in BONDS {
        let mut w = world();
        strong_and_quick(&mut w, 10, 10);
        let start = w.player_pos();
        suffer(&mut w, id, 3);
        slip_rolls(&mut w, MADE);
        let (away, took, lines) = step_under(&mut w, start, id);
        assert!(away, "{id}: {lines:?}");
        assert_eq!(took, Duration::seconds(6), "{id}");
        assert!(lines.iter().any(|l| l == end), "{id}: {lines:?}");
        assert!(w.state.player().effects.get(status(&w, id)).is_none());
    }
}

#[test]
fn untrained_a_struggle_failed_keeps_the_player_caught_at_the_steps_price() {
    for (id, _, still) in BONDS {
        let mut w = world();
        strong_and_quick(&mut w, 10, 10);
        let start = w.player_pos();
        suffer(&mut w, id, 3);
        slip_rolls(&mut w, FAILED);
        let (away, took, lines) = step_under(&mut w, start, id);
        assert!(!away, "{id}: {lines:?}");
        assert_eq!(took, Duration::seconds(6), "{id}");
        assert!(lines.iter().any(|l| l == still), "{id}: {lines:?}");
    }
}

#[test]
fn untrained_a_blocked_step_is_one_check_and_no_refusal() {
    for (id, _, _) in BONDS {
        let mut w = world();
        let start = w.player_pos();
        suffer(&mut w, id, 3);
        let before = draws(&w);
        let (_, _, lines) = step_under(&mut w, start, id);
        assert_eq!(draws(&w), before + 1, "{id}: one check");
        let name = w.content().status(status(&w, id)).name.to_lowercase();
        let refused = format!("You cannot move while {name}.");
        assert!(!lines.contains(&refused), "{id}: {lines:?}");
    }
}

#[test]
fn untrained_only_strength_counts_against_bonds() {
    // A natural 12: Strength 10 (+0) is one short of 13, Strength 12 (+1) makes it; a Dexterity of
    // 40 (+15) changes nothing.
    for (strength, free) in [(10, false), (12, true)] {
        let mut w = world();
        strong_and_quick(&mut w, strength, 40);
        let start = w.player_pos();
        suffer(&mut w, "webbed", 3);
        slip_rolls(&mut w, 12);
        let (away, _, lines) = step_under(&mut w, start, "webbed");
        assert_eq!(away, free, "Strength {strength}: {lines:?}");
    }
}

#[test]
fn untrained_a_struggle_marks_no_escape_artist() {
    for natural in [MADE, FAILED] {
        let mut w = world();
        let start = w.player_pos();
        suffer(&mut w, "webbed", 3);
        slip_rolls(&mut w, natural);
        step_under(&mut w, start, "webbed");
        assert_eq!(marks(&w, "escape_artist"), 0, "natural {natural}");
    }
}

#[test]
fn trained_a_struggle_made_frees_the_player_and_takes_the_step_at_its_price() {
    for (id, end, _) in BONDS {
        let mut w = world();
        train(&mut w, "escape_artist", 10);
        strong_and_quick(&mut w, 10, 10);
        let start = w.player_pos();
        suffer(&mut w, id, 3);
        slip_rolls(&mut w, MADE);
        let (away, took, lines) = step_under(&mut w, start, id);
        assert!(away, "{id}: {lines:?}");
        assert_eq!(took, Duration::seconds(6), "{id}");
        assert!(lines.iter().any(|l| l == end), "{id}: {lines:?}");
        assert!(w.state.player().effects.get(status(&w, id)).is_none());
    }
}

#[test]
fn trained_a_struggle_failed_keeps_the_player_caught_at_the_steps_price() {
    for (id, _, still) in BONDS {
        let mut w = world();
        train(&mut w, "escape_artist", 10);
        strong_and_quick(&mut w, 10, 10);
        let start = w.player_pos();
        suffer(&mut w, id, 3);
        slip_rolls(&mut w, FAILED);
        let (away, took, lines) = step_under(&mut w, start, id);
        assert!(!away, "{id}: {lines:?}");
        assert_eq!(took, Duration::seconds(6), "{id}");
        assert!(lines.iter().any(|l| l == still), "{id}: {lines:?}");
    }
}

#[test]
fn a_failed_struggle_against_a_pin_spends_the_action_that_eases_it() {
    let mut w = world();
    train(&mut w, "escape_artist", 1);
    strong_and_quick(&mut w, 1, 1);
    let pinned = status(&w, "pinned");
    let start = w.player_pos();
    suffer(&mut w, "pinned", 3);
    // Given before this action, as a creature's or a trap's is.
    w.fresh.clear();
    slip_rolls(&mut w, FAILED);
    w.apply(&Action::Move(Dir::W));
    assert_eq!(w.player_pos(), start, "still pinned");
    assert_eq!(
        w.state.player().effects.get(pinned).map(|e| e.severity),
        Some(2)
    );
}

#[test]
fn trained_the_better_of_strength_and_dexterity_counts() {
    let mut w = world();
    train(&mut w, "escape_artist", 100);
    let plus = |score: u8| {
        let scores = Stats::new(PerStat::splat(score), PerStat::splat(40));
        scores.modifier(Stat::Strength)
    };
    strong_and_quick(&mut w, 30, 10);
    assert_eq!(w.slipping(Stat::Strength), plus(30) + 8, "the Strength");
    strong_and_quick(&mut w, 10, 30);
    assert_eq!(w.slipping(Stat::Strength), plus(30) + 8, "the Dexterity");
}

#[test]
fn trained_a_quick_hand_slips_bonds_that_strength_alone_would_not() {
    // A natural 2 with Escape artist's +8: 10 against 13 by Strength 10, 20 by Dexterity 30.
    for (dexterity, free) in [(10, false), (30, true)] {
        let mut w = world();
        train(&mut w, "escape_artist", 100);
        strong_and_quick(&mut w, 10, dexterity);
        let start = w.player_pos();
        suffer(&mut w, "webbed", 3);
        slip_rolls(&mut w, FAILED);
        let (away, _, lines) = step_under(&mut w, start, "webbed");
        assert_eq!(away, free, "Dexterity {dexterity}: {lines:?}");
    }
}

#[test]
fn held_trained_the_player_slips_the_grip_by_dexterity() {
    // No holder: the hold's own grip of 13. A natural 12 with Dexterity 40 (+15) and +8 makes it.
    let mut w = world();
    train(&mut w, "escape_artist", 100);
    strong_and_quick(&mut w, 1, 40);
    let start = w.player_pos();
    suffer(&mut w, "held", 3);
    struggle_rolls(&mut w, 12);
    let (away, took, lines) = step_under(&mut w, start, "held");
    assert!(away, "{lines:?}");
    assert_eq!(took, Duration::seconds(6));
    assert!(lines.iter().any(|l| l == "You break free."), "{lines:?}");
}

#[test]
fn held_untrained_the_player_struggles_by_strength_alone() {
    // The same natural 12 with Strength 1 (−5) is short of 13, whatever the Dexterity.
    let mut w = world();
    strong_and_quick(&mut w, 1, 40);
    let start = w.player_pos();
    suffer(&mut w, "held", 3);
    struggle_rolls(&mut w, 12);
    let (away, took, lines) = step_under(&mut w, start, "held");
    assert!(!away, "{lines:?}");
    assert_eq!(took, Duration::seconds(6));
    let line = "You struggle, but cannot break free.";
    assert!(lines.iter().any(|l| l == line), "{lines:?}");
}

#[test]
fn a_status_that_slows_made_ends_and_the_action_goes_ahead_at_its_price() {
    let mut w = world();
    train(&mut w, "escape_artist", 10);
    strong_and_quick(&mut w, 10, 10);
    let start = w.player_pos();
    suffer(&mut w, "zz_snared", 3);
    slip_rolls(&mut w, MADE);
    let (away, took, lines) = step_under(&mut w, start, "zz_snared");
    assert!(away, "{lines:?}");
    assert!(
        w.state
            .player()
            .effects
            .get(status(&w, "zz_snared"))
            .is_none()
    );
    assert_eq!(took, Duration::seconds(6), "its plain price");
    assert!(lines.iter().any(|l| l == "You kick free."), "{lines:?}");
}

#[test]
fn a_status_that_slows_failed_stays_and_the_action_goes_ahead_slowed() {
    let mut w = world();
    train(&mut w, "escape_artist", 10);
    strong_and_quick(&mut w, 10, 10);
    let start = w.player_pos();
    suffer(&mut w, "zz_snared", 3);
    slip_rolls(&mut w, FAILED);
    let (away, took, lines) = step_under(&mut w, start, "zz_snared");
    assert!(away, "it never stops the step: {lines:?}");
    assert!(
        w.state
            .player()
            .effects
            .get(status(&w, "zz_snared"))
            .is_some()
    );
    assert_eq!(took, Duration::seconds(12), "slowed, no worse");
    let still = "You struggle, but you are still snared.";
    assert!(lines.iter().any(|l| l == still), "{lines:?}");
}

/// A trained player (10, Strength and Dexterity 10) webbed, the check's natural rigged to `n`.
fn webbed_trained(n: i32) -> World {
    let mut w = world();
    train(&mut w, "escape_artist", 10);
    strong_and_quick(&mut w, 10, 10);
    suffer(&mut w, "webbed", 3);
    slip_rolls(&mut w, n);
    w
}

#[test]
fn a_check_is_one_keyed_draw() {
    let mut w = webbed_trained(MADE);
    let before = draws(&w);
    w.struggle(&Action::Move(Dir::W), &mut Vec::new());
    assert_eq!(draws(&w), before + 1);
}

#[test]
fn a_check_draws_for_the_stats_marks() {
    let mut w = webbed_trained(MADE);
    let training = w.state.training.clone();
    w.struggle(&Action::Move(Dir::W), &mut Vec::new());
    assert_ne!(w.state.training, training, "the stats' chances draw");
}

#[test]
fn a_made_check_marks_escape_artist() {
    let mut w = webbed_trained(MADE);
    let spent = w.struggle(&Action::Move(Dir::W), &mut Vec::new());
    assert_eq!(spent, None, "made");
    assert_eq!(marks(&w, "escape_artist"), 1);
}

#[test]
fn a_failed_check_marks_escape_artist() {
    let mut w = webbed_trained(FAILED);
    let spent = w.struggle(&Action::Move(Dir::W), &mut Vec::new());
    assert!(spent.is_some(), "failed");
    assert_eq!(marks(&w, "escape_artist"), 1);
}

/// Webbed and held at once, barely trained (+0, Strength and Dexterity 10), each struggle's first
/// draw rigged to a natural 24: the first attempt frees the player of one of them.
fn doubly_bound() -> World {
    let mut w = world();
    train(&mut w, "escape_artist", 1);
    strong_and_quick(&mut w, 10, 10);
    suffer(&mut w, "webbed", 3);
    suffer(&mut w, "held", 3);
    let made = |r: &mut crate::rng::Rng| crate::combat::roll_natural(r) == MADE;
    crate::test_support::rig_each(
        &mut w,
        &[("hold/slip/player", &made), ("hold/struggle/player", &made)],
    );
    w
}

fn bonds_left(w: &World) -> usize {
    [status(w, "webbed"), status(w, "held")]
        .iter()
        .filter(|&&s| w.state.player().effects.get(s).is_some())
        .count()
}

#[test]
fn freed_of_one_bond_the_other_refuses_the_step_for_no_time() {
    let mut w = doubly_bound();
    let start = w.player_pos();
    let out = w.apply(&Action::Move(Dir::W));
    assert!(!out.took_turn, "refused");
    assert_eq!(w.player_pos(), start);
    assert_eq!(bonds_left(&w), 1);
    assert_eq!(marks(&w, "escape_artist"), 1, "one check");
}

#[test]
fn the_next_attempt_struggles_against_the_other_bond() {
    let mut w = doubly_bound();
    let start = w.player_pos();
    w.apply(&Action::Move(Dir::W));
    w.apply(&Action::Move(Dir::W));
    assert_eq!(bonds_left(&w), 0);
    assert_eq!(marks(&w, "escape_artist"), 2, "a check each");
    assert_eq!(
        w.player_pos(),
        start.step(Dir::W),
        "free, and the step taken"
    );
}

/// The player, trained at 1 in Escape artist and Athletics, steps into the pit east of them.
fn climber() -> World {
    let mut w = world();
    train(&mut w, "escape_artist", 1);
    train(&mut w, "athletics", 1);
    w
}

fn climb(w: &mut World) {
    w.apply(&Action::Move(Dir::E));
}

#[test]
fn a_climb_marks_escape_artist() {
    let mut w = climber();
    climb(&mut w);
    assert_eq!(marks(&w, "escape_artist"), 1);
}

/// The chance of a climb's Athletics mark (`data/skills/athletics.toml`).
fn athletics_chance(w: &World) -> u32 {
    let id = skill(w, "athletics");
    let rule = (w.content().skill(id).marks.iter())
        .find(|m| m.on == crate::skills::Use::Climb)
        .expect("a climb's mark");
    u32::from(rule.chance)
}

#[test]
fn a_climb_whose_athletics_draw_comes_up_marks_athletics() {
    let mut w = climber();
    let chance = athletics_chance(&w);
    crate::test_support::rig_training(&mut w, climb, |d| d < chance);
    climb(&mut w);
    assert!(marks(&w, "athletics") > 0);
}

#[test]
fn a_climb_whose_athletics_draw_fails_leaves_athletics_unmarked() {
    let mut w = climber();
    let chance = athletics_chance(&w);
    crate::test_support::rig_training(&mut w, climb, |d| d >= chance);
    climb(&mut w);
    assert_eq!(marks(&w, "athletics"), 0);
}

#[test]
fn athletics_cuts_no_climb() {
    let mut w = climber();
    let out = w.apply(&Action::Move(Dir::E));
    assert_eq!(out.elapsed, Duration::seconds(12));
}
