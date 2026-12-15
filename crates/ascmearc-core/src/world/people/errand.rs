//! The errand's log entry (`content/errand.rs`; docs/dev/quests.md "The errand"): the run's
//! campaign's errand, which the quest log lists first from the first turn while the run lasts.
//! It is no quest (`QuestKind::Errand`): no giver, no record, so nothing that tallies quests
//! sees it. Its status is `bearing` while the player carries the unique item it names, in the
//! pack or worn (the player's own pack is theirs to know), else `seeking`. Its objective is in the
//! words of the run's motive, where the errand has them.

use super::quest::QuestView;
use crate::content::{ERRAND_CHAPTER, QuestKind, data_line};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::perception::PerceptionView;
use crate::world::Speech;

impl<'a> PerceptionView<'a> {
    /// The run's campaign's errand as the quest log shows it, if the campaign has one.
    pub(crate) fn errand(&self) -> Option<QuestView> {
        let def = self.content.errand(self.campaign)?;
        let line = |field: &str| Arg::said(data_line::errand(&def.campaign, field));
        let objective = match self.motive() {
            Some(m) => line(&format!("motives.{m}")),
            None => line("objective"),
        };
        let carried = (self.player.inventory.iter())
            .any(|s| s.magic().and_then(|m| m.unique.as_deref()) == Some(def.carries.as_str()));
        let status = if carried { "bearing" } else { "seeking" };
        Some(QuestView {
            id: "errand".into(),
            name: Msg::new(msg::people::ERRAND_NAME).into(),
            kind: QuestKind::Errand,
            active: true,
            failed: false,
            completed: 0,
            giver: None,
            offer: Speech(Vec::new()),
            objective: Msg::new(msg::world::LINES)
                .role("lines", Arg::List(vec![objective, line("where")])),
            target: None,
            status: data_line::said(data_line::errand(&def.campaign, status)),
            sides: Vec::new(),
        })
    }

    /// Why the player came, which they know: the tag the told line of their story's errand
    /// chapter ([`ERRAND_CHAPTER`]) sets that the campaign's errand words its objective by (its
    /// `motives`); none without a story or an errand. The story's ids are the character's, saved
    /// with it.
    pub fn motive(&self) -> Option<&'a str> {
        let def = self.content.errand(self.campaign)?;
        let told = (self.character?.story.iter()).find(|t| t.chapter == ERRAND_CHAPTER)?;
        let chapter = self
            .content
            .background()?
            .chapter(self.campaign, ERRAND_CHAPTER)?;
        let line = chapter.line(&told.line)?;
        (line.tags.iter().map(String::as_str)).find(|t| def.motives.contains_key(*t))
    }
}
