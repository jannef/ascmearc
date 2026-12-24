//! The ids in focus, and those loaded, on each chunked level, kept:
//! [`Actors::in_focus`](super::Actors) and [`Actors::loaded`](super::Actors) would otherwise
//! build a new set from the chunk index on every call, and each creature's action, the light,
//! and perception ask them many times a turn. A level's sets are made for its chunks as each
//! turn begins ([`Actors::keep_focus`](super::Actors::keep_focus) for one span of chunks,
//! [`Actors::keep_loaded`](super::Actors::keep_loaded) for the chunks loaded then) and kept in
//! step with the chunk index by the same methods that change it. A reader is handed a set only
//! when it asks for the chunks it was made for, so a focus moved, or a chunk loaded or stored,
//! since is never read stale, only built as before. A narrower ask in focus reads neither: it
//! merges the chunk index's own sets of its chunks ([`Near`]).
//!
//! Derived like the rest of the index: never saved or hashed, and no part of the actors'
//! equality (two runs with the same actors are equal whatever each has kept).

use super::ByChunk;
use crate::chunk::Chunk;
use crate::light::Area;
use crate::world::ActorId;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// The chunks from `lo` to `hi` (rows and columns, inclusive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Span {
    pub(super) lo: Chunk,
    pub(super) hi: Chunk,
}

impl Span {
    /// The chunks of the cells of `area`.
    pub(super) fn of(area: Area) -> Self {
        Self {
            lo: Chunk::of(area.min),
            hi: Chunk::of(area.max),
        }
    }

    /// Whether chunk `c` is among them.
    pub(super) fn covers(self, c: Chunk) -> bool {
        (self.lo.x..=self.hi.x).contains(&c.x) && (self.lo.y..=self.hi.y).contains(&c.y)
    }

    /// Its chunks, row by row.
    pub(super) fn chunks(self) -> impl Iterator<Item = Chunk> {
        let Self { lo, hi } = self;
        (lo.y..=hi.y).flat_map(move |y| (lo.x..=hi.x).map(move |x| Chunk::new(x, y)))
    }
}

/// The chunks a kept set is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Of {
    /// Focus's span of chunks.
    Span(Span),
    /// The chunks loaded, in world-coordinate order (`LevelGrid::loaded`'s).
    Loaded(Vec<Chunk>),
}

impl Of {
    fn covers(&self, c: Chunk) -> bool {
        match self {
            Self::Span(span) => span.covers(c),
            Self::Loaded(chunks) => chunks.binary_search(&c).is_ok(),
        }
    }
}

/// The ids on some chunks of one level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Kept {
    pub(super) of: Of,
    pub(super) ids: BTreeSet<ActorId>,
}

impl Kept {
    /// The ids of `chunks` on the chunks of `of`.
    pub(super) fn of(chunks: &ByChunk, of: Of) -> Self {
        let ids = match &of {
            Of::Span(span) => gather(chunks, span.chunks()),
            Of::Loaded(loaded) => gather(chunks, loaded.iter().copied()),
        };
        Self { of, ids }
    }

    /// The same chunks' ids made again from `chunks`.
    pub(super) fn remade(&self, chunks: &ByChunk) -> Self {
        Self::of(chunks, self.of.clone())
    }
}

/// The ids of `chunks` on each of `of`.
pub(super) fn gather(chunks: &ByChunk, of: impl Iterator<Item = Chunk>) -> BTreeSet<ActorId> {
    of.filter_map(|c| chunks.get(&c))
        .flatten()
        .copied()
        .collect()
}

/// The kept sets of each chunked level that has them, by the level's id.
#[derive(Clone, Debug, Default)]
pub(super) struct KeptSets {
    /// The ids in focus ([`Of::Span`]).
    pub(super) focus: BTreeMap<String, Kept>,
    /// The ids loaded ([`Of::Loaded`]).
    pub(super) loaded: BTreeMap<String, Kept>,
}

/// A cache: equal whatever is kept (module docs).
impl PartialEq for KeptSets {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for KeptSets {}

impl KeptSets {
    /// Every kept set, mutably.
    pub(super) fn all_mut(&mut self) -> impl Iterator<Item = (&String, &mut Kept)> {
        self.focus.iter_mut().chain(self.loaded.iter_mut())
    }

    /// Every kept set.
    pub(super) fn all(&self) -> impl Iterator<Item = (&String, &Kept)> {
        self.focus.iter().chain(self.loaded.iter())
    }

    /// Actor `id` is now in chunk `c` of level `level`.
    pub(super) fn enter(&mut self, level: &str, c: Chunk, id: ActorId) {
        for kept in [self.focus.get_mut(level), self.loaded.get_mut(level)]
            .into_iter()
            .flatten()
        {
            if kept.of.covers(c) {
                kept.ids.insert(id);
            }
        }
    }

    /// Actor `id` is no longer in chunk `c` of level `level`.
    pub(super) fn leave(&mut self, level: &str, c: Chunk, id: ActorId) {
        for kept in [self.focus.get_mut(level), self.loaded.get_mut(level)]
            .into_iter()
            .flatten()
        {
            if kept.of.covers(c) {
                kept.ids.remove(&id);
            }
        }
    }
}

/// Who is in focus near a cell ([`WorldState::in_focus_near`](crate::world::WorldState)): a set
/// of ids, or, on a chunked level, the chunk index's sets of the chunks asked for, read merged in
/// id order ([`Actors::of_near`](super::Actors::of_near)).
pub(crate) enum Near<'a> {
    Ids(Cow<'a, BTreeSet<ActorId>>),
    Chunks(Vec<&'a BTreeSet<ActorId>>),
}

impl Near<'_> {
    /// Its ids, in id order: an actor is in one chunk, so the chunks' sets never share one.
    pub(super) fn ids(&self) -> impl Iterator<Item = &ActorId> {
        let (set, mut chunks) = match self {
            Self::Ids(ids) => (Some(ids.iter()), Vec::new()),
            Self::Chunks(sets) => (None, (sets.iter()).map(|s| s.iter().peekable()).collect()),
        };
        set.into_iter().flatten().chain(std::iter::from_fn(move || {
            let next = (chunks.iter_mut().enumerate())
                .filter_map(|(i, it)| it.peek().map(|id| (*id, i)))
                .min()?;
            chunks[next.1].next()
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::Near;
    use crate::chunk::{CHUNK, Chunk};
    use crate::geom::Pos;
    use crate::light::Area;
    use crate::test_support::chunked_run;
    use crate::test_support::rat_at;
    use crate::world::ActorId;
    use crate::world::turn::focus_tests::anchor_at;
    use std::borrow::Cow;

    /// A look round within a reach reads the chunk index's sets of its chunks, never a set built
    /// for them, and hands out the actors such a built one holds, in the same order.
    #[test]
    fn a_look_round_reads_the_chunk_sets_and_hands_out_what_a_built_one_holds() {
        let loaded = [0, 1, 2].map(|x| Chunk::new(x, 0));
        let mut w = chunked_run(
            &[loaded.as_slice(), &[Chunk::new(1, 1)]].concat(),
            Pos::new(10, 10),
        );
        for p in [
            (5, 5),
            (CHUNK - 3, 60),
            (CHUNK + 5, 60),
            (CHUNK + 3, CHUNK + 3),
        ] {
            rat_at(&mut w, Pos::new(p.0, p.1));
        }
        rat_at(&mut w, Pos::new(2 * CHUNK + 60, 60));
        anchor_at(&mut w, Chunk::new(1, 0));
        w.state.keep_focus("world:0");
        let focus = w.state.current().focus_bound().expect("an anchor");
        let asks = [
            (Pos::new(CHUNK - 3, 60), 10),
            (Pos::new(CHUNK + 60, 60), 5),
            (Pos::new(CHUNK + 60, CHUNK - 2), 4),
            (Pos::new(2 * CHUNK + 60, 60), 1000),
            (Pos::new(10, 10), 0),
            (Pos::new(6 * CHUNK, 5), 3),
        ];
        for (p, reach) in asks {
            let near = w.state.in_focus_near("world:0", p, reach);
            let borrowed = matches!(near, Near::Chunks(_) | Near::Ids(Cow::Borrowed(_)));
            assert!(borrowed, "{p:?} ± {reach}");
            let read: Vec<ActorId> = w.state.actors.of_near(&near).map(|a| a.id).collect();
            let area = Area {
                min: Pos::new(focus.min.x.max(p.x - reach), focus.min.y.max(p.y - reach)),
                max: Pos::new(focus.max.x.min(p.x + reach), focus.max.y.min(p.y + reach)),
            };
            let built = w.state.actors.in_focus("world:0", Some(area));
            assert_eq!(
                read,
                built.iter().copied().collect::<Vec<_>>(),
                "{p:?} ± {reach}"
            );
        }
    }
}
