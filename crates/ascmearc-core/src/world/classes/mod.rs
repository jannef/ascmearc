//! Classes and their abilities (docs/dev/character.md).

pub(in crate::world) mod ascetic;
mod charge;
pub(in crate::world) mod class;
mod class_ability;
mod consecrate;
mod defile;
mod defile_ground;
pub(in crate::world) mod holy_wrath;
pub(in crate::world) mod invest;
mod jack;
mod merchants_eye;
mod oath_paid;
mod onset;
mod rage;
pub(in crate::world) mod rite;
mod smite;
pub(in crate::world) mod stipend;
pub(in crate::world) mod thief;
pub(in crate::world) mod war_cry;
mod witch;
cfg_if! {
    if #[cfg(test)] {
        mod ascetic_tests;
        mod charge_tests;
        pub(in crate::world) mod class_active_tests;
        mod class_pool_tests;
        mod class_rogue_tests;
        mod lurk_passive_tests;
        mod class_tests;
        mod consecrate_tests;
        mod defile_ground_tests;
        mod holy_wrath_tests;
        mod invest_tests;
        mod lay_on_hands_tests;
        mod merchants_eye_tests;
        pub(in crate::world) mod oath_paid_tests;
        mod rage_tests;
        mod rite_tests;
        mod rite_town_tests;
        mod smite_tests;
        mod smite_wrath_tests;
        mod stipend_tests;
        pub(in crate::world) mod war_cry_tests;
        mod witch_tests;
    }
}
