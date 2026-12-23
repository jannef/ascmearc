//! Weapon tiers: a material moves a weapon's cost within its bound, and the loader refuses a cost
//! outside the tier's band.

use crate::test_support::{CONTENT, refused};

#[test]
fn a_material_swings_the_cost_by_its_share_of_the_weight_within_the_bound() {
    let mut tiers = CONTENT.action_costs().weapon_tiers().clone();
    (tiers.material_share, tiers.material_bound) = (50, 20);
    let swings = [0, 60, 79, 100, 121, 140, 1000].map(|weight| tiers.swing(weight));
    assert_eq!(swings, [80, 80, 89, 100, 110, 120, 120]);
}

#[test]
fn a_base_weapon_outside_its_tiers_band_is_refused() {
    refused(&[(
        "objects",
        "attack_cost = 700",
        "attack_cost = 1000",
        "object `dagger`: `attack_cost = 1000` is outside the `quick` tier's band",
    )]);
}
