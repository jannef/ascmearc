//! First-sight lines (`first_sight.rs`): said once a run per type, the first time one is seen,
//! and remembered in the save.

use crate::test_support::{replays_and_saves, run, scene, times_said};
use crate::world::*;

// A lit hall split by a door: the player, a pixie in sight, and a second pixie and a nymph
// beyond the door.
const HALL: &str = "
###############
#.@..p..#..pn.#
#.......+.....#
###############
";

fn world() -> World {
    scene(HALL)
        .legend('p', "creature = \"pixie\", faction = \"peaceful\"")
        .legend('n', "creature = \"nymph\", faction = \"peaceful\"")
        .world()
}

const PIXIE: &str = "A pixie. When it laughs, your pack is lighter.";
const NYMPH: &str = "A nymph. Lovely, and light-fingered; mind your pack.";

#[test]
fn a_dread_type_seen_is_named_once_a_run_and_the_save_remembers() {
    let said = |w: &World| [PIXIE, NYMPH].map(|line| times_said(w, line));
    let mut w = world();
    assert_eq!(said(&w), [0, 0], "said by the turn's perception");
    run(&mut w, "wait");
    assert_eq!(said(&w), [1, 0], "the nymph is behind the door");
    let walk = "wait*3 move:E*4 move:SE open:E move:E";
    let (w, loaded) = replays_and_saves(world(), walk);
    assert_eq!(said(&w), [1, 1], "not again for the second pixie");
    let sighted = &loaded.state.progress.sighted;
    assert!(sighted.iter().eq(["nymph", "pixie"]), "{sighted:?}");
}
