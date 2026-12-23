//! The ratfolk craving (`world/character/craving.rs`, `data/rules/craving.toml`): a
//! ratfolk's sapient corpse gives one training mark in a random stat; the first says the
//! craving's line in place of the law's; every row gives its talent and message at its exact
//! count, and all of them add up; the deed toward evil; from 10 a fresh corpse
//! never comes back up nor sickens; a human is untouched; the dump says the rows crossed.

use crate::action::Meal;
use crate::alignment::Score;
use crate::stats::{PerStat, Stat, Stats};
pub(super) use crate::test_support::times_said;
use crate::test_support::{Scene, pace_with, refused, said, scene};
use crate::world::*;

const LAW_FIRST: &str = "You feel as if you have gone against something fundamental.";
const CRAVING_FIRST: &str = "The ancient craving awakens in you.";
const NOURISHED: &str = "The flesh nourishes you.";
const EMPOWERED: &str = "The flesh empowers you.";

/// Food underfoot, nothing else about.
pub(super) fn pantry() -> Scene {
    scene("#######\n#@....#\n#######").level("ambient = [200, 200, 200, 0]")
}

pub(super) fn world_of(pantry: &Scene, who: &str) -> World {
    let mut w = pantry.clone().character(who).seed(7).world();
    w.edit_player().stats = Stats::new(PerStat::splat(12), PerStat::splat(40));
    w.player_mut().rare_mut().alignment = Some(Score::new(0));
    w
}

pub(super) fn ratfolk() -> World {
    world_of(&pantry(), "ratfolk,thief")
}

/// The craving an elf's: a ratfolk or a human craves nothing.
fn uncraved() -> Scene {
    pantry().edit("rules/craving", "race = \"ratfolk\"", "race = \"elf\"")
}

/// A ratfolk who craves nothing ([`uncraved`]): the control whose marks are everything but the
/// craving's (a vomit costs Toughness marks, `stats.toml`).
pub(super) fn uncraving() -> World {
    world_of(&uncraved(), "ratfolk,thief")
}

pub(super) fn human() -> World {
    world_of(&pantry(), "human,thief")
}

/// Lays a fresh corpse of `creature` on the player's cell and eats it, with room for it.
pub(super) fn eat(w: &mut World, creature: &str) {
    let corpse = (w.content().object_id(&format!("{creature}_corpse"))).expect("a corpse");
    let here = w.player_pos();
    let now = w.time();
    w.state
        .current_mut()
        .set_pile(here, vec![Stack::corpse(corpse, now)]);
    w.edit_player().rare().satiation = Some(crate::hunger::Satiation::new(1000));
    w.apply(&Action::Eat(Meal::Floor(0)));
}

pub(super) fn marks(w: &World) -> i32 {
    Stat::ALL
        .iter()
        .map(|&s| w.state.player().rare().stat_marks[s])
        .sum()
}

pub(super) fn holds(w: &World, id: &str) -> bool {
    w.state.player().rare().talents.has(id)
}

pub(super) fn score(w: &World, stat: Stat) -> u8 {
    w.state.player().stats.score(stat)
}

pub(super) fn alignment(w: &World) -> i32 {
    w.state.player().rare().alignment.expect("a score").value()
}

pub(super) fn set_eaten(w: &mut World, n: u32) {
    w.state.progress.laws.eaten = n;
}

#[test]
fn a_ratfolk_hears_the_craving_first_once_and_never_the_law() {
    let mut w = ratfolk();
    assert!(w.craves());
    eat(&mut w, "rat");
    assert!(
        said(&w).iter().all(|l| l != CRAVING_FIRST),
        "a rat is no thinking thing"
    );
    eat(&mut w, "kobold");
    eat(&mut w, "kobold");
    assert_eq!(w.laws_broken().eaten(), 2);
    assert_eq!(times_said(&w, CRAVING_FIRST), 1);
    assert_eq!(
        times_said(&w, LAW_FIRST),
        0,
        "the craving's line replaces the law's"
    );
}

#[test]
fn every_sapient_corpse_trains_one_mark_and_a_rat_none() {
    let (mut w, mut control) = (ratfolk(), uncraving());
    eat(&mut w, "rat");
    eat(&mut control, "rat");
    assert_eq!(
        marks(&w),
        marks(&control),
        "a rat's corpse gives no craving mark"
    );
    for n in 1..=5 {
        eat(&mut w, "kobold");
        eat(&mut control, "kobold");
        assert_eq!(
            marks(&w) - marks(&control),
            n,
            "one mark per sapient corpse"
        );
    }
}

/// Every row behind one who became a ratfolk comes at their next such meal, and only then.
#[test]
fn a_human_turned_ratfolk_gets_every_row_behind_them_at_the_next_meal() {
    let mut w = human();
    set_eaten(&mut w, 60);
    w.change_species(crate::content::Species::Race("ratfolk"));
    let rows = [
        "craving_nourished",
        "craving_empowered",
        "craving_unleashed",
    ];
    assert!(rows.iter().all(|r| !holds(&w, r)));
    eat(&mut w, "kobold");
    assert!(rows.iter().all(|r| holds(&w, r)));
    assert!(!holds(&w, "craving_throttled"));
    let at = |w: &World, text: &str| said(w).iter().position(|l| l == text);
    assert!(at(&w, NOURISHED).is_some() && at(&w, NOURISHED) < at(&w, EMPOWERED));
    let strength = score(&w, Stat::Strength);
    eat(&mut w, "kobold");
    assert_eq!(
        (times_said(&w, NOURISHED), times_said(&w, EMPOWERED)),
        (1, 1)
    );
    assert_eq!(score(&w, Stat::Strength), strength);
}

/// One who ate before hears the craving awaken as they become a ratfolk; one who never did, at
/// their first such meal.
#[test]
fn the_craving_awakens_at_the_change_in_one_who_ate_before() {
    for eaten in [0, 1] {
        let mut w = human();
        set_eaten(&mut w, eaten);
        w.change_species(crate::content::Species::Race("ratfolk"));
        assert_eq!(times_said(&w, CRAVING_FIRST), eaten as usize);
        eat(&mut w, "kobold");
        assert_eq!(times_said(&w, CRAVING_FIRST), 1);
    }
}

#[test]
fn a_human_is_untouched() {
    let mut w = human();
    let mut control = world_of(&uncraved(), "human,thief");
    assert!(!w.craves());
    // The first, and those that would cross two rows.
    for before in [0, 9, 24] {
        set_eaten(&mut w, before);
        set_eaten(&mut control, before);
        eat(&mut w, "kobold");
        eat(&mut control, "kobold");
    }
    assert_eq!(w.laws_broken().eaten(), 25);
    assert_eq!(times_said(&w, LAW_FIRST), 1);
    assert_eq!(times_said(&w, CRAVING_FIRST), 0);
    assert_eq!(marks(&w), marks(&control), "no craving mark");
    assert_eq!(said(&w), said(&control), "nothing else said");
    assert!(!holds(&w, "craving_nourished") && !holds(&w, "craving_empowered"));
    assert_eq!(times_said(&w, NOURISHED) + times_said(&w, EMPOWERED), 0);
    assert_eq!(alignment(&w), 0, "a kobold is no kin of a hostile human's");
    assert_eq!(w.hunger_percent(), pace_with(&w, 0));
    assert_eq!(w.craving_crossed(), None);
}

/// Every row but the last (which draws a gift, `craving_gifts_tests.rs`), one corpse short of it
/// and then across: its talent, its line, once, and a hunger the rows' own percents add up to.
#[test]
fn each_row_comes_once_at_its_exact_count() {
    let mut w = ratfolk();
    let content = w.content().clone();
    let rows = &content.craving().thresholds;
    for (crossed, row) in rows.iter().filter(|r| r.profane.is_none()).enumerate() {
        let id = &content.talents().get(row.talent).id;
        set_eaten(&mut w, row.eaten - 2);
        eat(&mut w, "kobold");
        assert!(!holds(&w, id), "{} is not {}", row.eaten - 1, row.eaten);
        eat(&mut w, "kobold");
        assert!(holds(&w, id), "{id} at {}", row.eaten);
        assert_eq!(w.craving_crossed(), Some(crossed + 1));
        let evil = alignment(&w);
        eat(&mut w, "kobold");
        assert_eq!(times_said(&w, &row.message), 1, "crossed once");
        assert_eq!(alignment(&w), evil, "the count alone moves nothing");
    }
}

#[test]
fn the_rows_add_up_in_the_body_and_in_the_hunger() {
    let mut w = ratfolk();
    let before = w.state.player().clone();
    let armour = |w: &World| {
        w.defence_of(w.state.player)
            .bonus(crate::combat::Category::Natural)
    };
    let (skin, mut pace) = (armour(&w), 0);
    for (count, more) in [
        (10, 10),
        (25, 10),
        (50, 10),
        (100, 10),
        (200, 10),
        (300, 10),
        (400, 20),
    ] {
        set_eaten(&mut w, count - 1);
        eat(&mut w, "kobold");
        pace += more;
        assert_eq!(w.hunger_percent(), pace_with(&w, pace), "at {count}");
    }
    assert_eq!(armour(&w), skin + 2, "natural armour");
    let after = w.state.player();
    assert!(after.max_hp() > before.max_hp());
    for stat in Stat::ALL {
        let (was, now) = (before.stats.score(stat), after.stats.score(stat));
        match stat {
            Stat::Strength | Stat::Dexterity | Stat::Toughness => assert!(now > was, "{stat:?}"),
            Stat::Intelligence | Stat::Presence => assert!(now < was, "{stat:?}"),
            _ => assert_eq!(now, was, "{stat:?}"),
        }
    }
}

#[test]
fn each_row_is_a_deed_toward_evil_diminishing() {
    let mut w = ratfolk();
    set_eaten(&mut w, 9);
    eat(&mut w, "kobold");
    assert_eq!(alignment(&w), -100, "the 10 row from 0: −100 in full");
    set_eaten(&mut w, 24);
    eat(&mut w, "kobold");
    // −100 with the lean, by the share of the way left: 900 of 1000.
    assert_eq!(alignment(&w), -190);
}

/// `w` after it has eaten `eaten` corpses and then a cambion (vomit 70), the corpse's draw
/// rigged to come out as `came` says of a twin who has eaten none (before the craving's row):
/// what that same draw does from where `w` stands.
fn eats_a_cambion_after(mut w: World, eaten: u32, came: fn(&World) -> bool) -> World {
    set_eaten(&mut w, eaten);
    crate::test_support::rig_trial(
        &mut w,
        |c| {
            let mut twin = c.clone();
            set_eaten(&mut twin, 0);
            eat(&mut twin, "cambion");
            came(&twin)
        },
        |_, came| came,
    );
    eat(&mut w, "cambion");
    w
}

/// The twin brought it back up.
fn vomited(w: &World) -> bool {
    times_said(w, "You vomit!") == 1
}

/// The twin kept it down and the corpse's harm sickened them.
fn sickened(w: &World) -> bool {
    times_said(w, "You vomit!") == 0 && w.state.player().effects.has(sickness(w))
}

fn sickness(w: &World) -> crate::content::StatusId {
    let sickness = w.content().hunger().sickness.as_deref();
    w.content()
        .status_id(sickness.expect("a sickness"))
        .expect("a status")
}

#[test]
fn before_the_row_a_cambion_comes_back_up_by_its_draw() {
    let w = eats_a_cambion_after(ratfolk(), 5, vomited);
    assert_eq!(times_said(&w, "You vomit!"), 1, "{:?}", said(&w));
    assert_eq!(w.laws_broken().eaten(), 6, "the count still moves");
}

#[test]
fn before_the_row_a_corpse_that_comes_back_up_gives_its_mark() {
    let w = eats_a_cambion_after(ratfolk(), 5, vomited);
    let control = eats_a_cambion_after(uncraving(), 5, vomited);
    assert_eq!(times_said(&w, "You vomit!"), 1, "it came back up");
    assert_eq!(marks(&w) - marks(&control), 1);
}

#[test]
fn from_ten_a_fresh_corpse_never_comes_back_up() {
    // The tenth itself included.
    let w = eats_a_cambion_after(ratfolk(), 9, vomited);
    assert_eq!(times_said(&w, "You vomit!"), 0, "{:?}", said(&w));
}

#[test]
fn from_ten_a_fresh_corpse_never_sickens() {
    let w = eats_a_cambion_after(ratfolk(), 9, sickened);
    assert!(!w.state.player().effects.has(sickness(&w)));
}

#[test]
fn from_ten_the_corpses_message_stays() {
    let w = eats_a_cambion_after(ratfolk(), 9, vomited);
    assert_eq!(times_said(&w, "Half of it was almost a man."), 1);
}

#[test]
fn a_humans_roll_stands() {
    let w = eats_a_cambion_after(human(), 30, vomited);
    assert_eq!(times_said(&w, "You vomit!"), 1);
}

#[test]
fn without_the_file_a_ratfolk_hears_the_law() {
    let mut w = uncraving();
    assert!(!w.craves());
    eat(&mut w, "kobold");
    assert_eq!(times_said(&w, LAW_FIRST), 1);
    assert_eq!(times_said(&w, CRAVING_FIRST), 0);
}

#[test]
fn the_rows_are_saved_and_dumped() {
    let mut w = ratfolk();
    set_eaten(&mut w, 9);
    eat(&mut w, "kobold");
    let json = serde_json::to_string(&w.state).expect("saved");
    let back: WorldState = serde_json::from_str(&json).expect("restored");
    assert_eq!(back.progress.laws, w.state.progress.laws);
    assert!(
        back.actors[&back.player]
            .rare()
            .talents
            .has("craving_nourished")
    );
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Progress);
    assert!(
        rows.contains(&"laws broken: ate 10 sapient, summoned 0 fiend; craving 1 threshold".into()),
        "{rows:?}"
    );
    let talents = crate::dump::layer_rows(&w, crate::dump::Layer::Talents);
    assert!(
        talents.contains(&"Nourished (craving)".into()),
        "{talents:?}"
    );
}

#[test]
fn the_loader_refuses_a_bad_craving() {
    refused(&[
        (
            "talents/craving_nourished",
            "kind = \"hunger_percent\", value = 10",
            "kind = \"hunger_percent\", value = -10",
            "softens hunger",
        ),
        (
            "rules/craving",
            "stance_floor = \"aggressive\"",
            "stance_floor = \"defensive\"",
            "stance_floor",
        ),
        ("rules/craving", "every = 100", "every = 0", "`every`"),
        (
            "rules/craving",
            "again.\"\nprofane = { rolls = 1, tiers = { lesser = 20, greater = 50, dire = 30 } }",
            "again.\"\nprofane = { rolls = 1, tiers = { lesser = 20, greater = 50, dire = 40 } }",
            "sum to 110",
        ),
        ("rules/craving", "scale = 150", "scale = 90", "at least 100"),
    ]);
}
