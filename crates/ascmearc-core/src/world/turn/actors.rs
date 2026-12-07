//! Every actor of the run, by id ([`Actors`], `WorldState::actors`), with an index of who is on
//! which level (#1507), on a chunked level in which chunk (`docs/design/continuous-world.md`
//! §7.1), and who is someone's ally (#3097): a run keeps the actors of every level it visited,
//! and the rules that ask who is on one level or in focus (each creature, each turn), or who a
//! master's allies are, read the index instead of all of them; and who carries which npc id
//! (#3254): a named character is found by its id ([`Actors::named`]), never by a search of the
//! whole map that would take the first of two.
//!
//! The actors are a slab, actor `id` at index `id.0` (#3262): ids are dense and never reused
//! (`WorldState::next_actor_id`), so a lookup is one bounds-checked index, and a walk in index
//! order is id order. Reading is [`Actors::get`] and the walks; what changes the actors goes
//! through the methods here, which keep the index. An actor's level changes only in
//! [`Actors::set_level`], its position on a chunked level only in [`Actors::set_pos`] (every
//! move goes through it), its ally only in [`Actors::set_ally`], and its npc id only in
//! [`Actors::set_npc`]. The index is derived: never saved or hashed (the actors serialize as a
//! map by id, the bytes a `BTreeMap` of them writes), rebuilt on load.

use crate::chunk::Chunk;
use crate::geom::Pos;
use crate::light::Area;
use crate::world::{Actor, ActorId, Ally, LevelState};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::iter::FusedIterator;
use std::ops::Index;

/// The ids on each chunk of a chunked level.
type ByChunk = BTreeMap<Chunk, BTreeSet<ActorId>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Actors {
    /// Actor `id` at index `id.0`, `None` where no actor has that id (not yet, or no longer):
    /// never ends in `None` ([`Actors::remove`] trims), so two stores of the same actors are
    /// equal.
    slots: Vec<Option<Actor>>,
    /// How many slots hold an actor.
    len: usize,
    /// The ids on each level, by the level's id (an actor in the retinue too: it keeps the
    /// level it left).
    by_level: BTreeMap<String, BTreeSet<ActorId>>,
    /// The ids on each chunk of each chunked level ([`Actors::chunk_level`]), by the level's id:
    /// a key for every chunked level, none for a dense one. Empty on a run of dense levels only,
    /// so a move there pays one test of emptiness (#3072).
    by_chunk: BTreeMap<String, ByChunk>,
    /// The ids of the actors who are someone's ally (`Actor::ally`), wherever they are: a
    /// master's allies are found among them, never in the whole map (#3097). An actor's ally
    /// changes only in [`Actors::set_ally`].
    allied: BTreeSet<ActorId>,
    /// The ids of the actors carrying each npc id (`Actor::npc`), by the npc id: one for a named
    /// character (the load and placement refuse a second: `World::from_state`,
    /// `travel::make_creature`), any number for an encounter party's voice
    /// (`Content::is_voice`). An actor's npc id changes only in [`Actors::set_npc`].
    by_npc: BTreeMap<String, BTreeSet<ActorId>>,
}

impl Index<&ActorId> for Actors {
    type Output = Actor;

    /// Actor `id`, which must be here.
    fn index(&self, id: &ActorId) -> &Actor {
        self.get(id).expect("no actor with this id")
    }
}

impl<'a> IntoIterator for &'a Actors {
    type Item = (&'a ActorId, &'a Actor);
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

/// Saved as a map of the actors by id, in id order: the bytes a `BTreeMap` of them writes.
impl Serialize for Actors {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.iter())
    }
}

impl<'de> Deserialize<'de> for Actors {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<ActorId, Actor>::deserialize(d)?;
        if let Some((id, actor)) = map.iter().find(|(id, a)| a.id != **id) {
            let msg = format!("actor {} is saved under id {id}", actor.id); // lang: error
            return Err(serde::de::Error::custom(msg));
        }
        Ok(Self::from_map(map))
    }
}

/// Every actor with its id, in id order ([`Actors::iter`]).
#[derive(Clone, Debug)]
pub struct Iter<'a> {
    slots: std::slice::Iter<'a, Option<Actor>>,
    /// How many actors are still to come.
    left: usize,
}

impl<'a> Iterator for Iter<'a> {
    type Item = (&'a ActorId, &'a Actor);

    fn next(&mut self) -> Option<Self::Item> {
        if self.left == 0 {
            return None;
        }
        let actor = self.slots.find_map(Option::as_ref)?;
        self.left -= 1;
        Some((&actor.id, actor))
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
        let actor = self.slots.rfind(|s| s.is_some())?.as_ref()?;
        self.left -= 1;
        Some((&actor.id, actor))
    }
}

impl ExactSizeIterator for Iter<'_> {}

impl FusedIterator for Iter<'_> {}

impl Actors {
    fn from_map(map: BTreeMap<ActorId, Actor>) -> Self {
        let len = map.len();
        let mut slots = Vec::new();
        for (id, actor) in map {
            let i = slot(id);
            slots.resize_with(i, || None);
            slots.push(Some(actor));
        }
        Self {
            by_level: index(&slots),
            allied: allied(&slots),
            by_npc: by_npc(&slots),
            slots,
            len,
            by_chunk: BTreeMap::new(),
        }
    }

    /// Actor `id`, if it is here: one index (#3262).
    #[inline]
    pub fn get(&self, id: &ActorId) -> Option<&Actor> {
        self.slots.get(slot(*id))?.as_ref()
    }

    /// Whether actor `id` is here.
    #[inline]
    pub fn contains_key(&self, id: &ActorId) -> bool {
        self.get(id).is_some()
    }

    /// How many actors there are.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Every actor with its id, in id order: as [`Actors::values`].
    pub fn iter(&self) -> Iter<'_> {
        Iter {
            slots: self.slots.iter(),
            left: self.len,
        }
    }

    /// Every actor's id, in id order: as [`Actors::values`].
    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &ActorId> + ExactSizeIterator + Clone {
        self.iter().map(|(id, _)| id)
    }

    /// Level `level` is chunked: its actors are indexed by chunk too, from now on (a world-sized
    /// level as it is made or loaded, `World::assemble`).
    pub(crate) fn chunk_level(&mut self, level: &str) {
        let chunks = chunk_index(&self.slots, level);
        self.by_chunk.insert(level.to_string(), chunks);
    }

    /// The actors on level `level`, in id order (the order of the whole map, filtered), an
    /// actor in the retinue among them.
    pub fn on_level<'a>(&'a self, level: &str) -> impl Iterator<Item = &'a Actor> + 'a {
        (self.by_level.get(level).into_iter().flatten()).map(|id| self.read(id))
    }

    /// Every actor of the run, in id order: only where an id or identity link, or the player's
    /// retinue, needs the whole map (§6.1); a rule about who is near reads
    /// [`Actors::in_focus`] or [`Actors::at_cell`].
    pub fn values(&self) -> impl DoubleEndedIterator<Item = &Actor> + ExactSizeIterator + Clone {
        self.iter().map(|(_, a)| a).inspect(|a| probe::read(a.id))
    }

    /// The ids of the actors on level `level` whose chunk is in `focus` (the level's
    /// [`LevelState::focus_bound`](crate::world::LevelState::focus_bound)), in id order: all of
    /// the level's ([`Actors::on_level`]) on a dense level or with no focus. Read it with
    /// [`Actors::of`]; the dense level's borrowed, so its readers pay nothing per actor.
    pub(crate) fn in_focus(&self, level: &str, focus: Option<Area>) -> Cow<'_, BTreeSet<ActorId>> {
        if let Some(focus) = focus
            && let Some(chunks) = self.by_chunk.get(level)
        {
            let (lo, hi) = (Chunk::of(focus.min), Chunk::of(focus.max));
            let all = (lo.y..=hi.y).flat_map(|y| (lo.x..=hi.x).map(move |x| Chunk::new(x, y)));
            let ids = all.filter_map(|c| chunks.get(&c));
            return Cow::Owned(ids.flatten().copied().collect());
        }
        match self.by_level.get(level) {
            Some(ids) => Cow::Borrowed(ids),
            None => Cow::Owned(BTreeSet::new()),
        }
    }

    /// The actors on level `level` in the chunk that holds `p`, in id order: on a dense level
    /// every one of the level's ([`Actors::on_level`]). Who stands on one cell is among them
    /// (`WorldState::actor_at`), in focus or frozen (§6.2).
    pub(crate) fn at_cell<'a>(
        &'a self,
        level: &str,
        p: Pos,
    ) -> impl Iterator<Item = &'a Actor> + 'a {
        // On a run of dense levels there are no chunks: one test, as `set_pos`.
        let ids = match self.by_chunk.get(level) {
            Some(chunks) => chunks.get(&Chunk::of(p)),
            None => self.by_level.get(level),
        };
        ids.into_iter().flatten().map(|id| self.read(id))
    }

    /// The ids of the actors on `level` whose chunk is loaded, in id order: what is seen or
    /// lights (`docs/design/continuous-world.md` §6.1); all of the level's
    /// ([`Actors::on_level`]) on a dense level, borrowed as [`Actors::in_focus`]'s.
    pub(crate) fn loaded(&self, level: &LevelState) -> Cow<'_, BTreeSet<ActorId>> {
        let id = level.record.id.as_str();
        if let Some(chunks) = self.by_chunk.get(id) {
            let ids = level.terrain.loaded().filter_map(|c| chunks.get(&c));
            return Cow::Owned(ids.flatten().copied().collect());
        }
        match self.by_level.get(id) {
            Some(ids) => Cow::Borrowed(ids),
            None => Cow::Owned(BTreeSet::new()),
        }
    }

    /// The actors of `ids` ([`Actors::in_focus`], [`Actors::loaded`]), in their order.
    pub fn of<'a>(&'a self, ids: &'a BTreeSet<ActorId>) -> impl Iterator<Item = &'a Actor> + 'a {
        ids.iter().map(|id| self.read(id))
    }

    /// Actor `id` of the index, handed to a reader (the probe's one door, [`probe`]).
    fn read(&self, id: &ActorId) -> &Actor {
        probe::read(*id);
        &self[id]
    }

    /// The key of actor `id` for keyed draws ([`Actor::key`]; `rng.rs`, "Actor keys"), or
    /// `#<id>` for one no longer here (a fallen actor's last draws).
    pub fn key(&self, id: ActorId) -> std::borrow::Cow<'_, str> {
        match self.get(&id) {
            Some(actor) => std::borrow::Cow::Borrowed(actor.key.as_str()),
            None => std::borrow::Cow::Owned(format!("#{}", id.0)),
        }
    }

    /// The actors who are someone's ally, wherever they are (the retinue among them), in id
    /// order: a master's allies are among them (`World::allies_of`).
    pub fn allied(&self) -> impl Iterator<Item = &Actor> {
        self.allied.iter().map(|id| self.read(id))
    }

    /// The named character `npc` (an npc id a level, a town, or a quest gives one actor), wherever
    /// it is in the run, read through the index alone: one actor a run, which the load and
    /// placement keep (`World::from_state`, `travel::make_creature`). Never asked of an
    /// encounter's voice, which many carry ([`Actors::voices`]).
    pub fn named(&self, npc: &str) -> Option<&Actor> {
        let ids = self.by_npc.get(npc)?;
        debug_assert!(ids.len() == 1, "npc `{npc}` is {} actors", ids.len());
        ids.first().map(|id| self.read(id))
    }

    /// Each npc id more than one actor carries, with their ids, in id order: none but an
    /// encounter's voices in a sound run (`World::from_state` refuses the rest).
    pub(crate) fn voices(&self) -> impl Iterator<Item = (&str, &BTreeSet<ActorId>)> {
        (self.by_npc.iter())
            .filter(|(_, ids)| ids.len() > 1)
            .map(|(npc, ids)| (npc.as_str(), ids))
    }

    /// Gives actor `id` npc id `npc` (`None`: none); returns the one it had.
    pub fn set_npc(&mut self, id: ActorId, npc: Option<String>) -> Option<String> {
        let actor = self.slots.get_mut(slot(id))?.as_mut()?;
        let old = std::mem::replace(&mut actor.npc, npc.clone());
        unname(&mut self.by_npc, id, old.as_deref());
        if let Some(npc) = npc {
            self.by_npc.entry(npc).or_default().insert(id);
        }
        old
    }

    /// Makes actor `id` the ally `ally` says (`None`: no one's); returns the ally it was.
    pub fn set_ally(&mut self, id: ActorId, ally: Option<Ally>) -> Option<Ally> {
        let actor = self.slots.get_mut(slot(id))?.as_mut()?;
        match ally.is_some() {
            true => self.allied.insert(id),
            false => self.allied.remove(&id),
        };
        std::mem::replace(&mut actor.ally, ally)
    }

    /// Actor `id`, to change. Never its level, nor its position: [`Actors::set_level`] and
    /// [`Actors::set_pos`] move it; nor its ally: [`Actors::set_ally`]; nor its npc id:
    /// [`Actors::set_npc`].
    #[inline]
    pub fn get_mut(&mut self, id: &ActorId) -> Option<&mut Actor> {
        self.slots.get_mut(slot(*id))?.as_mut()
    }

    /// Every actor, to change. Never their levels, positions, allies, or npc ids:
    /// [`Actors::set_level`], [`Actors::set_pos`], [`Actors::set_ally`], and
    /// [`Actors::set_npc`] change them.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Actor> {
        (self.slots.iter_mut().flatten()).inspect(|a| probe::read(a.id))
    }

    /// Adds actor `actor` under `id`, its own id, replacing any there; returns the one replaced.
    /// A new id is past every other ([`WorldState::next_actor_id`](crate::world::WorldState)),
    /// so the slab grows at its end.
    pub fn insert(&mut self, id: ActorId, actor: Actor) -> Option<Actor> {
        debug_assert_eq!(actor.id, id, "an actor is kept under its own id");
        let (level, pos) = (actor.level.clone(), actor.pos);
        match actor.ally.is_some() {
            true => self.allied.insert(id),
            false => self.allied.remove(&id),
        };
        if let Some(npc) = &actor.npc {
            self.by_npc.entry(npc.clone()).or_default().insert(id);
        }
        let i = slot(id);
        if i >= self.slots.len() {
            self.slots.resize_with(i + 1, || None);
        }
        let old = self.slots[i].replace(actor);
        if old.is_none() {
            self.len += 1;
        }
        if let Some(old) = &old {
            self.unindex(id, &old.level, old.pos);
            if Some(&old.npc) != self.slots[i].as_ref().map(|a| &a.npc) {
                unname(&mut self.by_npc, id, old.npc.as_deref());
            }
        }
        self.index_chunk(id, &level, pos);
        self.by_level.entry(level).or_default().insert(id);
        old
    }

    /// Takes actor `id` out of the run.
    pub fn remove(&mut self, id: &ActorId) -> Option<Actor> {
        let actor = self.slots.get_mut(slot(*id))?.take()?;
        self.len -= 1;
        self.trim();
        self.allied.remove(id);
        unname(&mut self.by_npc, *id, actor.npc.as_deref());
        self.unindex(*id, &actor.level, actor.pos);
        Some(actor)
    }

    /// Keeps only the actors `keep` says to.
    pub fn retain(&mut self, mut keep: impl FnMut(&ActorId, &mut Actor) -> bool) {
        for s in &mut self.slots {
            if let Some(a) = s
                && !keep(&{ a.id }, a)
            {
                *s = None;
                self.len -= 1;
            }
        }
        self.trim();
        self.by_level = index(&self.slots);
        self.allied = allied(&self.slots);
        self.by_npc = by_npc(&self.slots);
        for (level, chunks) in &mut self.by_chunk {
            *chunks = chunk_index(&self.slots, level);
        }
    }

    /// Drops the empty slots at the end, past the last actor.
    fn trim(&mut self) {
        while let Some(None) = self.slots.last() {
            self.slots.pop();
        }
    }

    /// Moves actor `id` to level `to` (where it stands stays: [`Actors::set_pos`] places it);
    /// returns the level it was on.
    pub fn set_level(&mut self, id: ActorId, to: &str) -> Option<String> {
        let actor = self.slots.get_mut(slot(id))?.as_mut()?;
        let pos = actor.pos;
        let from = std::mem::replace(&mut actor.level, to.to_string());
        self.unindex(id, &from, pos);
        self.index_chunk(id, to, pos);
        self.by_level.entry(to.to_string()).or_default().insert(id);
        Some(from)
    }

    /// Moves actor `id` to `to` on its level, and on a chunked level to `to`'s chunk in the
    /// index, at once (§7.2); returns where it stood. Every move of an actor in the rules is this.
    pub fn set_pos(&mut self, id: ActorId, to: Pos) -> Option<Pos> {
        let actor = self.slots.get_mut(slot(id))?.as_mut()?;
        let from = std::mem::replace(&mut actor.pos, to);
        // On a run of dense levels the index has no chunks to keep: one test, no lookup.
        if !self.by_chunk.is_empty() {
            self.rechunk(id, from, to);
        }
        Some(from)
    }

    /// Actor `id`, moved from `from` to `to`, changes chunk in the index if its level is
    /// chunked and the step crossed a chunk's line (reached only on a run with a chunked level:
    /// [`Actors::set_pos`] tests that first).
    fn rechunk(&mut self, id: ActorId, from: Pos, to: Pos) {
        let Some(Some(actor)) = self.slots.get(slot(id)) else {
            return;
        };
        let level = &actor.level;
        let (was, is) = (Chunk::of(from), Chunk::of(to));
        let Some(chunks) = self.by_chunk.get_mut(level).filter(|_| was != is) else {
            return;
        };
        unchunk(chunks, id, was);
        chunks.entry(is).or_default().insert(id);
    }

    /// Actor `id`, now on `level` at `pos`, in its chunk's ids if `level` is chunked.
    fn index_chunk(&mut self, id: ActorId, level: &str, pos: Pos) {
        if let Some(chunks) = self.by_chunk.get_mut(level) {
            chunks.entry(Chunk::of(pos)).or_default().insert(id);
        }
    }

    fn unindex(&mut self, id: ActorId, level: &str, pos: Pos) {
        if let Some(ids) = self.by_level.get_mut(level) {
            ids.remove(&id);
            if ids.is_empty() {
                self.by_level.remove(level);
            }
        }
        if let Some(chunks) = self.by_chunk.get_mut(level) {
            unchunk(chunks, id, Chunk::of(pos));
        }
    }

    /// Whether the index says what the actors' own levels, positions, allies, and npc ids say
    /// (`WorldState::check`, and after every action in debug builds).
    pub(in crate::world) fn indexed(&self) -> bool {
        self.len == self.slots.iter().flatten().count()
            && !matches!(self.slots.last(), Some(None))
            && (self.slots.iter().enumerate())
                .all(|(i, s)| s.as_ref().is_none_or(|a| slot(a.id) == i))
            && self.by_level == index(&self.slots)
            && self.allied == allied(&self.slots)
            && self.by_npc == by_npc(&self.slots)
            && (self.by_chunk.iter())
                .all(|(level, chunks)| *chunks == chunk_index(&self.slots, level))
    }
}

/// What the actor map hands its readers, watched by a test (`cfg(test)` only: elsewhere
/// [`probe::read`] is empty and inlined away). A test watches some ids ([`probe::watch`]) and
/// asks whether any reader was handed one of them ([`probe::touched`]): the continuous world's
/// rules read no actor outside their bound (`docs/design/continuous-world.md` §6.3, S4c).
pub(crate) mod probe {
    #[cfg(not(test))]
    #[inline(always)]
    pub(super) fn read(_: crate::world::ActorId) {}

    #[cfg(test)]
    pub(crate) use watched::{read, touched, watch};

    #[cfg(test)]
    mod watched {
        use crate::world::ActorId;
        use std::cell::RefCell;
        use std::collections::BTreeSet;

        thread_local! {
            /// The ids watched, and those of them handed to a reader since.
            static WATCHED: RefCell<Option<(BTreeSet<ActorId>, BTreeSet<ActorId>)>> =
                const { RefCell::new(None) };
        }

        pub(crate) fn read(id: ActorId) {
            WATCHED.with_borrow_mut(|w| {
                if let Some((watched, read)) = w
                    && watched.contains(&id)
                {
                    read.insert(id);
                }
            });
        }

        /// Watches `ids` on this thread from now on, forgetting what was read before.
        pub(crate) fn watch(ids: BTreeSet<ActorId>) {
            WATCHED.set(Some((ids, BTreeSet::new())));
        }

        /// How many of the watched ids a reader was handed since [`watch`].
        pub(crate) fn touched() -> usize {
            WATCHED.with_borrow(|w| w.as_ref().map_or(0, |(_, read)| read.len()))
        }
    }
}

/// Takes `id` out of chunk `c`'s ids (none left: the chunk's entry goes).
fn unchunk(chunks: &mut ByChunk, id: ActorId, c: Chunk) {
    if let Some(ids) = chunks.get_mut(&c) {
        ids.remove(&id);
        if ids.is_empty() {
            chunks.remove(&c);
        }
    }
}

/// The ids on each chunk of level `level`.
fn chunk_index(slots: &[Option<Actor>], level: &str) -> ByChunk {
    let mut chunks = ByChunk::new();
    for actor in slots.iter().flatten().filter(|a| a.level == level) {
        chunks
            .entry(Chunk::of(actor.pos))
            .or_default()
            .insert(actor.id);
    }
    chunks
}

/// The ids of the actors who are someone's ally.
fn allied(slots: &[Option<Actor>]) -> BTreeSet<ActorId> {
    (slots.iter().flatten())
        .filter(|a| a.ally.is_some())
        .map(|a| a.id)
        .collect()
}

/// The ids of the actors carrying each npc id.
fn by_npc(slots: &[Option<Actor>]) -> BTreeMap<String, BTreeSet<ActorId>> {
    let mut by_npc: BTreeMap<String, BTreeSet<ActorId>> = BTreeMap::new();
    for actor in slots.iter().flatten() {
        if let Some(npc) = &actor.npc {
            by_npc.entry(npc.clone()).or_default().insert(actor.id);
        }
    }
    by_npc
}

/// Takes `id` out of npc id `npc`'s ids (none left: the npc id's entry goes).
fn unname(by_npc: &mut BTreeMap<String, BTreeSet<ActorId>>, id: ActorId, npc: Option<&str>) {
    let Some(npc) = npc else {
        return;
    };
    if let Some(ids) = by_npc.get_mut(npc) {
        ids.remove(&id);
        if ids.is_empty() {
            by_npc.remove(npc);
        }
    }
}

/// The ids on each level.
fn index(slots: &[Option<Actor>]) -> BTreeMap<String, BTreeSet<ActorId>> {
    let mut by_level: BTreeMap<String, BTreeSet<ActorId>> = BTreeMap::new();
    for actor in slots.iter().flatten() {
        by_level
            .entry(actor.level.clone())
            .or_default()
            .insert(actor.id);
    }
    by_level
}

/// The index of actor `id`'s slot.
#[inline]
fn slot(id: ActorId) -> usize {
    id.0 as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::world::World;

    fn actors() -> Actors {
        let content = crate::test_support::builtin();
        World::new(content, "showcase", None)
            .expect("world")
            .state
            .actors
    }

    /// A level's actors are the whole map's on it, in the same order.
    fn agrees(actors: &Actors) {
        assert!(actors.indexed());
        for level in (actors.values())
            .map(|a| a.level.as_str())
            .chain(["nowhere"])
        {
            let indexed: Vec<ActorId> = actors.on_level(level).map(|a| a.id).collect();
            let scanned: Vec<ActorId> = (actors.values())
                .filter(|a| a.level == level)
                .map(|a| a.id)
                .collect();
            assert_eq!(indexed, scanned, "{level}");
        }
    }

    #[test]
    fn the_index_follows_every_change() {
        let mut actors = actors();
        assert!(actors.len() > 2, "the showcase has creatures");
        agrees(&actors);
        let ids: Vec<ActorId> = actors.keys().copied().collect();
        let from = actors.set_level(ids[1], "elsewhere").expect("an actor");
        assert_ne!(from, "elsewhere");
        agrees(&actors);
        assert_eq!(actors.on_level("elsewhere").count(), 1);
        let moved = actors.remove(&ids[1]).expect("there");
        agrees(&actors);
        assert_eq!(actors.on_level("elsewhere").count(), 0);
        let mut back = moved.clone();
        back.level = from;
        assert!(actors.insert(ids[1], back).is_none());
        agrees(&actors);
        // Replacing one with an actor of another level moves it in the index.
        assert!(actors.insert(ids[1], moved).is_some());
        agrees(&actors);
        assert_eq!(actors.on_level("elsewhere").count(), 1);
        actors.retain(|id, _| *id != ids[2]);
        agrees(&actors);
    }

    /// A named character is found by its npc id through every change (#3254).
    #[test]
    fn the_npc_index_follows_every_change() {
        let mut actors = actors();
        let ids: Vec<ActorId> = actors.keys().copied().collect();
        let named = |actors: &Actors| actors.named("someone").map(|a| a.id);
        assert_eq!(actors.set_npc(ids[1], Some("someone".into())), None);
        assert_eq!(named(&actors), Some(ids[1]));
        let gone = actors.remove(&ids[1]).expect("there");
        assert_eq!(named(&actors), None);
        actors.insert(ids[1], gone);
        assert_eq!(named(&actors), Some(ids[1]));
        assert!(actors.indexed());
        actors.retain(|id, _| *id != ids[1]);
        assert_eq!(named(&actors), None);
        assert!(actors.indexed());
    }

    /// Saved (and hashed) as a map of the actors by id alone, the bytes a `BTreeMap` of them
    /// writes (#3262), and loaded with its index.
    #[test]
    fn saves_the_map_alone() {
        let mut actors = actors();
        // A gap in the ids and a removed last one: neither shows in the bytes.
        let ids: Vec<ActorId> = actors.keys().copied().collect();
        actors.remove(&ids[1]);
        actors.remove(ids.last().expect("actors"));
        let map: BTreeMap<ActorId, Actor> =
            (actors.iter()).map(|(id, a)| (*id, a.clone())).collect();
        let json = serde_json::to_string(&actors).expect("serializes");
        assert_eq!(json, serde_json::to_string(&map).expect("serializes"));
        let loaded: Actors = serde_json::from_str(&json).expect("loads");
        assert_eq!(loaded, actors);
        agrees(&loaded);
    }

    /// One actor of the showcase, to be given any id.
    fn model() -> &'static Actor {
        static MODEL: std::sync::OnceLock<Actor> = std::sync::OnceLock::new();
        MODEL.get_or_init(|| actors().values().next().expect("an actor").clone())
    }

    #[derive(Clone, Debug)]
    enum Op {
        Insert(u32, bool),
        Remove(u32),
        Retain(u32),
    }

    fn op() -> impl proptest::strategy::Strategy<Value = Op> {
        use proptest::prelude::*;
        prop_oneof![
            3 => (0u32..48, any::<bool>()).prop_map(|(id, l)| Op::Insert(id, l)),
            2 => (0u32..48).prop_map(Op::Remove),
            1 => (1u32..5).prop_map(Op::Retain),
        ]
    }

    proptest::proptest! {
        /// The store answers every lookup, walk, and save as a `BTreeMap` of the same actors
        /// does, in the same order, through any inserts, replacements, and removals (#3262).
        #[test]
        fn behaves_as_a_map(ops in proptest::collection::vec(op(), 0..80)) {
            use proptest::prelude::*;
            let mut actors = Actors::default();
            let mut map: BTreeMap<ActorId, Actor> = BTreeMap::new();
            for op in ops {
                match op {
                    Op::Insert(n, elsewhere) => {
                        let (id, mut actor) = (ActorId(n), model().clone());
                        actor.id = id;
                        actor.key = format!("k{n}/{elsewhere}");
                        if elsewhere {
                            actor.level = "elsewhere".into();
                        }
                        prop_assert_eq!(actors.insert(id, actor.clone()), map.insert(id, actor));
                    }
                    Op::Remove(n) => {
                        prop_assert_eq!(actors.remove(&ActorId(n)), map.remove(&ActorId(n)));
                    }
                    Op::Retain(k) => {
                        actors.retain(|id, _| id.0 % k != 0);
                        map.retain(|id, _| id.0 % k != 0);
                    }
                }
                prop_assert_eq!(actors.len(), map.len());
                prop_assert_eq!(actors.is_empty(), map.is_empty());
                for n in 0..50 {
                    let id = ActorId(n);
                    prop_assert_eq!(actors.get(&id), map.get(&id));
                    prop_assert_eq!(actors.contains_key(&id), map.contains_key(&id));
                    prop_assert_eq!(actors.get_mut(&id).is_some(), map.contains_key(&id));
                }
                prop_assert!(actors.keys().eq(map.keys()));
                prop_assert!(actors.values().eq(map.values()));
                prop_assert!(actors.values().rev().eq(map.values().rev()));
                prop_assert!(actors.iter().eq(map.iter()));
                prop_assert_eq!(actors.values().len(), map.len());
                prop_assert!(actors.values_mut().map(|a| a.id).eq(map.keys().copied()));
                prop_assert!(actors.indexed());
            }
            let json = serde_json::to_string(&actors).expect("serializes");
            prop_assert_eq!(&json, &serde_json::to_string(&map).expect("serializes"));
            let loaded: Actors = serde_json::from_str(&json).expect("loads");
            prop_assert_eq!(loaded, actors);
        }
    }
}
