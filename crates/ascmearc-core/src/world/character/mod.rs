//! The character: creation, progression, stats (docs/dev/character-creation.md, background.md,
//! progression.md, experience.md, stats.md, skills.md, alignment.md, resources.md).

pub(in crate::world) mod alignment;
mod background;
mod cold_blood;
mod craving;
pub(in crate::world) mod creation;
mod credit;
mod element_gifts;
pub(in crate::world) mod experience;
mod flavour;
pub(in crate::world) mod gifts;
mod heirloom;
pub(crate) mod laws;
mod lucky;
mod oath;
mod polymorph;
mod profane;
mod profane_taken;
mod racial;
pub(in crate::world) mod resource;
mod sign_picks;
pub(in crate::world) mod skill_roll;
pub(in crate::world) mod stars;
pub(in crate::world) mod stat_deeds;
pub(in crate::world) mod stat_training;
pub(in crate::world) mod talent;
mod train;
mod vigour;
cfg_if! {
    if #[cfg(test)] {
        mod alignment_tests;
        mod body_talent_tests;
        mod character_tests;
        mod cold_blood_tests;
        mod craving_gifts_tests;
        mod craving_rows_tests;
        mod craving_surrender_tests;
        mod craving_tests;
        mod credit_tests;
        mod creation_tests;
        mod damage_talent_tests;
        mod element_gift_tests;
        mod experience_tests;
        mod flavour_tests;
        mod gifts_tests;
        mod heirloom_tests;
        mod land_talent_tests;
        mod laws_tests;
        mod lucky_tests;
        mod mana_talent_tests;
        mod oath_tests;
        mod polymorph_tests;
        mod race_growth_tests;
        mod race_tests;
        mod racial_magic_tests;
        mod racial_tests;
        mod racial_way_tests;
        mod resource_talent_tests;
        mod resource_tests;
        mod sign_pick_tests;
        mod skill_roll_tests;
        mod skills_tests;
        mod spell_talent_tests;
        mod stars_roc_tests;
        mod stars_tests;
        mod stat_deeds_tests;
        mod stat_paths_tests;
        mod stat_training_tests;
        mod stats_tests;
        mod talent_arms_tests;
        mod talent_tests;
        mod talent_wits_tests;
        mod waste_not_tests;
        mod weapon_roll_tests;
    }
}
