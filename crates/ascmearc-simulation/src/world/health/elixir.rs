//! Elixirs (the combat progression design §10.5): a potion of kind
//! `elixir`, drunk through [`World::drink_potion`] as any potion, raises its stat for good.
//!
//! - **The score**: `points` trained rises ([`Stats::train`]): the score +1 each, never past
//!   the scores' range; the potential then lifted to the score where it was below (a trained
//!   rise alone leaves it, the stat training design §4.4; an elixir is nature's change).
//! - **The potential**: then raised by a roll of `potential` ("1d2"), one gameplay draw, never
//!   past the range ([`Stats::widen`]).
//! - **What follows**: hit points follow a Toughness rise at once (as a trained rise brings them,
//!   `World::settle`); the maximum mana, the carrying limits, and everything else derived
//!   from the score follow by themselves.
//! - **What is said**: the trained rise's words ("You feel stronger."), with ", and that you
//!   could be stronger yet." when the potential rose by 2 or more; never a number.
//!
//! The marks it gives (its `marks`) are the `elixir` use's, given by `drink_potion`.
//!
//! [`Stats::train`]: crate::stats::Stats::train
//! [`Stats::widen`]: crate::stats::Stats::widen

use crate::dice::Dice;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::stats::Stat;
use crate::world::{ActorId, World};

/// What an elixir of `stat` says: `rose` whether the score rose, `widened` whether the potential
/// rose by 2 or more besides.
fn news(stat: Stat, rose: bool, widened: bool) -> Msg {
    let feel = stat.comparative();
    let id = match (rose, widened) {
        (true, true) => msg::health::ELIXIR_RISE_YET,
        (true, false) => msg::health::ELIXIR_RISE,
        (false, true) => msg::health::ELIXIR_YET,
        (false, false) => return msg::health::ELIXIR_NO_DIFFERENCE.into(),
    };
    Msg::new(id).role("feel", feel)
}

impl World {
    /// Actor `by` drank an elixir of `stat` (module docs): `points` trained rises, then the
    /// potential raised by a roll of `potential` (one draw, `elixir/{key}`), and the hit points a
    /// Toughness rise brings. A creature's shows in nothing.
    pub(super) fn drink_elixir(
        &mut self,
        by: ActorId,
        (stat, points, potential): (Stat, u8, Dice),
    ) {
        let content = self.content.clone();
        let key = self.state.actors.key(by);
        let roll = u8::try_from(potential.roll(&mut draw!(self, "elixir/{key}")).max(0))
            .unwrap_or(u8::MAX);
        let Some(me) = self.state.actors.get_mut(&by) else {
            return;
        };
        let before = me.max_hp();
        let rose = (0..points)
            .filter(|_| me.edit(&content).stats.train(stat))
            .count()
            > 0;
        // A trained rise leaves the potential; an elixir's lifts it to the score first.
        let below = me
            .stats
            .score(stat)
            .saturating_sub(me.stats.potential(stat));
        me.edit(&content).stats.widen(stat, below);
        let widened = me.edit(&content).stats.widen(stat, roll) >= 2;
        let grown = me.max_hp() - before;
        if grown > 0 {
            me.hp += grown;
        }
        if by == self.state.player {
            self.say(news(stat, rose, widened));
        }
    }
}
