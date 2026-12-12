//! Every actor of the run, by id ([`Actors`], `WorldState::actors`), with an index of who is on
//! which level (#1507), on a chunked level in which chunk (`docs/design/continuous-world.md`
//! §7.1), and who is someone's ally (#3097): a run keeps the actors of every level it visited,
//! and the rules that ask who is on one level or in focus (each creature, each turn), or who a
//! master's allies are, read the index instead of all of them; and who carries which npc id
//! (#3254): a named character is found by its id ([`Actors::named`]), never by a search of the
//! whole map that would take the first of two.
//!
//! The actors themselves are kept in a [`Store`] (#3262): a lookup by id is cheap, and every
//! walk goes in id order. Reading is [`Actors::get`] and the walks; what changes the actors goes
//! through the methods here, which keep the index. An actor's level changes only in
//! [`Actors::set_level`], its position on a chunked level only in [`Actors::set_pos`] (every
//! move goes through it), its ally only in [`Actors::set_ally`], and its npc id only in
//! [`Actors::set_npc`]. The index is derived: never saved or hashed (the actors serialize as a
//! map by id, the bytes a `BTreeMap` of them writes), rebuilt on load. So are the ids in focus
//! kept for each chunked level as a turn begins ([`Actors::keep_focus`], `kept.rs`, #3267),
//! which the same methods keep in step, and the ids loaded ([`Actors::keep_loaded`], #3382).

use crate::chunk::Chunk;
use crate::geom::Pos;
use crate::ident::Ident;
use crate::light::Area;
use crate::world::{Actor, ActorId, ActorKey, Ally, LevelState};
pub(crate) use kept::Near;
use kept::{Kept, KeptSets, Of, Span};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Index;
use store::Store;

mod kept;
mod store;

/// The ids a run's actors can have: below this. Ids are never reused, and a run makes some tens of
/// thousands of actors (16,267 on a walk over 4,307 squares, #3326). The store's index holds a
/// place for every id up to the highest (`store.rs`), so a save is read only with ids below this:
/// an index of at most 64 MiB, where a damaged or crafted id near `u32::MAX` would ask for 16 GiB
/// before the state's own check against `WorldState::next_actor_id` could refuse it (#3283).
pub(crate) const MAX_IDS: u32 = 1 << 24;

/// The ids on each chunk of a chunked level.
type ByChunk = BTreeMap<Chunk, BTreeSet<ActorId>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Actors {
    /// The actors, by id.
    store: Store,
    /// The ids on each level, by the level's id (an actor in the retinue too: it keeps the
    /// level it left).
    by_level: BTreeMap<Ident, BTreeSet<ActorId>>,
    /// The ids on each chunk of each chunked level ([`Actors::chunk_level`]), by the level's id:
    /// a key for every chunked level, none for a dense one. Empty on a run of dense levels only,
    /// so a move there pays one test of emptiness (#3072).
    by_chunk: BTreeMap<Ident, ByChunk>,
    /// The ids of the actors who are someone's ally (`Actor::ally`), wherever they are: a
    /// master's allies are found among them, never in the whole map (#3097). An actor's ally
    /// changes only in [`Actors::set_ally`].
    allied: BTreeSet<ActorId>,
    /// The ids of the actors carrying each npc id (`Actor::npc`), by the npc id: one for a named
    /// character (the load and placement refuse a second: `World::from_state`,
    /// `travel::make_creature`), any number for an encounter party's voice
    /// (`Content::is_voice`). An actor's npc id changes only in [`Actors::set_npc`].
    by_npc: BTreeMap<Ident, BTreeSet<ActorId>>,
    /// The ids in focus and those loaded on each chunked level, kept as a turn begins
    /// ([`Actors::keep_focus`], [`Actors::keep_loaded`]): a chunk entered or left in `by_chunk`
    /// is entered or left here in the same call.
    kept: KeptSets,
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
        d.deserialize_map(ById).map(Self::from_store)
    }
}

/// Reads the actors by id straight into a [`Store`], one by one. A map of them built first and
/// freed once moved into the store left a large run's heap with tens of MB of holes between
/// what was read after it (#3292, `docs/dev/saves.md` "Memory after a load"). The actors are
/// written in id order, so the store holds them in the order the map gave.
struct ById;

impl<'de> Visitor<'de> for ById {
    type Value = Store;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a map of actors by id")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Store, A::Error> {
        let mut store = Store::default();
        while let Some((id, actor)) = map.next_entry::<ActorId, Actor>()? {
            if actor.id != id {
                let msg = format!("actor {} is saved under id {id}", actor.id); // lang: error
                return Err(serde::de::Error::custom(msg));
            }
            if id.0 >= MAX_IDS {
                let msg = format!("actor id {id} is beyond any run's"); // lang: error
                return Err(serde::de::Error::custom(msg));
            }
            store.insert(id, actor);
        }
        Ok(store)
    }
}

/// The key of an actor for keyed draws ([`Actors::key`]): its own, or `#<id>` for one no longer
/// here. Prints as its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyOf {
    Here(ActorKey),
    Gone(ActorId),
}

impl std::fmt::Display for KeyOf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Here(key) => key.fmt(f),
            Self::Gone(id) => write!(f, "#{}", id.0),
        }
    }
}

/// Every actor with its id, in id order ([`Actors::iter`]).
pub type Iter<'a> = std::iter::Map<store::Iter<'a>, fn(&'a Actor) -> (&'a ActorId, &'a Actor)>;

impl Actors {
    fn from_store(store: Store) -> Self {
        Self {
            by_level: index(&store),
            allied: allied(&store),
            by_npc: by_npc(&store),
            store,
            by_chunk: BTreeMap::new(),
            kept: KeptSets::default(),
        }
    }

    /// Actor `id`, if it is here.
    #[inline]
    pub fn get(&self, id: &ActorId) -> Option<&Actor> {
        self.store.get(*id)
    }

    /// Whether actor `id` is here.
    #[inline]
    pub fn contains_key(&self, id: &ActorId) -> bool {
        self.get(id).is_some()
    }

    /// How many actors there are.
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.store.len() == 0
    }

    /// Every actor with its id, in id order: as [`Actors::values`].
    pub fn iter(&self) -> Iter<'_> {
        self.store
            .iter()
            .map(with_id as fn(&Actor) -> (&ActorId, &Actor))
    }

    /// Every actor's id, in id order: as [`Actors::values`].
    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &ActorId> + ExactSizeIterator + Clone {
        self.iter().map(|(id, _)| id)
    }

    /// Level `level` is chunked: its actors are indexed by chunk too, from now on (a world-sized
    /// level as it is made or loaded, `World::assemble`).
    pub(crate) fn chunk_level(&mut self, level: &str) {
        let chunks = chunk_index(&self.store, level);
        self.by_chunk.insert(Ident::new(level), chunks);
        self.rekeep();
    }

    /// Keeps the ids of level `level` whose chunk is in `focus` (the level's
    /// [`LevelState::focus_bound`](crate::world::LevelState::focus_bound)), for
    /// [`Actors::in_focus`] to hand out while focus stays there; with no focus, or on a level
    /// not keyed by chunk, keeps none.
    pub(crate) fn keep_focus(&mut self, level: &str, focus: Option<Area>) {
        match (focus.map(Span::of), self.by_chunk.get(level)) {
            (Some(span), Some(chunks)) => {
                let of = Of::Span(span);
                if !self.kept.focus.get(level).is_some_and(|k| k.of == of) {
                    let kept = Kept::of(chunks, of);
                    self.kept.focus.insert(level.to_string(), kept);
                }
            }
            _ => {
                self.kept.focus.remove(level);
            }
        }
    }

    /// Keeps the ids of chunked level `level` whose chunk is among `loaded` (the level's loaded
    /// chunks now, in world-coordinate order), for [`Actors::loaded`] to hand out while the same
    /// chunks are loaded; on a level not keyed by chunk, keeps none.
    pub(crate) fn keep_loaded(&mut self, level: &str, loaded: impl Iterator<Item = Chunk>) {
        let Some(chunks) = self.by_chunk.get(level) else {
            self.kept.loaded.remove(level);
            return;
        };
        let of = Of::Loaded(loaded.collect());
        if !self.kept.loaded.get(level).is_some_and(|k| k.of == of) {
            let kept = Kept::of(chunks, of);
            self.kept.loaded.insert(level.to_string(), kept);
        }
    }

    /// Every kept set made again from the chunk index (after a change to the whole index).
    fn rekeep(&mut self) {
        let by_chunk = &self.by_chunk;
        for (level, kept) in self.kept.all_mut() {
            *kept = match by_chunk.get(level.as_str()) {
                Some(chunks) => kept.remade(chunks),
                None => kept.remade(&ByChunk::new()),
            };
        }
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
    /// [`Actors::of`]; the dense level's borrowed, so its readers pay nothing per actor, and so
    /// is a chunked level's kept set when `focus` covers the chunks kept ([`Actors::keep_focus`]).
    pub(crate) fn in_focus(&self, level: &str, focus: Option<Area>) -> Cow<'_, BTreeSet<ActorId>> {
        if let Some(focus) = focus
            && let Some(chunks) = self.by_chunk.get(level)
        {
            let of = Of::Span(Span::of(focus));
            if let Some(kept) = self.kept.focus.get(level)
                && kept.of == of
            {
                return Cow::Borrowed(&kept.ids);
            }
            return Cow::Owned(Kept::of(chunks, of).ids);
        }
        match self.by_level.get(level) {
            Some(ids) => Cow::Borrowed(ids),
            None => Cow::Owned(BTreeSet::new()),
        }
    }

    /// [`Actors::in_focus`] for a reader that wants only the chunks of `near`, which `focus`
    /// holds ([`WorldState::in_focus_near`](crate::world::WorldState)): the kept focus set,
    /// borrowed and read for `near`'s chunks alone ([`Actors::of_near`]), when it is `focus`'s;
    /// else the ids of `near`'s chunks, built as [`Actors::in_focus`] builds them. Either way
    /// [`Actors::of_near`] hands out the same actors in the same (id) order.
    pub(crate) fn in_focus_near(
        &self,
        level: &str,
        focus: Option<Area>,
        near: Option<Area>,
    ) -> Near<'_> {
        let (Some(focus), Some(near)) = (focus, near) else {
            return Near {
                ids: self.in_focus(level, near),
                within: None,
            };
        };
        let (span, within) = (Span::of(focus), Span::of(near));
        if let Some(kept) = self.kept.focus.get(level)
            && kept.of == Of::Span(span)
            && span.holds(within)
        {
            return Near {
                ids: Cow::Borrowed(&kept.ids),
                within: Some(within),
            };
        }
        Near {
            ids: self.in_focus(level, Some(near)),
            within: None,
        }
    }

    /// The actors of `near` ([`Actors::in_focus_near`]), in id order: of a kept set read for
    /// some of its chunks, those on them alone.
    pub(crate) fn of_near<'a>(
        &'a self,
        near: &'a Near<'_>,
    ) -> impl Iterator<Item = &'a Actor> + 'a {
        near.ids.iter().filter_map(move |id| {
            let actor = &self[id];
            let within = near.within.is_none_or(|w| w.covers(Chunk::of(actor.pos)));
            within.then(|| self.read(id))
        })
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
    /// ([`Actors::on_level`]) on a dense level, borrowed as [`Actors::in_focus`]'s, and so is a
    /// chunked level's kept set while the chunks it was kept for are those loaded
    /// ([`Actors::keep_loaded`]).
    pub(crate) fn loaded(&self, level: &LevelState) -> Cow<'_, BTreeSet<ActorId>> {
        let id = level.record.id.as_str();
        if let Some(chunks) = self.by_chunk.get(id) {
            if let Some(Kept {
                of: Of::Loaded(kept),
                ids,
            }) = self.kept.loaded.get(id)
                && level.terrain.loaded().eq(kept.iter().copied())
            {
                debug_assert_eq!(*ids, kept::gather(chunks, level.terrain.loaded()));
                return Cow::Borrowed(ids);
            }
            return Cow::Owned(kept::gather(chunks, level.terrain.loaded()));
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
    pub fn key(&self, id: ActorId) -> KeyOf {
        match self.get(&id) {
            Some(actor) => KeyOf::Here(actor.key),
            None => KeyOf::Gone(id),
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
    pub fn set_npc(&mut self, id: ActorId, npc: Option<Ident>) -> Option<Ident> {
        let actor = self.store.get_mut(id)?;
        let old = std::mem::replace(&mut actor.rare_mut().npc, npc);
        unname(&mut self.by_npc, id, old.as_deref());
        if let Some(npc) = npc {
            self.by_npc.entry(npc).or_default().insert(id);
        }
        old
    }

    /// Makes actor `id` the ally `ally` says (`None`: no one's); returns the ally it was.
    pub fn set_ally(&mut self, id: ActorId, ally: Option<Ally>) -> Option<Ally> {
        let actor = self.store.get_mut(id)?;
        match ally.is_some() {
            true => self.allied.insert(id),
            false => self.allied.remove(&id),
        };
        std::mem::replace(&mut actor.rare_mut().ally, ally)
    }

    /// Actor `id`, to change. Never its level, nor its position: [`Actors::set_level`] and
    /// [`Actors::set_pos`] move it; nor its ally: [`Actors::set_ally`]; nor its npc id:
    /// [`Actors::set_npc`].
    #[inline]
    pub fn get_mut(&mut self, id: &ActorId) -> Option<&mut Actor> {
        self.store.get_mut(*id)
    }

    /// Every actor, to change. Never their levels, positions, allies, or npc ids:
    /// [`Actors::set_level`], [`Actors::set_pos`], [`Actors::set_ally`], and
    /// [`Actors::set_npc`] change them.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Actor> {
        self.store.values_mut().inspect(|a| probe::read(a.id))
    }

    /// Adds actor `actor` under `id`, its own id, replacing any there; returns the one replaced.
    /// A new id is past every other ([`WorldState::next_actor_id`](crate::world::WorldState)),
    /// so the slab grows at its end.
    pub fn insert(&mut self, id: ActorId, actor: Actor) -> Option<Actor> {
        debug_assert_eq!(actor.id, id, "an actor is kept under its own id");
        let (level, pos) = (actor.level, actor.pos);
        match actor.rare().ally.is_some() {
            true => self.allied.insert(id),
            false => self.allied.remove(&id),
        };
        if let Some(npc) = &actor.rare().npc {
            self.by_npc.entry(*npc).or_default().insert(id);
        }
        let old = self.store.insert(id, actor);
        if let Some(old) = &old {
            self.unindex(id, &old.level, old.pos);
            if Some(&old.rare().npc) != self.store.get(id).map(|a| &a.rare().npc) {
                unname(&mut self.by_npc, id, old.rare().npc.as_deref());
            }
        }
        self.index_chunk(id, &level, pos);
        self.by_level.entry(level).or_default().insert(id);
        old
    }

    /// Takes actor `id` out of the run.
    pub fn remove(&mut self, id: &ActorId) -> Option<Actor> {
        let actor = self.store.remove(*id)?;
        self.allied.remove(id);
        unname(&mut self.by_npc, *id, actor.rare().npc.as_deref());
        self.unindex(*id, &actor.level, actor.pos);
        Some(actor)
    }

    /// Keeps only the actors `keep` says to.
    pub fn retain(&mut self, mut keep: impl FnMut(&ActorId, &mut Actor) -> bool) {
        let gone: Vec<ActorId> = (self.store.values_mut())
            .filter_map(|a| (!keep(&{ a.id }, a)).then_some(a.id))
            .collect();
        for id in gone {
            self.store.remove(id);
        }
        self.by_level = index(&self.store);
        self.allied = allied(&self.store);
        self.by_npc = by_npc(&self.store);
        for (level, chunks) in &mut self.by_chunk {
            *chunks = chunk_index(&self.store, level);
        }
        self.rekeep();
    }

    /// Moves actor `id` to level `to` (where it stands stays: [`Actors::set_pos`] places it);
    /// returns the level it was on.
    pub fn set_level(&mut self, id: ActorId, to: &str) -> Option<Ident> {
        let actor = self.store.get_mut(id)?;
        let pos = actor.pos;
        let to = Ident::new(to);
        let from = std::mem::replace(&mut actor.level, to);
        self.unindex(id, &from, pos);
        self.index_chunk(id, &to, pos);
        self.by_level.entry(to).or_default().insert(id);
        Some(from)
    }

    /// Moves actor `id` to `to` on its level, and on a chunked level to `to`'s chunk in the
    /// index, at once (§7.2); returns where it stood. Every move of an actor in the rules is this.
    pub fn set_pos(&mut self, id: ActorId, to: Pos) -> Option<Pos> {
        let actor = self.store.get_mut(id)?;
        let from = std::mem::replace(&mut actor.pos, to);
        // On a run of dense levels the index has no chunks to keep: one test, no lookup.
        if !self.by_chunk.is_empty() {
            self.rechunk(id, from, to);
        }
        Some(from)
    }

    /// [`Actors::set_pos`], and whether the move crossed a chunk's line on a chunked level:
    /// never on a dense one (`World::move_actor`, which asks a crossing whether it froze).
    pub(in crate::world) fn step(&mut self, id: ActorId, to: Pos) -> Option<(Pos, bool)> {
        let actor = self.store.get_mut(id)?;
        let from = std::mem::replace(&mut actor.pos, to);
        let crossed = !self.by_chunk.is_empty() && self.rechunk(id, from, to);
        Some((from, crossed))
    }

    /// Actor `id`, moved from `from` to `to`, changes chunk in the index if its level is
    /// chunked and the step crossed a chunk's line (reached only on a run with a chunked level:
    /// [`Actors::set_pos`] tests that first); whether it did.
    fn rechunk(&mut self, id: ActorId, from: Pos, to: Pos) -> bool {
        let Some(actor) = self.store.get(id) else {
            return false;
        };
        let level = actor.level.as_str();
        let (was, is) = (Chunk::of(from), Chunk::of(to));
        let Some(chunks) = self.by_chunk.get_mut(level).filter(|_| was != is) else {
            return false;
        };
        unchunk(chunks, id, was);
        chunks.entry(is).or_default().insert(id);
        self.kept.leave(level, was, id);
        self.kept.enter(level, is, id);
        true
    }

    /// Actor `id`, now on `level` at `pos`, in its chunk's ids if `level` is chunked.
    fn index_chunk(&mut self, id: ActorId, level: &str, pos: Pos) {
        if let Some(chunks) = self.by_chunk.get_mut(level) {
            chunks.entry(Chunk::of(pos)).or_default().insert(id);
            self.kept.enter(level, Chunk::of(pos), id);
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
            self.kept.leave(level, Chunk::of(pos), id);
        }
    }

    /// Whether the index says what the actors' own levels, positions, allies, and npc ids say,
    /// the kept sets in focus included (`WorldState::check`, and after every action in debug
    /// builds).
    pub(in crate::world) fn indexed(&self) -> bool {
        self.store.sound()
            && self.by_level == index(&self.store)
            && self.allied == allied(&self.store)
            && self.by_npc == by_npc(&self.store)
            && (self.by_chunk.iter())
                .all(|(level, chunks)| *chunks == chunk_index(&self.store, level))
            && (self.kept.all())
                .all(|(level, kept)| *kept == kept.remade(&chunk_index(&self.store, level)))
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

/// Actor `actor` with its id, as the walks over pairs hand it ([`Actors::iter`]).
fn with_id(actor: &Actor) -> (&ActorId, &Actor) {
    (&actor.id, actor)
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
fn chunk_index(store: &Store, level: &str) -> ByChunk {
    let mut chunks = ByChunk::new();
    for actor in store.iter().filter(|a| a.level == level) {
        chunks
            .entry(Chunk::of(actor.pos))
            .or_default()
            .insert(actor.id);
    }
    chunks
}

/// The ids of the actors who are someone's ally.
fn allied(store: &Store) -> BTreeSet<ActorId> {
    (store.iter())
        .filter(|a| a.rare().ally.is_some())
        .map(|a| a.id)
        .collect()
}

/// The ids of the actors carrying each npc id.
fn by_npc(store: &Store) -> BTreeMap<Ident, BTreeSet<ActorId>> {
    let mut by_npc: BTreeMap<Ident, BTreeSet<ActorId>> = BTreeMap::new();
    for actor in store.iter() {
        if let Some(npc) = actor.rare().npc {
            by_npc.entry(npc).or_default().insert(actor.id);
        }
    }
    by_npc
}

/// Takes `id` out of npc id `npc`'s ids (none left: the npc id's entry goes).
fn unname(by_npc: &mut BTreeMap<Ident, BTreeSet<ActorId>>, id: ActorId, npc: Option<&str>) {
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
fn index(store: &Store) -> BTreeMap<Ident, BTreeSet<ActorId>> {
    let mut by_level: BTreeMap<Ident, BTreeSet<ActorId>> = BTreeMap::new();
    for actor in store.iter() {
        by_level.entry(actor.level).or_default().insert(actor.id);
    }
    by_level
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

    /// An actor saved under an id not its own is refused (#3292: read straight into the store,
    /// each is checked as it is read).
    #[test]
    fn refuses_an_actor_under_another_id() {
        let mut actor = model().clone();
        actor.id = ActorId(7);
        let json = serde_json::to_string(&BTreeMap::from([(ActorId(3), actor)])).expect("json");
        let err = serde_json::from_str::<Actors>(&json).expect_err("refused");
        assert!(
            err.to_string().contains("actor #7 is saved under id #3"),
            "{err}"
        );
    }

    /// An actor saved under an id at or past [`MAX_IDS`] is refused as it is read, before the
    /// store's index is sized for it (#3283: an index of 4 bytes an id up to the highest).
    #[test]
    fn refuses_an_actor_id_beyond_any_runs() {
        let mut actor = model().clone();
        actor.id = ActorId(MAX_IDS);
        let bytes = postcard::to_allocvec(&BTreeMap::from([(actor.id, actor)])).expect("bytes");
        assert!(postcard::from_bytes::<Actors>(&bytes).is_err());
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
                        actor.key = format!("k{n}/{elsewhere}").into();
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
