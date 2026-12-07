//! Freezing (stub).

use crate::chunk::Chunk;
use crate::world::World;

impl World {
    /// Stub.
    pub(in crate::world) fn freeze_chunk(&mut self, _id: &str, _c: Chunk) {}

    /// Stub.
    pub(in crate::world) fn thaw_chunk(&mut self, _id: &str, _c: Chunk) -> bool {
        false
    }

    /// Stub.
    pub(in crate::world) fn fire_across(&mut self, _thawed: &[Chunk]) {}
}
