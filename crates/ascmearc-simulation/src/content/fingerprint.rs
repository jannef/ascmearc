//! The content fingerprint a save is pinned to.

use super::table::{Record, Table};
use super::{
    Content, ObjectId,
    campaign::{of_path, ours},
};
use std::collections::BTreeSet;

/// The ids of `table` up to the last a run of campaign `campaign` may meet: indices count, so only
/// the other campaigns' rows after it go.
fn numbered<'a, T: Record>(table: &'a Table<T>, campaign: &str) -> Vec<&'a str> {
    let ours = |id: T::Id| ours(of_path(table.file(id)), Some(campaign));
    let mut ids: Vec<_> = table.ids().collect();
    while ids.pop_if(|(id, _)| !ours(*id)).is_some() {}
    ids.into_iter().map(|(_, row)| row.id()).collect()
}

impl Content {
    /// [`numbered`] of the templated creature types: their files are their bases'.
    fn layered_for(&self, campaign: &str) -> Vec<&str> {
        let last = (self.layered.iter()).rposition(|c| ours(c.campaign.as_deref(), Some(campaign)));
        let kept = &self.layered[..last.map_or(0, |i| i + 1)];
        kept.iter().map(|c| c.id.as_str()).collect()
    }

    /// A stable hash (64-bit FNV-1a) of the ordered ids of every table a save names by index,
    /// the levels and dungeon branches, and the mods laid over the files with what they hold, as a
    /// run of campaign `campaign` sees them: the levels and branches of other campaigns left out,
    /// and so are their creature types, factions, and faiths numbered after every one the run may
    /// meet, with their corpses (the objects after every other). A save of a campaign then
    /// loads in a build that holds more campaigns or fewer, as long as its indices are the same: a
    /// release build without the test world (whose types come last) and a developer build with it.
    ///
    /// **A table whose id type is `Serialize` is listed here**: a save is only meaningful for
    /// content with the same ids in the same order. The id of a table left out derives no serde.
    pub fn fingerprint_for(&self, campaign: &str) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut feed = |bytes: &[u8]| {
            for &b in bytes {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        let ours = |owner: Option<&str>| ours(owner, Some(campaign));
        let creatures = numbered(&self.creatures, campaign);
        let gone: BTreeSet<ObjectId> = self.corpses[creatures.len()..]
            .iter()
            .flatten()
            .copied()
            .collect();
        let objects = (0..self.objects.len())
            .rposition(|i| !gone.contains(&ObjectId(i as u16)))
            .map_or(0, |i| i + 1);
        let groups: &[Vec<&str>] = &[
            self.terrain.iter().map(|t| t.id.as_str()).collect(),
            creatures,
            self.layered_for(campaign),
            numbered(&self.factions.defs, campaign),
            numbered(&self.faiths.defs, campaign),
            (self.levels.iter())
                .map(|l| l.id.as_str())
                .filter(|id| ours(self.level_campaign(id)))
                .collect(),
            self.lights.iter().map(|l| l.id.as_str()).collect(),
            (self.dungeons.iter())
                .filter(|d| ours(d.campaign.as_deref()))
                .map(|d| d.id.as_str())
                .collect(),
            (self.objects[..objects].iter())
                .map(|o| o.id.as_str())
                .collect(),
            self.slots.iter().map(|s| s.id.as_str()).collect(),
            self.skills.list.iter().map(|s| s.id.as_str()).collect(),
            (self.room_effects.defs().iter())
                .map(|e| e.id.as_str())
                .collect(),
            (self.weapon_skills.skills().iter())
                .map(|s| s.id.as_str())
                .collect(),
            (self.weapon_abilities.iter())
                .map(|a| a.id.as_str())
                .collect(),
            self.statuses.iter().map(|s| s.id.as_str()).collect(),
            self.diseases.iter().map(|d| d.id.as_str()).collect(),
            self.traps.iter().map(|t| t.id.as_str()).collect(),
            self.damage_types.iter().map(|t| t.id.as_str()).collect(),
            self.resources.iter().map(|r| r.id.as_str()).collect(),
            (self.stances.all().iter()).map(|s| s.id.as_str()).collect(),
            self.spells.iter().map(|s| s.id.as_str()).collect(),
            self.shops.defs().iter().map(|d| d.id.as_str()).collect(),
        ];
        for ids in groups {
            for id in ids {
                feed(id.as_bytes());
                feed(&[0]);
            }
            // Group separator, so an id cannot migrate between groups unnoticed.
            feed(&[1]);
        }
        self.feed_mods(&mut feed);
        hash
    }
}
