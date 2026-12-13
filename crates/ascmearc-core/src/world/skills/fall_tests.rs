//! A softer fall (Dodging, #2829; `world/skills/fall.rs`): Dodging's `fall` effect comes off a
//! fall into a pit, never below 1. The roll is the fall's own: a twin without the skill, on the
//! same stream, falls as hard before the cut. The collapsing floor's half is in
//! `world/fixtures/collapse_tests.rs`.

use crate::content::ContentFiles;
use crate::world::*;

/// Builtin content, a lit hall at danger 30 (the pit's `4d6` rung), the player of 1000 hit
/// points without a character (no talents).
fn world() -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_fall.toml",
        "name = \"Test\"\nambient = [200, 200, 200, 0]\n\
         danger = 30\npopulation = [\"kobold\"]\nspawn = { chance = 0 }\n\
         map = '''\n#####\n#@..#\n#####\n'''\n\
         [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
    );
    files.insert(
        "scenarios/test_fall.toml",
        "name = \"T\"\nstart_level = \"test_fall\"\nhp = 1000\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_fall", None).expect("world")
}

/// The pit sprung under the player of `w` at Dodging `dodging` (untrained at `None`): what it
/// takes off them.
fn pit_loss(w: &mut World, dodging: Option<i32>) -> i32 {
    let content = w.content().clone();
    let pit = content.trap_id("pit").expect("pit");
    if let Some(value) = dodging {
        let skill = content.skill_id("dodging").expect("dodging");
        w.edit_player().skills.add(skill, value);
    }
    let (player, here) = (w.player_id(), w.state.player().pos);
    let trap = crate::content::Trap::new(pit, content.trap(pit), false, None);
    w.state.current_mut().traps.insert(here, trap);
    let before = w.state.player().hp;
    w.spring_trap(here, player, &mut Vec::new());
    before - w.state.player().hp
}

/// What a pit rigged to roll `roll` (the run seed under which an untrained twin loses that much)
/// takes off a player of Dodging `dodging`, and Dodging's fall effect (`Effect::Fall`) there,
/// read from the content.
fn fall_with_dodging(roll: i32, dodging: i32) -> (i32, i32) {
    let mut w = world();
    crate::test_support::rig_trial(&mut w, |w| pit_loss(w, None), |_, loss| loss == roll);
    let skill = w.content().skill_id("dodging").expect("dodging");
    let mut cut = w.clone();
    cut.edit_player().skills.add(skill, dodging);
    let cut = (cut.state.player()).skill_effect(cut.content(), crate::skills::Effect::Fall);
    (pit_loss(&mut w, Some(dodging)), cut)
}

#[test]
fn dodging_takes_its_fall_effect_off_a_pit_fall() {
    // The pit's 4d6 rolled 12; Dodging 65's cut off it.
    let (lost, cut) = fall_with_dodging(12, 65);
    assert!(
        cut > 0 && 12 - cut > 1,
        "a cut that leaves more than 1: {cut}"
    );
    assert_eq!(lost, 12 - cut);
}

#[test]
fn dodging_never_takes_a_pit_fall_below_one() {
    // A roll of 5 under the top of Dodging (255: a cut of 5).
    let (lost, cut) = fall_with_dodging(5, 255);
    assert!(cut >= 5, "a cut as big as the roll: {cut}");
    assert_eq!(lost, 1);
}
