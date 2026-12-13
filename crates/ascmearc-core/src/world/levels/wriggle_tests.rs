//! Wriggling past (`wriggle.rs`, #1032): a step into a creature that keeps its post is a refusal
//! untrained and an automatic Escape artist check trained.

use crate::content::ContentFiles;
use crate::geom::{Dir, Pos};
use crate::skills::{SkillId, Trained};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::last_text as last;
use crate::world::people::talk::Refusal;
use crate::world::*;

/// The player and a shopkeeper keeping its post east of them.
const ROOM: &str = "#########\n#.@s....#\n#.......#\n#########\n";

fn world() -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/wriggle.toml",
        &format!(
            "name = \"Wriggle\"\nambient = [255, 255, 255, 0]\nmap = '''\n{ROOM}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"s\" = {{ terrain = \"floor\", creature = \"shopkeeper\" }}\n"
        ),
    );
    files.insert(
        "scenarios/wriggle.toml",
        "name = \"Wriggle\"\nstart_level = \"wriggle\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content.clone(), "wriggle", Some(3)).expect("world");
    let me = w.player_mut();
    me.edit(&content).hp_base = 500;
    me.hp = 500;
    let mut scores = PerStat::splat(10);
    scores[Stat::Dexterity] = 14;
    w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
    w
}

fn skill(w: &World) -> SkillId {
    w.content().skill_id("escape_artist").expect("skill")
}

fn train(w: &mut World, value: u16) {
    let id = skill(w);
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

fn marks(w: &World) -> u8 {
    (w.state.player().skills.get(skill(w))).map_or(0, |t| t.marks)
}

#[test]
fn untrained_the_refusal_stands_and_takes_no_time() {
    let mut w = world();
    let start = w.player_pos();
    let out = w.apply(&Action::Move(Dir::E));
    assert!(!out.took_turn);
    assert_eq!(w.player_pos(), start);
    assert_eq!(last(&w), "The shopkeeper doesn't budge.");
    assert_eq!(marks(&w), 0);
}

#[test]
fn the_other_refusals_stand_for_the_trained() {
    let mut w = world();
    train(&mut w, 200);
    let level = w.state.current().record.id;
    let id = w
        .state
        .actor_at(&level, Pos::new(3, 1))
        .expect("shopkeeper")
        .id;
    assert_eq!(w.refusal(id), Some(Refusal::Budge));
    assert!(matches!(
        w.wriggle(id, Refusal::Water, Pos::new(3, 1), true),
        super::wriggle::Wriggled::No
    ));
}

#[test]
fn tries_are_deterministic() {
    let run = || {
        let mut w = world();
        train(&mut w, 100);
        for _ in 0..5 {
            w.apply(&Action::Move(Dir::E));
        }
        w.state_hash()
    };
    assert_eq!(run(), run());
}

/// The shopkeeper east of the player.
fn keeper(w: &World) -> ActorId {
    let level = w.state.current().record.id;
    (w.state.actor_at(&level, Pos::new(3, 1)))
        .expect("shopkeeper")
        .id
}

/// The next try at wriggling past the shopkeeper (`wriggle/<its key>`) rolls natural `n`.
fn wriggle_rolls(w: &mut World, n: i32) {
    let label = format!("wriggle/{}", w.state.actors.key(keeper(w)));
    crate::test_support::rig(w, &label, |r| crate::combat::roll_natural(r) == n);
}

#[test]
fn trained_a_try_made_swaps_places_at_a_steps_price() {
    let mut w = world();
    train(&mut w, 100);
    wriggle_rolls(&mut w, crate::combat::HIGHEST);
    let out = w.apply(&Action::Move(Dir::E));
    assert!(out.took_turn, "a try takes the step's time");
    assert_eq!(w.player_pos(), Pos::new(3, 1));
    assert_eq!(
        w.state.actors[&keeper_of(&w)].pos,
        Pos::new(2, 1),
        "swapped"
    );
    assert!(
        w.messages()
            .iter()
            .any(|m| m.text == "You wriggle past the shopkeeper.")
    );
}

/// The shopkeeper, wherever it stands now.
fn keeper_of(w: &World) -> ActorId {
    let kind = w.content().creature_id("shopkeeper").expect("a type");
    (w.state.actors.values())
        .find(|a| a.creature == kind)
        .expect("the shopkeeper")
        .id
}

#[test]
fn trained_a_try_failed_leaves_the_player_where_they_were_at_a_steps_price() {
    let mut w = world();
    train(&mut w, 100);
    let start = w.player_pos();
    wriggle_rolls(&mut w, crate::combat::FUMBLE);
    let out = w.apply(&Action::Move(Dir::E));
    assert!(out.took_turn, "a try takes the step's time");
    assert_eq!(w.player_pos(), start);
    assert_eq!(
        last(&w),
        "You try to wriggle past the shopkeeper, but it is in the way."
    );
}

#[test]
fn a_try_is_dexterity_and_escape_artist_against_the_tuning_and_the_creatures_nerve() {
    // Barely trained (+0) at Dexterity 10 (+0): the natural that makes the difficulty exactly gets
    // past, one less does not.
    let w = world();
    let nerve = w.state.actors[&keeper(&w)].check_modifier(w.content(), Stat::Willpower);
    let against = w.content().tuning().wriggle.difficulty + nerve;
    for (natural, past) in [(against, true), (against - 1, false)] {
        let mut w = world();
        w.edit_player().stats = Stats::new(PerStat::splat(10), PerStat::splat(40));
        train(&mut w, 1);
        let start = w.player_pos();
        wriggle_rolls(&mut w, natural);
        w.apply(&Action::Move(Dir::E));
        assert_eq!(w.player_pos() != start, past, "natural {natural}");
    }
}

/// The chance of a wriggle's Escape artist mark (`data/skills/escape_artist.toml`).
fn wriggle_chance(w: &World) -> u32 {
    let rule = (w.content().skill(skill(w)).marks.iter())
        .find(|m| m.on == crate::skills::Use::Wriggle)
        .expect("a wriggle's mark");
    u32::from(rule.chance)
}

/// A direct try at wriggling past the shopkeeper: a turn's end would spend the marks on a skill
/// roll.
fn try_past(w: &mut World) {
    let id = keeper(w);
    w.wriggle(id, Refusal::Budge, Pos::new(3, 1), true);
}

#[test]
fn a_try_whose_mark_draw_comes_up_marks_escape_artist() {
    let mut w = world();
    train(&mut w, 100);
    let chance = wriggle_chance(&w);
    crate::test_support::rig_training(&mut w, try_past, |d| d < chance);
    try_past(&mut w);
    assert!(marks(&w) > 0);
}

#[test]
fn a_try_whose_mark_draw_fails_leaves_escape_artist_unmarked() {
    let mut w = world();
    train(&mut w, 100);
    let chance = wriggle_chance(&w);
    crate::test_support::rig_training(&mut w, try_past, |d| d >= chance);
    try_past(&mut w);
    assert_eq!(marks(&w), 0);
}
