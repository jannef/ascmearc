//! Skill uses (docs/dev/skills.md, searching.md, stealing.md, hearing.md).

mod appraise;
mod disarm;
mod fall;
mod feint;
pub(in crate::world) mod forage;
pub(in crate::world) mod gather;
mod intimidate;
mod knowledge;
mod listen;
mod lockpick;
pub(in crate::world) mod mark;
pub(in crate::world) mod search;
mod sidestep;
mod song;
mod steal;
mod trapwise;
mod wedge;
cfg_if! {
    if #[cfg(test)] {
        mod appraise_tests;
        mod disarm_tests;
        mod fall_tests;
        mod feint_tests;
        mod forage_tests;
        mod gather_tests;
        pub(in crate::world) mod intimidate_tests;
        mod knowledge_tests;
        mod lockpick_tests;
        mod mark_tests;
        mod lullaby_tests;
        mod music_tests;
        mod search_tests;
        mod sidestep_tests;
        mod song_tests;
        mod steal_tests;
        mod theft_tests;
        mod trapwise_tests;
        mod wedge_tests;
    }
}
