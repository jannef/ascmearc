//! Loading `data/sounds/` (docs/design/audio.md §3): a table of files, each a family of sounds
//! (`[[sound]]`, in the synthesiser's form), two files of numbers, `limits.toml` and `mix.toml`,
//! and the event map, `map.toml`, the three in the base folder alone. A mod replaces whole
//! files. Every error names its file. The patches (category `music`) are kept apart, and checked
//! as patches by the music's loader (`content/music/`).

use super::{SoundLimits, SoundMap, SoundMix, Sounds};
use crate::content::{ContentError, ContentFiles, duplicate_id};
use ascmearc_sfx::{Category, File, validate, validate_mix};
use std::collections::BTreeMap;

/// The name of the table: `data/sounds/**/*.toml`, then each campaign's `data/sounds/`.
const TABLE: &str = "sounds";
const LIMITS: &str = "data/sounds/limits.toml";
const MIX: &str = "data/sounds/mix.toml";
pub(super) const MAP: &str = "data/sounds/map.toml";

/// Loads and checks the sounds. Content with no sound file loads with the numbers of the shipped
/// limits and mix files; content with a sound must have both files.
pub(in crate::content) fn load(files: &ContentFiles) -> Result<Sounds, ContentError> {
    let mut table = Sounds::default();
    let (mut limits, mut mix, mut map) = (None, None, None);
    let mut families: Vec<(&str, File)> = Vec::new();
    for (path, text) in files.table(TABLE) {
        let blame = |message: String| ContentError::new(path, message);
        let toml = |e: toml::de::Error| ContentError::new(path, e.to_string());
        if path == LIMITS {
            limits = Some(SoundLimits::from_toml(text).map_err(blame)?);
        } else if path == MIX {
            mix = Some(SoundMix::from_toml(text).map_err(blame)?);
        } else if path == MAP {
            map = Some(text);
        } else if ["/limits.toml", "/mix.toml", "/map.toml"]
            .iter()
            .any(|name| path.ends_with(name))
        {
            return Err(blame(format!(
                "the sound limits, the mix, and the map are {LIMITS}, {MIX}, and {MAP} alone: \
                 a campaign's sounds folder holds sounds"
            )));
        } else {
            families.push((path, toml::from_str(text).map_err(toml)?));
        }
    }
    if let Some((path, _)) = families.iter().find(|(_, f)| !f.sounds.is_empty()) {
        for (file, given) in [(LIMITS, limits.is_some()), (MIX, mix.is_some())] {
            if !given {
                return Err(ContentError::new(
                    path,
                    format!("sounds are checked against {file}, and it is missing"),
                ));
            }
        }
    }
    table.limits = limits.unwrap_or_default();
    table.mix = mix.unwrap_or_default();
    let mut seen: BTreeMap<String, &str> = BTreeMap::new();
    for (path, family) in families {
        for sound in family.sounds {
            let id = &sound.sound.id;
            if let Some(first) = seen.insert(id.clone(), path) {
                return Err(duplicate_id("sound", id, path, first));
            }
            if sound.mix.category == Category::Music {
                // A patch: checked as one (`validate_patch`) by the music's loader, against its
                // limits. The music plays it on its own bus: its mix's fields are passed over,
                // but held to their ranges like any sound's.
                validate_mix(&sound.mix)
                    .map_err(|e| ContentError::new(path, format!("sound `{id}`: {e}")))?;
                table.patches.push(sound.sound);
                table.patch_files.push(path.to_string());
                continue;
            }
            validate(&sound, &table.limits.sound)
                .map_err(|e| ContentError::new(path, format!("sound `{id}`: {e}")))?;
            table.ids.insert(id.clone(), table.sounds.len());
            table.sounds.push(sound);
            table.files.push(path.to_string());
        }
    }
    let count = table.sounds.len();
    if count > table.limits.sounds as usize {
        return Err(ContentError::new(
            LIMITS,
            format!(
                "the content has {count} sounds: the limit `sounds` is {}",
                table.limits.sounds
            ),
        ));
    }
    if let Some(text) = map {
        let known = |id: &str| table.ids.contains_key(id);
        table.map = SoundMap::from_toml(text, &known).map_err(|e| ContentError::new(MAP, e))?;
    }
    let buffers = table.buffers();
    if buffers > u64::from(table.limits.buffers) {
        return Err(ContentError::new(
            LIMITS,
            format!(
                "the sounds' variations and muffle classes make {buffers} buffers: the limit \
                 `buffers` is {}",
                table.limits.buffers
            ),
        ));
    }
    Ok(table)
}
