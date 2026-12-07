//! The run's score (`docs/dev/saves.md` "The graveyard"): five terms, each a milestone or a
//! first, so none grows by repeating anything. The numbers are `[score]` in
//! `data/experience.toml` and the ending row's `score`:
//!
//! - **danger reached**: the highest danger of any place the player arrived on, as arrival
//!   paid for it (`Progress::peak_danger`), at most `danger_cap`, times `danger`;
//! - **uniques slain**: each unique creature type whose death was credited to the player (the
//!   kill tally, `Quests::kills`), its level times `unique`;
//! - **creature types first slain**: each type whose first kill paid discovery
//!   (`Discovered::kills`), its level times `first_kill`; a family (the animated blades, the
//!   mimics) at its least level;
//! - **quests done**: each quest done at least once, times `quest`;
//! - **the ending**: the row's `score`; a death adds nothing.
//!
//! Shown only once the run has ended, so nothing of it is told during play.

use super::PerceptionView;
use std::collections::BTreeSet;

impl PerceptionView<'_> {
    /// The run's score once it has ended (by death or by an ending); `None` while it goes on.
    pub fn own_score(&self) -> Option<u32> {
        if self.death.is_none() && self.ending.is_none() {
            return None;
        }
        let content = self.content;
        let rules = content.experience().score();
        let peak = self.progress.peak_danger.min(rules.danger_cap);
        let danger = peak.saturating_mul(rules.danger);
        // The level a kill or a first kill is known by: a family's least, else the type's own.
        let level = |key: &str| {
            content.creature_id(key).map_or(0, |id| {
                let least = content.family_levels(id).map(|(least, _)| least);
                u32::from(least.unwrap_or(content.creature(id).level))
            })
        };
        let killed: BTreeSet<&str> = (self.quests.kills()).map(|(_, id, _)| id).collect();
        let uniques: u32 = (killed.into_iter())
            .filter(|id| (content.creature_id(id)).is_some_and(|c| content.creature(c).unique))
            .map(|id| level(id).saturating_mul(rules.unique))
            .fold(0, u32::saturating_add);
        let firsts: u32 = (self.progress.discovered.kills.iter())
            .map(|id| level(id).saturating_mul(rules.first_kill))
            .fold(0, u32::saturating_add);
        let done = (self.quests.records())
            .filter(|(_, r)| r.completed > 0)
            .count();
        let quests = u32::try_from(done)
            .unwrap_or(u32::MAX)
            .saturating_mul(rules.quest);
        let ending = (self.ending)
            .and_then(|e| content.ending(&e.id))
            .map_or(0, |row| row.score);
        Some(
            [danger, uniques, firsts, quests, ending]
                .into_iter()
                .fold(0, u32::saturating_add),
        )
    }
}
