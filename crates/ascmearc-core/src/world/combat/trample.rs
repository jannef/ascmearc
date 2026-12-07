//! Trample (Kinbane's upside, the stages design §4.3–§4.6, #3217): while its holder rages
//! (`MartialMods::trample`, written `while = "raging"`), a melee blow of the player's that kills
//! the creature beside them, or drives it back, may carry them into the cell it left; holding
//! Cleave, the cleave then turns from that step, so a kill may carry them on into the next.
//!
//! - **A link** ([`World::trample_on`]): the end of an attack whose target fell beside the
//!   player, and the end of each cleave that killed (`free_blow.rs::after_attack`, before the
//!   next cleave is chosen); a drive that moved its creature ([`World::trample_after_drive`]:
//!   `tilt_knock`, `knock_back`), which kills nothing of itself and so ends the chain.
//! - **The step**: into the cell left, if it would not stop a drive (`World::stops_at`: nobody
//!   there, walkable, no brink, no ice), but a trap there stops it only when the player knows of
//!   it, so stopping gives none away; not when they stand fast (planted), could not move under
//!   their load there, or a shopkeeper they owe would turn them back. Then one draw against the
//!   effect's `chance`, `fury/trample/<player>`. Made, they step: a step onto a cell like any
//!   other (`enter.rs`'s `Entry`), taken unwillingly (a hidden trap there goes off) and at no
//!   price (the attack's price pays for it, as for the cleave's blows; a pit's climb is still
//!   lost), with the free blows of leaving and of stepping up (`World::step_away`,
//!   `World::step_up`). "You surge into the gap."
//! - **The cap**: at most the effect's `steps` steps in one attack ([`Chain`], begun anew by
//!   each attack's end, `after_attack`, so a drive after the blows counts toward it).
//! - **The cleave's turn**: a cleave by a player who stands on the fallen's cell (they trampled
//!   into it) starts from the way of the step ([`Chain::onward`], `World::cleave`): onward first,
//!   then clockwise.
//!
//! Only the player tramples: Kinbane is a profane gift. Whoever the cleave takes under blind fury
//! (`blind_fury.rs`), its death is a link like any other.

use crate::action::Event;
use crate::geom::{Dir, Pos};
use crate::msg;
use crate::rng::draw;
use crate::world::levels::enter::Entry;
use crate::world::levels::ice::Footing;
use crate::world::{ActorId, World};

/// The trample chain of the player's attack under way (not saved: every attack's end begins it
/// anew, `free_blow.rs::after_attack`).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::world) struct Chain {
    /// The trample steps taken in this attack.
    taken: u16,
    /// The way of the last step taken: where a cleave from the cell it reached turns from.
    pub(in crate::world) onward: Option<Dir>,
}

impl World {
    /// An attack of actor `attacker` has ended: its chain begins anew (module docs).
    pub(in crate::world) fn begin_chain(&mut self, attacker: ActorId) {
        if attacker == self.state.player {
            self.chain = Chain::default();
        }
    }

    /// A blow of actor `striker` at `fallen` is over: if it killed `fallen` beside it, a link
    /// (module docs); the player may step into the cell it fell on.
    pub(in crate::world) fn trample_on(
        &mut self,
        striker: ActorId,
        fallen: ActorId,
        events: &mut Vec<Event>,
    ) {
        if striker != self.state.player || self.state.actors.contains_key(&fallen) {
            return;
        }
        let me = self.state.player();
        let at = (self.actor_or_fallen(fallen))
            .filter(|a| a.level == me.level && a.pos.chebyshev(me.pos) == 1)
            .map(|a| a.pos);
        if let Some(at) = at {
            self.trample(at, events);
        }
    }

    /// Actor `striker`'s drive moved its creature off `from`: the player may step into it
    /// (module docs).
    pub(in crate::world) fn trample_after_drive(
        &mut self,
        striker: ActorId,
        from: Pos,
        events: &mut Vec<Event>,
    ) {
        if striker == self.state.player && from.chebyshev(self.player_pos()) == 1 {
            self.trample(from, events);
        }
    }

    /// The player steps into `to`, beside them, if trample carries them there (module docs).
    fn trample(&mut self, to: Pos, events: &mut Vec<Event>) {
        let player = self.state.player;
        if self.state.death.is_some() {
            return;
        }
        let me = self.state.player();
        let Some(trample) = me.talent_mods(&self.content).martial.trample else {
            return;
        };
        let from = me.pos;
        let Some(dir) = Dir::from_delta(to.x - from.x, to.y - from.y) else {
            return;
        };
        let load = self.state.load_at(&self.content, me, to).penalty();
        if self.chain.taken >= trample.steps
            || self.stops_at(to, |trap| trap.known).is_some()
            || self.stands_fast(player)
            || !load.can_move()
            || self.owing_exit(from, to).is_some()
        {
            return;
        }
        let key = self.state.actors.key(player);
        if !draw!(self, "fury/trample/{}", key).chance(trample.chance) {
            return;
        }
        self.chain.taken += 1;
        // Stepping out of a hostile opportunist's reach, it strikes first.
        if !self.step_away(player, to, events) {
            return;
        }
        self.say(msg::combat::SURGE_INTO_THE_GAP);
        let fleeing = self.flees(player, to);
        let onto = self.state.current().terrain[to];
        let entry = Entry {
            from,
            to,
            // No ice there (`stops_at`).
            footing: Footing::Plain,
            fleeing,
            noise: 100,
            price: self.step_price(player, self.content.terrain(onto), fleeing),
            willing: false,
            swap: None,
        };
        let climb = self.enter_cell(entry, events);
        // At no price, but a pit's climb out is still lost.
        if let Some(me) = self.state.actors.get_mut(&player) {
            me.energy = me.energy.saturating_sub(climb);
        }
        self.chain.onward = Some(dir);
        if self.state.death.is_none() {
            self.step_up(player, from, events);
        }
    }
}
