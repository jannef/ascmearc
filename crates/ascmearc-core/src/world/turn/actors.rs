//! Every actor of the run, by id ([`Actors`], `WorldState::actors`), with an index of who is on
//! which level (#1507), on a chunked level in which chunk (`docs/design/continuous-world.md`
//! §7.1), and who is someone's ally (#3097): a run keeps the actors of every level it visited,
//! and the rules that ask who is on one level or in focus (each creature, each turn), or who a
//! master's allies are, read the index instead of all of them; and who carries which npc id
//! (#3254): a named character is found by its id ([`Actors::named`]), never by a search of the
//! whole map that would take the first of two.
//!
//! Reading is the map's own (`Deref`); what changes the map goes through the methods here,
//! which keep the index. An actor's level changes only in [`Actors::set_level`], its position
//! on a chunked level only in [`Actors::set_pos`] (every move goes through it), its ally
//! only in [`Actors::set_ally`], and its npc id only in [`Actors::set_npc`]. The index is
//! derived: never saved or hashed (the map serializes as before), rebuilt on load.

use crate::chunk::Chunk;
use crate::geom::Pos;
use crate::light::Area;
use crate::world::{Actor, ActorId, Ally, LevelState};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;

/// The ids on each chunk of a chunked level.
type ByChunk = BTreeMap<Chunk, BTreeSet<ActorId>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Actors {
    map: BTreeMap<ActorId, Actor>,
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

impl Deref for Actors {
    type Target = BTreeMap<ActorId, Actor>;

    fn deref(&self) -> &Self::Target {
        &self.map
    }
}

impl<'a> IntoIterator for &'a Actors {
    type Item = (&'a ActorId, &'a Actor);
    type IntoIter = std::collections::btree_map::Iter<'a, ActorId, Actor>;

    fn into_iter(self) -> Self::IntoIter {
        self.map.iter()
    }
}

impl Serialize for Actors {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.map.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Actors {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        BTreeMap::deserialize(d).map(Self::from_map)
    }
}

impl Actors {
    fn from_map(map: BTreeMap<ActorId, Actor>) -> Self {
        let by_level = index(&map);
        let allied = allied(&map);
        let by_npc = by_npc(&map);
        Self {
            map,
            by_level,
            by_chunk: BTreeMap::new(),
            allied,
            by_npc,
        }
    }

    /// Level `level` is chunked: its actors are indexed by chunk too, from now on (a world-sized
    /// level as it is made or loaded, `World::assemble`).
    pub(crate) fn chunk_level(&mut self, level: &str) {
        let chunks = chunk_index(&self.map, level);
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
        self.map.values().inspect(|a| probe::read(a.id))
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
        &self.map[id]
    }

    /// The key of actor `id` for keyed draws ([`Actor::key`]; `rng.rs`, "Actor keys"), or
    /// `#<id>` for one no longer here (a fallen actor's last draws).
    pub fn key(&self, id: ActorId) -> std::borrow::Cow<'_, str> {
        match self.map.get(&id) {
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
        let actor = self.map.get_mut(&id)?;
        let old = std::mem::replace(&mut actor.npc, npc.clone());
        unname(&mut self.by_npc, id, old.as_deref());
        if let Some(npc) = npc {
            self.by_npc.entry(npc).or_default().insert(id);
        }
        old
    }

    /// Makes actor `id` the ally `ally` says (`None`: no one's); returns the ally it was.
    pub fn set_ally(&mut self, id: ActorId, ally: Option<Ally>) -> Option<Ally> {
        let actor = self.map.get_mut(&id)?;
        match ally.is_some() {
            true => self.allied.insert(id),
            false => self.allied.remove(&id),
        };
        std::mem::replace(&mut actor.ally, ally)
    }

    /// Actor `id`, to change. Never its level, nor its position: [`Actors::set_level`] and
    /// [`Actors::set_pos`] move it; nor its ally: [`Actors::set_ally`]; nor its npc id:
    /// [`Actors::set_npc`].
    pub fn get_mut(&mut self, id: &ActorId) -> Option<&mut Actor> {
        self.map.get_mut(id)
    }

    /// Every actor, to change. Never their levels, positions, allies, or npc ids:
    /// [`Actors::set_level`], [`Actors::set_pos`], [`Actors::set_ally`], and
    /// [`Actors::set_npc`] change them.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Actor> {
        self.map.values_mut().inspect(|a| probe::read(a.id))
    }

    /// Adds actor `actor` under `id`, replacing any there; returns the one replaced.
    pub fn insert(&mut self, id: ActorId, actor: Actor) -> Option<Actor> {
        let (level, pos) = (actor.level.clone(), actor.pos);
        match actor.ally.is_some() {
            true => self.allied.insert(id),
            false => self.allied.remove(&id),
        };
        if let Some(npc) = &actor.npc {
            self.by_npc.entry(npc.clone()).or_default().insert(id);
        }
        let old = self.map.insert(id, actor);
        if let Some(old) = &old {
            self.unindex(id, &old.level, old.pos);
            if old.npc != self.map[&id].npc {
                unname(&mut self.by_npc, id, old.npc.as_deref());
            }
        }
        self.index_chunk(id, &level, pos);
        self.by_level.entry(level).or_default().insert(id);
        old
    }

    /// Takes actor `id` out of the run.
    pub fn remove(&mut self, id: &ActorId) -> Option<Actor> {
        let actor = self.map.remove(id)?;
        self.allied.remove(id);
        unname(&mut self.by_npc, *id, actor.npc.as_deref());
        self.unindex(*id, &actor.level, actor.pos);
        Some(actor)
    }

    /// Keeps only the actors `keep` says to.
    pub fn retain(&mut self, mut keep: impl FnMut(&ActorId, &mut Actor) -> bool) {
        self.map.retain(|id, a| keep(id, a));
        self.by_level = index(&self.map);
        self.allied = allied(&self.map);
        self.by_npc = by_npc(&self.map);
        for (level, chunks) in &mut self.by_chunk {
            *chunks = chunk_index(&self.map, level);
        }
    }

    /// Moves actor `id` to level `to` (where it stands stays: [`Actors::set_pos`] places it);
    /// returns the level it was on.
    pub fn set_level(&mut self, id: ActorId, to: &str) -> Option<String> {
        let actor = self.map.get_mut(&id)?;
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
        let actor = self.map.get_mut(&id)?;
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
        let level = &self.map[&id].level;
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
        self.by_level == index(&self.map)
            && self.allied == allied(&self.map)
            && self.by_npc == by_npc(&self.map)
            && (self.by_chunk.iter())
                .all(|(level, chunks)| *chunks == chunk_index(&self.map, level))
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
fn chunk_index(map: &BTreeMap<ActorId, Actor>, level: &str) -> ByChunk {
    let mut chunks = ByChunk::new();
    for (id, actor) in map.iter().filter(|(_, a)| a.level == level) {
        chunks.entry(Chunk::of(actor.pos)).or_default().insert(*id);
    }
    chunks
}

/// The ids of the actors who are someone's ally.
fn allied(map: &BTreeMap<ActorId, Actor>) -> BTreeSet<ActorId> {
    (map.iter())
        .filter(|(_, a)| a.ally.is_some())
        .map(|(id, _)| *id)
        .collect()
}

/// The ids of the actors carrying each npc id.
fn by_npc(map: &BTreeMap<ActorId, Actor>) -> BTreeMap<String, BTreeSet<ActorId>> {
    let mut by_npc: BTreeMap<String, BTreeSet<ActorId>> = BTreeMap::new();
    for (id, actor) in map {
        if let Some(npc) = &actor.npc {
            by_npc.entry(npc.clone()).or_default().insert(*id);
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
fn index(map: &BTreeMap<ActorId, Actor>) -> BTreeMap<String, BTreeSet<ActorId>> {
    let mut by_level: BTreeMap<String, BTreeSet<ActorId>> = BTreeMap::new();
    for (id, actor) in map {
        by_level.entry(actor.level.clone()).or_default().insert(*id);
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

    /// Saved (and hashed) as the map alone, and loaded with its index.
    #[test]
    fn saves_the_map_alone() {
        let actors = actors();
        let json = serde_json::to_string(&actors).expect("serializes");
        assert_eq!(json, serde_json::to_string(&*actors).expect("serializes"));
        let loaded: Actors = serde_json::from_str(&json).expect("loads");
        assert_eq!(loaded, actors);
        agrees(&loaded);
    }
}
