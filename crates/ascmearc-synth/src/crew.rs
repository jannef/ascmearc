//! Who renders a player's voices (docs/dev/music.md "Rendered ahead"): the player keeps its
//! places in **groups**, a fixed share of them each, and between two notes' samples hands a
//! [`Crew`] the span to render in every group. The player itself lets notes in, lets voices
//! go, and sums: it adds each place's samples of the span **in the order the voices started**,
//! the very additions one group makes, so a piece is the same bits whatever the number of
//! groups and whoever renders them.
//!
//! - [`InTurn`] renders the groups one after another on the caller's thread: what every
//!   player does unless it is given another crew (the offline rendering, the web's worklet,
//!   and a stream rendered on the audio thread).
//! - A crew of threads (`ascmearc-music`'s `Band`) sends each group to a thread of its own and
//!   waits for them all. The synthesiser has no thread: a crew is anyone's who can render a
//!   group.

use std::ops::Range as Span;

use crate::player::Group;

/// A span of every group to render: its frames of the chunk that starts on the player's
/// sample `first`, the steal's fall, and whether pans are read as 0. Made by the player.
#[derive(Clone, Debug)]
pub struct Job {
    pub(crate) first: u64,
    pub(crate) span: Span<usize>,
    pub(crate) steal: u64,
    pub(crate) mono: bool,
}

/// Renders a player's groups over the tables `T` a piece's notes read: see the module's
/// documentation.
pub trait Crew<T> {
    /// How many groups it renders at once: a player made for it has as many (fewer if its
    /// pool has fewer places).
    fn groups(&self) -> usize;
    /// Renders `job` in every group ([`Group::render`]), and returns once every group is
    /// rendered and back in its place in `groups`: a group that is not back is a broken
    /// player.
    fn render(&mut self, tables: &T, groups: &mut [Option<Box<Group>>], job: &Job);
    /// The caller has rendered what it was asked for and the next span is a while off (a
    /// stream's block is done): a crew of threads lets them sleep rather than wait busily for
    /// it. Nothing for a crew with no thread.
    fn rest(&mut self) {}
}

/// The groups rendered one after another on the caller's thread: `InTurn(n)` makes a player
/// of `n` groups (the tests' way to take the groups' path with no thread), `InTurn(1)` (the
/// default) one group, which the player renders straight into its sums.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InTurn(pub usize);

impl Default for InTurn {
    fn default() -> InTurn {
        InTurn(1)
    }
}

impl<T: crate::Tables> Crew<T> for InTurn {
    fn groups(&self) -> usize {
        self.0.max(1)
    }

    fn render(&mut self, tables: &T, groups: &mut [Option<Box<Group>>], job: &Job) {
        for group in groups.iter_mut().flatten() {
            group.render(tables, job);
        }
    }
}
