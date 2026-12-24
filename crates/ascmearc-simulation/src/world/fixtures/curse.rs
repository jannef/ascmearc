//! Cursed rooms: the dead rise. A creature that dies on a cell whose effects raise the dead
//! ([`crate::content::Here::rise`]: a cursed room, or a whole cursed level) and leaves a corpse
//! that can ([`Content::raised`]) is marked to rise ([`World::curse_corpse`], one line in
//! `fight.rs::creature_dies`): a [`Rising`] is kept in the level's state until it is due. At the
//! end of every turn ([`World::rise_tick`], beside the spawns) the risings due on the **current**
//! level rise: if a corpse of the dead's type still lies where it died, one is taken and what it
//! rises as stands there (or on the nearest free cell). A corpse picked up, eaten, or destroyed
//! meanwhile does not rise; one carried out and dropped elsewhere is not cursed again. Levels the
//! player is not on stay frozen, so what was due while they were away rises on their first turn
//! back; on a world, a chunk out of focus pauses its risings instead (`world/turn/freeze.rs`).

use crate::content::{Content, CreatureId, CreatureSpawn};
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::noise::Act;
use crate::rot;
use crate::time::GameTime;
use crate::world::combat::fight;
use crate::world::{World, levels::travel};
use serde::{Deserialize, Serialize};

/// One of the dead due to rise (kept in the level's state, saved and hashed).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rising {
    /// When it rises.
    pub(crate) at: GameTime,
    /// Where it died, where its corpse lies.
    pub(crate) pos: Pos,
    /// What died (whose corpse rises).
    pub(crate) from: CreatureId,
}

impl Rising {
    /// Whether its creature type is in `content` (a guard for loaded saves).
    pub(crate) fn is_valid_for(&self, content: &Content) -> bool {
        content.has_creature(self.from)
    }

    /// When it rises.
    pub fn at(&self) -> GameTime {
        self.at
    }

    /// Where its corpse lies.
    pub fn pos(&self) -> Pos {
        self.pos
    }

    /// What died.
    pub fn dead(&self) -> CreatureId {
        self.from
    }
}

impl World {
    /// Creature `dead` has just died (its corpse, if any, left at its cell): if the effects there
    /// raise the dead and it may rise, its rising is kept; returns the line the player is told,
    /// if they saw it.
    pub(in crate::world) fn curse_corpse(&mut self, dead: &crate::world::Actor) -> Option<Msg> {
        let content = self.content.clone();
        let now = self.state.time;
        let after = self.effects_at(&dead.level, dead.pos).rise()?;
        let corpse = rot::corpse_left(&content, dead.creature, now)?;
        content.raised(&corpse, now).ok()?;
        let rising = Rising {
            at: now + after,
            pos: dead.pos,
            from: dead.creature,
        };
        self.state
            .levels
            .get_mut(dead.level.as_str())?
            .risings
            .push(rising);
        let seen =
            dead.level == self.state.current_level && self.perception.sees_actors_at(dead.pos);
        seen.then(|| {
            Msg::new(msg::fixtures::CORPSE_TWITCHES)
                .role("dead", fight::creature(content.creature(dead.creature)))
        })
    }

    /// The end of a turn: every rising due on the current level rises, in the order they died.
    /// One on a chunk of a world out of focus (frozen, or stored with its corpse out of the level,
    /// `world/turn/stored.rs`) waits until the chunk is in focus again, its moment shifted by the
    /// time it was frozen (`world/turn/freeze.rs`).
    pub(in crate::world) fn rise_tick(&mut self) {
        let now = self.state.time;
        let level = self.state.current_mut();
        if level.risings.is_empty() {
            return;
        }
        let risings = std::mem::take(&mut level.risings);
        let (due, waiting): (Vec<Rising>, Vec<Rising>) = risings
            .into_iter()
            .partition(|r| r.at <= now && level.in_focus(r.pos));
        level.risings = waiting;
        for rising in due {
            if self.state.death.is_some() {
                return;
            }
            self.rise(rising);
        }
    }

    /// `rising` is due: if a corpse of its dead still lies where it died, one is taken and the
    /// risen creature stands there (or on the nearest free cell). The player is told if they see
    /// it, else they may hear it groan.
    fn rise(&mut self, rising: Rising) {
        let content = self.content.clone();
        let Some(corpse) = content.corpse_of(rising.from) else {
            return;
        };
        let (id, now) = (self.state.current_level.clone(), self.state.time);
        let level = self.state.current_mut();
        let mut pile = level.objects_at(rising.pos).to_vec();
        let Some(at) = pile.iter().position(|s| s.object == corpse) else {
            return;
        };
        let Ok(into) = content.raised(&pile[at], now) else {
            return;
        };
        pile[at].count -= 1;
        if pile[at].count == 0 {
            pile.remove(at);
        }
        level.set_pile(rising.pos, pile);
        let spawn = CreatureSpawn::bare(into, self.free_cell_near(&id, rising.pos));
        let risen = travel::make_creature(&mut self.state, &content, &id, &spawn);
        let seen =
            self.perception.sees_actors_at(rising.pos) || self.perception.sees_actors_at(spawn.pos);
        if seen {
            let (dead, risen) = (
                fight::creature(content.creature(rising.from)),
                fight::creature(content.creature(into)),
            );
            self.say(
                Msg::new(msg::fixtures::CORPSE_RISES)
                    .role("dead", dead)
                    .role("risen", risen),
            );
        } else {
            self.make_noise_at(risen, Act::Mutter, 100);
        }
    }

    /// The risings due on the current level, in the order they died (dev dumps).
    pub fn risings(&self) -> &[Rising] {
        &self.state.current().risings
    }
}
