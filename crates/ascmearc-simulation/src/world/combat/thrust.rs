//! A unique weapon's Thrust power (Gār; `content/unique.rs` [`Power::Thrust`]): a melee
//! blow made with it that hits also strikes whoever stands right behind the one struck.
//!
//! - **Who**: the actor on the next cell along the line from the attacker through the one
//!   struck (the blow from beside it: Gār has no reach), friend or foe alike (a spear does not
//!   know), the player too; nobody there, nothing.
//! - **The strike**: a blow of its own ([`World::resolve`] again, with the same profile, rolled
//!   to hit against the one behind's Defence, on its own stream `fight/strike/<attacker>/<them>`),
//!   its damage the power's percent of what it would deal (rounded down, at least 1 when it
//!   would deal any). It thrusts no farther: the strike behind carries no thrust of its own.
//!   The player's is said as their blows are ([`World::player_strikes`], after the first blow's
//!   line, as a kill's news is); a creature's by its event, as its blows are.
//! - Only a melee blow: a thrown Gār is a spear.
//!
//! One read, at the end of [`World::resolve`]; the share is taken at its start
//! ([`BlowState::thrusting`](crate::world::turn::scratch::BlowState::thrusting)).
//!
//! [`Power::Thrust`]: crate::content::Power::Thrust

use super::blow::Made;
use super::melee::MeleeBlow;
use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile};
use crate::content::Power;
use crate::geom::Pos;
use crate::world::{ActorId, World};

impl World {
    /// `blow` as the thrust-through under way deals it: `share` percent of its damage
    /// and of what the target absorbs of it.
    pub(super) fn thrust_share(blow: Blow, share: Option<u8>) -> Blow {
        let Some(percent) = share else {
            return blow;
        };
        let part = |whole: i32| match whole > 0 {
            true => (whole * i32::from(percent) / 100).max(1),
            false => whole,
        };
        Blow {
            damage: part(blow.damage),
            heals: part(blow.heals),
            ..blow
        }
    }

    /// The thrust-through of a resolved melee `blow` by `attacker` (from `from`) at the one on
    /// `to`, `made` so, as `profile` says (module docs).
    pub(super) fn thrust_through(
        &mut self,
        attacker: ActorId,
        (from, to): (Pos, Pos),
        made: Made,
        (profile, blow): (Profile, Blow),
        events: &mut Vec<Event>,
    ) {
        let Some(Power::Thrust(percent)) = profile.power else {
            return;
        };
        if made.kind != AttackKind::Melee || !blow.strike.is_hit() {
            return;
        }
        if self.state.death.is_some() || from.chebyshev(to) != 1 {
            return;
        }
        let Some(level) = self.state.actors.get(&attacker).map(|a| a.level) else {
            return;
        };
        let behind = Pos::new(2 * to.x - from.x, 2 * to.y - from.y);
        let Some(them) = self.state.actor_at(&level, behind).map(|a| a.id) else {
            return;
        };
        if them == attacker {
            return;
        }
        let profile = Profile {
            power: None,
            ..profile
        };
        let blow = MeleeBlow {
            made,
            profile,
            kick: false,
        };
        self.blow.thrusting = Some(percent);
        let seen = self.sees_doer(them, behind);
        if attacker == self.state.player {
            // Said after the first blow's own lines, as a kill's news is.
            self.told_after(|w| {
                w.strike_melee((attacker, them), seen, blow, false, events);
            });
        } else {
            self.strike_melee((attacker, them), seen, blow, false, events);
        }
        self.blow.thrusting = None;
    }
}
