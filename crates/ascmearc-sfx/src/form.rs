//! The sound files' form (docs/design/audio.md §3.3), behind the crate's `serde` feature.
//!
//! A file's `[[sound]]` entry stays one flat table, as its author writes it: the mix's fields
//! (`category`, `priority`, `instances`, `cooldown`, `spatial`, `duck`, and `jitter.gain`)
//! beside the synthesiser's. Reading one takes the mix's fields out of the table, reads them as
//! a [`Mix`], and reads what is left as the synthesiser's [`Sound`] (its own form,
//! `ascmearc_synth::File`'s), so neither vocabulary has a second copy here. A field neither
//! knows is the synthesiser's error, as everywhere in the content; a mix's field left out takes
//! [`Mix::new`]'s default, and `category` is required.
//!
//! [`File::parse`] reads the text into toml's spanned tables (`toml::de::DeTable`) and splits
//! those, so every value keeps its place in the file: an error in an entry shows the line of
//! the field at fault, and its message names the sound by its `id`.

use serde::Deserialize;
use serde::de::{self, Deserializer, Visitor};
use std::ops::Range;
use toml::Spanned;
use toml::de::{DeString, DeTable, DeValue, Error, ValueDeserializer};

use crate::{Category, GameSound, Mix};
use ascmearc_synth::{Sound, VowelRow};

/// A sound file: its `[[sound]]` entries, in the file's order.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub sounds: Vec<GameSound>,
    /// The formants singers' vowels name: its `[[vowel]]` entries.
    pub vowels: Vec<VowelRow>,
}

/// A file's shape: nothing beside its `[[sound]]` and `[[vowel]]` lists.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shape {
    #[serde(rename = "sound", default)]
    _sounds: Vec<toml::Table>,
    #[serde(rename = "vowel", default)]
    vowels: Vec<VowelRow>,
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

impl File {
    /// Reads a sound file's `text`. An error shows the place in `text` of what is wrong, and
    /// an error in an entry names its sound.
    pub fn parse(text: &str) -> Result<File, Error> {
        let shown = |mut error: Error| {
            error.set_input(Some(text));
            error
        };
        let root = DeTable::parse(text)?;
        let shape =
            Shape::deserialize(ValueDeserializer::from(table(root.clone()))).map_err(shown)?;
        let mut sounds = Vec::new();
        for (key, value) in root.into_inner() {
            if let ("sound", DeValue::Array(entries)) = (key.get_ref().as_ref(), value.into_inner())
            {
                for entry in entries {
                    sounds.push(game_sound(entry).map_err(shown)?);
                }
            }
        }
        Ok(File {
            sounds,
            vowels: shape.vowels,
        })
    }
}

/// A spanned table as a spanned value.
fn table(table: Spanned<DeTable<'_>>) -> Spanned<DeValue<'_>> {
    let span = table.span();
    Spanned::new(span, DeValue::Table(table.into_inner()))
}

/// One `[[sound]]` entry, split into its mix and its sound.
fn game_sound(entry: Spanned<DeValue<'_>>) -> Result<GameSound, Error> {
    let span = entry.span();
    let DeValue::Table(mut sound) = entry.into_inner() else {
        // `Shape` has held every entry to a table.
        return Err(placed("a sound is a table".into(), span));
    };
    let id = match sound.get("id").map(Spanned::get_ref) {
        Some(DeValue::String(id)) => Some(id.to_string()),
        _ => None,
    };
    let mut mix = DeTable::new();
    for field in MIX {
        if let Some((key, value)) = sound.remove_entry(field) {
            mix.insert(key, value);
        }
    }
    if let Some(DeValue::Table(jitter)) = sound.get_mut("jitter").map(Spanned::get_mut)
        && let Some((key, gain)) = jitter.remove_entry("gain")
    {
        let key = Spanned::new(key.span(), DeString::Borrowed("jitter_gain"));
        mix.insert(key, gain);
    }
    // The error at its own place, the sound named. One of the whole sound (the synthesiser's
    // checks as it is made: a `root` that is no pitch) is at the entry's.
    let named = |error: Error| {
        let at = error.span().unwrap_or(span.clone());
        match id.as_deref() {
            Some(id) => placed(format!("sound `{id}`: {}", error.message()), at),
            None => placed(error.message().to_owned(), at),
        }
    };
    let at = |fields| ValueDeserializer::from(Spanned::new(span.clone(), DeValue::Table(fields)));
    let mix = MixForm::deserialize(at(mix)).map_err(named)?;
    let sound = Sound::deserialize(at(sound)).map_err(named)?;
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

/// An error of `message` at `span`. toml makes its errors' places itself: a value read at
/// `span` that refuses itself gets that place.
fn placed(message: String, span: Range<usize>) -> Error {
    let value = Spanned::new(span, DeValue::Boolean(true));
    match Refuse(message).deserialize(ValueDeserializer::from(value)) {
        Err(error) => error,
        Ok(never) => match never {},
    }
}

/// A value that refuses whatever it is given, with its message.
struct Refuse(String);

/// What a [`Refuse`] gives: nothing.
enum Never {}

impl Refuse {
    fn deserialize<'de, D: Deserializer<'de>>(self, deserializer: D) -> Result<Never, D::Error> {
        deserializer.deserialize_bool(self)
    }
}

impl Visitor<'_> for Refuse {
    type Value = Never;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<Never, E> {
        Err(E::custom(self.0))
    }
}
