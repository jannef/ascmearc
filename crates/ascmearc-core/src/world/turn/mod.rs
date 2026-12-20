//! The run, the turn, and time (docs/dev/world.md, saves.md, rendering.md's perception).

pub(in crate::world) mod actor;
pub(in crate::world) mod actor_derived;
pub(in crate::world) mod actor_key;
pub(in crate::world) mod actor_rare;
pub(in crate::world) mod actors;
mod anchor;
mod dev;
mod eyes;
pub(in crate::world) mod focus;
pub(in crate::world) mod freeze;
mod glare;
pub(in crate::world) mod hash;
mod hearing;
pub(in crate::world) mod level;
pub(in crate::world) mod patrol;
mod perceive;
pub(in crate::world) mod phrase;
pub(in crate::world) mod record;
pub(in crate::world) mod rest;
mod room_index;
pub(in crate::world) mod run;
mod run_stairs;
mod schedule;
pub(in crate::world) mod stamp;
pub(in crate::world) mod stepwise;
pub(in crate::world) mod stored;
mod stored_rare;
pub(in crate::world) mod stride;
pub(in crate::world) mod terrain;
mod voice;
cfg_if! {
    if #[cfg(test)] {
        mod anchor_tests;
        mod cost_tests;
        mod crossing_tests;
        mod crowd_tests;
        mod focus_tests;
        mod freeze_tests;
        mod hearing_check_tests;
        mod hearing_tests;
        mod indoor_light_tests;
        pub(in crate::world) mod light_tests;
        mod memory_tests;
        mod moon_tests;
        mod npc_tests;
        mod numbers_tests;
        mod rest_close_tests;
        mod room_index_tests;
        mod run_stairs_tests;
        mod run_tests;
        mod senses_focus_tests;
        mod shield_slow_tests;
        mod speed_tests;
        mod stamina_tests;
        mod stored_tests;
        mod stride_tests;
        mod sun_tests;
        mod tests;
        mod pool_tests;
        mod record_tests;
        mod tier_tests;
        mod unarmed_die_tests;
        mod time_tests;
        mod voice_tests;
        mod weather_tests;
    }
}
