//! Whom an action may strike (the stages design §4.1, #3216): [`World::may_strike`], the one
//! predicate every guard on the actions of an actor reads, in place of asking the stance
//! itself. It is "hostile, or in blind fury": Kinbane's `blind_fury` effect, held while raging
//! (`MartialMods::blind_fury`), leaves no friend, neutral, or ally spared. The guards: moving
//! into someone and its price, an incorporeal creature struck in its wall (and a seal's gate),
//! the shield bash, the weapon actives aimed at a cell and the sweeps of the foes beside, the
//! blows a class active aims in a direction, cleave and great cleave, Charge and Whirling
//! charge, Feint and Mark (and a bow's mark), Intimidate, War cry, a worn roar, Hound's bay,
//! the stare, the songs on hearers, a hex, Fork, a backfire's choice of foes, and the free
//! blows struck in another's move by whoever holds them (the opportunist's, the gatekeeper's,
//! the lurker's, and Point-blank's shot: `World::step_away`, `World::step_up`,
//! `World::approached`).
//! `PerceptionView::may_strike` is the same rule on what the player knows (what a command
//! beside them may act on, `beside.rs`; the client's auto-targeting).
//!
//! [`World::stance`] does not change: it also decides who follows down the stairs, whether
//! talk, parley, taming and theft open, whether a step flees (`World::leaves`), and what others
//! do (a creature's choice of target). What a blow at a friend costs is the world's own
//! rules for any attack by the player (`World::provoke`: a shop's keeper outraged, a court
//! provoked, a truce broken). Nothing here draws.

use crate::content::Stance;
use crate::world::{ActorId, World};

impl World {
    /// Whether actor `by` may strike `target` with an action of its own: it is hostile to `by`,
    /// or `by` is in blind fury (the module docs). Never itself.
    pub(in crate::world) fn may_strike(&self, by: ActorId, target: ActorId) -> bool {
        by != target && (self.stance(by, target) == Stance::Hostile || self.blind_fury(by))
    }

    /// Whether actor `id` is in blind fury now: a `blind_fury` effect held (Kinbane's, while
    /// raging).
    fn blind_fury(&self, id: ActorId) -> bool {
        (self.state.actors.get(&id)).is_some_and(|a| {
            !a.rare().talents.is_empty() && a.talent_mods(&self.content).martial.blind_fury
        })
    }
}
