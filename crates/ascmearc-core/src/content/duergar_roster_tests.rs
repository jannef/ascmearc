//! The duergar (#518): their stance toward the others, and their weapons and ammunition.

use super::gear_roll_tests::{holds_what_takes_a_slot, rolls_no_weapon, wields_its_racial_weapon};
use crate::test_support::builtin;

/// The duergar who wield their racial weapons or shoot (the miners, warriors, and smiths of the
/// delf are `bestiary_tests`').
const ARMED: &[&str] = &[
    "duergar_slinger",
    "duergar_crossbowman",
    "duergar_veteran",
    "duergar_priest",
    "duergar_hulk",
    "duergar_spider_rider",
    "duergar_mindbreaker",
    "duergar_thane",
    "duergar_king",
];

/// Each armed duergar with a racial weapon wields it when its line comes up (its draw rigged
/// under the line's chance) and not when it misses (a draw of it). How often that is, and how often a shooter has its ammunition, are
/// balance probes (`cargo xtask balance --only gear_`).
#[test]
fn an_armed_duergar_wields_its_racial_weapon_when_its_line_comes_up() {
    let content = builtin();
    for &id in ARMED {
        let creature = content.creature_id(id).expect(id);
        if content.creature(creature).gear.racial_weapon.is_some() {
            assert!(wields_its_racial_weapon(&content, creature), "{id}");
        }
    }
}

/// One without a racial weapon fights bare.
#[test]
fn a_duergar_without_a_racial_weapon_rolls_no_weapon() {
    let content = builtin();
    for &id in ARMED {
        let creature = content.creature_id(id).expect(id);
        if content.creature(creature).gear.racial_weapon.is_none() {
            assert!(rolls_no_weapon(&content, creature), "{id}");
        }
    }
}

/// What a duergar rolls for a slot, it holds.
#[test]
fn a_duergar_holds_what_it_rolls_for_a_slot() {
    let content = builtin();
    for &id in ARMED {
        let creature = content.creature_id(id).expect(id);
        assert!(holds_what_takes_a_slot(&content, creature), "{id}");
    }
}
