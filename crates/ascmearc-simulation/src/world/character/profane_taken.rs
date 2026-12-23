//! The thirteenth profane gift (`docs/dev/character.md` "Profane gifts, templates, and the
//! craving"): with the [`TAKEN_AT`]th gift a character has ever received, held or lost since
//! (`WorldState::gifts_received`), the Profane sets the day it takes them
//! (`Progress::doom`), [`DOOM`] later to the second. Until then the quest log counts down and
//! each dawn says so; at the moment itself the run ends, [`Cause::Profane`]. It is no harm, so
//! nothing that undoes a death is asked. One who leaves by an ending first has won, and the
//! epilogue tells the rest (`when.doomed`).

use crate::content::QuestKind;
use crate::lang::Msg;
use crate::msg;
use crate::perception::PerceptionView;
use crate::time::{DAY, Duration, GameTime};
use crate::world::{ActorId, Cause, QuestView, Speech, World};

/// How many profane gifts ever received doom the character.
pub(crate) const TAKEN_AT: usize = 13;

/// How long the doomed have left from that gift on.
pub(crate) const DOOM: Duration = Duration::seconds(13 * DAY);

impl World {
    /// After a gift is taken: if it is the [`TAKEN_AT`]th the player has ever received, their
    /// doom begins. Each gift adds one to the record, so a later one never moves the date.
    pub(in crate::world) fn call_back_flesh(&mut self) {
        if self.state.gifts_received.len() == TAKEN_AT {
            self.say(msg::character::TAKEN_CALLED_BACK);
            self.state.progress.doom = Some(self.state.time + DOOM);
        }
    }

    /// The Profane takes the player, if actor `id` is they and their doom is due at `when`.
    /// Whether it did.
    pub(in crate::world) fn profane_takes(&mut self, id: ActorId, when: GameTime) -> bool {
        let due = self.state.progress.doom.is_some_and(|doom| doom <= when);
        if id != self.state.player || !due {
            return false;
        }
        self.say(msg::character::TAKEN_WAKES);
        self.die_of(Cause::Profane, when);
        true
    }

    /// What a doomed player is told at the dawn of `when`: how long is left, more starkly at the
    /// last dawn.
    pub(in crate::world) fn doom_dawns(&mut self, when: GameTime) {
        let Some(doom) = self.state.progress.doom else {
            return;
        };
        let left = doom.since(when);
        let line = match left.as_seconds() <= DAY {
            true => msg::character::DOOM_LAST_DAWN,
            false => msg::character::DOOM_DAWN,
        };
        self.say(Msg::new(line).role("time", left.spoken()));
    }
}

impl PerceptionView<'_> {
    /// The doom as the quest log shows it, counting down: no quest, as the errand is none.
    pub(crate) fn doom(&self) -> Option<QuestView> {
        let left = self.progress.doom?.since(self.time);
        Some(QuestView {
            id: "doom".into(),
            name: Msg::new(msg::character::DOOM_NAME).into(),
            kind: QuestKind::Doom,
            active: true,
            failed: false,
            completed: 0,
            giver: None,
            offer: Speech(Vec::new()),
            objective: Msg::new(msg::character::DOOM_OBJECTIVE),
            target: None,
            status: Msg::new(msg::character::DOOM_STATUS).role("time", left.spoken()),
            sides: Vec::new(),
        })
    }
}

#[cfg(test)]
#[path = "profane_taken_tests.rs"]
mod tests;
