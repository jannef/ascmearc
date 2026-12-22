//! Freezing and the shift on thaw (`docs/design/continuous-world.md` §5.3, §5.4, §13 O11): a
//! chunk of a world-sized level out of focus is **frozen**, and comes back exactly as it was.
//!
//! - **Freezing** ([`World::freeze_chunk`]): as a chunk leaves focus (the anchor's move,
//!   `anchor.rs`; the level left, [`World::freeze_focus`]) or is made outside it (a square of
//!   the ring, `world/levels/surface.rs`), its record's `frozen_at` is set to now, and so is each
//!   actor's standing in it ([`crate::world::Actor::frozen_at`]). Its fires' events leave the
//!   queue (`world/levels/fire.rs`, [`LevelState::pause_fires`]), and a spell zone with cells in
//!   it and in focus is cut in two at its line ([`LevelState::split_zones`]), so each zone lies
//!   wholly in focus or wholly in one frozen chunk. A chunk frozen already keeps its moment, as a
//!   stored one does.
//! - **The shift on thaw** ([`World::thaw_chunk`]): as a frozen chunk comes into focus at `now`
//!   (the anchor's move, an arrival), every moment in it moves on by `now − frozen_at`
//!   ([`LevelState::shift_chunk`]: fires, burning and catching cells, burning objects, blood and
//!   char, what lies in piles, chests, and statues, its risings and its zones, its spawner's next
//!   attempt), its fires' events go back in the queue, and each actor standing in it moves on by
//!   its own gap ([`Actor::shift`]). `frozen_at` is `None` again. Then each burnable cell beside
//!   fire across one of its lines starts its wait (`fire.rs`, [`World::fire_across`]).
//! - **A creature stepping in** ([`World::move_actor`], §7.3): one in focus that moves into a
//!   frozen chunk of the ring freezes there and then, its own `frozen_at` now, and leaves the turn
//!   under way with the energy its step left it (`schedule.rs`); it keeps its mind and route, and
//!   the chunk's thaw moves it on by its own gap. One that changes level while frozen (a
//!   companion left behind, coming along) arrives thawed by its gap (`World::cross_to`,
//!   `world/levels/travel.rs`, §7.4).
//! - **One function per timed type**, each an exhaustive destructure (`let Self { a, b } =
//!   self;`, no `..`), so a field added to one does not compile until it is shifted here or
//!   named as untimed ([`crate::object::Stack::shift`] is beside its private fields).
//!
//! **What is not shifted, and why**: the ice and its clock (`ice_until`) follow the weather, which
//! runs everywhere: a loaded chunk's ice is brought up to the clock in focus or out of it
//! (`world/levels/ice.rs`) and a stored one is given the weather's ice as it is loaded.
//! Statuses and diseases are banks of seconds lived, advanced only as their bearer lives (in
//! focus, `World::pass_time`), so they pause with no shift. What counts turns, not the clock
//! (what a creature noticed and glimpsed, a streak), is named untimed. What the player remembers
//! is theirs, not the chunk's.
//!
//! A dense level never freezes: what came due on a level while the player was away happens on
//! their return, as before (§5.3). The freeze and the thaw run on the anchor's move, an arrival,
//! a departure, and a square made in the ring, never on an ordinary step; each visits only the
//! chunk's entries (a range of each map by its columns) and the actors the index keys to it.

use super::level::LevelState;
use super::record::ChunkRecord;
use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::time::Duration;
use crate::world::{Actor, ActorId, Ally, Blaze, Fire, Rising, Shield, Spawner, World, Zone};
use std::collections::BTreeMap;

impl World {
    /// Freezes loaded chunk `c` of world-sized level `id` now, and the actors standing in it
    /// (module docs). Nothing for a chunk not made or not loaded, or frozen already.
    pub(in crate::world) fn freeze_chunk(&mut self, id: &str, c: Chunk) {
        let now = self.state.time;
        let content = self.content.clone();
        let Some(level) = self.state.levels.get_mut(id) else {
            return;
        };
        if !level.terrain.is_loaded(c) {
            return;
        }
        let Some(record) = level.chunks.get_mut(&c) else {
            return;
        };
        if record.frozen_at.is_some() {
            return;
        }
        record.frozen_at = Some(now);
        level.pause_fires(&content, c);
        level.split_zones(c);
        let player = self.state.player;
        for a in self.in_chunk(id, c) {
            if let Some(actor) = (self.state.actors.get_mut(&a)).filter(|_| a != player) {
                actor.frozen_at.get_or_insert(now);
                self.counts.freezes += 1;
            }
        }
    }

    /// Freezes every chunk of world-sized level `id`'s focus: the player has left it (§5.2's z
    /// rule). Nothing on a dense level.
    pub(in crate::world) fn freeze_focus(&mut self, id: &str) {
        let Some(anchor) = self.state.levels.get(id).and_then(|l| l.anchor) else {
            return;
        };
        for c in super::anchor::focus_of(anchor) {
            self.freeze_chunk(id, c);
        }
    }

    /// Thaws loaded chunk `c` of world-sized level `id` now, and the actors standing in it, each
    /// moved on by its own gap (module docs). Whether it was frozen.
    pub(in crate::world) fn thaw_chunk(&mut self, id: &str, c: Chunk) -> bool {
        let now = self.state.time;
        let content = self.content.clone();
        let Some(level) = self.state.levels.get_mut(id) else {
            return false;
        };
        if !level.terrain.is_loaded(c) {
            return false;
        }
        let Some(at) = (level.chunks.get_mut(&c)).and_then(|r| r.frozen_at.take()) else {
            return false;
        };
        level.shift_chunk(c, now.since(at));
        level.resume_fires(&content, c);
        for a in self.in_chunk(id, c) {
            let Some(actor) = self.state.actors.get_mut(&a) else {
                continue;
            };
            if let Some(since) = actor.frozen_at.take() {
                // An ally's `until` changes, never whether it is one: the allied index holds.
                actor.shift(now.since(since));
            }
        }
        true
    }

    /// Moves actor `id` to `to` on its level (`Actors::set_pos`): the way every
    /// move by rule within a level goes (a step, a stride, a drive, a teleport, a swap), arrivals
    /// and the player's being put somewhere aside. One that crosses into a frozen chunk freezes
    /// there and then, at its own moment (§7.3, `frozen_at`); it keeps its energy, mind, and
    /// route, and the chunk's thaw moves it on by its own gap. The player's enters and leaves shops
    /// ([`World::shop_step`]).
    pub(in crate::world) fn move_actor(&mut self, id: ActorId, to: Pos) {
        // Only a step over a chunk's line on a chunked level asks more (one step in 120 there,
        // none on a dense level).
        let Some((from, crossed)) = self.state.actors.step(id, to) else {
            return;
        };
        if id == self.state.player && from != to {
            self.counts.perceivable += 1;
            self.shop_step(Some(from), Some(to));
        }
        if crossed {
            self.stepped_in(id, to);
            self.cross_place(id, from, to);
        }
    }

    /// Actor `id`, just come onto `to` from another chunk of a chunked level, freezes if that
    /// chunk is frozen ([`World::move_actor`]).
    #[cold]
    fn stepped_in(&mut self, id: ActorId, to: Pos) {
        let now = self.state.time;
        let Some(actor) = self
            .state
            .actors
            .get(&id)
            .filter(|_| id != self.state.player)
        else {
            return;
        };
        let frozen = (self.state.levels.get(actor.level.as_str()))
            .and_then(|l| l.chunks.get(&Chunk::of(to)))
            .is_some_and(|r| r.frozen_at.is_some());
        if let Some(actor) = self.state.actors.get_mut(&id).filter(|_| frozen) {
            actor.frozen_at.get_or_insert(now);
            self.counts.freezes += 1;
        }
    }

    /// The ids of the actors standing in chunk `c` of level `id`, in id order.
    fn in_chunk(&self, id: &str, c: Chunk) -> Vec<ActorId> {
        (self.state.actors.at_cell(id, c.origin()))
            .filter(|a| Chunk::of(a.pos) == c)
            .map(|a| a.id)
            .collect()
    }
}

/// The cells of chunk `c`'s columns, whatever their row (cells order by x, then y).
fn strip(c: Chunk) -> std::ops::Range<Pos> {
    let o = c.origin();
    Pos::new(o.x, i32::MIN)..Pos::new(o.x + CHUNK, i32::MIN)
}

/// `layer`'s entries in chunk `c`, to change: a range of its columns, its rows picked out.
pub(in crate::world) fn of_chunk_mut<V>(
    layer: &mut BTreeMap<Pos, V>,
    c: Chunk,
) -> impl Iterator<Item = (&Pos, &mut V)> {
    let rows = c.origin().y..c.origin().y + CHUNK;
    (layer.range_mut(strip(c))).filter(move |(p, _)| rows.contains(&p.y))
}

/// `layer`'s entries in chunk `c`, as [`of_chunk_mut`].
pub(in crate::world) fn of_chunk<V>(
    layer: &BTreeMap<Pos, V>,
    c: Chunk,
) -> impl Iterator<Item = (&Pos, &V)> {
    let rows = c.origin().y..c.origin().y + CHUNK;
    (layer.range(strip(c))).filter(move |(p, _)| rows.contains(&p.y))
}

impl LevelState {
    /// Moves every moment of chunk `c`'s layers and lists on by `by` (module docs). One
    /// destructure names every field, so a layer added to [`LevelState`] does not compile until
    /// it is shifted here or named as untimed.
    pub(super) fn shift_chunk(&mut self, c: Chunk, by: Duration) {
        let LevelState {
            // The level's own, and what has no moment.
            record: _,
            anchor: _,
            // With the player's memory of it, which is theirs (module docs).
            terrain: _,
            ground: _,
            ground_memory: _,
            start: _,
            lights: _,
            altars: _,
            flow: _,
            flashes: _,
            locks: _,
            wedged: _,
            secrets: _,
            hidden: _,
            places: _,
            hollows: _,
            dug: _,
            rooms: _,
            room_index: _,
            webs: _,
            traps: _,
            trap_memory: _,
            graves: _,
            buried: _,
            below: _,
            storey: _,
            // What the player remembers is theirs (module docs).
            object_memory: _,
            blood_memory: _,
            scorch_memory: _,
            zone_memory: _,
            // The weather's (module docs).
            ice: _,
            snow_marks: _,
            // Rebuilt from `burning` and `catching` as the fires resume (`fire.rs`).
            burn_due: _,
            // No shop is made in a world's chunk (location squares stay unmade until O16); its
            // unpaid goods' moments are the level's.
            shops: _,
            chunks,
            objects,
            fires,
            chests,
            statues,
            blood,
            scorch,
            risings,
            zones,
            burning,
            catching,
        } = self;
        if let Some(record) = chunks.get_mut(&c) {
            record.shift(by);
        }
        for (_, pile) in of_chunk_mut(objects, c) {
            pile.iter_mut().for_each(|s| s.shift(by));
        }
        for (_, chest) in of_chunk_mut(chests, c) {
            chest.holds.iter_mut().for_each(|s| s.shift(by));
        }
        for (_, statue) in of_chunk_mut(statues, c) {
            statue.holds.iter_mut().for_each(|s| s.shift(by));
        }
        for (_, fire) in of_chunk_mut(fires, c) {
            fire.shift(by);
        }
        for (_, stain) in of_chunk_mut(blood, c).chain(of_chunk_mut(scorch, c)) {
            stain.shift(by);
        }
        for (_, blaze) in of_chunk_mut(burning, c) {
            blaze.shift(by);
        }
        for (_, at) in of_chunk_mut(catching, c) {
            *at += by;
        }
        for rising in risings.iter_mut().filter(|r| Chunk::of(r.pos) == c) {
            rising.shift(by);
        }
        // A zone frozen with the chunk lies wholly in it (`split_zones`).
        let wholly = |z: &Zone| !z.cells.is_empty() && z.cells.iter().all(|p| Chunk::of(*p) == c);
        for zone in zones.iter_mut().filter(|z| wholly(z)) {
            zone.shift(by);
        }
    }

    /// Cuts each spell zone with cells both in chunk `c` and outside it in two at the chunk's
    /// line: the cells in `c` a zone of their own, alike in all else, after the others. Laying a
    /// new zone takes its cells from an old one, so two zones never share a cell (`zone.rs`).
    pub(super) fn split_zones(&mut self, c: Chunk) {
        let mut cut = Vec::new();
        for zone in &mut self.zones {
            let inside: std::collections::BTreeSet<Pos> = (zone.cells.iter())
                .copied()
                .filter(|p| Chunk::of(*p) == c)
                .collect();
            if inside.is_empty() || inside.len() == zone.cells.len() {
                continue;
            }
            zone.cells.retain(|p| !inside.contains(p));
            let mut part = zone.clone();
            part.cells = inside;
            cut.push(part);
        }
        self.zones.extend(cut);
    }
}

impl ChunkRecord {
    /// Its moments moved on by `by` (module docs).
    fn shift(&mut self, by: Duration) {
        let ChunkRecord {
            id: _,
            name: _,
            kind: _,
            ambient: _,
            statics: _,
            floor: _,
            seals: _,
            no_teleport: _,
            item_level: _,
            ground_noise_pct: _,
            pervading: _,
            temperature: _,
            stairs: _,
            // The weather's clock (module docs).
            ice_until: _,
            // Its thaw's, taken by it.
            frozen_at: _,
            // None while it is loaded.
            stored: _,
            spawner,
        } = self;
        if let Some(spawner) = spawner {
            spawner.shift(by);
        }
    }
}

impl Spawner {
    /// Its next attempt moved on by `by`: it pauses while its chunk is frozen, and makes no
    /// attempt it would have made meanwhile (§5.3's table).
    fn shift(&mut self, by: Duration) {
        let Spawner {
            at,
            rng: _,
            outside: _,
            walkable: _,
        } = self;
        *at += by;
    }
}

impl Blaze {
    /// When it caught, moved on by `by`: it burns out as long after the thaw as it had left.
    fn shift(&mut self, by: Duration) {
        let Blaze { from: _, lit } = self;
        *lit += by;
    }
}

impl Fire {
    /// When it burns out, moved on by `by`.
    fn shift(&mut self, by: Duration) {
        let Fire { light: _, until } = self;
        *until += by;
    }
}

impl crate::blood::Stain {
    /// When it was spilled, moved on by `by`: it dries from where it froze.
    fn shift(&mut self, by: Duration) {
        let crate::blood::Stain {
            amount: _,
            color: _,
            spilled,
            faces: _,
        } = self;
        *spilled += by;
    }
}

impl Rising {
    /// When it rises, moved on by `by`.
    fn shift(&mut self, by: Duration) {
        let Rising {
            at,
            pos: _,
            from: _,
            into: _,
        } = self;
        *at += by;
    }
}

impl Zone {
    /// When it ends, moved on by `by`.
    fn shift(&mut self, by: Duration) {
        let Zone {
            kind: _,
            cells: _,
            until,
            by: _,
            harm: _,
            light: _,
            spell: _,
        } = self;
        *until += by;
    }
}

impl Ally {
    /// When its stay ends, moved on by `by`.
    fn shift(&mut self, by: Duration) {
        let Ally {
            master: _,
            source: _,
            order: _,
            retinue: _,
            until,
            rooted: _,
        } = self;
        if let Some(until) = until {
            *until += by;
        }
    }
}

impl Shield {
    /// When it is gone, moved on by `by`.
    fn shift(&mut self, by: Duration) {
        let Shield { hp: _, until } = self;
        *until += by;
    }
}

impl crate::world::Underneath {
    /// What it carried under its form, moved on by `by`.
    fn shift(&mut self, by: Duration) {
        let crate::world::Underneath {
            creature: _,
            status: _,
            shift: _,
            inventory,
            equipment: _,
        } = self;
        inventory.iter_mut().for_each(|s| s.shift(by));
    }
}

impl Actor {
    /// Its moments moved on by `by`, its own gap since it froze (module docs).
    pub(in crate::world) fn shift(&mut self, by: Duration) {
        let Actor {
            id: _,
            key: _,
            kind: _,
            level: _,
            pos: _,
            patrol: _,
            energy: _,
            heard: _,
            mind: _,
            // Turns, not the clock (module docs).
            noticed: _,
            waited: _,
            hp: _,
            regen: _,
            mana: _,
            mana_regen: _,
            weapon_skills: _,
            stance: _,
            spells: _,
            // Its thaw's, taken by it.
            frozen_at: _,
            rare,
            inputs,
            // Nothing it is derived from moves with the clock.
            derived: _,
        } = self;
        // A shift changes nothing derived (`actor_derived.rs`): what is carried keeps its weight.
        let crate::world::Inputs {
            creature: _,
            stats: _,
            hp_base: _,
            mana_base: _,
            skills: _,
            // Banks of seconds lived (module docs).
            effects: _,
            grade: _,
            inventory,
        } = inputs.unlock();
        inventory.shift(by);
        if let Some(rare) = rare {
            rare.shift(by);
        }
    }
}

impl crate::world::Rare {
    /// Its moments moved on by `by` (module docs); a shift never empties a field, so the block
    /// stays.
    fn shift(&mut self, by: Duration) {
        let crate::world::Rare {
            streak: _,
            resources: _,
            stat_marks: _,
            // Banks of seconds lived (module docs).
            diseases: _,
            drained: _,
            faction_override: _,
            wronged_from: _,
            summoner: _,
            split_from: _,
            alignment: _,
            alignment_override: _,
            faith: _,
            free_blows: _,
            boons: _,
            npc: _,
            talk: _,
            home: _,
            tallies: _,
            planted: _,
            gathered: _,
            truce: _,
            risen,
            rage_sleeps,
            shield,
            inputs,
        } = self;
        // Neither a form's melded pack nor an ally's moments are derived from (`actor_derived.rs`).
        let crate::world::RareInputs {
            damage: _,
            satiation: _,
            talents: _,
            underneath,
            ally,
        } = inputs.unlock();
        if let Some(underneath) = underneath {
            underneath.shift(by);
        }
        if let Some(ally) = ally {
            ally.shift(by);
        }
        for t in [risen, rage_sleeps].into_iter().flatten() {
            *t += by;
        }
        if let Some(shield) = shield {
            shield.shift(by);
        }
    }
}
