//! Sleepers (teeming dens; `docs/dev/world.md`): a creature
//! with a status that `sleeps` (Asleep; a den's sleepers are placed with it, `mapgen/den.rs`)
//! takes no turn ([`World::sleep_on`], at the top of `creature_turn`) and is unaware of everyone
//! (`ambush.rs`: a sneak attack lands). Nothing wakes it with time; it wakes when
//!
//! - **a noise** it hears ([`World::spread_noise`], `world/turn/hearing.rs`, where every noise is
//!   heard) at its den's `wake` stage or louder (`"loud"`; any stage outside a den);
//! - **a blow** or any other harm leaves it alive (`fight.rs::hurt`);
//! - a neighbour's **cry**: a sleeper that wakes cries out at once (a voice of its den's `cry`
//!   loudness where it lies, through [`World::make_noise_at`]; none outside a den), which may
//!   wake the next, and so on through the den: a cascade, deterministic, each sleeper waking
//!   once.
//!
//! Light and sight never wake a sleeper. Waking ends the status ("The goblin wakes up." when the
//! player sees it); the creature is an ordinary one from its next turn on.
//!
//! The player asleep (a hex turned back on its caster, a night hag's Slumber) is helpless as a
//! sleeper is, but acts: the action they take asleep is followed by the sleep's `player_turns`
//! lost turns, a wait's price each, through which they sleep on ([`World::doze`]); then they wake
//! ("You wake up."). A blow wakes them sooner and gives back the lost turns not yet slept
//! ([`World::roused`]). With no `player_turns`, the action itself wakes them
//! (`World::spend_actions`). A creature's sleep never ends by time or by its turns.

use crate::content::ActionKind;
use crate::lang::Msg;
use crate::msg;
use crate::noise::{Act, VOICE_NOISE, Volume};
use crate::world::combat::fight;
use crate::world::{ActorId, World};

/// The energy `energy` with `back` given back, which makes no one more than ready (0).
pub(super) fn given_back(energy: i64, back: i64) -> i64 {
    energy.saturating_add(back).min(0).max(energy)
}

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

    /// As the player's turn begins (`run_turn`, as [`World::faint`] does): if they sleep, but
    /// not from a sleep given during the action just taken, they sleep on for the sleep's
    /// `player_turns`, each a wait's price. Returns that price (0 for none), kept in `dozing`
    /// so that a blow may give back what is left ([`World::roused`]).
    pub(in crate::world) fn doze(&mut self) -> i64 {
        let player = self.state.player;
        self.action.dozing = 0;
        let Some(sleep) = self.sleep_of(player) else {
            return 0;
        };
        let turns = self.content.status(sleep).player_turns;
        if turns == 0 || self.fresh.contains(&(player, sleep)) {
            return 0;
        }
        let wait = self.price_of(player, ActionKind::Wait);
        self.action.dozing = wait.saturating_mul(i64::from(turns));
        self.action.dozing
    }

    /// The player's energy `energy` while the turn runs, once a blow has woken them from a doze
    /// ([`World::doze`]): the lost turns not yet slept are given back, so they act as soon as
    /// the action they took is paid for. Unchanged while they sleep on or did not doze.
    pub(in crate::world) fn roused(&mut self, energy: i64) -> i64 {
        if self.action.dozing == 0 || self.asleep(self.state.player) {
            return energy;
        }
        given_back(energy, std::mem::take(&mut self.action.dozing))
    }

    /// As the player's turn ends: a doze slept to its end ([`World::doze`]) wakes them.
    pub(in crate::world) fn doze_ends(&mut self) {
        if std::mem::take(&mut self.action.dozing) > 0 {
            self.wake(self.state.player);
        }
    }

    /// Whether actor `id` sleeps.
    pub(in crate::world) fn asleep(&self, id: ActorId) -> bool {
        self.sleep_of(id).is_some()
    }

    /// Creature `id`'s turn if it sleeps: it forgets what it heard and waits (a stride's waits
    /// at once while the player rests, as an idle creature away from them would: a sleeper costs
    /// next to nothing in a rest). `None`: it is awake and acts as usual.
    /// A disguised mimic (`mimic.rs`) waits the same way: it never acts until found out.
    pub(in crate::world) fn sleep_on(&mut self, id: ActorId) -> Option<i64> {
        if !self.asleep(id) && !self.disguised(id) {
            return None;
        }
        if let Some(actor) = self.state.actors.get_mut(&id) {
            actor.heard.clear();
        }
        Some(match self.resting() {
            true => self.waits_ahead(id),
            false => self.price_of(id, ActionKind::Wait),
        })
    }

    /// Whether sleeper `id` wakes to a noise it heard at stage `volume`: at its den's `wake`
    /// stage or louder (any stage outside a den).
    pub(in crate::world) fn wakes_to(&self, id: ActorId, volume: Volume) -> bool {
        if !self.asleep(id) {
            return false;
        }
        let Some(actor) = self.state.actors.get(&id) else {
            return false;
        };
        let level = self.state.current();
        let here = level.effects_at(&self.content, actor.pos);
        volume >= here.swarm().map_or(Volume::Faint, |s| s.wake)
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
        // Not `ended`: a waking is said below, at once.
        actor.edit(&self.content).effects.remove(sleep);
        let (pos, creature) = (actor.pos, actor.creature);
        // The player, woken by a blow or at the end of their doze (`doze_ends`): told.
        let def = self.content.status(sleep);
        if id == self.state.player && def.end.is_some() {
            let key = crate::content::data_line::status_end(def);
            self.say(crate::lang::data_line(crate::lang::Arg::said(key)));
        }
        if id != self.state.player && self.perception.sees_actors_at(pos) {
            let who = fight::creature(self.content.creature(creature));
            let text = Msg::new(msg::creatures::WAKES_UP).role("who", who);
            // Woken by the player's attack that found it asleep: after that attack's line.
            if self.action.sleeper_struck == Some(id) {
                self.action.news.push(text);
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
