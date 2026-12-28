//! Loading `data/sounds/` (docs/design/audio.md §3): a table of files, each a family of sounds
//! (`[[sound]]`, in the synthesiser's form; and `[[vowel]]`, the formants singers name), two files
//! of numbers, `limits.toml` and `mix.toml`, the event map, `map.toml`, the signs of sung words,
//! `ipa.toml`, those who sing and play by networks, `artists.toml`, and the instruments' other tones,
//! `tones.toml`, the six in the base folder
//! alone. A mod replaces whole files. Every error names its file. The patches (category `music`) are
//! kept apart, and checked as patches by the music's loader.

use super::{Refused, SoundLimits, SoundMap, SoundMix, Sounds};
use crate::{Category, File, validate, validate_mix};
use ascmearc_synth::VowelRow;
use std::collections::BTreeMap;

const LIMITS: &str = "data/sounds/limits.toml";
const MIX: &str = "data/sounds/mix.toml";
pub(super) const MAP: &str = "data/sounds/map.toml";
pub(super) const IPA: &str = "data/sounds/ipa.toml";
pub(super) const ARTISTS: &str = "data/sounds/artists.toml";
pub(super) const TONES: &str = "data/sounds/tones.toml";

impl Sounds {
    /// Loads and checks the sounds of `files`, each `(path, text)`: `data/sounds/**/*.toml`, then
    /// each campaign's `data/sounds/`. With no sound file they are the numbers of the shipped limits
    /// and mix files; with a sound both files must be there.
    pub fn load<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Sounds, Refused> {
        let mut table = Sounds::default();
        let (mut limits, mut mix, mut map) = (None, None, None);
        let mut families: Vec<(&str, File)> = Vec::new();
        for (path, text) in files {
            table.texts.feed(path).feed(text);
            let blame = |message: String| Refused::new(path, message);
            let toml = |e: toml::de::Error| Refused::new(path, e.to_string());
            if path == LIMITS {
                limits = Some(SoundLimits::from_toml(text).map_err(blame)?);
            } else if path == MIX {
                mix = Some(SoundMix::from_toml(text).map_err(blame)?);
            } else if path == MAP {
                map = Some(text);
            } else if path == IPA {
                table.ipa = toml::from_str(text).map_err(toml)?;
                table.ipa.check().map_err(blame)?;
            } else if path == ARTISTS {
                table.artists = toml::from_str(text).map_err(toml)?;
                table.artists.check().map_err(blame)?;
            } else if path == TONES {
                table.tones = toml::from_str(text).map_err(toml)?;
                table.tones.check().map_err(blame)?;
            } else if [LIMITS, MIX, MAP, IPA, ARTISTS, TONES]
                .iter()
                .any(|own| path.rsplit('/').next() == own.rsplit('/').next())
            {
                return Err(blame(format!(
                    "the sound limits, the mix, the map, the signs of sung words, the \
                     networks' artists, and the instruments' other tones are {LIMITS}, {MIX}, \
                     {MAP}, {IPA}, {ARTISTS}, and {TONES} alone: \
                     a campaign's sounds folder holds sounds"
                )));
            } else {
                families.push((path, File::parse(text).map_err(toml)?));
            }
        }
        if let Some((path, _)) = families.iter().find(|(_, f)| !f.sounds.is_empty()) {
            for (file, given) in [(LIMITS, limits.is_some()), (MIX, mix.is_some())] {
                if !given {
                    return Err(Refused::new(
                        path,
                        format!("sounds are checked against {file}, and it is missing"),
                    ));
                }
            }
        }
        table.limits = limits.unwrap_or_default();
        table.mix = mix.unwrap_or_default();
        // The vowels every file's singers name, in whichever file.
        let mut vowels: Vec<VowelRow> = Vec::new();
        for (path, family) in &families {
            for row in &family.vowels {
                if (vowels.iter()).any(|other| (other.part, other.vowel) == (row.part, row.vowel)) {
                    let (part, vowel) = (row.part, row.vowel);
                    let message = format!("a second row for the vowel {vowel:?} of a {part:?}");
                    return Err(Refused::new(path, message));
                }
                vowels.push(*row);
            }
        }
        table.ipa.vowels = vowels.clone();
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for (path, family) in families {
            for mut sound in family.sounds {
                sound.sound.give_vowels(&vowels);
                let id = &sound.sound.id;
                if let Some(first) = seen.insert(id.clone(), path) {
                    let also = match first == path {
                        true => String::new(),
                        false => format!(" (also in {first})"),
                    };
                    return Err(Refused::new(
                        path,
                        format!("duplicate sound id `{id}`{also}"),
                    ));
                }
                if sound.mix.category == Category::Music {
                    // A patch: checked as one (`validate_patch`) by the music's loader, against its
                    // limits. The music plays it on its own bus: its mix's fields are passed over,
                    // but held to their ranges like any sound's.
                    validate_mix(&sound.mix)
                        .map_err(|e| Refused::new(path, format!("sound `{id}`: {e}")))?;
                    table.patches.push(sound.sound);
                    table.patch_files.push(path.to_string());
                    continue;
                }
                validate(&sound, &table.limits.sound)
                    .map_err(|e| Refused::new(path, format!("sound `{id}`: {e}")))?;
                table.ids.insert(id.clone(), table.sounds.len());
                table.sounds.push(sound);
            }
        }
        let count = table.sounds.len();
        if count > table.limits.sounds as usize {
            return Err(Refused::new(
                LIMITS,
                format!(
                    "the content has {count} sounds: the limit `sounds` is {}",
                    table.limits.sounds
                ),
            ));
        }
        if let Some(text) = map {
            let known = |id: &str| table.ids.contains_key(id);
            table.map = SoundMap::from_toml(text, &known).map_err(|e| Refused::new(MAP, e))?;
        }
        let buffers = table.buffers();
        if buffers > u64::from(table.limits.buffers) {
            return Err(Refused::new(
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
}
