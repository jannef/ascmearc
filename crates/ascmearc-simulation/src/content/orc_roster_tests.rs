//! The orc tribe: their stance toward the tribes they raid, and their weapons.

use super::gear_roll_tests::{holds_what_takes_a_slot, rolls_no_weapon, wields_its_racial_weapon};
use crate::test_support::builtin;

/// Each orc with a racial weapon wields it when its line comes up (its draw rigged under the
/// line's chance) and not when it misses (a draw of it). How often that is, and how often a bowman
/// has bow and arrows, are balance probes (`cargo xtask balance --only gear_`).
#[test]
fn an_orc_wields_its_racial_weapon_when_its_line_comes_up() {
    let content = builtin();
    // The runt, the common orc, and those with a calling.
    assert!(content.drawn_by("orc", None).count() > 2);
    for orc in content.drawn_by("orc", None) {
        let id = &content.creature(orc).id;
        assert!(wields_its_racial_weapon(&content, orc), "{id}");
        assert!(holds_what_takes_a_slot(&content, orc), "{id}");
    }
}

#[test]
fn the_wargs_roll_no_weapon() {
    let content = builtin();
    for id in ["warg", "dire_warg"] {
        let warg = content.creature_id(id).expect(id);
        assert!(rolls_no_weapon(&content, warg), "{id}");
    }
}
