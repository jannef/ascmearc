//! Hunger in the turn pipeline ([`crate::hunger`]).
//!
//! Game time burns the player's nutrition as the scheduler moves the clock, so long actions,
//! rests, and overworld journeys burn it too, at their body's resting pace
//! ([`World::hunger_percent`], `crate::body`): it is one of the things that happen while the
//! player lives through the time ([`World::pass_time`], `status.rs`), each state change a moment
//! of its own ([`World::until_hungrier`]), so it makes no difference how the time is cut up. An
//! activity (walking, fighting, digging, swimming, climbing, struggling) burns its own time once
//! more at its intensity above idle ([`World::exert`], charged as the turn runs,
//! [`World::burn_exertion`]). The state it puts them in takes effect:
//! - **Weak** (and worse) saps Strength and Dexterity where combat and burden use them
//!   ([`crate::world::Actor::effective_stats`]);
//! - **Fainting** (and Starving): at the start of each turn the player may faint (one draw of the
//!   gameplay stream), losing turns while the others act ([`World::faint`]);
//! - **Starving**: no hit points come back ([`World::healing_rate`], the one pace), and some are
//!   lost by the clock ([`World::digest`]), until the player starves to death; a rest does not
//!   sleep through that: the first hit point lost stops it ([`World::starving_stops_rest`]);
//! - **Bloated**: every price the player pays is raised, as a burden raises it
//!   ([`World::bloated`], applied in `schedule.rs`).
//!
//! The player is told when their state changes; getting hungrier (into Hungry or worse) is a
//! message that stops a rest, the rest are only logged.

use crate::content::{ActionKind, Activity, Effect, IDLE};
use crate::hunger::Hunger;
use crate::msg;
use crate::rng::draw;
use crate::talent::TalentMods;
use crate::time::GameTime;
use crate::world::{ActorId, Cause, Death, World};

impl World {
    /// How much the player needs to eat at rest, in percent of the reference body (the player
    /// creature's `weight`): their true body's pace ([`crate::body::pace`] of
    /// [`crate::body::of`]; a form's body never counts), 100 without a character.
    pub(in crate::world) fn hunger_percent(&self) -> u16 {
        let content = &self.content;
        let body = (self.state.character.as_ref()).map_or(100, |c| {
            let reference = content.ids().player.map_or(0, |p| content.creature(p).weight);
            let mass = crate::body::of(content, c, &self.state.player().stats);
            crate::body::pace(mass, u64::from(reference))
        });
        // Then their talents (Lean) and what they wear (of Sustenance: hunger comes slower): a
        // signed percent of that pace, at least 1. Sustenance does nothing for one the ratfolk
        // craving has stripped (`craving.rs`); of Hunger still bites.
        let player = self.state.player();
        let worn = player.mods().get(Effect::Hunger);
        let worn = if worn > 0 && self.unshielded() {
            0
        } else {
            worn
        };
        let percent = player.talent_mods(&self.content).hunger.hunger_percent - worn;
        let pace = TalentMods::scaled(u64::from(body), percent);
        u16::try_from(pace).unwrap_or(u16::MAX).max(1)
    }

    /// How hungry the player is; `None` when nobody hungers.
    pub(in crate::world) fn player_hunger(&self) -> Option<Hunger> {
        self.state.player().hunger(&self.content)
    }

    /// How long from now, in seconds, until hunger next changes something for actor `id` (at
    /// least 1): its next state ([`Hunger`]) while it is not Starving, else the next hit point
    /// starving costs it. `None` for an actor that does not hunger.
    pub(in crate::world) fn until_hungrier(&self, id: ActorId) -> Option<u64> {
        let def = self.content.hunger()?;
        let fed = self.state.actors.get(&id)?.rare().satiation?;
        let state = def.state(fed.nutrition);
        Some(
            match def.least(state) {
                Some(least) => {
                    let points = u64::try_from(i64::from(fed.nutrition) - i64::from(least) + 1);
                    let per_point = u64::from(def.burn_seconds.max(1)) * 100;
                    let need = points.unwrap_or(1).saturating_mul(per_point) - fed.banked;
                    need.div_ceil(u64::from(self.hunger_percent().max(1)))
                }
                None => {
                    u64::from(def.starve.seconds.max(1)).saturating_sub(u64::from(fed.starving))
                }
            }
            .max(1),
        )
    }

    /// `seconds` of game time pass for actor `id`'s hunger, within which its state stays as it is
    /// ([`World::until_hungrier`]): its nutrition burns, and while it is Starving the time costs
    /// hit points. Returns the hit points lost, and its state before.
    pub(in crate::world) fn digest(&mut self, id: ActorId, seconds: u64) -> (i32, Option<Hunger>) {
        let content = self.content.clone();
        let Some(def) = content.hunger() else {
            return (0, None);
        };
        // An actor that does not hunger has nothing to digest: no edit, so nothing made again.
        if (self.state.actors.get(&id)).is_none_or(|a| a.rare().satiation.is_none()) {
            return (0, None);
        }
        let percent = self.hunger_percent();
        // Starving's damage, as hunger's harm falls on it (the ratfolk craving's doubled).
        let damage = (self.state.actors.get(&id)).map_or(def.starve.damage, |a| {
            let harm = a
                .talent_mods(&content)
                .hunger
                .harm(i32::from(def.starve.damage));
            u16::try_from(harm).unwrap_or(u16::MAX)
        });
        // Its numbers are made again only as it crosses Weak (`Actor::change_satiation`).
        let Some((before, was, now, lost)) = (self.state.actors.get_mut(&id)).and_then(|a| {
            a.change_satiation(&content, |fed| {
                let before = def.state(fed.nutrition);
                let was = fed.nutrition;
                fed.burn(seconds, percent, def.burn_seconds);
                let now = fed.nutrition;
                let lost = if before == Hunger::Starving {
                    fed.starve(seconds, def.starve.seconds, damage)
                } else {
                    fed.starving = 0;
                    0
                };
                (before, was, now, lost)
            })
        }) else {
            return (0, None);
        };
        // Each hit point the player starves away may cost Toughness marks.
        if id == self.state.player && lost > 0 {
            self.stat_deed_times(crate::content::StatDeed::Starved, lost.unsigned_abs());
        }
        if id == self.state.player && before == Hunger::Bloated {
            self.train_bloated(was, now);
        }
        (lost, Some(before))
    }

    /// The player, Bloated, digested from `was` nutrition down to `now`: with Second breakfast
    /// (`bloated_training`, every `every` points) each multiple of `every` passed on the way
    /// down is a `bloated` use of stat training ([`crate::content::StatUse::Bloated`]), one
    /// after another (each its rules' draws in turn), so the marks and the training stream are
    /// the same however the time is cut.
    fn train_bloated(&mut self, was: i32, now: i32) {
        let Some(every) = (self.state.player().talent_mods(&self.content).hunger).bloated_training
        else {
            return;
        };
        let every = i32::from(every.max(1));
        for _ in 0..(was.div_euclid(every) - now.div_euclid(every)) {
            self.train_stat(crate::content::StatUse::Bloated);
        }
    }

    /// A hit point lost to starving stops a rest, which would otherwise run on
    /// to the player's death; the other long actions are short and may be what saves them (a
    /// meal), so they go on. A traveller's step says nothing: the question was asked before it.
    pub(super) fn starving_stops_rest(&mut self, id: ActorId) {
        if self.resting && id == self.state.player {
            self.say(msg::health::WASTING_AWAY);
        }
    }

    /// The player's action is `activity` (`[activity]` in `data/hunger.toml`): its time burns
    /// once more at its intensity less idle as the turn runs ([`World::burn_exertion`]). An
    /// action of several activities counts the hardest. Lean (`no_exertion`) counts none harder
    /// than walking.
    pub(in crate::world) fn exert(&mut self, activity: Activity) {
        let Some(def) = self.content.hunger() else {
            return;
        };
        let mut intensity = def.activity.of(activity);
        if (self.state.player().talent_mods(&self.content).hunger).no_exertion {
            intensity = intensity.min(def.activity.of(Activity::Walk));
        }
        self.exertion = self.exertion.max(intensity);
    }

    /// The player's action, of energy `price`, was an activity ([`World::exert`]): its time
    /// (`price` over their speed) burns again at the intensity above idle, the intensity first
    /// multiplied by the slowdown of the load they carry (`Burden::slow`), at their pace.
    pub(in crate::world) fn burn_exertion(&mut self, price: i64) {
        let intensity = std::mem::take(&mut self.exertion);
        let content = self.content.clone();
        let (Some(def), Some(before)) = (content.hunger(), self.player_hunger()) else {
            return;
        };
        if intensity <= IDLE {
            return;
        }
        let player = self.state.player;
        let loaded = self.load_of(player).penalty().slow(i64::from(intensity));
        let extra = u64::try_from(loaded - i64::from(IDLE)).unwrap_or(0);
        let speed = u64::from(self.state.player().speed().max(1));
        // In second-percents: price / speed seconds at pace × extra / 100 percent.
        let price = u64::try_from(price).unwrap_or(0);
        let pace = u64::from(self.hunger_percent());
        let burned = price.saturating_mul(pace).saturating_mul(extra) / (100 * speed);
        if let Some(me) = self.state.actors.get_mut(&player) {
            me.change_satiation(&content, |fed| {
                fed.burn(burned, 1, def.burn_seconds);
            });
        }
        self.hunger_news(before);
    }

    /// As a turn begins, a player who is Fainting or Starving may faint (one draw of the gameplay
    /// stream, while the chance is not 0): they lose turns, a wait each, while the others act.
    /// Long fast never faints (no draw). Returns the price of the turns lost (0 if they did not
    /// faint).
    pub(in crate::world) fn faint(&mut self) -> i64 {
        let content = self.content.clone();
        let Some(def) = content.hunger() else {
            return 0;
        };
        if def.faint.chance == 0 || !self.player_hunger().is_some_and(Hunger::faints) {
            return 0;
        }
        let mods = self.state.player().talent_mods(&content);
        if mods.hunger.no_hunger_weakness {
            return 0;
        }
        // Hunger's harm (the ratfolk craving's doubled), never past always.
        let chance = mods.hunger.harm(i32::from(def.faint.chance)).clamp(0, 100);
        if !draw!(self, "hunger/faint/player").chance(chance.unsigned_abs()) {
            return 0;
        }
        self.say(msg::health::FAINT);
        self.stat_deed(crate::content::StatDeed::Fainted);
        let wait = self.price_of(self.state.player, ActionKind::Wait);
        wait.saturating_mul(i64::from(def.faint.turns))
    }

    /// `price` as the player pays it while Bloated: raised by `[bloated] slow` percent (rounded
    /// up to a whole unit of energy), like a burden; as it is for anyone else. One whom Bloated
    /// never slows (`bloated_unslowed`, the halflings' Second breakfast) pays the price as it is.
    pub(in crate::world) fn bloated(&self, id: crate::world::ActorId, price: i64) -> i64 {
        let Some(def) = self.content.hunger() else {
            return price;
        };
        let bloated = (self.state.actors.get(&id)).is_some_and(|a| {
            a.hunger(&self.content) == Some(Hunger::Bloated)
                && !a.talent_mods(&self.content).hunger.bloated_unslowed
        });
        if !bloated {
            return price;
        }
        let slow = i64::from(def.bloated_slow);
        price.saturating_mul(slow).saturating_add(99) / 100
    }

    /// Says how the player's hunger changed since it was `before`: getting hungrier, into Hungry
    /// or worse, stops a rest; satiation wearing off and being fed are only logged.
    pub(in crate::world) fn hunger_news(&mut self, before: Hunger) {
        let Some(now) = self.player_hunger() else {
            return;
        };
        let Some(id) = Hunger::news(before, now) else {
            return;
        };
        if Hunger::worsens(before, now) {
            self.say(id);
        } else {
            self.note(id);
        }
    }

    /// The player dies of `cause` at moment `when`, hunger or overeating: the run ends there (no
    /// creature killed them, so no [`crate::Event::Died`]).
    pub(in crate::world) fn die_of(&mut self, cause: Cause, when: GameTime) {
        if self.state.death.is_some() {
            return;
        }
        let player = self.player_mut();
        player.hp = player.hp.min(0);
        self.state.death = Some(Death {
            turn: self.state.turn,
            time: when,
            place: crate::lang::Arg::from(self.state.current().record.name),
            by: None,
            of: None,
            cause: Some(cause),
        });
        let line = cause.message(self);
        self.say(line);
    }
}
