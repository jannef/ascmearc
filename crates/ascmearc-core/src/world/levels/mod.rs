//! Travel, levels, and the overworld (docs/dev/overworld.md, encounters.md, mapgen.md,
//! temperature.md, fire.md, webs.md).

mod blood_dev;
pub(in crate::world) mod chunk_cache;
mod commit;
pub(in crate::world) mod depart;
mod edge_exit;
mod edge_leave;
pub(in crate::world) mod encounter;
mod encounter_area;
pub(in crate::world) mod endless;
pub(in crate::world) mod enter;
mod evict;
pub(in crate::world) mod fire;
mod firewalk;
mod footing;
pub(in crate::world) mod forgotten;
mod goto_dev;
pub(in crate::world) mod ice;
pub(in crate::world) mod ice_curve;
mod layer_boss;
pub(in crate::world) mod pit;
mod place;
mod quick_leave;
mod reveal;
mod stair_followers;
pub(in crate::world) mod surface;
pub(in crate::world) mod swim;
pub(in crate::world) mod talk_past;
pub(in crate::world) mod travel;
mod travel_dev;
pub(in crate::world) mod web;
pub(in crate::world) mod worker;
mod wriggle;
cfg_if! {
    if #[cfg(test)] {
        mod beside_tests;
        mod blood_dev_tests;
        mod branch_tests;
        mod commit_tests;
        mod depart_tests;
        mod edge_exit_tests;
        mod edge_leave_tests;
        mod encounter_tests;
        mod endless_tests;
        mod escape_tests;
        mod everlasting_tests;
        mod evict_tests;
        mod fill_tests;
        mod fire_exposure_tests;
        mod fire_tests;
        mod forgotten_tests;
        mod firewalk_tests;
        mod footing_tests;
        mod gate_tests;
        mod goto_dev_tests;
        mod ground_tests;
        mod ice_load_tests;
        mod ice_tests;
        mod layer_boss_tests;
        mod overworld_tests;
        mod pit_tests;
        mod place_tests;
        mod quick_leave_tests;
        mod reveal_tests;
        mod room_temperature_tests;
        mod stair_followers_tests;
        mod surface_tests;
        mod swim_deep_tests;
        mod swim_drown_tests;
        mod swim_tests;
        mod tower_tests;
        mod way_out_tests;
        mod web_tests;
        mod worker_tests;
        mod wriggle_tests;
    }
}
