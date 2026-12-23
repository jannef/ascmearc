//! Faith, prayer, and piety (docs/dev/character.md, magic.md): the one Pray, who answers
//! it, praying at an altar, the dark face's twists, and what the player's god thinks of them.

pub(in crate::world) mod altar;
pub(in crate::world) mod convert;
pub(in crate::world) mod dark_face;
mod gifts;
mod heresy;
pub(in crate::world) mod piety;
pub(in crate::world) mod pray;
pub(in crate::world) mod sacrifice;
mod standing;
mod temple;
pub(in crate::world) mod worship;
pub(in crate::world) mod wrath;
cfg_if! {
    if #[cfg(test)] {
        mod altar_tests;
        mod convert_tests;
        mod dark_face_tests;
        mod favour_tests;
        mod gifts_tests;
        mod heresy_tests;
        mod piety_tests;
        mod pray_tests;
        mod sacrifice_living_tests;
        mod sacrifice_tests;
        pub(in crate::world) mod test_chapel;
        mod worship_tests;
        mod wrath_tests;
    }
}
