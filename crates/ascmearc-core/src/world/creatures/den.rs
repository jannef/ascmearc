//! Sleepers (teeming dens; `docs/dev/special-rooms.md`): a creature
//! with a status that `sleeps` (Asleep; a den's sleepers are placed with it, `mapgen/den.rs`)
//! takes no turn ([`World::slumbers`], at the top of `creature_turn`) and is unaware of everyone
//! (`ambush.rs`: a sneak attack lands). Nothing wakes it with time; it wakes when
//!
//! - **a noise** reaches it ([`World::spread_noise`], where every noise is heard): at least its hearing
//!   threshold × its den's `wake` percent (100 % outside a den) where it lies;
//! - **a blow** or any other harm leaves it alive (`fight.rs::hurt`);
//! - a neighbour's **cry**: a sleeper that wakes cries out at once (a voice of its den's `cry`
//!   loudness where it lies, through [`World::make_noise_at`]; none outside a den), which may
//!   wake the next, and so on through the den: a cascade, deterministic, each sleeper waking
//!   once.
//!
//! Light and sight never wake a sleeper. Waking ends the status ("The goblin wakes up." when the
//! player sees it); the creature is an ordinary one from its next turn on.
//!
//! The player asleep (a hex turned back on its caster) is helpless as a sleeper is, but acts:
//! their next action wakes them (`World::spend_actions`, "You wake up."; #2674), unless a blow
//! does first. A creature's sleep never ends by time or by its turns.

use crate::content::ActionKind;
use crate::lang::Msg;
use crate::msg;
use crate::noise::{self, Act, Heard, Noise, VOICE_NOISE};
use crate::world::combat::fight;
use crate::world::{ActorId, World};

impl World {
    /// Creature `id`'s sleep, if it sleeps: its status that `sleeps` (Asleep).
    fn sleep_of(&self, id: ActorId) -> Option<crate::content::StatusId> {
        let actor = self.state.actors.get(&id)?;
        if actor.effects.is_empty() {
            return None;
        }
        (actor.effects.iter())
            .map(|e| e.status)
            .find(|&s| self.content.status(s).sleeps)
    }

    /// Whether actor `id` sleeps.
    pub(in crate::world) fn asleep(&self, id: ActorId) -> bool {
        self.sleep_of(id).is_some()
    }

    /// Creature `id`'s turn if it sleeps: it forgets what it heard and waits (a stride's waits
    /// at once while the player rests, as an idle creature away from them would: a sleeper costs
    /// next to nothing in a rest). `None`: it is awake and acts as usual.
    /// A disguised mimic (`mimic.rs`) waits the same way: it never acts until found out.
    pub(in crate::world) fn slumbers(&mut self, id: ActorId) -> Option<i64> {
        if !self.asleep(id) && !self.disguised(id) {
            return None;
        }
        if let Some(actor) = self.state.actors.get_mut(&id) {
            actor.heard.clear();
        }
        let wait = self.price_of(id, ActionKind::Wait);
        let times = if self.resting {
            i64::from(crate::world::turn::stride::STRIDE)
        } else {
            1
        };
        Some(wait.saturating_mul(times))
    }

    /// `noise` is heard on the current level: everyone it reaches loudly enough keeps it in
    /// their [`crate::world::Actor::heard`] list, and the sleepers it is loud enough for wake.
    pub(in crate::world) fn spread_noise(&mut self, noise: Noise) {
        let hearers = noise::hearers(&self.state, &self.content, noise);
        let mut woken = Vec::new();
        for (id, loudness) in hearers {
            if let Some(actor) = self.state.actors.get_mut(&id) {
                actor.heard.push(Heard {
                    kind: noise.kind,
                    at: noise.at,
                    loudness,
                });
            }
            if self.wakes_to(id, loudness) {
                woken.push(id);
            }
        }
        for id in woken {
            self.wake(id);
        }
    }

    /// Whether sleeper `id` wakes to a noise `loudness` loud where it lies: at least its
    /// hearing threshold × its den's `wake` percent.
    fn wakes_to(&self, id: ActorId, loudness: u16) -> bool {
        if !self.asleep(id) {
            return false;
        }
        let Some(actor) = self.state.actors.get(&id) else {
            return false;
        };
        let Some(threshold) = actor.hearing(&self.content) else {
            return false;
        };
        let level = self.state.current();
        let here = level.effects_at(&self.content, actor.pos);
        let percent = u64::from(here.swarm().map_or(100, |s| s.wake));
        u64::from(loudness) * 100 >= u64::from(threshold) * percent
    }

    /// Actor `id` wakes, if it sleeps: its sleep ends, the player is told if they see it, and it
    /// cries out (its den's `cry`), which may wake others.
    pub(in crate::world) fn wake(&mut self, id: ActorId) {
        let Some(sleep) = self.sleep_of(id) else {
            return;
        };
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        actor.effects.remove(sleep);
        let (pos, creature) = (actor.pos, actor.creature);
        // The player, woken before their next action would wake them (`spend_actions`): told.
        let def = self.content.status(sleep);
        if id == self.state.player && def.end.is_some() {
            let key = crate::content::data_line::status_end(def);
            self.say(crate::lang::data_line(crate::lang::Arg::said(key)));
        }
        if id != self.state.player && self.perception.sees_actors_at(pos) {
            let who = fight::creature(self.content.creature(creature));
            let text = Msg::new(msg::creatures::WAKES_UP).role("who", who);
            // Woken by the player's attack that found it asleep: after that attack's line.
            if self.sleeper_struck == Some(id) {
                self.news.push(text);
            } else {
                self.say(text);
            }
        }
        let level = self.state.current();
        let cry = (level.effects_at(&self.content, pos).swarm()).map_or(0, |s| s.cry);
        if cry > 0 {
            let percent = u32::from(cry) * 100 / u32::from(VOICE_NOISE);
            self.make_noise_at(id, Act::Mutter, percent);
        }
    }
}
