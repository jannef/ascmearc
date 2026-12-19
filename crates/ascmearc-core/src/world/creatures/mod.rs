//! Creatures (docs/dev/creatures.md, summoning.md, animated.md).

pub(in crate::world) mod ai;
mod animated;
pub(in crate::world) mod aura;
mod avert;
mod blink;
mod breath;
pub(in crate::world) mod court;
mod creature_burst;
mod creature_cast;
mod den;
mod first_sight;
mod gaze;
mod incorporeal;
pub(in crate::world) mod mimic;
pub(in crate::world) mod parley;
mod path;
mod rooted;
mod snatch;
pub(in crate::world) mod spawn;
mod spin;
pub(in crate::world) mod split;
pub(in crate::world) mod statue;
mod summon;
pub(in crate::world) mod summon_dev;
pub(in crate::world) mod swing;
pub(in crate::world) mod unseen;
cfg_if! {
    if #[cfg(test)] {
        mod ai_tests;
        mod animated_blade_tests;
        mod animated_dread_tests;
        mod animated_panoply_tests;
        mod animated_tests;
        mod aura_tests;
        mod beast_den_tests;
        mod bestiary_tests;
        mod breath_tests;
        mod court_tests;
        mod creature_burst_tests;
        mod creature_cast_tests;
        mod creature_flask_tests;
        mod creature_magic_tests;
        mod den_tests;
        mod dwell_tests;
        mod first_sight_tests;
        pub(in crate::world) mod fixture_factions;
        mod weightless_tests;
        mod gaze_tests;
        mod incorporeal_tests;
        mod mimic_tests;
        mod parley_tests;
        mod rooted_tests;
        mod spawn_tests;
        mod spin_tests;
        mod split_tests;
        mod statue_tests;
        mod summon_dev_tests;
        mod summon_tests;
        mod swing_tests;
        mod trait_quest_tests;
        mod unique_tests;
        mod unseen_light_tests;
        mod unseen_tests;
        mod variant_tests;
    }
}
