//! Guild ranks (the guild design §7.6): the player's rank in each
//! guild is derived from their quest records, never saved, and is a title only. The master names
//! the player to a new rank as the quest that reaches it is given or done, once.

use crate::content::{Content, GuildDef, View};
use crate::lang::Msg;
use crate::msg;
use crate::perception::PerceptionView;
use crate::world::{Quests, Stage, World};

/// The player's standing in a guild they have joined.
#[derive(Clone, Debug)]
pub struct GuildRank<'a> {
    pub guild: &'a GuildDef,
    /// The rank, an index into the guild's `ranks`.
    pub rank: usize,
}

impl GuildRank<'_> {
    /// The rank's title ("Tin").
    pub fn title(&self) -> &str {
        &self.guild.ranks[self.rank].title
    }
}

impl Quests {
    /// The rank the player holds in `guild`, by index; `None` before joining.
    pub(crate) fn guild_rank(&self, content: &Content, guild: &GuildDef) -> Option<usize> {
        let record = |q| self.record(&content.quest(q).id);
        guild.rank(
            |q| record(q).is_some_and(|r| r.stage == Stage::Active || r.completed > 0),
            |q| record(q).is_some_and(|r| r.completed > 0),
        )
    }

    /// The guilds the player belongs to, in table order, with their ranks.
    pub(crate) fn guild_ranks<'a>(&self, view: View<'a, '_>) -> Vec<GuildRank<'a>> {
        (view.guilds())
            .filter_map(|guild| {
                let rank = self.guild_rank(&view, guild)?;
                Some(GuildRank { guild, rank })
            })
            .collect()
    }
}

impl<'a> PerceptionView<'a> {
    /// The guilds the player belongs to and their ranks, which they know.
    pub fn own_guilds(&self) -> Vec<GuildRank<'a>> {
        self.quests.guild_ranks(self.content.view(self.campaign))
    }
}

impl World {
    /// Each guild's rank before a quest was given or done, to [`World::promote`] after.
    pub(super) fn guild_standing(&self) -> Vec<Option<usize>> {
        (self.view().guilds())
            .map(|g| self.state.quests.guild_rank(&self.content, g))
            .collect()
    }

    /// Names the player to each guild rank risen since `before` ([`World::guild_standing`]):
    /// "Wat One-Eye names you a Pewter of the Weyfarers' Gilde."
    pub(super) fn promote(&mut self, before: &[Option<usize>]) {
        let content = self.content.clone();
        let campaign = self.state.campaign.clone();
        for (guild, before) in content.view(&campaign).guilds().zip(before) {
            let now = self.state.quests.guild_rank(&content, guild);
            if let Some(rank) = now.filter(|&r| Some(r) > *before) {
                self.say(
                    Msg::new(msg::people::NAMES_YOU)
                        .role("master", content.speaker_phrase(guild.master))
                        .role("title", content.guild_rank_phrase(&guild.id, rank))
                        .role("guild", content.guild_phrase(&guild.id)),
                );
                self.train_stat(crate::content::StatUse::Promoted);
            }
        }
    }
}
