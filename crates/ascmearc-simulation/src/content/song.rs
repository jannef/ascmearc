//! Songs (`assets/data/rules/songs.toml`): the Music skill's uses, as Tame is Handle
//! animal's (`docs/dev/creatures.md` "Companion and familiar").
//!
//! Each song is sung from the abilities menu ([`crate::ability::Ability::Song`], listed in the
//! place of the skill with the `song_degrees` benefit, Music) by whoever is trained in that skill
//! and holds `least` of it, and the singer holds the alternative resource a song is paid in
//! from then on (Inspire's Inspiration; `world/skills/song.rs`). A class enhances a song
//! through its talents (`talent/song.rs`: the bard's Rousing song and Virtuoso), never owns it.

use super::purpose::{Purpose, Tags};
use super::table::{Ref, Table};
use super::{ResourceCost, ResourceDef, SongOn, StatusDef, StatusId};
use crate::stats::Stat;
use crate::talent::SongEffect;
use serde::{Deserialize, Serialize};

/// Index of a song in [`Content::songs`](super::Content::songs), in file order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SongId(pub u8);

super::table::record!(SongDef: SongId = "song");

/// What a song costs: one thing (the owner: no dual costs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SongCost {
    /// So much of an alternative resource (Inspire's Inspiration).
    Resource(ResourceCost),
    /// So much mana.
    Mana(i32),
}

/// A song as the data has it: what anyone trained in Music sings, before a talent enhances it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongDef {
    /// Its id: the action's (`sing:inspire`), its name's (`ability:<id>`) and its words'
    /// (`song:<id>`, "You sing a lullaby.").
    pub id: String,
    pub name: String,
    pub description: String,
    /// The Music it asks for: 0, trained at all.
    pub least: u16,
    /// Whom it is sung on.
    pub on: SongOn,
    /// The status it gives, at `severity` degrees and what the singer's Music adds.
    pub status: StatusId,
    pub severity: u16,
    /// What it costs.
    pub cost: SongCost,
    /// A song on its hearers: the stat each hostile hearer checks, and its difficulty (before
    /// the singer's Music's craft).
    pub check: Option<(Stat, i32)>,
    /// What it is good for.
    pub purpose: Purpose,
}

/// The songs, in file order (`Content::songs`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Songs {
    pub list: Table<SongDef>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SongsFile {
    #[serde(default)]
    song: Vec<SongEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SongEntry {
    id: String,
    name: String,
    description: String,
    #[serde(default)]
    least: u16,
    on: SongOn,
    status: Ref<StatusDef>,
    #[serde(default = "super::de::n_u16::<1>")]
    severity: u16,
    #[serde(default)]
    resource: Option<Ref<ResourceDef>>,
    #[serde(default)]
    cost: u16,
    #[serde(default)]
    mana: i32,
    #[serde(default)]
    check: Option<Stat>,
    #[serde(default)]
    difficulty: i32,
    #[serde(default)]
    tags: Tags,
    #[serde(default)]
    player_only: Option<String>,
}

impl Songs {
    /// The song called `id`.
    pub fn id(&self, id: &str) -> Option<SongId> {
        self.list.id(id)
    }

    /// Every song with its id, in file order.
    pub fn iter(&self) -> impl Iterator<Item = (SongId, &SongDef)> {
        self.list.ids()
    }

    /// Song `id`.
    pub fn get(&self, id: SongId) -> &SongDef {
        self.list.at(id)
    }
}

impl super::table::Rules for Songs {
    const PATH: &'static str = "data/rules/songs.toml";
    type File = SongsFile;

    fn resolve(parsed: SongsFile, content: &super::Content) -> Result<Self, String> {
        if parsed.song.len() > usize::from(u8::MAX) {
            return Err("too many songs".into());
        }
        let mut list = Table::default();
        for e in parsed.song {
            let at = |m: &str| format!("song `{}`: {m}", e.id);
            let status = e.status.id();
            if !(1..=10).contains(&e.severity) {
                return Err(at("`severity` is 1 to 10"));
            }
            if e.least > 200 {
                return Err(at("`least` is at most 200"));
            }
            let cost = match (&e.resource, e.mana) {
                (Some(r), 0) => {
                    let resource = r.id();
                    if !(1..=100).contains(&e.cost) {
                        return Err(at("`cost` is 1 to 100"));
                    }
                    SongCost::Resource(ResourceCost {
                        resource,
                        amount: e.cost,
                    })
                }
                (None, mana) if (1..=100).contains(&mana) && e.cost == 0 => SongCost::Mana(mana),
                _ => {
                    return Err(at(
                        "costs one thing: `cost` of a `resource`, or `mana` (1 to 100)",
                    ));
                }
            };
            let check = match (e.on, e.check) {
                (SongOn::Hearers, Some(stat)) if (0..=30).contains(&e.difficulty) => {
                    Some((stat, e.difficulty))
                }
                (SongOn::Hearers, Some(_)) => return Err(at("`difficulty` is 0 to 30")),
                (SongOn::Hearers, None) => return Err(at("a song on its hearers needs a `check`")),
                (SongOn::Singer, None) if e.difficulty == 0 => None,
                (SongOn::Singer, _) => {
                    return Err(at("a song on the singer has no `check` or `difficulty`"));
                }
            };
            let purpose = Purpose::new(e.tags, e.player_only.clone()).map_err(at)?;
            let song = SongDef {
                id: e.id,
                name: e.name,
                description: e.description,
                least: e.least,
                on: e.on,
                status,
                severity: e.severity,
                cost,
                check,
                purpose,
            };
            list.push(Self::PATH, song).map_err(|e| e.message)?;
        }
        // A talent that makes a song cheaper names one of these (the talents are loaded first).
        for (_, def) in content.talents().iter() {
            for effect in def.all_effects() {
                if let super::TalentEffect::Song(SongEffect::CheaperSong { song, .. }) = effect
                    && !list.iter().any(|s| &s.id == song)
                {
                    return Err(format!(
                        "talent `{}`: `cheaper_song` names no song `{song}`",
                        def.id
                    ));
                }
            }
        }
        Ok(Self { list })
    }
}

#[cfg(test)]
mod tests {
    use super::Songs;
    use crate::content::table::tests::read_rules;
    use crate::test_support::refused_by;

    #[test]
    fn a_bad_song_is_refused() {
        let read = |fields: &str| {
            read_rules::<Songs>(&format!(
                "[[song]]\nid = \"x\"\nname = \"X\"\ndescription = \"d\"\n\
                 status = \"inspired\"\ntags = [\"strengthen\"]\n{fields}\n"
            ))
        };
        refused_by(
            read,
            &[
                ("on = \"self\"", "costs one thing"),
                (
                    "on = \"self\"\nmana = 6\nresource = \"inspiration\"\ncost = 3",
                    "costs one thing",
                ),
                (
                    "on = \"self\"\nresource = \"nerve\"\ncost = 3",
                    "unknown resource `nerve`",
                ),
                (
                    "on = \"self\"\nmana = 6\ncheck = \"willpower\"",
                    "no `check`",
                ),
                ("on = \"hearers\"\nmana = 6", "needs a `check`"),
                (
                    "on = \"self\"\nmana = 6\nseverity = 0",
                    "`severity` is 1 to 10",
                ),
                ("on = \"self\"\nmana = 6\nleast = 201", "at most 200"),
                // The bard's Rousing song names Inspire: without the song it names nothing.
                ("on = \"self\"\nmana = 6", "names no song `inspire`"),
            ],
        );
    }
}
