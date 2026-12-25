//! The music a place names (`music` on a level, a `[[region]]`, `[dungeon.level]`, or a
//! `[[dungeon.levels]]` row; the fields: `data/dungeons.toml`), and a creature
//! ([`CreatureMusic`]): the pieces by their names, and how they come round. A plain fact of the
//! place or the type, for the client: nothing here plays, reads, or checks it, no run holds it,
//! and no rule asks it.

use super::{Content, ContentError};
use serde::Deserialize;

/// What plays in a place. No pieces: silence, said of a place whose dungeon or region has music.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Music {
    /// In their order, played as one song.
    pub pieces: Vec<String>,
    /// Times through the pieces before the silence; 0: over and over, with none.
    #[serde(default)]
    pub repeats: u32,
    /// Seconds of silence after them, and then they begin again.
    #[serde(default)]
    pub silence: u32,
    /// Seconds between two pieces.
    #[serde(default)]
    pub pause: u32,
}

/// What plays for a foe of a type that names it (`[creature.music]`): a boss's. One made of the
/// type by a template keeps it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureMusic {
    /// Over the place's while the player fights it.
    pub when_engaged: Option<Music>,
    /// Through to its end when the player sees it die.
    pub when_defeated: Option<Music>,
}

impl Content {
    /// The music level `id` names: a hand-made level's own, or a dungeon floor's plan's.
    pub fn music(&self, id: &str) -> Option<&Music> {
        if let Some(level) = self.level(id) {
            return level.music.as_ref();
        }
        let (dungeon, depth) = self.branch_level(id)?;
        dungeon.plan(depth)?.music.as_ref()
    }

    /// Every `music` of the levels, their regions, the dungeons, and the creatures put to
    /// `check`, with whether it is to end (a `when_defeated`); what it refuses is refused with the
    /// file.
    pub fn check_music(
        &self,
        check: impl Fn(&Music, bool) -> Result<(), String>,
    ) -> Result<(), ContentError> {
        for level in self.levels.iter() {
            let regions = level.regions.iter().filter_map(|r| r.music.as_ref());
            for music in level.music.iter().chain(regions) {
                check(music, false).map_err(|why| self.levels.err(&level.id, why))?;
            }
        }
        for dungeon in self.dungeons.iter() {
            for music in dungeon.plans().filter_map(|plan| plan.music.as_ref()) {
                check(music, false).map_err(|why| self.dungeons.err(&dungeon.id, why))?;
            }
        }
        for creature in self.creatures.iter() {
            let named = creature.music.iter();
            let cues = named.flat_map(|m| [(&m.when_engaged, false), (&m.when_defeated, true)]);
            for (music, ends) in cues.filter_map(|(m, ends)| Some((m.as_ref()?, ends))) {
                check(music, ends).map_err(|why| self.creatures.err(&creature.id, why))?;
            }
        }
        Ok(())
    }
}
