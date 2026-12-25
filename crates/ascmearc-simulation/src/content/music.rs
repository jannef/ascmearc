//! The music a place names (`music` on a level, a `[[region]]`, `[dungeon.level]`, or a
//! `[[dungeon.levels]]` row; the fields: `data/dungeons.toml`): the pieces by their names, and
//! how they come round. A plain fact of the place, for the client: nothing here plays, reads, or
//! checks it, no run holds it, and no rule asks it.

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

impl Content {
    /// The music level `id` names: a hand-made level's own, or a dungeon floor's plan's.
    pub fn music(&self, id: &str) -> Option<&Music> {
        if let Some(level) = self.level(id) {
            return level.music.as_ref();
        }
        let (dungeon, depth) = self.branch_level(id)?;
        dungeon.plan(depth)?.music.as_ref()
    }

    /// Every `music` of the levels, their regions, and the dungeons put to `check`; what it
    /// refuses is refused with the file.
    pub fn check_music(
        &self,
        check: impl Fn(&Music) -> Result<(), String>,
    ) -> Result<(), ContentError> {
        for level in self.levels.iter() {
            let regions = level.regions.iter().filter_map(|r| r.music.as_ref());
            for music in level.music.iter().chain(regions) {
                check(music).map_err(|why| self.levels.err(&level.id, why))?;
            }
        }
        for dungeon in self.dungeons.iter() {
            for music in dungeon.plans().filter_map(|plan| plan.music.as_ref()) {
                check(music).map_err(|why| self.dungeons.err(&dungeon.id, why))?;
            }
        }
        Ok(())
    }
}
