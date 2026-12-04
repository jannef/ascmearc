//! Songs (`assets/data/rules/songs.toml`; #2792): the Music skill's uses, as Tame is Handle
//! animal's (`docs/dev/companion.md` "Taming").
//!
//! Each song is sung from the abilities menu ([`crate::ability::Ability::Song`], listed in the
//! place of the skill with the `song_degrees` benefit, Music) by whoever is trained in that skill
//! and holds `least` of it, and the singer holds the alternative resource a song is paid in
//! from then on (Inspire's Inspiration; `world/skills/song.rs`). A class enhances a song
//! through its talents (`talent/song.rs`: the bard's Rousing song and Virtuoso), never owns it.
//!
//! The file is optional: without it nobody sings, and Music is a skill read by rules alone.

use super::{Content, ContentError, ResourceCost, SongOn, StatusId};
use crate::stats::Stat;
use crate::talent::SongEffect;
use serde::Deserialize;

/// Index of a song in [`Content::songs`], in file order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SongId(pub u8);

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
}

/// The songs, in file order (`Content::songs`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Songs {
    pub list: Vec<SongDef>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SongsFile {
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
    status: String,
    #[serde(default = "one")]
    severity: u16,
    #[serde(default)]
    resource: Option<String>,
    #[serde(default)]
    cost: u16,
    #[serde(default)]
    mana: i32,
    #[serde(default)]
    check: Option<Stat>,
    #[serde(default)]
    difficulty: i32,
}

const fn one() -> u16 {
    1
}

impl Songs {
    /// Parses `data/rules/songs.toml`: every id once, statuses and resources known, one cost
    /// (`cost` of a `resource`, 1 to 100, or `mana`, 1 to 100), `severity` 1 to 10, `least` at
    /// most 200, and a song on its hearers with a `check` (its `difficulty` 0 to 30), one on
    /// the singer without.
    fn parse(file: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: SongsFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        if parsed.song.len() > usize::from(u8::MAX) {
            return Err(err("too many songs".into()));
        }
        let mut list: Vec<SongDef> = Vec::new();
        for e in parsed.song {
            let at = |m: &str| err(format!("song `{}`: {m}", e.id));
            if list.iter().any(|s| s.id == e.id) {
                return Err(at("named twice"));
            }
            let status = (content.status_id(&e.status))
                .ok_or_else(|| at(&format!("unknown status `{}`", e.status)))?;
            if !(1..=10).contains(&e.severity) {
                return Err(at("`severity` is 1 to 10"));
            }
            if e.least > 200 {
                return Err(at("`least` is at most 200"));
            }
            let cost = match (&e.resource, e.mana) {
                (Some(r), 0) => {
                    let resource = (content.resource_id(r))
                        .ok_or_else(|| at(&format!("unknown resource `{r}`")))?;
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
            list.push(SongDef {
                id: e.id,
                name: e.name,
                description: e.description,
                least: e.least,
                on: e.on,
                status,
                severity: e.severity,
                cost,
                check,
            });
        }
        // A talent that makes a song cheaper names one of these (the talents are loaded first).
        for (_, def) in content.talents().iter() {
            for effect in &def.effects {
                if let super::TalentEffect::Song(SongEffect::CheaperSong { song, .. }) = effect
                    && !list.iter().any(|s| &s.id == song)
                {
                    return Err(err(format!(
                        "talent `{}`: `cheaper_song` names no song `{song}`",
                        def.id
                    )));
                }
            }
        }
        Ok(Self { list })
    }

    /// The song called `id`.
    pub fn id(&self, id: &str) -> Option<SongId> {
        (self.list.iter().position(|s| s.id == id)).and_then(|i| u8::try_from(i).ok().map(SongId))
    }

    /// Every song with its id, in file order.
    pub fn iter(&self) -> impl Iterator<Item = (SongId, &SongDef)> {
        (self.list.iter().enumerate()).map(|(i, s)| (SongId(i as u8), s))
    }

    /// Song `id`.
    pub fn get(&self, id: SongId) -> &SongDef {
        &self.list[usize::from(id.0)]
    }
}

impl super::RulesFile for Songs {
    const PATH: &'static str = "data/rules/songs.toml";

    fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        Self::parse(path, text, content)
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles, SongCost, SongOn};

    const PATH: &str = "data/rules/songs.toml";

    #[test]
    fn the_shipped_songs_are_inspire_and_the_lullaby() {
        let content = crate::test_support::builtin();
        let songs = content.songs();
        let ids: Vec<&str> = songs.iter().map(|(_, s)| s.id.as_str()).collect();
        assert_eq!(ids, ["inspire", "lullaby"]);
        let inspire = songs.get(songs.id("inspire").expect("Inspire"));
        assert_eq!(
            (inspire.on, inspire.least, inspire.check),
            (SongOn::Singer, 0, None)
        );
        let pool = content.resource_id("inspiration").expect("inspiration");
        assert!(
            matches!(inspire.cost, SongCost::Resource(c) if c.resource == pool && c.amount == 3)
        );
        let lullaby = songs.get(songs.id("lullaby").expect("the Lullaby"));
        assert_eq!(
            (lullaby.on, lullaby.least, lullaby.cost),
            (SongOn::Hearers, 50, SongCost::Mana(6))
        );
        assert_eq!(lullaby.check, Some((crate::stats::Stat::Willpower, 13)));
    }

    #[test]
    fn a_bad_song_is_refused_and_none_is_no_singing() {
        let song = |fields: &str| {
            format!(
                "[[song]]\nid = \"x\"\nname = \"X\"\ndescription = \"d\"\nstatus = \"inspired\"\n{fields}\n"
            )
        };
        for (fields, why) in [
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
        ] {
            let mut files = ContentFiles::builtin();
            files.insert(PATH, &song(fields));
            let err = Content::load(&files).expect_err(fields);
            assert!(err.message.contains(why), "{fields}: {}", err.message);
        }
        // The bard's Rousing song names Inspire: without the song it names nothing.
        let mut files = ContentFiles::builtin();
        files.insert(PATH, &song("on = \"self\"\nmana = 6"));
        let err = Content::load(&files).expect_err("no Inspire");
        assert!(
            err.message.contains("names no song `inspire`"),
            "{}",
            err.message
        );
        let mut files = ContentFiles::builtin();
        files.remove(PATH);
        // Rousing song then cheapens nothing.
        let content = Content::load(&files).expect("songs are optional");
        assert_eq!(content.songs().iter().count(), 0);
    }
}
