//! The duergar: their stance toward the others, and their weapons and ammunition.

use super::gear_roll_tests::{holds_what_takes_a_slot, rolls_no_weapon, wields_its_racial_weapon};
use crate::test_support::builtin;

/// Each duergar with a racial weapon wields it when its line comes up (its draw rigged under the
/// line's chance) and not when it misses (a draw of it), one without fights bare, and what each
/// rolls for a slot, it holds. How often a line comes up, and how often a shooter has its
/// ammunition, are balance probes (`cargo xtask balance --only gear_`).
#[test]
fn a_duergar_wields_its_racial_weapon_or_none() {
    let content = builtin();
    assert!(content.kinds_tagged("duergar").count() > 1);
    for duergar in content.kinds_tagged("duergar") {
        let def = content.creature(duergar);
        // A miner's other lines may give the same axe.
        if def.id == "duergar_miner" {
            continue;
        }
        let as_it_should = match def.gear.racial_weapon {
            Some(_) => wields_its_racial_weapon(&content, duergar),
            None => rolls_no_weapon(&content, duergar),
        };
        assert!(as_it_should, "{}", def.id);
        assert!(holds_what_takes_a_slot(&content, duergar), "{}", def.id);
    }
}
