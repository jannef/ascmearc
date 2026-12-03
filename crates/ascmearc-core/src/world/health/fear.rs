//! The fear rule (#2579): one rule for every source of fear, a status that `flees`
//! (Frightened). Everyone is equal before it, the player as any creature.
//!
//! - **Who pays no heed** ([`World::fearless`], no draw): the mindless (`Content::has_mind`:
//!   the mindless undead, constructs, vermin, the animated), whoever is immune to the status by
//!   type or talent (Oath of the grim), and whoever wears a unique that wards it off (the player
//!   is told of the ward, as [`World::afflict`] tells it).
//! - **The check**: the target's Willpower against the source's difficulty, the shared check of
//!   a status resisted ([`World::resists_on`]: the effective modifier, what talents add to every
//!   Willpower check, and the player's Knowledge of a creature that frightens them; made, it
//!   trains Willpower). No automatic ends (`check.rs`).
//! - **Failed**: the target suffers the status for the source's degrees (a number, or a roll
//!   clamped to 1 and the status's `max`), caused by the source's actor.
//!
//! The sources keep their own reach, difficulty, and words: Gorthak's roar (`roar.rs`, once a
//! fight), War cry and Intimidate (`war_cry.rs`, `intimidate.rs`), Hound's bay
//! (`sign_picks.rs`, a threat as War cry's), Wrathful smite (`smite.rs`), a creature's blow or
//! gaze that carries fear (`status.rs` `World::rider`, a rider whose `check` is Willpower, the
//! loader's rule), and the fear of a spell, a rod, a drink, or a miscast, whose data gives a
//! `difficulty` beside the status (the loaders' rule; [`World::lay_status`]): the Fear spell (cast,
//! read, or a vial of nightmares thrown), Rebuke, a rod of terror, a vial of nightmares drunk,
//! and a miscast's flinch. Rebuke is the one exception to who pays no heed: its fear
//! `takes_mindless`, so the mindless dead take it with no check ([`Fear::mindless`]). A
//! creature's aura of fear asks [`World::heedless`] before its own Willpower check
//! (`aura.rs`), and a ward is told of when that check fails, as [`World::afflict`] tells it.
//!
//! Determinism: one stream per fright, `fear/<source>/<target key>`: the check's two draws,
//! then the degrees' roll if they are rolled and it failed. A fearless target, and a mindless
//! one that Rebuke takes, draws nothing.

use crate::action::Event;
use crate::content::StatusId;
use crate::dice::Dice;
use crate::lang::{Arg, data_line};
use crate::rng::draw;
use crate::stats::Stat;
use crate::world::{ActorId, World};

/// A fright from one source: what it causes, the check it asks, and for how long.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) struct Fear {
    /// The source, named in the draw's label (`roar`, `war_cry`, `smite`, `rider`).
    pub source: &'static str,
    /// The status it causes (Frightened).
    pub status: StatusId,
    /// The Willpower check's difficulty.
    pub difficulty: i32,
    /// The degrees a failed check suffers.
    pub degrees: Degrees,
    /// Whether the mindless take it with no check rather than pay it no heed (Rebuke).
    pub mindless: bool,
}

/// The degrees of a [`Fear`].
#[derive(Clone, Copy, Debug)]
pub(in crate::world) enum Degrees {
    /// So many.
    Fixed(u16),
    /// Rolled after the failed check, from 1 to the status's `max`.
    Rolled(Dice),
}

/// How a target took a [`Fear`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Fright {
    /// It has no mind, is immune, or is warded: no check was made.
    NoHeed,
    /// It made the check.
    Stands,
    /// It failed and suffers the status.
    Quails,
}

impl World {
    /// Whether `target` pays fear of `status` no heed (module docs): no mind, immune by type or
    /// talent, or warded by a unique. Gone: yes.
    pub(in crate::world) fn fearless(&self, target: ActorId, status: StatusId) -> bool {
        self.heedless(target, status) || self.warded(target, status)
    }

    /// [`World::fearless`] but for a ward: no mind, or immune by type or talent. Gone: yes.
    pub(in crate::world) fn heedless(&self, target: ActorId, status: StatusId) -> bool {
        !self.has_mind(target) || self.immune_to_fear(target, status)
    }

    /// Whether `target` is immune to `status` by its type or its talents. Gone: yes.
    fn immune_to_fear(&self, target: ActorId, status: StatusId) -> bool {
        let Some(them) = self.state.actors.get(&target) else {
            return true;
        };
        let content = &self.content;
        content.creature(them.creature).immune.contains(&status)
            || (!them.talents.is_empty()
                && (them.talent_mods(content).vigour.immune_statuses).contains(&status))
    }

    /// Whether `target` wears a unique that wards `status` off.
    fn warded(&self, target: ActorId, status: StatusId) -> bool {
        (self.state.actors.get(&target)).is_some_and(|a| a.ward(&self.content, status).is_some())
    }

    /// The fear a source whose data gives a Willpower `difficulty` lays as `status` at
    /// `degrees` (module docs): `Some` when the status flees and the source has one.
    pub(in crate::world) fn fear_of(
        &self,
        source: &'static str,
        (status, degrees): (StatusId, u16),
        difficulty: Option<i32>,
        mindless: bool,
    ) -> Option<Fear> {
        let difficulty = difficulty.filter(|_| self.content.status(status).flees)?;
        Some(Fear {
            source,
            status,
            difficulty,
            degrees: Degrees::Fixed(degrees),
            mindless,
        })
    }

    /// `by` (if anyone) lays `status` at `degrees` on `target`: by the fear rule when it is
    /// `fear` ([`World::fear_of`]), else afflicted as it is. How a fright took; `None`: no fear.
    pub(in crate::world) fn lay_status(
        &mut self,
        by: Option<ActorId>,
        target: ActorId,
        (status, degrees): (StatusId, u16),
        fear: Option<Fear>,
        events: &mut Vec<Event>,
    ) -> Option<Fright> {
        match fear {
            Some(fear) => Some(self.frighten(by, target, fear, events)),
            None => {
                self.afflict(target, status, degrees, by, events);
                None
            }
        }
    }

    /// `by` (if anyone) frightens `target` with `fear` (module docs): no heed, or the
    /// Willpower check and, failed, the status.
    pub(in crate::world) fn frighten(
        &mut self,
        by: Option<ActorId>,
        target: ActorId,
        fear: Fear,
        events: &mut Vec<Event>,
    ) -> Fright {
        let key = self.state.actors.key(target);
        if fear.mindless && !self.has_mind(target) && !self.immune_to_fear(target, fear.status) {
            // Taken with no check (Rebuke's hold on the mindless): `afflict` keeps a ward out,
            // and tells of it.
            let mut rng = draw!(self, "fear/{}/{key}", fear.source);
            let degrees = self.fear_degrees(fear, &mut rng);
            self.afflict(target, fear.status, degrees, by, events);
            return if self.suffers_fear(target, fear.status) {
                Fright::Quails
            } else {
                Fright::NoHeed
            };
        }
        if self.fearless(target, fear.status) {
            // A ward is told of, as `afflict` tells it.
            let ward =
                (self.state.actors.get(&target)).and_then(|a| a.ward(&self.content, fear.status));
            if let Some(key) = ward.filter(|_| target == self.state.player) {
                self.say(data_line(Arg::said(key)));
            }
            return Fright::NoHeed;
        }
        let mut rng = draw!(self, "fear/{}/{key}", fear.source);
        if self.resists_on(&mut rng, target, by, Stat::Willpower, fear.difficulty, 0) {
            return Fright::Stands;
        }
        let degrees = self.fear_degrees(fear, &mut rng);
        self.afflict(target, fear.status, degrees, by, events);
        Fright::Quails
    }

    /// The degrees `fear` lays: its number, or its roll from `rng` clamped to 1 and the
    /// status's `max`.
    fn fear_degrees(&self, fear: Fear, rng: &mut crate::rng::Rng) -> u16 {
        match fear.degrees {
            Degrees::Fixed(n) => n,
            Degrees::Rolled(dice) => {
                let max = i32::from(self.content.status(fear.status).max).max(1);
                u16::try_from(dice.roll(rng).clamp(1, max)).unwrap_or(1)
            }
        }
    }

    /// Whether `target` suffers `status` now.
    fn suffers_fear(&self, target: ActorId, status: StatusId) -> bool {
        (self.state.actors.get(&target)).is_some_and(|a| a.effects.get(status).is_some())
    }
}
