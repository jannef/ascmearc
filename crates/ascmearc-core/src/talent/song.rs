//! The song talents (#1495, #2792): what a talent does to the songs, the Music skill's uses
//! (`content/song.rs`, sung in `world/skills/song.rs`). A talent never gives a song; it makes one
//! better (the bard's Rousing song and Virtuoso). [`SongEffect`] is the data (a talent's
//! `[[effect]]` of one of [`SongEffect::KINDS`]), [`SongMods`] the sum every rule reads
//! (`TalentMods::song`). A new effect of the area is a variant here, its field and its arm in
//! [`SongMods::add`] here, its wiki text in `xtask/src/wiki/talents/song.rs`, and its one read.

use crate::content::{Content, SongCost, SongDef, SongId, SongOn, StatusId};
use crate::stats::Stat;
use serde::Deserialize;

/// What a talent of the area does, one typed effect, read by one rule each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SongEffect {
    /// Song `song` costs `by` less of its resource or mana, never below 1 (Rousing song:
    /// Inspire a point of inspiration less).
    CheaperSong { song: String, by: u16 },
    /// Every song costs nothing and gives a degree more; a song on the singer gives `status`
    /// instead (Virtuoso: Inspired greatly).
    Virtuoso { status: String },
}

impl SongEffect {
    /// The `kind`s of the data that are effects of the area, one a variant (`TalentEffect`'s
    /// deserializer hands these to [`SongEffect`]).
    pub const KINDS: [&'static str; 2] = ["cheaper_song", "virtuoso"];
}

/// What an actor's talents of the area do, summed: one field per effect kind, read by one
/// rule each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SongMods {
    /// How much less each song costs: `(song, less)`, added up by song (Rousing song).
    pub cheaper: Vec<(SongId, u16)>,
    /// The status a song on the singer gives instead, every song free and a degree greater
    /// (Virtuoso).
    pub virtuoso: Option<StatusId>,
}

impl SongMods {
    /// Adds what `effect` does.
    pub(crate) fn add(&mut self, content: &Content, effect: SongEffect) {
        match effect {
            // A song content lacks is no song to cheapen (content without songs).
            SongEffect::CheaperSong { song, by } => {
                if let Some(id) = content.songs().id(&song) {
                    match self.cheaper.iter_mut().find(|(s, _)| *s == id) {
                        Some((_, less)) => *less = less.saturating_add(by),
                        None => self.cheaper.push((id, by)),
                    }
                }
            }
            SongEffect::Virtuoso { status } => self.virtuoso = content.status_id(&status),
        }
    }

    /// Song `def` (`id`) as these talents have it sung: a Virtuoso's free, a degree greater,
    /// and on the singer giving the Virtuoso's status; else its cost less what makes it
    /// cheaper (at least 1).
    pub fn song(&self, id: SongId, def: &SongDef) -> Song {
        let song = Song {
            id,
            on: def.on,
            status: def.status,
            severity: def.severity,
            cost: Some(def.cost),
            check: def.check,
        };
        if let Some(status) = self.virtuoso {
            return Song {
                status: match def.on {
                    SongOn::Singer => status,
                    SongOn::Hearers => def.status,
                },
                severity: def.severity + 1,
                cost: None,
                ..song
            };
        }
        let less = (self.cheaper.iter())
            .find(|(s, _)| *s == id)
            .map_or(0, |&(_, less)| less);
        let cost = match def.cost {
            SongCost::Resource(mut cost) => {
                cost.amount = cost.amount.saturating_sub(less).max(1);
                SongCost::Resource(cost)
            }
            SongCost::Mana(mana) => SongCost::Mana((mana - i32::from(less)).max(1)),
        };
        Song {
            cost: Some(cost),
            ..song
        }
    }
}

/// A song as it is sung (`world/skills/song.rs`): which it is, whom it is sung on, the status it
/// gives at its base degrees, what it costs (`None`: nothing, a Virtuoso's), and for a song on
/// its hearers the stat they check and its difficulty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Song {
    pub id: SongId,
    pub on: SongOn,
    pub status: StatusId,
    pub severity: u16,
    pub cost: Option<SongCost>,
    pub check: Option<(Stat, i32)>,
}
