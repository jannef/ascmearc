//! Where an encounter's fight opens (`docs/dev/creatures.md`):
//! the cell's square of the walk, as `>` comes down onto it (`walk_map.rs`, an arrival), the
//! player and the party placed by outcome.
//!
//! The **way in** is the straight line from the arrival cell **A** (the edge cell
//! `mapgen::local::arrival` gives for the side the player came from, as `>` lands) to the
//! square's middle. The
//! player stands `[positions] player.<outcome>` percent of the way along it (the owner: the more
//! the encounter favours them, the nearer the edge; ambushed, in the middle). The party, from
//! the player: a fight `fight` cells further in, spread one cell apart across the way; lying in
//! wait `ambush` cells further in, walking back along the way past the player's cover; ambushed
//! `ambushed` cells around them, the lead on the edge's side; a failed evade `close` cells off,
//! between them and the edge. Each lands on the free cell nearest its mark, among the cells
//! reachable on foot from A (walkable, not water), so nobody stands across a river from the
//! fight. No stream is drawn here but the members' gear (`gear/<actor id>`).

use super::encounter::{How, Opening, Party};
use crate::action::Event;
use crate::chunk::Chunk;
use crate::content::{
    BASE_TURN, Content, CreatureId, CreatureSpawn, EncounterEntry, SURFACE, local_area_id, price,
};
use crate::geom::{Dir, Pos};
use crate::light::Area;
use crate::world::{ActorId, World, levels::travel::make_creature};
use std::collections::{BTreeMap, BTreeSet};

/// The cells of `within` reachable on foot from `from` on `level` (8 neighbours; walkable and not
/// water), in focus (`world/turn/focus.rs`), each with the steps to it.
pub(super) fn reachable(
    level: &crate::world::LevelState,
    content: &Content,
    from: Pos,
    within: Area,
) -> BTreeMap<Pos, i32> {
    let mut ways = BTreeMap::from([(from, 0)]);
    let mut queue = std::collections::VecDeque::from([(from, 0)]);
    while let Some((p, steps)) = queue.pop_front() {
        for d in Dir::ALL {
            let q = p.step(d);
            if within.contains(q)
                && level.in_focus(q)
                && !ways.contains_key(&q)
                && level.is_walkable(content, q)
                && level.water_at(content, q).is_none()
            {
                ways.insert(q, steps + 1);
                queue.push_back((q, steps + 1));
            }
        }
    }
    ways
}

/// `a` moved `percent` of the way to `b`, rounded to the nearest cell.
fn lerp(a: Pos, b: Pos, percent: i32) -> Pos {
    let part =
        |from: i32, to: i32| from + ((to - from) * percent * 2 + 100 * (to - from).signum()) / 200;
    Pos::new(part(a.x, b.x), part(a.y, b.y))
}

/// `p` moved `cells` along the way's direction `(dx, dy)` (Chebyshev length `len`); negative
/// `cells` go back toward the edge.
fn along(p: Pos, (dx, dy): (i32, i32), cells: i32) -> Pos {
    let len = dx.abs().max(dy.abs()).max(1);
    let round = |v: i32| (v * 2 + len * v.signum()) / (2 * len);
    Pos::new(p.x + round(dx * cells), p.y + round(dy * cells))
}

/// The nearest cell to `target` for which `ok` holds, in ring order (as `free_cell_near`).
pub(in crate::world) fn nearest(target: Pos, ok: impl Fn(Pos) -> bool, reach: i32) -> Option<Pos> {
    if ok(target) {
        return Some(target);
    }
    for r in 1..=reach {
        for dy in -r..=r {
            for dx in -r..=r {
                let q = Pos::new(target.x + dx, target.y + dy);
                if q.chebyshev(target) == r && ok(q) {
                    return Some(q);
                }
            }
        }
    }
    None
}

/// The offsets across the way, one cell apart from the middle out: 0, 1, -1, 2, -2, ...
fn spread(i: usize) -> i32 {
    let k = i32::try_from(i.div_ceil(2)).unwrap_or(0);
    if i % 2 == 1 { k } else { -k }
}

/// A cell for each of `marks`, in their order: the cell nearest it that is `free` and no
/// earlier one's; none for a mark, nor for those after it, once no cell is left.
pub(super) fn spots(
    marks: impl Iterator<Item = Pos>,
    free: impl Fn(Pos) -> bool,
    reach: i32,
) -> Vec<Pos> {
    let mut spots = Vec::new();
    for mark in marks {
        let Some(spot) = nearest(mark, |q| free(q) && !spots.contains(&q), reach) else {
            break;
        };
        spots.push(spot);
    }
    spots
}

impl World {
    /// Makes a member of `entry`'s party on the surface at `pos`, of the first of the two types
    /// given, walking `route`. The lead's type, the second, speaks the entry's voice (villagers
    /// all).
    pub(super) fn make_member(
        &mut self,
        entry: &EncounterEntry,
        (creature, lead): (CreatureId, CreatureId),
        pos: Pos,
        route: Vec<Dir>,
    ) -> ActorId {
        let spawn = CreatureSpawn {
            npc: entry.npc.clone().filter(|_| creature == lead),
            route,
            rolls_gear: true,
            ..CreatureSpawn::bare(creature, pos)
        };
        make_creature(&mut self.state, &self.content, SURFACE, &spawn)
    }

    /// Opens the area `opening` names and places everyone (module docs), then perceives; an
    /// ambushed player owes `[ambush] owed_turns` turns, which the party takes before the player
    /// has noticed them: each member's first attack in them finds the player unaware, a sneak
    /// attack with no check, and makes the player aware of that member (`surprise.rs`).
    pub(super) fn open_encounter(&mut self, opening: Opening, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let Some(rules) = content.meetings() else {
            return;
        };
        let Opening { pending, how } = opening;
        let campaign = self.state.campaign.clone();
        let Some((_, entry)) = content.view(&campaign).encounter_entry(&pending.entry) else {
            return;
        };
        let from = self.state.current_level.clone();
        if !self.walks(pending.cell) || !self.make_surface() {
            return;
        }
        let id = SURFACE.to_owned();
        // The square's focus first, so the way in is sought in the square as it is.
        let c = Chunk::new(pending.cell.x, pending.cell.y);
        let thawed = self.anchor_arrival(&id, c.origin());
        let a = self.walk_landing(c, Some(pending.side));
        let level = &self.state.levels[&id];
        // The middle of the anchor's chunk, the square's (`world/turn/focus.rs`).
        let (middle, far) = (level.middle(), level.focus_reach());
        let reach = reachable(level, &content, a, level.focus());
        let near = self.state.in_focus(&id);
        let occupied: BTreeSet<Pos> = (self.state.actors.of(&near)).map(|x| x.pos).collect();
        let pos = rules.positions;
        let percent = match how {
            How::Ambush => pos.player.ambush,
            How::Fight | How::Hail | How::Hunt => pos.player.fight,
            How::Close => pos.player.close,
            How::Ambushed => pos.player.ambushed,
        };
        let mark = lerp(a, middle, i32::try_from(percent).unwrap_or(100));
        let free = |q: Pos| reach.contains_key(&q) && !occupied.contains(&q);
        let level = &self.state.levels[&id];
        // Lying in wait, the player takes cover beside something that hides them, if any is near.
        let cover = |q: Pos| {
            Dir::ALL.into_iter().any(|d| {
                (level.terrain.get(q.step(d))).is_some_and(|&t| !content.terrain(t).transparent)
            })
        };
        let me = match how {
            How::Ambush => nearest(mark, |q| free(q) && cover(q), 2),
            _ => None,
        };
        // The surface is the encounter's square by now, so there is no turning back: with no
        // cell free, the player lands on the way in, as `>` does.
        let me = me.or_else(|| nearest(mark, free, far)).unwrap_or(a);
        (self.travel(&id, Some(me))).expect("the surface is made and the cell given");
        // Fire across the lines of the chunks that thawed, now the level is the player's.
        self.fire_across(&thawed);
        events.push(Event::LevelChanged {
            from,
            to: id.clone(),
        });
        // The way's direction; ambushed in the middle, still from the edge in.
        let way = match (middle.x - a.x, middle.y - a.y) {
            (0, 0) => pending.side.opposite().delta(),
            d => d,
        };
        let across = (-way.1.signum(), way.0.signum());
        let (cells, back) = match how {
            How::Fight | How::Hail | How::Hunt => (pos.fight, false),
            How::Ambush => (pos.ambush, false),
            How::Close => (pos.close, true),
            How::Ambushed => (pos.ambushed, true),
        };
        let center = along(me, way, if back { -cells } else { cells });
        // Ambushed: the lead toward the edge, the rest around the player.
        let ring: Vec<(i32, i32)> = vec![
            (-way.0, -way.1),
            across,
            (-across.0, -across.1),
            way,
            (-way.0 + across.0, -way.1 + across.1),
            (-way.0 - across.0, -way.1 - across.1),
            (way.0 + across.0, way.1 + across.1),
            (way.0 - across.0, way.1 - across.1),
        ];
        let known = self.known_party(&pending.entry, pending.cell);
        let count = if known.is_empty() {
            pending.members.len()
        } else {
            known.len()
        };
        // Whoever stands here now: the player's retinue stepped out beside them (`ally.rs`).
        let near = self.state.in_focus(&id);
        let mut taken: BTreeSet<Pos> = (self.state.actors.of(&near))
            .filter(|x| !x.in_retinue())
            .map(|x| x.pos)
            .collect();
        taken.insert(me);
        let marks = (0..count).map(|i| match how {
            How::Ambushed => along(me, ring[i % ring.len()], cells),
            _ => {
                let s = spread(i);
                Pos::new(center.x + across.0 * s, center.y + across.1 * s)
            }
        });
        let spots = spots(
            marks,
            |q| reach.contains_key(&q) && !taken.contains(&q),
            far,
        );
        let turn = self.state.turn;
        let route = |spot: Pos| -> Vec<Dir> {
            // Lying in wait: they walk back along the way, past the player, and on.
            let toward = Dir::from_delta((me.x - spot.x).signum(), (me.y - spot.y).signum());
            let n = usize::try_from(spot.chebyshev(me) + 3).unwrap_or(3);
            toward.map_or_else(Vec::new, |d| {
                std::iter::repeat_n(d, n)
                    .chain(std::iter::repeat_n(d.opposite(), n))
                    .collect()
            })
        };
        let mut members: Vec<ActorId> = Vec::new();
        for (i, &spot) in spots.iter().enumerate() {
            let route = if how == How::Ambush {
                route(spot)
            } else {
                Vec::new()
            };
            let actor = match known.get(i) {
                Some(&actor) => {
                    self.state.actors.set_pos(actor, spot);
                    let now = self.state.time;
                    if let Some(x) = self.state.actors.get_mut(&actor) {
                        // One left frozen in a chunk out of focus comes on by its own gap.
                        if let Some(since) = x.frozen_at.take() {
                            x.shift(now.since(since));
                        }
                        x.energy = 0;
                        x.mind = Default::default();
                        x.patrol = crate::world::Patrol::new(&route);
                    }
                    actor
                }
                None => {
                    let types = (pending.members[i], pending.members[0]);
                    self.make_member(entry, types, spot, route)
                }
            };
            members.push(actor);
        }
        if known.is_empty() && !members.is_empty() {
            self.state.parties.push(Party {
                entry: pending.entry.clone(),
                area: local_area_id(pending.cell),
                members: members.clone(),
                met: false,
            });
        }
        if let Some(&first) = members.first() {
            self.party_met(first);
        }
        let debt = price(1000, BASE_TURN);
        for &m in &members {
            let Some(x) = self.state.actors.get_mut(&m) else {
                continue;
            };
            match how {
                // Not noticed yet: unaware of the player until a look of its own notices them
                // (`notice.rs`), and one action behind (the player acts first).
                How::Ambush => {
                    x.energy = -debt;
                }
                How::Fight | How::Close | How::Ambushed => {
                    x.mind.last_seen = Some(me);
                    x.noticed.insert(crate::world::ActorKey::PLAYER, turn);
                }
                How::Hail | How::Hunt => {}
            }
            // The player knows they are there, seen or not (their noticed set, `notice.rs`);
            // ambushed, not until they strike.
            if how != How::Ambushed {
                let key = x.key;
                self.player_mut().noticed.insert(key, turn);
            }
        }
        // Ambushed, the player owes `owed_turns` turns, which the party takes before the player
        // has looked about (`surprise.rs::player_unaware`): long enough for every member to close
        // and strike once, each first attack a sneak attack.
        if how == How::Ambushed {
            for _ in 0..rules.owed_turns {
                if self.state.death.is_some() {
                    break;
                }
                self.run_turn(debt, events);
            }
            // Struck, the player knows they are all there, seen or not.
            let turn = self.state.turn;
            for m in &members {
                let Some(key) = self.state.actors.get(m).map(|x| x.key) else {
                    continue;
                };
                self.player_mut().noticed.insert(key, turn);
            }
        }
        self.perceive(events);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_takes_the_free_cell_nearest_its_mark_and_no_one_elses() {
        let at = |x| Pos::new(x, 0);
        // A corridor of five cells, the first taken.
        let free = |q: Pos| q.y == 0 && (1..5).contains(&q.x);
        let of = |marks: &[i32]| spots(marks.iter().map(|&x| at(x)), free, 5);
        assert_eq!(of(&[3, 1]), [at(3), at(1)], "on their marks");
        assert_eq!(of(&[0, 0]), [at(1), at(2)], "the next one along");
        assert_eq!(
            of(&[2, 2, 2, 2, 2]).len(),
            4,
            "as many as there is room for"
        );
    }
}
