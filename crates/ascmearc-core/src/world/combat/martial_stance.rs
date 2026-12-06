//! Martial stances (#3012; `content/stance.rs`): the rows of `data/stances.toml` beyond the five
//! fixed ids. One is taken by its id (`stance:wind`, `Action::SetStance`) once known: a talent's
//! `stance` effect makes it so ([`Actor::knows_stance`]). The fixed stances are known to all.
//! Taken, it trades as its row says, and `+`/`-` step from it as from Neutral
//! (`CombatStance::more_aggressive`); rage's frenzy takes over from it as from any other, and its
//! end leaves Aggressive (`frenzy.rs`).

use crate::content::{CombatStance, Content};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::world::{Actor, World};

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
}

impl World {
    /// The stance the player names by `id`, if there is one and they know it; else none, the
    /// refusal said (the action takes no time).
    pub(in crate::world) fn stance_named(&mut self, id: &str) -> Option<CombatStance> {
        let content = self.content.clone();
        let Some(stance) = content.stances().find(id) else {
            self.say(Msg::new(msg::world::NO_STANCE_NAMED).role("id", Arg::id(id)));
            return None;
        };
        if !self.state.player().knows_stance(&content, stance) {
            let name = content.stance_phrase(stance);
            self.say(Msg::new(msg::world::NOT_A_STANCE_YOU_KNOW).role("stance", name));
            return None;
        }
        Some(stance)
    }
}
