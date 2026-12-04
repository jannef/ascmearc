//! A softer fall (Dodging, #2829; `world/skills/fall.rs`): Dodging takes a point off a fall into
//! a pit at 15, another at 65, and one more every 50 past it, never below 1. The roll is the
//! fall's own: a twin without the skill, on the same stream, falls as hard before the cut. The
//! collapsing floor's half is in `world/fixtures/collapse_tests.rs`.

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

/// What a pit sprung under the player takes off them on streams `0..streams`, at Dodging
/// `dodging` (untrained at `None`).
fn pit_losses(dodging: Option<i32>, streams: u64) -> Vec<i32> {
    let fresh = world();
    let content = fresh.content().clone();
    let pit = content.trap_id("pit").expect("pit");
    let skill = content.skill_id("dodging").expect("dodging");
    (0..streams)
        .map(|s| {
            let mut w = fresh.clone();
            w.state.seed = s;
            if let Some(value) = dodging {
                w.player_mut().skills.add(skill, value);
            }
            let (player, here) = (w.player_id(), w.state.player().pos);
            let trap = crate::content::Trap::new(pit, content.trap(pit), false, None);
            w.state.current_mut().traps.insert(here, trap);
            let before = w.state.player().hp;
            w.spring_trap(here, player, &mut Vec::new());
            before - w.state.player().hp
        })
        .collect()
}

#[test]
fn dodging_takes_points_off_a_pit_fall_never_below_one() {
    let base = pit_losses(None, 80);
    assert!(base.iter().all(|l| (4..=24).contains(l)), "4d6: {base:?}");
    for (dodging, cut) in [
        (0, 0),
        (14, 0),
        (15, 1),
        (64, 1),
        (65, 2),
        (114, 2),
        (115, 3),
        (165, 4),
        (999, 20),
    ] {
        let expected: Vec<i32> = base.iter().map(|&l| (l - cut).max(1)).collect();
        assert_eq!(pit_losses(Some(dodging), 80), expected, "Dodging {dodging}");
    }
    // At the top, most falls are cut to the 1 they never go below.
    assert!(pit_losses(Some(999), 80).iter().all(|&l| l >= 1));
    assert!(base.iter().any(|&l| l <= 21), "some fall cut to 1");
}
