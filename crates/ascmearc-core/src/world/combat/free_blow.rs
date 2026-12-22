//! Free blows: the blows the end of a melee attack may bring, and the blows others get in.
//! [`World::free_blow`] is the one place each is decided, on its [`Cue`] (an attack's own further
//! blows at its target are its hands', `hands.rs`):
//!
//! - a **cleave**: when an attack's blows kill its target, a blow at another hostile beside the
//!   striker, the next clockwise from where the target fell; one per attack, or with great
//!   cleave another after each cleave that kills;
//! - a **riposte**: when a blow of a melee attack missed by its target's Parry, a blow back at
//!   the attacker once the attack is over;
//! - an **opportunist's blow**: a hostile stepping away from beside the striker is struck as it
//!   turns to go, before it leaves its cell (it may not live to take the step).
//!
//! Each is a blow like any other (its own event, blood, wounds, kills, and marks), free (no time,
//! no exertion), and silent but the opportunist's, an attack of its own (the others follow a blow
//! that made the noise of the fight). A free blow brings none of its own but a cleave after a
//! cleave, so free blows never chain past the hostiles around. The player's are said as they
//! strike; what they strike in another's turn (a riposte, an opportunist's blow) waits until that
//! turn's reports have been said, so it never comes before what it answers.
//!
//! Who gets which is switched per actor ([`FreeBlows`], read through
//! [`World::free_blows_of`]): talents and class abilities switch them on. A trigger that does not
//! fire draws nothing from the gameplay stream, so fights without free blows are unchanged. The
//! Gatekeeper gift's blow is struck by chance, by the stance ([`World::gatekeeper_odds`]), drawn
//! from a stream of the approach's own, never the gameplay stream.

use super::blow::Made;
use super::melee::MeleeBlow;
use super::powers::{Moments, Situation};
use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Category, Profile, Strike};
use crate::content::{Stance, Trigger};
use crate::geom::{Dir, Pos};
use crate::rng::Rng;
use crate::world::{Actor, ActorId, World};
use serde::{Deserialize, Serialize};

/// The free blows an actor is given: the switches talents and class
/// abilities turn on. None by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeBlows {
    /// A blow of its melee attack that kills gives it a blow at another hostile beside it.
    pub cleave: bool,
    /// Cleaving goes on while the blows kill (it cleaves as `cleave` does, and more).
    pub great_cleave: bool,
    /// A melee attack on it that its Parry made miss gives it a blow back.
    pub riposte: bool,
    /// A hostile stepping away from beside it gives it a blow.
    pub opportunist: bool,
    /// Its melee attacks with nothing in hand strike twice, the second blow at −2.
    pub flurry: bool,
    /// A hostile stepping up beside it gives it a blow (Gatekeeper).
    pub gatekeeper: bool,
}

impl FreeBlows {
    /// Whether it gets none.
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// Those of either: what the actor's own switches and its talents' give together.
    pub fn either(self, other: Self) -> Self {
        Self {
            cleave: self.cleave || other.cleave,
            great_cleave: self.great_cleave || other.great_cleave,
            riposte: self.riposte || other.riposte,
            opportunist: self.opportunist || other.opportunist,
            flurry: self.flurry || other.flurry,
            gatekeeper: self.gatekeeper || other.gatekeeper,
        }
    }
}

/// What happened that may give a blow more, as [`World::free_blow`] is asked: by the striker,
/// at the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Cue {
    /// The striker's melee attack on the target is over, `parried` if one of its blows missed by
    /// the target's Parry: a cleave if it killed the target, else its riposte.
    Attacked { parried: bool },
    /// The striker's cleave at the target is over: another, with great cleave, if it killed.
    Cleaved,
    /// The target is about to step away from beside the striker, out of its reach.
    Leaves,
    /// The target has just stepped up beside the striker.
    Approaches,
}

/// What a blow more is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Free {
    /// The off hand's blow, or a shield bash, after an attack's first; or a grown hand's
    /// (`extra_limbs.rs`).
    Second,
    /// At another hostile, after a kill.
    Cleave,
    /// Back at a blow the striker's Parry made miss.
    Riposte,
    /// At a hostile stepping away.
    Opportunist,
    /// At a hostile stepping up beside (Gatekeeper).
    Gatekeeper,
}

impl Free {
    /// Whether it makes the noise of an attack: only the opportunist's, an attack of its own.
    pub(super) fn noisy(self) -> bool {
        matches!(self, Free::Opportunist | Free::Gatekeeper)
    }

    /// Whether it is struck in another's turn (in answer to what they did).
    fn out_of_turn(self) -> bool {
        matches!(self, Free::Riposte | Free::Opportunist | Free::Gatekeeper)
    }
}

/// A blow more ([`World::free_blow`]): who strikes whom, what it is, and with what.
#[derive(Clone, Debug)]
pub(in crate::world) struct FreeBlow {
    pub(in crate::world) by: ActorId,
    pub(in crate::world) at: ActorId,
    pub(in crate::world) kind: Free,
    /// Where in the striker's inventory what it is made with lies: another hand's weapon or the
    /// shield; `None` for a blow with what the striker wields (else its natural attack or bare
    /// hands).
    pub(in crate::world) with: Option<usize>,
    pub(in crate::world) profile: Profile,
}

/// Whether `blow` missed by its target's Parry.
pub(in crate::world) fn parried(blow: Option<Blow>) -> bool {
    blow.is_some_and(|b| {
        b.strike
            == Strike::Missed {
                by: Some(Category::Parry),
            }
    })
}

impl World {
    /// The free blows actor `actor` is given: the one place the switches are read.
    pub(in crate::world) fn free_blows_of(&self, actor: &Actor) -> FreeBlows {
        // Its own switches (class abilities), those its talents turn on, and those its weapon
        // abilities do with what it holds (`weapon_ability.rs`).
        let blows = (actor.rare().free_blows)
            .either(actor.talent_mods(&self.content).offence.free_blows)
            .either(self.ability_switches(actor).free_blows);
        // Averted (`avert.rs`), the player strikes no free blow at all.
        if self.averted(actor.id) {
            return FreeBlows::default();
        }
        // Flat-footed (Stunned), it strikes nothing out of its turn (`surprise.rs`).
        if self.off_guard(actor.id) {
            return FreeBlows {
                riposte: false,
                opportunist: false,
                gatekeeper: false,
                ..blows
            };
        }
        blows
    }

    /// Whether actor `id` still stands to strike or be struck: alive, and the run not over.
    pub(in crate::world) fn stands(&self, id: ActorId) -> bool {
        self.state.death.is_none() && self.state.actors.contains_key(&id)
    }

    /// The free blow, by actor `striker` at `target`, that `cue` gives, if any. The one place a
    /// blow outside an attack's own is decided; it neither draws nor spends:
    /// - [`Cue::Attacked`]: `striker`'s attack is over: a cleave if it killed `target`, else
    ///   `target`'s riposte;
    /// - [`Cue::Cleaved`]: another cleave, with great cleave, after one that killed `target`;
    /// - [`Cue::Leaves`]: `target` steps away from beside `striker`: the opportunist's blow;
    /// - [`Cue::Approaches`]: `target` stepped up beside `striker`: the gatekeeper's blow.
    fn free_blow(&self, striker: ActorId, target: ActorId, cue: Cue) -> Option<FreeBlow> {
        match cue {
            // One free blow an attack: a cleave, else the riposte.
            Cue::Attacked { parried } => (self.cleave(striker, target, false))
                .or_else(|| self.riposte(striker, target, parried)),
            Cue::Cleaved => self.cleave(striker, target, true),
            Cue::Leaves => self.opportunist(striker, target),
            Cue::Approaches => self.gatekeeper(striker, target),
        }
    }

    /// The free blows the end of actor `attacker`'s melee attack on `target` brings, `parried`
    /// if one of its blows missed by the target's Parry: a cleave if it killed the target (and
    /// with great cleave another after each cleave that kills), else the target's riposte.
    /// Each kill may first carry the player into the fallen's cell (`trample.rs`).
    pub(in crate::world) fn after_attack(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        parried: bool,
        events: &mut Vec<Event>,
    ) {
        self.begin_chain(attacker);
        self.trample_on(attacker, target, events);
        // A parry fires the target's weapon abilities (Staggering block) as the attack ends,
        // before the free blows it may bring.
        if parried && self.stands(attacker) && self.stands(target) {
            let fired = Situation {
                owner: target,
                moment: Moments::on(Trigger::Parried),
                other: attacker,
                made: Made::handless(AttackKind::Melee, self.held_skills(target)),
                blow: None,
            };
            self.trigger(fired, events);
        }
        let cue = Cue::Attacked { parried };
        let mut next = self.free_blow(attacker, target, cue);
        while let Some(blow) = next {
            let (by, at, kind) = (blow.by, blow.at, blow.kind);
            self.strike_free(blow, events);
            next = match kind {
                Free::Cleave => {
                    self.trample_on(by, at, events);
                    self.free_blow(by, at, Cue::Cleaved)
                }
                _ => None,
            };
        }
        // A full-tilt blow drives its foe back once the attack is done (`gather.rs`).
        self.tilt_knock(events);
    }

    /// Actor `id` is about to step to `to`: every hostile opportunist beside it whose reach the
    /// step leaves strikes it first, in actor order. Returns whether it still stands to take the
    /// step.
    pub(in crate::world) fn step_away(
        &mut self,
        id: ActorId,
        to: Pos,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(me) = self.state.actors.get(&id) else {
            return false;
        };
        // Only those beside it can be left: the chunks that reach its cell.
        let near = self.state.in_focus_near(&me.level, me.pos, 1);
        let behind: Vec<ActorId> = (self.state.actors.of_near(&near))
            // Who it leaves first: its talents are dear to read.
            // Whom the opportunist may strike: a hostile, or anyone in its blind fury
            // (`blind_fury.rs`).
            .filter(|other| self.out_of_reach(me, other, to) && self.may_strike(other.id, id))
            .filter(|other| self.free_blows_of(other).opportunist)
            .map(|other| other.id)
            .collect();
        for other in behind {
            if let Some(blow) = self.free_blow(other, id, Cue::Leaves) {
                self.strike_free(blow, events);
            }
        }
        self.stands(id)
    }

    /// Actor `id` has just stepped from `from` up beside a hostile gatekeeper (Gatekeeper): each
    /// one it was not beside before strikes it as it comes, in actor order, while it stands. The
    /// player lying in wait for it (Lurk, `thief.rs`) strikes it with no draw, the turn's one
    /// lurk blow.
    pub(in crate::world) fn step_up(&mut self, id: ActorId, from: Pos, events: &mut Vec<Event>) {
        let Some(me) = self.state.actors.get(&id) else {
            return;
        };
        // Only those beside it can strike: the chunks that reach its cell.
        let near = self.state.in_focus_near(&me.level, me.pos, 1);
        let keepers: Vec<ActorId> = (self.state.actors.of_near(&near))
            .filter(|other| other.id != id)
            .filter(|other| other.pos.chebyshev(me.pos) == 1 && other.pos.chebyshev(from) > 1)
            .filter(|other| self.gatekeeper_odds(other).is_some() || self.lies_in_wait(other, me))
            // Whom the keeper may strike: a hostile, or anyone in its blind fury (`blind_fury.rs`).
            .filter(|other| self.may_strike(other.id, id))
            .map(|other| other.id)
            .collect();
        for keeper in keepers {
            let lurk = (self
                .state
                .actors
                .get(&keeper)
                .zip(self.state.actors.get(&id)))
            .is_some_and(|(k, m)| self.lies_in_wait(k, m));
            let blow = if lurk {
                self.gatekeeper_blow(keeper, id)
            } else {
                self.free_blow(keeper, id, Cue::Approaches)
                    .filter(|_| self.gatekeeper_draw(keeper, id))
            };
            if let Some(blow) = blow {
                if lurk {
                    self.lurk_turn = Some(self.state.turn);
                }
                let struck = self.strike_free(blow, events);
                // Brace of steel: a braced foe the blow hits staggers.
                let hit = struck.is_some_and(|b| b.strike.is_hit());
                if let Some((_, status)) = self.brace_of(keeper).filter(|_| hit) {
                    self.afflict(id, status, 1, Some(keeper), events);
                }
            }
        }
        // Weapon abilities that fire on a hostile approaching (Point-blank).
        self.approached(id, from, events);
    }

    /// Actor `striker`'s blow at `mover`, which stepped up beside it ([`World::step_up`]): a
    /// blow with what it wields, if it is a gatekeeper.
    pub(super) fn gatekeeper(&self, striker: ActorId, mover: ActorId) -> Option<FreeBlow> {
        let me = self.state.actors.get(&striker)?;
        self.gatekeeper_odds(me).is_some().then_some(())?;
        self.gatekeeper_blow(striker, mover)
    }

    /// Actor `striker`'s blow at `mover`, which stepped up beside it, whatever its odds: a
    /// gatekeeper's ([`World::gatekeeper`]) or a lurk's (`thief.rs`).
    fn gatekeeper_blow(&self, striker: ActorId, mover: ActorId) -> Option<FreeBlow> {
        if !self.stands(striker) || !self.stands(mover) {
            return None;
        }
        let me = &self.state.actors[&striker];
        let mut profile = me.melee(&self.content);
        // Brace of steel: a Brace's blow is surer.
        if let Some((to_hit, _)) = self.brace_of(striker) {
            profile.to_hit += to_hit;
        }
        Some(FreeBlow {
            by: striker,
            at: mover,
            kind: Free::Gatekeeper,
            with: None,
            profile,
        })
    }

    /// The odds of actor `actor`'s gatekeeper's blow at a hostile stepping up beside it, as
    /// (in, of); `None` without one. Every time, `(1, 1)`, for the switch (a class ability, a
    /// weapon ability's Brace); by the Gatekeeper gift's chance otherwise, one in its
    /// `one_in` scaled by the stance's `gatekeeper` percent, at most always. Flat-footed, none.
    pub(super) fn gatekeeper_odds(&self, actor: &Actor) -> Option<(u32, u32)> {
        if self.free_blows_of(actor).gatekeeper {
            return Some((1, 1));
        }
        let one_in = actor.talent_mods(&self.content).offence.gatekeeper_one_in?;
        if self.off_guard(actor.id) {
            return None;
        }
        let of = one_in.saturating_mul(100);
        let percent = self
            .content
            .stance_def(actor.fought_as(&self.content))
            .gatekeeper;
        Some((percent.min(of), of))
    }

    /// Whether actor `keeper`'s gatekeeper's blow at `mover`, which has just stepped up beside
    /// it, is struck: always at odds of always, else one draw from the approach's own stream
    /// (`gatekeeper/<keeper>/<mover>/<second>`, derived on demand: no other stream moves).
    fn gatekeeper_draw(&self, keeper: ActorId, mover: ActorId) -> bool {
        let odds = (self.state.actors.get(&keeper)).and_then(|a| self.gatekeeper_odds(a));
        let Some((odds, of)) = odds else {
            return false;
        };
        if odds >= of {
            return true;
        }
        let label = format!(
            "gatekeeper/{}/{}/{}",
            keeper.0,
            mover.0,
            self.state.time.seconds()
        );
        Rng::stream(self.state.seed, &label).below(of) < odds
    }

    /// Whether `me` stepping to `to` takes it out of the reach of `other`, a hostile beside it
    /// now (the coward's flight; "Free blows": the opportunist's blow).
    pub(in crate::world) fn leaves(&self, me: &Actor, other: &Actor, to: Pos) -> bool {
        self.out_of_reach(me, other, to) && self.stance(me.id, other.id) == Stance::Hostile
    }

    /// Whether `me` stepping to `to` takes it out of the reach of `other`, beside it now.
    fn out_of_reach(&self, me: &Actor, other: &Actor, to: Pos) -> bool {
        other.id != me.id
            && other.level == me.level
            && other.pos.chebyshev(me.pos) == 1
            && other.pos.chebyshev(to) > 1
    }

    /// A cleave by actor `striker` after its blow killed `fallen`, `again` after a cleave (which
    /// takes great cleave): a blow with what it wields at the next hostile beside it clockwise
    /// from where `fallen` stood, or, trampled into that cell, from the way of the step
    /// (`trample.rs`). No draw: it is the striker's to give.
    pub(super) fn cleave(
        &self,
        striker: ActorId,
        fallen: ActorId,
        again: bool,
    ) -> Option<FreeBlow> {
        if !self.stands(striker) || self.state.actors.contains_key(&fallen) {
            return None;
        }
        let me = &self.state.actors[&striker];
        let blows = self.free_blows_of(me);
        if !(blows.great_cleave || (blows.cleave && !again)) {
            return None;
        }
        let turn =
            |p: Pos| Dir::toward(me.pos, p).and_then(|d| Dir::ALL.iter().position(|&a| a == d));
        let onward = |d: Dir| Dir::ALL.iter().position(|&a| a == d);
        let trampled = striker == self.state.player && self.action.chain.onward.is_some();
        let start = match self.actor_or_fallen(fallen) {
            // A trample step carried the striker off (a floor giving way): no cleave from where
            // they landed (`trample.rs`).
            Some(a) if trampled && (a.level != me.level || a.pos.chebyshev(me.pos) > 1) => {
                return None;
            }
            Some(a) if a.pos == me.pos => self.action.chain.onward.and_then(onward),
            Some(a) => turn(a.pos),
            None => None,
        }
        .unwrap_or(0);
        let near = self.state.in_focus_near(&me.level, me.pos, 1);
        let (_, at) = (self.state.actors.of_near(&near))
            .filter(|other| other.id != striker)
            .filter(|other| other.pos.chebyshev(me.pos) == 1)
            .filter(|other| self.may_strike(striker, other.id))
            .filter_map(|other| Some(((turn(other.pos)? + 8 - start) % 8, other.id)))
            .min()?;
        Some(FreeBlow {
            by: striker,
            at,
            kind: Free::Cleave,
            with: None,
            profile: me.melee(&self.content),
        })
    }

    /// Actor `target`'s riposte at `attacker`, whose melee attack on it is over, `parried` if a
    /// blow of it missed by `target`'s Parry: a blow back with what it wields.
    pub(super) fn riposte(
        &self,
        attacker: ActorId,
        target: ActorId,
        parried: bool,
    ) -> Option<FreeBlow> {
        if !parried || !self.stands(attacker) || !self.stands(target) {
            return None;
        }
        let (me, them) = (&self.state.actors[&target], &self.state.actors[&attacker]);
        let beside = me.level == them.level && me.pos.chebyshev(them.pos) == 1;
        (beside && self.free_blows_of(me).riposte).then(|| FreeBlow {
            by: target,
            at: attacker,
            kind: Free::Riposte,
            with: None,
            profile: me.melee(&self.content),
        })
    }

    /// The flurry's second blow of actor `striker` at `target` (Flurry): with nothing in hand, its
    /// bare hands again at −2 to hit, spending what it costs (a point of stamina, `flurry_cost`; holding
    /// less, no blow). No draw.
    pub(in crate::world) fn flurry(
        &mut self,
        striker: ActorId,
        target: ActorId,
        events: &mut Vec<Event>,
    ) -> Option<FreeBlow> {
        if !self.stands(striker) || !self.stands(target) {
            return None;
        }
        let me = &self.state.actors[&striker];
        if !self.free_blows_of(me).flurry || me.weapon_item(&self.content).is_some() {
            return None;
        }
        // A blow at full tilt pays for it (`gather.rs`).
        if let Some(cost) = me.talent_mods(&self.content).martial.flurry_cost
            && !self.full_tilt(striker)
            && !self.spend_resource(striker, cost.resource, cost.amount, events)
        {
            return None;
        }
        let me = &self.state.actors[&striker];
        let mut profile = me.melee(&self.content);
        profile.to_hit += self.content.tuning().flurry.to_hit;
        Some(FreeBlow {
            by: striker,
            at: target,
            kind: Free::Second,
            with: None,
            profile,
        })
    }

    /// Actor `striker`'s blow at `mover`, stepping away from beside it ([`World::step_away`]):
    /// a blow with what it wields, if it is an opportunist.
    pub(super) fn opportunist(&self, striker: ActorId, mover: ActorId) -> Option<FreeBlow> {
        if !self.stands(striker) || !self.stands(mover) {
            return None;
        }
        let me = &self.state.actors[&striker];
        self.free_blows_of(me).opportunist.then(|| FreeBlow {
            by: striker,
            at: mover,
            kind: Free::Opportunist,
            with: None,
            profile: me.melee(&self.content),
        })
    }

    /// Strikes `blow`, at a target the player, striking, `seen` or not: as [`World::strike_melee`].
    pub(super) fn strike_more(
        &mut self,
        blow: FreeBlow,
        seen: bool,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let me = self.state.actors.get(&blow.by)?;
        let made = MeleeBlow::of(me, blow.with, blow.profile, &self.content);
        self.strike_melee((blow.by, blow.at), seen, made, blow.kind.noisy(), events)
    }

    /// Strikes `blow`, a blow like any other (`fight.rs`). The player's is said as they strike
    /// it, or, in another's turn, after that turn's reports: what is said meanwhile is held
    /// ([`World::say`]) and joins the news, which `perceive` says last. Returns the blow.
    pub(in crate::world) fn strike_free(
        &mut self,
        blow: FreeBlow,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let seen = (self.state.actors.get(&blow.at))
            .is_some_and(|a| self.perception.sees_actors_at(a.pos));
        if blow.by != self.state.player || !blow.kind.out_of_turn() {
            return self.strike_more(blow, seen, events);
        }
        let earlier = std::mem::take(&mut self.action.news);
        self.action.held = Some(Vec::new());
        let struck = self.strike_more(blow, seen, events);
        let held = self.action.held.take().unwrap_or_default();
        self.action.news = earlier;
        self.action.news.extend(held);
        struck
    }
}
