//! Doors, chests, traps, and special rooms (docs/dev/world.md, items.md).

mod boons;
mod chest;
pub(in crate::world) mod curse;
pub(in crate::world) mod dig;
mod door;
pub(in crate::world) mod drink;
pub(in crate::world) mod feature;
pub(in crate::world) mod graves;
pub(in crate::world) mod graveyard;
mod hoard;
mod knock;
pub(in crate::world) mod outcome;
pub(in crate::world) mod pray;
pub(in crate::world) mod rig;
pub(in crate::world) mod rooms;
pub(in crate::world) mod seal;
mod trap;
pub(in crate::world) mod treasury;
cfg_if! {
    if #[cfg(test)] {
        mod bargain_tests;
        mod bound_tests;
        mod chest_hall_tests;
        mod chest_tests;
        mod chest_trap_tests;
        mod curse_tests;
        mod dig_tests;
        mod door_tests;
        mod door_trap_tests;
        mod feature_tests;
        mod graveyard_tests;
        mod hidden_cave_tests;
        mod hoard_tests;
        mod knock_tests;
        mod outcome_tests;
        mod rig_tests;
        mod room_tests;
        mod seal_run_tests;
        mod seal_tests;
        mod spring_tests;
        mod trap_rung_tests;
        mod trap_tests;
        mod treasury_tests;
    }
}
