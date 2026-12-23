//! The loader refuses a hand-made level whose ways out are not reached from where it is entered
//! (`level.rs::check_ways_out`).

use crate::test_support::scene;

/// Stairs down past a wall are refused; a door, locked or secret, is no wall.
#[test]
fn stairs_walled_off_are_refused_and_doors_are_no_wall() {
    let level = |map: &str| {
        scene(map)
            .legend('>', "terrain = \"stairs_down\"")
            .legend('L', "terrain = \"door_closed\", lock = \"pantry\"")
            .legend('S', "terrain = \"door_closed\", secret = true")
    };
    let said = level("#####\n#@#>#\n#####").refusal();
    assert!(said.contains("not reached"), "{said}");
    level("#######\n#@L.S>#\n#######").content();
}
