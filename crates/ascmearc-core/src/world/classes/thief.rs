//! The thief's identity abilities (the surprise design §6.2, #684; the stealth design §9.4,
//! #2662): what the class table gives that no skill does.
//!
//! - **Lurk** (a passive, `lurk { hide }`): on a wait turn (`Actor::waited`: the last action a
//!   wait, each turn of a search or a rest, `notice.rs`) the thief's Hide is `hide` more on top
//!   of stillness ([`lurk_hide`], read by `notice.rs::passive`), and a hostile that steps up
//!   beside them without having noticed them (its set lacks them) takes their free blow at once
//!   ([`World::lies_in_wait`], struck by `free_blow.rs::step_up` with no draw). Unnoticing, the
//!   hostile is unaware of them, so the blow is a sneak attack, flat-footed, and makes it notice
//!   them (`fight.rs::resolve`). **At most one a turn**: a turn is the thief's own, from one of
//!   their actions to the next, each turn of a search or a rest one (`WorldState::turn`, which
//!   `schedule.rs::run_turn` steps as the thief's action is paid); `World::lurk_turn` holds
//!   the turn of the last (not saved: a save falls between two of the thief's actions, so a
//!   turn never spans one). The blow is an attack beside them, so a search or a rest of several
//!   turns stops for it (`rest.rs::keep_at`).
//! - **Vanishing act** (a class passive, `sneak_kill_status`): a sneak attack of theirs that
//!   kills leaves them a degree of its status (Light-footed), read in `fight.rs::resolve` where
//!   a sneak attack's blow kills.
//!
//! Nothing here draws: the blows draw as any blow does.

use crate::action::Event;
use crate::content::Content;
use crate::world::combat::notice;
use crate::world::{Actor, ActorId, World};

/// The Hide actor `me`'s Lurk adds on a wait turn: none without it.
pub(crate) fn lurk_hide(content: &Content, me: &Actor) -> i32 {
    if me.rare().talents.is_empty() {
        return 0;
    }
    me.talent_mods(content).stealth.lurk.unwrap_or(0)
}

impl World {
    /// Whether actor `keeper` lies in wait for `mover`, which has just stepped up beside it
    /// (Lurk): the keeper is the player, with Lurk, on a wait turn, free to strike out of their
    /// turn (not averted, not flat-footed), no lurk blow struck yet this turn, and `mover` has not
    /// noticed them. Its blow is struck at once, with no draw (`free_blow.rs::step_up`).
    pub(in crate::world) fn lies_in_wait(&self, keeper: &Actor, mover: &Actor) -> bool {
        keeper.id == self.state.player
            && keeper.waited
            && self.lurk_turn != Some(self.state.turn)
            && !keeper.rare().talents.is_empty()
            && keeper.talent_mods(&self.content).stealth.lurk.is_some()
            && !notice::knows(&self.state, &self.content, mover, keeper)
            && !self.averted(keeper.id)
            && !self.off_guard(keeper.id)
    }

    /// Vanishing act: `attacker`'s sneak attack killed; it takes a degree of the status its
    /// talents name for that (Light-footed), if any.
    pub(in crate::world) fn vanishing_act(&mut self, attacker: ActorId, events: &mut Vec<Event>) {
        let status = (self.state.actors.get(&attacker))
            .filter(|a| !a.rare().talents.is_empty())
            .and_then(|a| a.talent_mods(&self.content).stealth.sneak_kill_status);
        if let Some(status) = status {
            self.afflict(attacker, status, 1, Some(attacker), events);
        }
    }
}
