//! The duergar (#518): their stance toward the others, and their weapons and ammunition.

use super::Stance;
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

#[test]
fn the_duergar_hunt_the_player_and_leave_their_old_foes_be() {
    let content = builtin();
    let stance = |a: &str, b: &str| {
        let id = |n: &str| content.creature_id(n).expect(n);
        content.stance(id(a), id(b))
    };
    for (a, b, want) in [
        ("duergar_slinger", "player", Stance::Hostile),
        ("duergar_crossbowman", "goblin", Stance::Neutral),
        ("duergar_veteran", "orc_warrior", Stance::Neutral),
        ("duergar_priest", "skeleton", Stance::Neutral),
        ("duergar_hulk", "hill_giant", Stance::Neutral),
        ("duergar_spider_rider", "troll", Stance::Neutral),
        ("duergar_thane", "dretch", Stance::Neutral),
        ("duergar_king", "duergar_miner", Stance::Neutral),
        ("duergar_mindbreaker", "cultist", Stance::Neutral),
        ("duergar_priest", "kobold", Stance::Neutral),
        ("duergar_veteran", "fire_salamander", Stance::Neutral),
        ("duergar_slinger", "duergar_trader", Stance::Neutral),
    ] {
        assert_eq!(stance(a, b), want, "{a} and {b}");
    }
}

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
