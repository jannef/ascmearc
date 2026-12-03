//! The sound files' form (docs/design/audio.md §3.3), behind the crate's `serde` feature.
//!
//! A file's `[[sound]]` entry stays one flat table, as its author writes it: the mix's fields
//! (`category`, `priority`, `instances`, `cooldown`, `spatial`, `duck`, and `jitter.gain`)
//! beside the synthesiser's. Reading one takes the mix's fields out of the table, reads them as
//! a [`Mix`], and reads what is left as the synthesiser's [`Sound`] (its own form,
//! `ascmearc_synth::File`'s), so neither vocabulary has a second copy here. A field neither
//! knows is the synthesiser's error, as everywhere in the content; a mix's field left out takes
//! [`Mix::new`]'s default, and `category` is required. An error comes back through the file's
//! reader and names the sound by its `id`; the place the reader shows is where the file's
//! `[[sound]]` list begins, not the entry's own line (the split reads the entry's values, which
//! carry no place).

use serde::Deserialize;
use serde::de::{self, Deserializer};

use crate::{Category, GameSound, Mix};
use ascmearc_synth::Sound;

/// A sound file: its `[[sound]]` entries, in the file's order.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    #[serde(rename = "sound", default)]
    pub sounds: Vec<GameSound>,
}

/// The mix's fields of an entry.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MixForm {
    category: Category,
    priority: Option<u32>,
    instances: Option<u32>,
    cooldown: Option<f64>,
    spatial: Option<bool>,
    duck: Option<f64>,
    jitter_gain: Option<f64>,
}

/// The fields of an entry that are the mix's; and `jitter.gain`, inside the jitter's table.
const MIX: [&str; 6] = [
    "category",
    "priority",
    "instances",
    "cooldown",
    "spatial",
    "duck",
];

impl<'de> Deserialize<'de> for GameSound {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<GameSound, D::Error> {
        let mut table = toml::Table::deserialize(deserializer)?;
        let table_id = table
            .get("id")
            .and_then(toml::Value::as_str)
            .map(str::to_owned);
        let mut mix = toml::Table::new();
        for field in MIX {
            if let Some(value) = table.remove(field) {
                mix.insert(field.into(), value);
            }
        }
        if let Some(toml::Value::Table(jitter)) = table.get_mut("jitter")
            && let Some(gain) = jitter.remove("gain")
        {
            mix.insert("jitter_gain".into(), gain);
        }
        // The entry is read from its values, which carry no place in the file: an error names
        // the sound, so that an author can find it.
        let named = |error: toml::de::Error| match table_id.as_deref() {
            Some(id) => de::Error::custom(format!("sound `{id}`: {error}")),
            None => de::Error::custom(error),
        };
        let mix = MixForm::deserialize(toml::Value::Table(mix)).map_err(named)?;
        let sound = Sound::deserialize(toml::Value::Table(table)).map_err(named)?;
        let default = Mix::new(mix.category);
        Ok(GameSound {
            sound,
            mix: Mix {
                category: mix.category,
                priority: mix.priority.unwrap_or(default.priority),
                instances: mix.instances.unwrap_or(default.instances),
                cooldown: mix.cooldown.unwrap_or(default.cooldown),
                spatial: mix.spatial.unwrap_or(default.spatial),
                duck: mix.duck.unwrap_or(default.duck),
                jitter_gain: mix.jitter_gain.unwrap_or(default.jitter_gain),
            },
        })
    }
}
