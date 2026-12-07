//! The store under [`Actors`](super::Actors): every actor of the run by id, as a sparse set
//! (#3262). Ids are dense and never reused (`WorldState::next_actor_id`), so `index` maps an id
//! to its actor's place in `living` by one bounds-checked index; `living` holds the actors
//! packed, so a removed actor leaves only its 4-byte `index` entry behind. Every walk goes
//! through `index`, in id order.

use crate::world::{Actor, ActorId};
use std::iter::FusedIterator;

/// An `index` entry for an id with no actor: not yet, or no longer.
const GONE: u32 = u32::MAX;

#[derive(Clone, Debug, Default)]
pub(super) struct Store {
    /// The place in `living` of actor `id` at index `id.0`, or [`GONE`].
    index: Vec<u32>,
    /// The actors, packed, in no particular order (a removal moves the last into the gap).
    living: Vec<Actor>,
    /// The id of the actor at each place in `living`.
    ids: Vec<ActorId>,
}

/// Two stores are equal when they hold the same actors, whatever their places in `living`.
impl PartialEq for Store {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

impl Eq for Store {}

impl Store {
    /// Actor `id`, if it is here.
    #[inline]
    pub(super) fn get(&self, id: ActorId) -> Option<&Actor> {
        let at = *self.index.get(slot(id))?;
        self.living.get(at as usize)
    }

    /// Actor `id`, to change.
    #[inline]
    pub(super) fn get_mut(&mut self, id: ActorId) -> Option<&mut Actor> {
        let at = *self.index.get(slot(id))?;
        self.living.get_mut(at as usize)
    }

    /// How many actors there are.
    pub(super) fn len(&self) -> usize {
        self.living.len()
    }

    /// Every actor, in id order.
    pub(super) fn iter(&self) -> Iter<'_> {
        Iter {
            index: self.index.iter(),
            living: &self.living,
            left: self.living.len(),
        }
    }

    /// Every actor, to change, in id order.
    pub(super) fn values_mut(&mut self) -> impl Iterator<Item = &mut Actor> {
        let mut places: Vec<Option<&mut Actor>> = self.living.iter_mut().map(Some).collect();
        (self.index.iter().filter(|&&at| at != GONE))
            .map(move |&at| places[at as usize].take().expect("one id a place"))
    }

    /// Adds actor `actor` under `id`, replacing any there; returns the one replaced.
    pub(super) fn insert(&mut self, id: ActorId, actor: Actor) -> Option<Actor> {
        let i = slot(id);
        if i >= self.index.len() {
            self.index.resize(i + 1, GONE);
        }
        match self.index[i] {
            GONE => {
                self.index[i] = u32::try_from(self.living.len()).expect("fewer actors than ids");
                self.living.push(actor);
                self.ids.push(id);
                None
            }
            at => Some(std::mem::replace(&mut self.living[at as usize], actor)),
        }
    }

    /// Takes actor `id` out: the last actor moves into its place.
    pub(super) fn remove(&mut self, id: ActorId) -> Option<Actor> {
        let at = *self.index.get(slot(id))?;
        if at == GONE {
            return None;
        }
        self.index[slot(id)] = GONE;
        let actor = self.living.swap_remove(at as usize);
        self.ids.swap_remove(at as usize);
        if let Some(&moved) = self.ids.get(at as usize) {
            self.index[slot(moved)] = at;
        }
        Some(actor)
    }

    /// Whether `index`, `living`, and `ids` agree: each actor under its own id, once.
    pub(super) fn sound(&self) -> bool {
        self.ids.len() == self.living.len()
            && (self.ids.iter().zip(&self.living).enumerate()).all(|(at, (id, actor))| {
                actor.id == *id && self.index.get(slot(*id)) == Some(&(at as u32))
            })
            && self.index.iter().filter(|&&at| at != GONE).count() == self.living.len()
    }
}

/// The index of actor `id`'s entry.
#[inline]
fn slot(id: ActorId) -> usize {
    id.0 as usize
}

/// Every actor, in id order ([`Store::iter`]).
#[derive(Clone, Debug)]
pub struct Iter<'a> {
    index: std::slice::Iter<'a, u32>,
    living: &'a [Actor],
    /// How many actors are still to come.
    left: usize,
}

impl<'a> Iterator for Iter<'a> {
    type Item = &'a Actor;

    #[inline]
    fn next(&mut self) -> Option<&'a Actor> {
        if self.left == 0 {
            return None;
        }
        let at = *self.index.find(|&&at| at != GONE)?;
        self.left -= 1;
        Some(&self.living[at as usize])
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl DoubleEndedIterator for Iter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.left == 0 {
            return None;
        }
        let at = *self.index.rfind(|&&at| at != GONE)?;
        self.left -= 1;
        Some(&self.living[at as usize])
    }
}

impl ExactSizeIterator for Iter<'_> {}

impl FusedIterator for Iter<'_> {}
