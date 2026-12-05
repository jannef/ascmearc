//! Making out a scroll (#1024): who reads at once and who makes the check,
//! what a failure costs and keeps, the marks, and what the rule leaves alone: identify's list,
//! Scribe, and the study odds.

use super::caster_tests::sp;
use crate::action::{ReadTarget, parse_actions};
use crate::check;
use crate::content::ContentFiles;
use crate::replay::Replay;
use crate::skills::{Effect, SkillId, Trained};
use crate::stats::Stat;
use crate::test_support::{draws, rig, rig_trial};
use crate::test_support::{run, said_text as said};
use crate::world::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

const SWIMS: &str = "The writing swims before your eyes.";

/// Two scrolls of haste (difficulty 19, read on oneself).
const HASTE: &str = "\"scroll_of_haste*2\"";
/// A scroll of fireball (difficulty 19, aimed).
const FIREBALL: &str = "\"scroll_of_fireball\"";
const RESTORATION: &str = "\"scroll_of_restoration\"";

/// Who reads: their Decipher script, the skill of learning too (#1270), or untrained.
type Reader = Option<u16>;

const UNTRAINED: Reader = None;

fn files(carry: &str) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/hall.toml",
        "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n#########\n#.@.....#\n\
         #########\n'''\n[legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
    );
    files.insert(
        "scenarios/hall.toml",
        &format!(
            "name = \"Hall\"\nstart_level = \"hall\"\nhp = 500\nmana = 200\ncarry = [{carry}]\n"
        ),
    );
    files
}

/// The content for a pack, loaded once: the tests start hundreds of worlds, one a seed.
fn content(carry: &str) -> Arc<Content> {
    static LOADED: Mutex<BTreeMap<String, Arc<Content>>> = Mutex::new(BTreeMap::new());
    let mut loaded = LOADED.lock().expect("no test panics holding it");
    (loaded.entry(carry.to_string()))
        .or_insert_with(|| Arc::new(Content::load(&files(carry)).expect("test content is valid")))
        .clone()
}

fn world(carry: &str, reader: Reader, seed: u64) -> World {
    let mut w = World::new(content(carry), "hall", None).expect("world");
    train(&mut w, "spellcraft", None);
    train(&mut w, "decipher_script", reader);
    w.state.seed = seed;
    w
}

/// Sets the player's skill `id` to `value` with no marks, or leaves them without it.
fn train(w: &mut World, id: &str, value: Option<u16>) {
    let skill = w.content.skill_id(id).expect("a skill");
    let player = w.state.player;
    let skills = &mut w.state.actors.get_mut(&player).expect("player").skills;
    let mut all: Vec<(SkillId, Trained)> = skills.iter().filter(|(s, _)| *s != skill).collect();
    if let Some(value) = value {
        all.push((skill, Trained { value, marks: 0 }));
    }
    *skills = all.into_iter().collect();
}

fn carried(w: &World, object: &str) -> u32 {
    let id = w.content.object_id(object).expect("object");
    (w.state.player().inventory.iter())
        .filter(|s| s.object == id)
        .map(|s| s.count)
        .sum()
}

fn marks(w: &World, id: &str) -> u32 {
    let skill = w.content.skill_id(id).expect("a skill");
    (w.state.player().skills.get(skill)).map_or(0, |t| t.marks)
}

/// The player's next decipher check, made at the world's clock (a read's), rigged by its natural
/// roll: 24 makes it and 2 fails it at any modifier these tests give, against a difficulty-19
/// scroll's check of 12 or a no-spell one's 10.
fn rig_check(w: &mut World, made: bool) {
    use crate::combat::{FUMBLE, HIGHEST, roll_natural};
    let natural = if made { HIGHEST } else { FUMBLE };
    rig(w, "decipher/player", |rng| roll_natural(rng) == natural);
}

/// [`world`] with [`HASTE`] by `reader`, its first read's check rigged to be `made`.
fn reading(reader: Reader, made: bool) -> World {
    let mut w = world(HASTE, reader, 0);
    rig_check(&mut w, made);
    w
}

/// The Decipher script value whose learning is exactly `level`.
fn decipher_for(level: i32) -> u16 {
    let mut w = world("", UNTRAINED, 0);
    (0..=200)
        .find(|&v| {
            train(&mut w, "decipher_script", Some(v));
            w.state.player().learning(&w.content) == Some(level)
        })
        .expect("a value teaches exactly this level")
}

#[test]
fn the_numbers_are_the_designs() {
    let w = world("", UNTRAINED, 0);
    let rules = w.content.decipher().expect("the file ships");
    let table = [
        (8, 10, [75, 93, 100]),
        (12, 11, [69, 90, 99]),
        (19, 12, [62, 85, 98]),
        (43, 17, [25, 54, 81]),
        (64, 21, [7, 25, 54]),
        (78, 24, [1, 10, 31]),
    ];
    for (spell, difficulty, odds) in table {
        assert_eq!(
            rules.difficulty(Some(spell)),
            difficulty,
            "difficulty {spell}"
        );
        for (modifier, want) in [0, 4, 8].into_iter().zip(odds) {
            let percent = (check::ways(modifier, difficulty) * 100 + 72) / 144;
            assert_eq!(percent, want, "difficulty {spell}, modifier {modifier}");
        }
    }
    let skill = w.content.skill_id("decipher_script").expect("the skill");
    let benefit = (w.content.skill(skill).benefits.iter())
        .find(|b| b.effect == Effect::Decipher)
        .expect("the benefit");
    assert_eq!([0, 100, 200].map(|v| benefit.at(v)), [0, 8, 12]);
}

#[test]
fn a_learning_at_or_above_the_level_reads_the_scroll_at_once() {
    for value in [decipher_for(11), 200] {
        let mut w = world(HASTE, Some(value), 0);
        let out = run(&mut w, "read:a");
        assert!(out[0].took_turn);
        assert_eq!(carried(&w, "scroll_of_haste"), 1, "read, at {value}");
        assert!(!said(&w, SWIMS));
    }
}

#[test]
fn a_learning_one_short_of_the_level_makes_the_check() {
    let mut w = reading(Some(decipher_for(11) - 1), false);
    run(&mut w, "read:a");
    assert!(said(&w, SWIMS));
}

#[test]
fn a_failure_takes_a_reads_time() {
    let mut w = reading(UNTRAINED, false);
    let out = run(&mut w, "read:a");
    assert!(said(&w, SWIMS));
    assert!(out[0].took_turn);
    assert!(!out[0].elapsed.is_zero(), "a read's time");
}

#[test]
fn a_failure_keeps_the_scroll_and_its_label() {
    let mut w = reading(UNTRAINED, false);
    run(&mut w, "read:a");
    assert_eq!(carried(&w, "scroll_of_haste"), 2, "kept");
    let object = w.content.object_id("scroll_of_haste").expect("object");
    assert!(w.lore().label(object).is_some(), "still under its label");
    assert!(!said(&w, "It is a scroll of haste."));
}

#[test]
fn a_failure_casts_nothing() {
    let mut w = reading(UNTRAINED, false);
    run(&mut w, "read:a");
    let haste = w.content.status_id("hasted").expect("a status");
    assert!(!w.state.player().effects.iter().any(|e| e.status == haste));
}

#[test]
fn a_made_check_reads_as_any_other() {
    let mut w = reading(UNTRAINED, true);
    run(&mut w, "read:a");
    assert_eq!(carried(&w, "scroll_of_haste"), 1, "one used up");
    assert!(said(&w, "It is a scroll of haste."));
    let object = w.content.object_id("scroll_of_haste").expect("object");
    assert!(w.lore().label(object).is_none(), "its type is known now");
}

#[test]
fn a_refusal_comes_first_with_no_draw_and_no_mark() {
    let carry = format!("{FIREBALL}, {RESTORATION}");
    let reader = Some(10);
    let mut w = world(&carry, reader, 1);
    let rng = draws(&w);
    // No cell, the reader's own cell, and nothing to restore.
    for refused in ["read:a", "read:a:2,1", "read:b"] {
        assert!(!run(&mut w, refused)[0].took_turn, "{refused}");
    }
    assert_eq!(rng, draws(&w));
    assert_eq!(marks(&w, "decipher_script"), 0);
    assert_eq!(carried(&w, "scroll_of_fireball"), 1);
    assert_eq!(carried(&w, "scroll_of_restoration"), 1);
}

/// [`world`] with a scroll of restoration by `reader`, a point of Strength damaged.
fn hurt(reader: Reader) -> World {
    let mut w = world(RESTORATION, reader, 0);
    w.player_mut().damage.take(Stat::Strength, 1, 10);
    w
}

#[test]
fn any_decipher_script_reads_a_scroll_with_no_spell_at_once() {
    let mut w = hurt(Some(0));
    let before = draws(&w);
    run(&mut w, "read:a");
    assert!(!said(&w, SWIMS));
    assert_eq!(carried(&w, "scroll_of_restoration"), 0);
    assert!(!w.state.player().damage.is_damaged());
    assert_eq!(draws(&w), before, "no check");
}

#[test]
fn untrained_a_scroll_with_no_spell_is_a_check_whose_failure_mends_nothing() {
    let mut w = hurt(UNTRAINED);
    rig_check(&mut w, false);
    let out = run(&mut w, "read:a");
    assert!(said(&w, SWIMS));
    assert!(out[0].took_turn);
    assert_eq!(carried(&w, "scroll_of_restoration"), 1);
    assert!(w.state.player().damage.is_damaged());
}

#[test]
fn making_a_scroll_out_trains_intelligence() {
    let mut w = world(HASTE, Some(10), 0);
    let spent = w.start_decipher(0);
    assert_eq!(
        crate::world::crafting::work::stat_of(&w, spent),
        Some(Stat::Intelligence)
    );
}

#[test]
fn every_check_marks_decipher_script() {
    for made in [false, true] {
        let mut w = reading(Some(10), made);
        run(&mut w, "read:a");
        // The check's mark, and a made read's own by its chance (#1270).
        let marks_now = marks(&w, "decipher_script");
        let want = if made { 1..=2 } else { 1..=1 };
        assert!(want.contains(&marks_now), "made {made}: {marks_now}");
    }
}

#[test]
fn a_decipher_check_marks_no_spellcraft() {
    for made in [false, true] {
        let mut w = reading(Some(10), made);
        train(&mut w, "spellcraft", Some(0));
        run(&mut w, "read:a");
        assert_eq!(marks(&w, "spellcraft"), 0, "made {made}");
    }
}

#[test]
fn a_scroll_read_and_used_up_may_mark_decipher_script() {
    // A learning that reaches haste: no check, so a mark is the read's (by its chance, half:
    // the training stream chosen so this read's comes up).
    let mut w = world(HASTE, Some(decipher_for(11)), 0);
    let training = (0..1000u64)
        .map(crate::rng::Rng::training)
        .find(|training| {
            let mut copy = w.clone();
            copy.state.training = training.clone();
            run(&mut copy, "read:a");
            marks(&copy, "decipher_script") == 1
        })
        .expect("a stream under which the read marks");
    w.state.training = training;
    run(&mut w, "read:a");
    assert_eq!(carried(&w, "scroll_of_haste"), 1, "read and used up");
    assert_eq!(marks(&w, "decipher_script"), 1);
}

#[test]
fn decipher_scripts_points_are_on_the_check() {
    // At 55 the learning (9) is short of the level, so a check, with 4 points on it. The same
    // natural roll, one short of what makes it untrained, fails untrained and is made at 55.
    let check_of = |reader: Reader| {
        let mut w = world(HASTE, reader, 0);
        let difficulty = w
            .content
            .decipher()
            .expect("the file ships")
            .difficulty(Some(19));
        let bare = w
            .state
            .player()
            .check_modifier(&w.content, Stat::Intelligence);
        let natural = difficulty - bare - 1;
        rig(&mut w, "decipher/player", |rng| {
            crate::combat::roll_natural(rng) == natural
        });
        run(&mut w, "read:a");
        !said(&w, SWIMS)
    };
    assert!(!check_of(UNTRAINED), "fails untrained");
    assert!(check_of(Some(55)), "made at 55");
}

/// Identify and a dagger, or identify and a scroll of frost.
const IDENTIFY_DAGGER: &str = "\"scroll_of_identify\", \"dagger\"";
const IDENTIFY_FROST: &str = "\"scroll_of_identify\", \"scroll_of_frost\"";

/// Reading the scroll of identify (a) on the pack's second stack.
fn identify_b() -> Action {
    Action::Read {
        item: 0,
        target: Some(ReadTarget::Item(1)),
    }
}

#[test]
fn a_scroll_of_identify_on_a_plain_item_is_refused_with_no_draw() {
    let mut w = world(IDENTIFY_DAGGER, UNTRAINED, 0);
    let before = draws(&w);
    assert!(
        !w.apply(&identify_b()).took_turn,
        "a plain dagger tells nothing"
    );
    assert_eq!(before, draws(&w), "and no draw");
}

/// An untrained reader's scroll of identify read on a scroll of frost, the check rigged to be
/// `made`: whether the identify scroll is still carried and frost still labelled.
fn identify_frost(made: bool) -> (u32, bool) {
    let mut w = world(IDENTIFY_FROST, UNTRAINED, 0);
    rig_check(&mut w, made);
    let frost = w.content.object_id("scroll_of_frost").expect("frost");
    assert!(w.apply(&identify_b()).took_turn);
    assert_eq!(said(&w, SWIMS), !made);
    (
        carried(&w, "scroll_of_identify"),
        w.lore().label(frost).is_some(),
    )
}

#[test]
fn a_failed_scroll_of_identify_identifies_nothing_and_is_kept() {
    assert_eq!(identify_frost(false), (1, true));
}

#[test]
fn a_made_scroll_of_identify_identifies_and_is_used_up() {
    assert_eq!(identify_frost(true), (0, false));
}

#[test]
fn scribe_asks_no_check_and_what_it_writes_reads_by_the_rule() {
    let scribe = |reader, seed| {
        let mut w = world("\"blank_scroll\"", reader, seed);
        let me = w.player_mut();
        me.talents.take("scribe", None);
        me.spells.insert(sp("fireball"), 1);
        me.mana = me.mana_base;
        let rng = draws(&w);
        run(&mut w, "scribe:fireball");
        assert_eq!(rng, draws(&w), "writing rolls nothing");
        assert_eq!(carried(&w, "scroll_of_fireball"), 1, "written");
        assert_eq!(marks(&w, "decipher_script"), 0);
        w
    };
    let reader = Some(decipher_for(11));
    let mut w = scribe(reader, 0);
    run(&mut w, "read:a:6,1");
    assert_eq!(
        carried(&w, "scroll_of_fireball"),
        0,
        "the writer's learning reaches it"
    );
    // A writer whose learning does not reach their own spell still knows it: it reads at once.
    for seed in 0..40 {
        let reader = Some(10);
        let mut w = scribe(reader, seed);
        run(&mut w, "read:a:6,1");
        assert!(!said(&w, SWIMS));
        assert_eq!(carried(&w, "scroll_of_fireball"), 0);
        let marks = marks(&w, "decipher_script");
        assert!(
            (1..=2).contains(&marks),
            "a known spell still marks, and the read: {marks}"
        );
    }
}

/// A reader at 10 (or untrained) who knows haste, their check rigged to fail were it drawn.
fn knowing_haste(reader: Reader) -> World {
    let mut w = reading(reader, false);
    w.player_mut().spells.insert(sp("haste"), 1);
    w
}

#[test]
fn a_known_spell_reads_with_no_draw() {
    let mut w = knowing_haste(Some(10));
    let before = draws(&w);
    run(&mut w, "read:a");
    assert!(!said(&w, SWIMS));
    assert_eq!(carried(&w, "scroll_of_haste"), 1, "read");
    assert_eq!(before, draws(&w), "no draw");
}

#[test]
fn a_known_spell_still_marks_decipher_script() {
    let mut w = knowing_haste(Some(10));
    run(&mut w, "read:a");
    let marks_now = marks(&w, "decipher_script");
    assert!(
        (1..=2).contains(&marks_now),
        "the known spell's, and the read's: {marks_now}"
    );
}

#[test]
fn a_known_spell_read_untrained_marks_nothing() {
    let mut w = knowing_haste(UNTRAINED);
    run(&mut w, "read:a");
    assert_eq!(carried(&w, "scroll_of_haste"), 1, "read");
    assert_eq!(marks(&w, "decipher_script"), 0);
}

#[test]
fn a_learning_that_reaches_the_level_without_the_spell_keeps_the_bypass() {
    let reader = Some(decipher_for(11));
    let mut w = world(HASTE, reader, 0);
    let rng = draws(&w);
    run(&mut w, "read:a");
    assert_eq!(rng, draws(&w), "no draw");
    let marks = marks(&w, "decipher_script");
    assert!(marks <= 1, "no check's mark, at most the read's: {marks}");
}

#[test]
fn study_odds_read_decipher_scripts_tenth_not_its_reading_points() {
    let bonus = |decipher| {
        let w = world(FIREBALL, Some(decipher), 0);
        let spell = w.content.spell_id("fireball").expect("fireball");
        let odds = w.player_study_odds(spell).expect("odds");
        odds.check
            .expect("a check: learning 1 and 4 are short of 11")
            .0
    };
    // 0 to 30: the study tenth 0 to 3; the reading points (0 to 2) are not on it.
    assert_eq!(bonus(30) - bonus(0), 3);
}

#[test]
fn without_the_file_every_scroll_simply_reads() {
    let mut files = files(HASTE);
    files.remove("data/rules/decipher.toml");
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    assert!(content.decipher().is_none());
    let mut w = World::new(content, "hall", None).expect("world");
    let rng = draws(&w);
    run(&mut w, "read:a");
    assert_eq!(rng, draws(&w));
    assert!(!said(&w, SWIMS));
    assert_eq!(carried(&w, "scroll_of_haste"), 1);
}

#[test]
fn a_read_by_the_check_saves_and_replays() {
    let mut w = World::new(content(HASTE), "hall", Some(5)).expect("world");
    let content = w.content.clone();
    let mut replay = Replay::new(&w);
    for action in parse_actions("read:a*6 wait").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let loaded = crate::save::decode(&crate::save::encode(&w), content.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    let played = replay.run(content).expect("replays");
    assert_eq!(played.state_hash(), w.state_hash());
}

/// A reader at 10 with [`HASTE`] whose `decipher:a` makes the scroll out (`made`) or fails: the
/// first seed under which a copy does.
fn deciphering(made: bool) -> World {
    let mut w = world(HASTE, Some(10), 0);
    rig_trial(
        &mut w,
        |w| {
            run(w, "decipher:a");
        },
        |w, ()| {
            let object = w.content.object_id("scroll_of_haste").expect("object");
            w.lore().label(object).is_none() == made
        },
    );
    w
}

fn haste_labelled(w: &World) -> bool {
    let object = w.content.object_id("scroll_of_haste").expect("object");
    w.lore().label(object).is_some()
}

#[test]
fn making_out_takes_ten_minutes_made_or_not() {
    for made in [true, false] {
        let mut w = deciphering(made);
        let out = run(&mut w, "decipher:a");
        assert!(out[0].took_turn, "made {made}");
        assert_eq!(out[0].elapsed.as_seconds(), 600, "made {made}");
    }
}

#[test]
fn the_ability_learns_the_type_and_keeps_the_scroll_unread() {
    let mut w = deciphering(true);
    run(&mut w, "decipher:a");
    assert!(!haste_labelled(&w), "the type is known");
    assert_eq!(carried(&w, "scroll_of_haste"), 2, "kept, unread");
    assert!(said(&w, "You make out the writing: a scroll of haste."));
}

#[test]
fn the_abilitys_check_marks_decipher_script_once_made_or_not() {
    for made in [true, false] {
        let mut w = deciphering(made);
        run(&mut w, "decipher:a");
        assert_eq!(marks(&w, "decipher_script"), 1, "made {made}");
    }
}

#[test]
fn with_nothing_left_to_make_out_the_ability_is_refused() {
    let mut w = deciphering(true);
    run(&mut w, "decipher:a");
    assert!(!run(&mut w, "decipher:a")[0].took_turn);
}

#[test]
fn a_failure_to_make_out_keeps_the_label_and_the_scroll() {
    let mut w = deciphering(false);
    run(&mut w, "decipher:a");
    assert!(said(&w, SWIMS));
    assert!(haste_labelled(&w), "still a label");
    assert_eq!(carried(&w, "scroll_of_haste"), 2);
}

#[test]
fn the_ability_is_listed_for_the_trained_and_greyed_out_without_a_scroll() {
    use crate::ability::{Ability, Unavailable};
    let reader = Some(10);
    let row = |w: &World| {
        (w.perception().abilities().iter())
            .find(|a| a.ability == Ability::Decipher)
            .map(|a| a.unavailable)
    };
    let w = world(HASTE, reader, 0);
    assert_eq!(row(&w), Some(None), "usable with an unknown scroll");
    let w = world("", reader, 0);
    assert_eq!(row(&w), Some(Some(Unavailable::NoUnknownScroll)));
    let w = world(HASTE, UNTRAINED, 0);
    assert_eq!(row(&w), None, "untrained: not listed");
    assert_eq!(
        Ability::Decipher.action_on(&w.content, 3),
        Some(Action::Decipher { item: 3 })
    );
}

#[test]
fn the_ability_is_refused_with_no_time_for_a_non_scroll() {
    let reader = Some(10);
    let mut w = world(&format!("{HASTE}, \"dagger\""), reader, 0);
    let before = w.state.time;
    let stack = w
        .state
        .player()
        .inventory
        .iter()
        .position(|s| w.content.object(s.object).read.is_none())
        .expect("a stack that is no scroll");
    let out = run(&mut w, &format!("decipher:{stack}"));
    assert!(!out[0].took_turn);
    assert_eq!(w.state.time, before, "no time");
}
