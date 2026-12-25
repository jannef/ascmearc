//! What an outcome does for good (`world/fixtures/boons.rs`; the bargains are `bargain_tests.rs`):
//! a spring's gift, Unmade (a level gained again gives no choices), Forsaken (kept for life
//! through a save).

use crate::Pos;
use crate::action::Action;
use crate::content::OutcomeDef;
use crate::stats::Stat;
use crate::test_support::{scene, times_said};
use crate::world::World;

/// A room with an altar at (5, 2), the player beside it at (4, 3).
const ROOM: &str = "\
###########
#.........#
#....A....#
#...@.....#
#.........#
#.........#
###########
";

const ALTAR: Pos = Pos::new(5, 2);

/// The built-in content with [`ROOM`] (a neutral altar).
fn world() -> World {
    scene(ROOM)
        .level("ambient = [120, 120, 120, 0]\n[[room]]\neffect = \"altar\"\narea = [0, 0, 10, 6]")
        .legend('A', "terrain = \"altar\"")
        .start("character = { race = \"human\", class = \"warrior\" }")
        .world()
}

fn outcome(w: &World, id: &str) -> OutcomeDef {
    let tables = ["divine_wrath", "spring"].map(|t| w.content.outcomes().get(t).expect(t));
    (tables.iter().flat_map(|t| t.outcomes.iter()))
        .find(|o| o.id == id)
        .expect(id)
        .clone()
}

fn befall(w: &mut World, id: &str) {
    let outcome = outcome(w, id);
    w.befall(&outcome, ALTAR, &mut Vec::new());
    w.say_news();
}

fn scores(w: &World) -> (u32, u32) {
    let stats = w.state.player().stats;
    Stat::ALL.iter().fold((0, 0), |(s, p), &stat| {
        (
            s + u32::from(stats.score(stat)),
            p + u32::from(stats.potential(stat)),
        )
    })
}

fn talent_rows(w: &World) -> String {
    crate::dump::layer_rows(w, crate::dump::Layer::Talents).join("\n")
}

#[test]
fn gift_raises_a_stat_and_its_potential_for_good() {
    let mut w = world();
    let (score, potential) = scores(&w);
    befall(&mut w, "welling");
    assert!(times_said(&w, "Cold light runs through you with the water.") > 0);
    let (s, p) = scores(&w);
    assert!((1..=3).contains(&(s - score)), "{score} -> {s}");
    assert_eq!(s - score, p - potential);
}

#[test]
fn unmade_takes_a_level_back_and_the_level_regained_gives_no_choices() {
    let mut w = world();
    let factor = w.experience_factor();
    w.add_xp(w.content.experience().threshold_for(3, factor));
    w.apply(&Action::LevelUpAuto);
    assert_eq!(w.player_level(), 3);
    assert!(w.due().is_none());
    let (hp_base, mana_base) = (w.state.player().hp_base, w.state.player().mana_base);
    befall(&mut w, "unmade");
    assert!(times_said(&w, "Your past is torn from you.") > 0);
    assert!(times_said(&w, "You are level 2 again.") > 0);
    assert_eq!(w.player_level(), 2);
    assert_eq!(
        w.player_xp(),
        w.content.experience().threshold_for(2, factor)
    );
    let me = w.state.player();
    assert!(
        me.hp_base < hp_base,
        "the level's hit points are taken back"
    );
    assert!(me.hp <= me.max_hp() && me.hp >= 1);
    assert!(me.mana_base <= mana_base);
    // Gained again: the hit points come back, the choices do not.
    let need = w.content.experience().threshold_for(3, factor) - w.player_xp();
    w.add_xp(need);
    assert_eq!(w.player_level(), 3);
    assert_eq!(w.state.player().hp_base, hp_base);
    assert!(w.due().is_none(), "no second set of choices");
    // A save keeps the level lost.
    let loaded = World::from_state(w.content.clone(), w.state().clone()).expect("loaded");
    assert_eq!(loaded.state.player().rare().peak, 3);
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn unmade_at_level_one_takes_the_experience_toward_the_next() {
    let mut w = world();
    befall(&mut w, "unmade");
    assert!(times_said(&w, "Something gropes at your past, and finds none.") > 0);
    w.grant_xp(10);
    befall(&mut w, "unmade");
    assert_eq!(w.player_xp(), 0);
    assert_eq!(w.player_level(), 1);
}

#[test]
fn forsaken_marks_with_a_flaw_kept_through_a_save() {
    let mut w = world();
    befall(&mut w, "forsaken");
    assert!(times_said(&w, "You have been marked by your god's anger.") > 0);
    let me = w.state.player();
    assert_eq!(me.rare().boons.len(), 1);
    let flaw = me.rare().boons[0].id.clone();
    let book = w.content.talents();
    assert!(book.get(book.id(&flaw).expect("talent")).flaw);
    assert!(me.rare().talents.has(&flaw));
    assert!(
        talent_rows(&w).contains("(altar, flaw)"),
        "{}",
        talent_rows(&w)
    );
    // Restored, the granted talents are put back: the flaw with them.
    let loaded = World::from_state(w.content.clone(), w.state().clone()).expect("loaded");
    assert!(loaded.state.player().rare().talents.has(&flaw));
    assert_eq!(loaded.state_hash(), w.state_hash());
    // Every flaw held: nothing more to mark.
    let mut w = world();
    let flaws: Vec<String> = (w.content.talents().by_tree())
        .filter(|(_, d)| d.flaw)
        .map(|(_, d)| d.id.clone())
        .collect();
    for f in &flaws {
        w.player_takes(f, None);
    }
    befall(&mut w, "forsaken");
    assert!(times_said(&w, "Something marks you, and finds the mark already made.") > 0);
    assert!(w.state.player().rare().boons.is_empty());
}
