//! What the professions make (docs/dev/items.md): brews, ammunition, and gems cut and set.

pub(in crate::world) mod craft;
pub(in crate::world) mod craft_make;
pub(in crate::world) mod cut;
mod fletch;
pub(in crate::world) mod set;
cfg_if! {
    if #[cfg(test)] {
        mod brew_tests;
        mod craft_make_tests;
        mod craft_tests;
        mod cut_tests;
        mod fletch_tests;
        mod set_tests;
    }
}
