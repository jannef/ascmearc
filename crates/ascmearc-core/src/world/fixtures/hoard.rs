//! Tempting hoards (design §9.7): a tempting hoard's items lie unguarded
//! until the player lifts one. Then the room **seals**: every door of it shuts (an open one, unless
//! something stands in the doorway) and locks with a lock of the floor's level (no key fits it but
//! a skeleton key; it is picked or kicked as any other, `world/skills/lockpick.rs`, `world/fixtures/door.rs`), each
//! with a slam as loud as a kick, and "The doors slam shut!"; and `hoard.guardians` hostiles of
//! the level's danger + `hoard.danger` come at the room's edges, on cells the player does not see
//! where there are any. A cave chamber has no doors: only the guardians come. A room seals once
//! ([`SpecialRoom::sealed`], saved and hashed with the room).
//!
//! What seals it is the player's first pick-up inside it (one line in `carry.rs::pick_up`,
//! [`World::lift_in_hoard`]).
//!
//! The guardians are drawn from the gameplay stream: how many, then for each its type (the
//! branch's population and strays by the danger, [`danger::draw`], hostile to the player and
//! never unique, as a den's sleepers) and its cell. They are ordinary creatures from then on and
//! roll their gear as creatures that come do.

use crate::content::danger::{self, Candidate};
use crate::content::{CreatureSpawn, SpecialRoom, Stance, TrapNoise, Treasure};
use crate::door::Lock;
use crate::geom::{Dir, Pos};
use crate::msg;
use crate::noise::{KICK_NOISE, SoundKind};
use crate::rng::draw;
use crate::world::{ActorId, World, levels::travel};

impl World {
    /// The player has lifted something at `at`: inside a tempting hoard not yet sealed, it seals
    /// (module docs).
    pub(in crate::world) fn lift_in_hoard(&mut self, at: Pos) {
        let content = self.content.clone();
        let level = self.state.current_mut();
        let Some(room) = level.rooms_mut().iter_mut().find(|r| r.contains(at)) else {
            return;
        };
        let Some(hoard) = content.room_effect(room.effect).hoard else {
            return;
        };
        if room.sealed {
            return;
        }
        room.sealed = true;
        let room = room.clone();
        self.seal(&room, hoard);
    }

    /// `room` seals: its doors shut and lock, then its guardians come.
    fn seal(&mut self, room: &SpecialRoom, hoard: Treasure) {
        let mut slammed = Vec::new();
        for p in room.cells() {
            let Some(&t) = self.state.current().terrain.get(p) else {
                continue;
            };
            let def = self.content.terrain(t);
            if def.is_open_door() {
                let free = self.state.actor_at(&self.state.current_level, p).is_none()
                    && self.state.current().objects_at(p).is_empty();
                let Some(closed) = def.closes_to.filter(|_| free) else {
                    continue;
                };
                self.set_terrain(p, closed);
            } else if !def.is_closed_door() {
                continue;
            }
            let level = self.state.current_mut();
            level.locks.entry(p).or_insert_with(|| Lock::new(None));
            slammed.push(p);
        }
        for &p in &slammed {
            let slam = TrapNoise {
                sound: SoundKind::Banging,
                loudness: KICK_NOISE,
            };
            self.sound_at(Some(slam), p);
        }
        if !slammed.is_empty() {
            self.say(msg::fixtures::DOORS_SLAM);
        }
        self.guard(room, hoard);
    }

    /// Who may come at the player on level `place` when something calls them: the hostile kinds of
    /// its own population and of the generic list, never a unique, and the odds they are drawn
    /// by. `None` on a level nothing lives on.
    pub(super) fn hostile_candidates(
        &self,
        place: &str,
    ) -> Option<(Vec<Candidate>, Vec<Candidate>, danger::Odds)> {
        let content = &self.content;
        let (_, _, spawning) = content.spawning(place)?;
        let player = content.ids().player?;
        let hostile = |list| {
            let mut kinds = content.candidates(list, &self.state.progress.uniques);
            kinds.retain(|&(c, ..)| {
                !content.creature(c).unique && content.stance(c, player) == Stance::Hostile
            });
            kinds
        };
        let odds = content.draw_odds_at(place)?;
        Some((
            hostile(&spawning.population),
            hostile(&spawning.generic),
            odds,
        ))
    }

    /// The guardians of `room` come (module docs). Returns them, in the order they came.
    fn guard(&mut self, room: &SpecialRoom, hoard: Treasure) -> Vec<ActorId> {
        let id = self.state.current_level.clone();
        let place = self.place_at(room.min).to_owned();
        let Some((own, generic, odds)) = self.hostile_candidates(&place) else {
            return Vec::new();
        };
        let danger = self.danger(&place).saturating_add(hoard.danger);
        if danger == 0 {
            return Vec::new();
        }
        let (cells, edge) = self.guard_cells(room);
        let mut unseen: Vec<Pos> = (edge.iter().copied())
            .filter(|&p| !self.perception.sees_actors_at(p))
            .collect();
        let mut seen: Vec<Pos> = (edge.iter().copied())
            .filter(|&p| self.perception.sees_actors_at(p))
            .collect();
        let mut inner: Vec<Pos> = (cells.into_iter()).filter(|p| !edge.contains(p)).collect();
        let [least, most] = hoard.guardians;
        // The guardians: one stream of the room's (`hoard/guard/<level>/<room>`).
        let mut rng = draw!(
            self,
            "hoard/guard/{}/{},{}",
            self.state.current_level,
            room.min.x,
            room.min.y
        );
        let count = rng.range(i32::from(least), i32::from(most));
        let mut came = Vec::new();
        for _ in 0..count {
            let Some(creature) = danger::draw(&mut rng, &own, &generic, danger, &odds) else {
                break;
            };
            let from = [&mut unseen, &mut seen, &mut inner]
                .into_iter()
                .find(|cells| !cells.is_empty());
            let Some(cells) = from else {
                break;
            };
            let pos = cells.swap_remove(rng.index(cells.len()));
            let spawn = CreatureSpawn {
                creature,
                faction: None,
                alignment: None,
                npc: None,
                pos,
                route: Vec::new(),
                carry: Vec::new(),
                equipment: Default::default(),
                rolls_gear: true,
                asleep: false,
                status: Vec::new(),
            };
            came.push(travel::make_creature(
                &mut self.state,
                &self.content,
                &id,
                &spawn,
            ));
        }
        came
    }

    /// The cells of `room` a guardian may come on (walkable, free, no door or stairs), in cell
    /// order, and of them those on its edge: next to a cell that is outside it or not walkable.
    pub(super) fn guard_cells(&self, room: &SpecialRoom) -> (Vec<Pos>, Vec<Pos>) {
        let level = self.state.current();
        let content = &self.content;
        let walkable = |p: Pos| room.contains(p) && level.is_walkable(content, p);
        let cells: Vec<Pos> = (room.cells().into_iter())
            .filter(|&p| walkable(p))
            .filter(|&p| self.state.actor_at(&level.record.id, p).is_none())
            .filter(|&p| !level.is_door(content, p) && level.stairs_at(p).is_none())
            .collect();
        let edge = (cells.iter().copied())
            .filter(|&p| Dir::ALL.iter().any(|d| !walkable(p.step(*d))))
            .collect();
        (cells, edge)
    }
}
