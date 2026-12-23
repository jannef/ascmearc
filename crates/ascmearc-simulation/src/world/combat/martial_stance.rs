//! Martial stances (`content/stance.rs`): the rows of `data/stances.toml` beyond the five
//! fixed ids. One is taken by its id (`stance:wind`, `Action::SetStance`) once known: a talent's
//! `stance` effect makes it so ([`Actor::knows_stance`]). The fixed stances are known to all.
//! Taken, it trades as its row says, and `+`/`-` step from it as from Neutral
//! (`CombatStance::more_aggressive`); rage's frenzy takes over from it as from any other, and its
//! end leaves Aggressive (`frenzy.rs`).

use crate::content::{CombatStance, Content};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::world::Actor;

impl Actor {
    /// Whether it may take `stance`: every fixed stance, and a martial one a talent's `stance`
    /// effect names.
    pub fn knows_stance(&self, content: &Content, stance: CombatStance) -> bool {
        if !matches!(stance, CombatStance::Martial(_)) {
            return true;
        }
        let id = content.stances().id(stance);
        (self.talent_mods(content).defence.stances.iter()).any(|s| s == id)
    }

    /// The stance named `id`, if it may take it now, else why not: there is none, it does not
    /// know it, or [`Actor::stance_refusal`] (the stance menu's check) refuses it.
    pub(in crate::world) fn stance_to_take(
        &self,
        content: &Content,
        id: &str,
    ) -> Result<CombatStance, Msg> {
        let Some(stance) = content.stances().find(id) else {
            return Err(Msg::new(msg::world::NO_STANCE_NAMED).role("id", Arg::id(id)));
        };
        if !self.knows_stance(content, stance) {
            let name = content.stance_phrase(stance);
            return Err(Msg::new(msg::world::NOT_A_STANCE_YOU_KNOW).role("stance", name));
        }
        match self.stance_refusal(content, stance) {
            Some(why) => Err(why.said(stance, content)),
            None => Ok(stance),
        }
    }
}
