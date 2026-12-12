//! Decoration the state hash leaves out (`world/turn/hash.rs`): a field marked
//! `skip_serializing_if = "crate::unhashed::unhashed"` is skipped while
//! [`crate::world::WorldState::hash`] serializes the state, and only then: saves keep it, as a
//! save's format reads every field it wrote, in order (`docs/dev/saves.md`). Its own module, so
//! plain data outside the world (a [`crate::statue::Statue`]) can mark a field too.

use std::cell::Cell;

thread_local! {
    /// Whether the state is being serialized for [`crate::world::WorldState::hash`] on this
    /// thread.
    pub(crate) static HASHING: Cell<bool> = const { Cell::new(false) };
}

/// For `skip_serializing_if` on decoration the state hash leaves out (the graveyard's names,
/// `world/fixtures/graveyard.rs`; a level's gravestones, `world/fixtures/graves.rs`): skipped
/// while hashing, never in a save.
pub(crate) fn unhashed<T>(_: &T) -> bool {
    HASHING.with(Cell::get)
}
