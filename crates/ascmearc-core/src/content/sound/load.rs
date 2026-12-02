//! Loading `data/sounds/` (docs/design/audio.md §3): a table of files, each a family of sounds
//! (`[[sound]]`, in the synthesiser's form), and two files of numbers, `limits.toml` and
//! `mix.toml`, in the base folder alone. A mod replaces whole files. Every error names its file.

use super::Sounds;
use super::limits::LimitsFile;
use super::mix::MixFile;
use crate::content::{ContentError, ContentFiles, duplicate_id};
use ascmearc_synth::{File, validate};
use std::collections::BTreeMap;

/// The name of the table: `data/sounds/**/*.toml`, then each campaign's `data/sounds/`.
const TABLE: &str = "sounds";
const LIMITS: &str = "data/sounds/limits.toml";
const MIX: &str = "data/sounds/mix.toml";

/// Loads and checks the sounds. Content with no sound file loads with the numbers of the shipped
/// limits and mix files; content with a sound must have both files.
pub(in crate::content) fn load(files: &ContentFiles) -> Result<Sounds, ContentError> {
    let mut table = Sounds::default();
    let (mut limits, mut mix) = (None, None);
    let mut families: Vec<(&str, File)> = Vec::new();
    for (path, text) in files.table(TABLE) {
        let blame = |message: String| ContentError::new(path, message);
        let toml = |e: toml::de::Error| ContentError::new(path, e.to_string());
        if path == LIMITS {
            let file: LimitsFile = toml::from_str(text).map_err(toml)?;
            let own = file.limits.check();
            limits = Some(own.map_err(|m| blame(format!("`[limits]`: {m}")))?);
        } else if path == MIX {
            let file: MixFile = toml::from_str(text).map_err(toml)?;
            mix = Some(file.check().map_err(blame)?);
        } else if path.ends_with("/limits.toml") || path.ends_with("/mix.toml") {
            return Err(blame(format!(
                "the sound limits and the mix are {LIMITS} and {MIX} alone: a campaign's \
                 sounds folder holds sounds"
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
            if let Some(first) = seen.insert(sound.id.clone(), path) {
                return Err(duplicate_id("sound", &sound.id, path, first));
            }
            validate(&sound, &table.limits.sound)
                .map_err(|e| ContentError::new(path, format!("sound `{}`: {e}", sound.id)))?;
            table.ids.insert(sound.id.clone(), table.sounds.len());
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
    let buffers = table.buffers();
    if buffers > u64::from(table.limits.buffers) {
        return Err(ContentError::new(
            LIMITS,
            format!(
                "the sounds' variations make {buffers} buffers: the limit `buffers` is {}",
                table.limits.buffers
            ),
        ));
    }
    Ok(table)
}
