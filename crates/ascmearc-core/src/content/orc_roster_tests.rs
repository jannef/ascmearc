//! The orc tribe (#455): their stance toward the tribes they raid, and their weapons.

use super::gear_roll_tests::{holds_what_takes_a_slot, rolls_no_weapon, wields_its_racial_weapon};
use crate::test_support::builtin;

/// Every orc type, and whether it is a beast (the wargs).
const ORCS: &[(&str, bool)] = &[
    ("orc_runt", false),
    ("orc_warrior", false),
    ("orc_archer", false),
    ("warg", true),
    ("orc_raider", false),
    ("orc_shaman", false),
    ("orc_berserker", false),
    ("orc_veteran", false),
    ("orc_bowman", false),
    ("orc_war_chief", false),
    ("dire_warg", true),
    ("orc_high_shaman", false),
    ("orc_warlord", false),
];

/// Each orc with a racial weapon wields it when its line comes up (its draw rigged under the
/// line's chance) and not when it misses (a draw of it). How often that is, and how often a bowman has bow and arrows, are balance
/// probes (`cargo xtask balance --only gear_`).
#[test]
fn an_orc_wields_its_racial_weapon_when_its_line_comes_up() {
    let content = builtin();
    for &(id, beast) in ORCS.iter().filter(|(_, beast)| !beast) {
        let creature = content.creature_id(id).expect(id);
        assert!(
            wields_its_racial_weapon(&content, creature),
            "{id} (beast {beast})"
        );
    }
}

/// The wargs carry no weapon.
#[test]
fn the_wargs_roll_no_weapon() {
    let content = builtin();
    for &(id, _) in ORCS.iter().filter(|(_, beast)| *beast) {
        let creature = content.creature_id(id).expect(id);
        assert!(rolls_no_weapon(&content, creature), "{id}");
    }
}

/// What an orc rolls for a slot, it holds.
#[test]
fn an_orc_holds_what_it_rolls_for_a_slot() {
    let content = builtin();
    for &(id, _) in ORCS {
        let creature = content.creature_id(id).expect(id);
        assert!(holds_what_takes_a_slot(&content, creature), "{id}");
    }
}
