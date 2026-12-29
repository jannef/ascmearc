//! The files' form of the vocabulary, behind the crate's `serde` feature: a [`Sound`] reads
//! straight from a `[[sound]]` entry, so there is no second copy of the vocabulary to drift.
//!
//! What the form adds to the types:
//!
//! - a field left out takes its default, and the defaults have one home ([`Sound::new`],
//!   [`Layer::new`]);
//! - a **move** is a plain number, or `{ from, to }`, or `{ from, to, over }`;
//! - a `root` is a pitch name, `"A4"` or `"F#3"` or `"Bb-1"` ([`crate::sound::key`]);
//! - `wave = "square"` is a `pulse` at half duty, made one here before anything else sees it,
//!   and a `duty` beside it is refused;
//! - an unknown field is an error, as everywhere in the content.
//!
//! Reading checks the shape only. The ranges are [`crate::validate`]'s, which whoever loads a
//! file calls with the limits it has.
//!
//! **Writing.** A [`File`] and a [`Sound`] serialize to the same form, so an editor or a
//! generator can save the sounds it makes (`toml::to_string(&file)`), and what it wrote reads
//! back to an equal sound. The written form is the one a person would write: a field at its
//! default is left out, a move that does not move is a plain number, a `root` is a pitch name
//! (with a sharp: `"F#3"`), and a pulse without a duty is a `"square"`. Two things a sound
//! built in code may hold that the files cannot say: a key above 127 as its `root` is an error
//! when written, and a layer's formants are written in order without the gaps between them
//! (a voice skips a gap, so it sounds the same).

use core::fmt;

use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::ser::{self, SerializeStruct, Serializer};
use serde::{Deserialize, Serialize};

use crate::check::{Error, Problem};
use crate::sound::{
    Apart, Breath, Curve, Echo, Formant, Jitter, Jump, Layer, MAX_FORMANTS, Move, Partial, Pluck,
    Reverb, Scoop, Singer, Sound, Tremolo, Unison, Vibrato, VowelRow, Wave,
};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// A sound file: its `[[sound]]` entries, in the file's order. It reads from a file and
/// writes one (see the module's notes).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// The sounds, each a `[[sound]]` entry.
    #[serde(rename = "sound", default, skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<Sound>,
    /// The formants its singers' vowels name, each a `[[vowel]]` entry: [`Singer::give`].
    #[serde(rename = "vowel", default, skip_serializing_if = "Vec::is_empty")]
    pub vowels: Vec<VowelRow>,
}

/// Whether a number is 0: a field that is 0 when left out is not written.
pub(crate) fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

// Every `Option` here is a field the file may leave out: `None` is not written. The plain
// numbers and the tables come before the lists of tables (`layer`), as toml reads best.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SoundForm {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    root: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    apart: Option<Apart>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gain: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variations: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lfe: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    jitter: Option<JitterForm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    echo: Option<Echo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reverb: Option<Reverb>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    layer: Vec<LayerForm>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct JitterForm {
    #[serde(default, skip_serializing_if = "is_zero")]
    pitch: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    time: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    filter: f64,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum WaveForm {
    Sine,
    Triangle,
    Saw,
    Square,
    Pulse,
    White,
    Pink,
    Brown,
    Lfsr,
    LfsrShort,
    Pluck,
    Glottal,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LayerForm {
    wave: WaveForm,
    #[serde(skip_serializing_if = "Option::is_none")]
    freq: Option<Move>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duty: Option<Move>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pit: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    jumps: Vec<JumpForm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    vibrato: Option<VibratoForm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repeat: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attack: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hold: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    decay: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    struck: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    curve: Option<Curve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tremolo: Option<TremoloForm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    level: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lowpass: Option<Move>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resonance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    highpass: Option<Move>,
    #[serde(skip_serializing_if = "Option::is_none")]
    crush_rate: Option<Move>,
    #[serde(skip_serializing_if = "Option::is_none")]
    crush_bits: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    drive: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pan: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bright: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scoop: Option<Scoop>,
    #[serde(skip_serializing_if = "Option::is_none")]
    breath: Option<Breath>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    formants: Vec<Formant>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    partials: Vec<Partial>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unison: Option<Unison>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pluck: Option<Pluck>,
    #[serde(skip_serializing_if = "Option::is_none")]
    singer: Option<Box<Singer>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct JumpForm {
    at: f64,
    semitones: f64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct VibratoForm {
    depth: f64,
    rate: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    after: f64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TremoloForm {
    depth: f64,
    rate: f64,
}

impl LayerForm {
    fn into_layer(self, number: usize) -> Result<Layer, Error> {
        let wave = match self.wave {
            WaveForm::Sine => Wave::Sine,
            WaveForm::Triangle => Wave::Triangle,
            WaveForm::Saw => Wave::Saw,
            WaveForm::Square | WaveForm::Pulse => Wave::Pulse,
            WaveForm::White => Wave::White,
            WaveForm::Pink => Wave::Pink,
            WaveForm::Brown => Wave::Brown,
            WaveForm::Lfsr => Wave::Lfsr,
            WaveForm::LfsrShort => Wave::LfsrShort,
            WaveForm::Pluck => Wave::Pluck,
            WaveForm::Glottal => Wave::Glottal,
        };
        if self.wave == WaveForm::Square && self.duty.is_some() {
            let needs = "a pulse wave: a square's duty is one half";
            return Err(Error {
                layer: Some(number),
                field: "duty",
                problem: Problem::Needs { needs },
            });
        }
        let default = Layer::new(wave);
        if self.formants.len() > MAX_FORMANTS {
            return Err(Error {
                layer: Some(number),
                field: "formants",
                problem: Problem::Count {
                    count: self.formants.len(),
                    min: 0,
                    max: MAX_FORMANTS,
                },
            });
        }
        let mut formants = default.formants;
        for (place, formant) in formants.iter_mut().zip(self.formants) {
            *place = Some(formant);
        }
        Ok(Layer {
            wave,
            freq: self.freq,
            duty: self.duty,
            pit: self.pit.unwrap_or(default.pit),
            jumps: self
                .jumps
                .into_iter()
                .map(|jump| Jump {
                    at: jump.at,
                    semitones: jump.semitones,
                })
                .collect(),
            vibrato: self.vibrato.map(|vibrato| Vibrato {
                depth: vibrato.depth,
                rate: vibrato.rate,
                after: vibrato.after,
            }),
            repeat: self.repeat,
            at: self.at.unwrap_or(default.at),
            attack: self.attack.unwrap_or(default.attack),
            hold: self.hold.unwrap_or(default.hold),
            decay: self.decay.unwrap_or(default.decay),
            struck: self.struck.unwrap_or(default.struck),
            curve: self.curve.unwrap_or(default.curve),
            tremolo: self.tremolo.map(|tremolo| Tremolo {
                depth: tremolo.depth,
                rate: tremolo.rate,
            }),
            level: self.level.unwrap_or(default.level),
            lowpass: self.lowpass,
            resonance: self.resonance,
            highpass: self.highpass,
            crush_rate: self.crush_rate,
            crush_bits: self.crush_bits,
            drive: self.drive,
            pan: self.pan.unwrap_or(default.pan),
            bright: self.bright,
            scoop: self.scoop,
            breath: self.breath,
            formants,
            partials: self.partials,
            unison: self.unison,
            pluck: self.pluck,
            singer: self.singer,
        })
    }
}

impl SoundForm {
    fn into_sound(self) -> Result<Sound, Error> {
        let layers = self
            .layer
            .into_iter()
            .enumerate()
            .map(|(index, layer)| layer.into_layer(index + 1))
            .collect::<Result<Vec<Layer>, Error>>()?;
        let default = Sound::new("", Vec::new());
        let root = match self.root.as_deref() {
            None => None,
            Some(name) => Some(crate::sound::key(name).ok_or(Error {
                layer: None,
                field: "root",
                problem: Problem::NotAPitch,
            })?),
        };
        Ok(Sound {
            id: self.id,
            gain: self.gain.unwrap_or(default.gain),
            variations: self.variations.unwrap_or(default.variations),
            jitter: self.jitter.map(|jitter| Jitter {
                pitch: jitter.pitch,
                time: jitter.time,
                filter: jitter.filter,
            }),
            layers,
            seed: self.seed,
            echo: self.echo,
            reverb: self.reverb,
            lfe: self.lfe,
            root,
            apart: self.apart,
        })
    }
}

impl<'de> Deserialize<'de> for Sound {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Sound, D::Error> {
        SoundForm::deserialize(deserializer)?
            .into_sound()
            .map_err(de::Error::custom)
    }
}

/// A move: a number (a toml integer too), or a table of `from`, `to`, and maybe `over`.
impl<'de> Deserialize<'de> for Move {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Move, D::Error> {
        struct MoveVisitor;

        impl<'de> Visitor<'de> for MoveVisitor {
            type Value = Move;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number, or a move: { from, to } or { from, to, over }")
            }

            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Move, E> {
                Ok(Move::fixed(value))
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Move, E> {
                Ok(Move::fixed(value as f64))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Move, E> {
                Ok(Move::fixed(value as f64))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Move, A::Error> {
                let (mut from, mut to, mut over) = (None, None, None);
                while let Some(key) = map.next_key::<String>()? {
                    let slot = match key.as_str() {
                        "from" => &mut from,
                        "to" => &mut to,
                        "over" => &mut over,
                        other => {
                            return Err(de::Error::unknown_field(other, &["from", "to", "over"]));
                        }
                    };
                    if slot.replace(map.next_value::<f64>()?).is_some() {
                        return Err(de::Error::custom(format_args!("`{key}` is there twice")));
                    }
                }
                Ok(Move {
                    from: from.ok_or_else(|| de::Error::missing_field("from"))?,
                    to: to.ok_or_else(|| de::Error::missing_field("to"))?,
                    over,
                })
            }
        }

        deserializer.deserialize_any(MoveVisitor)
    }
}

/// A field's value if it is not the default; `None`, left out of the file, if it is.
fn unless<T: PartialEq>(value: T, default: T) -> Option<T> {
    (value != default).then_some(value)
}

/// The pitch name of a key number, with a sharp where it needs one: `69` is `"A4"`, `66`
/// `"F#4"`, `0` `"C-1"`. [`crate::sound::key`] reads it back. `None` above 127.
fn pitch_name(key: u8) -> Option<String> {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    (key <= 127).then(|| {
        let octave = i32::from(key / 12) - 1;
        format!("{}{octave}", NAMES[usize::from(key % 12)])
    })
}

impl LayerForm {
    fn from_layer(layer: &Layer) -> LayerForm {
        let default = Layer::new(layer.wave);
        let wave = match layer.wave {
            Wave::Sine => WaveForm::Sine,
            Wave::Triangle => WaveForm::Triangle,
            Wave::Saw => WaveForm::Saw,
            Wave::Pulse if layer.duty.is_none() => WaveForm::Square,
            Wave::Pulse => WaveForm::Pulse,
            Wave::White => WaveForm::White,
            Wave::Pink => WaveForm::Pink,
            Wave::Brown => WaveForm::Brown,
            Wave::Lfsr => WaveForm::Lfsr,
            Wave::LfsrShort => WaveForm::LfsrShort,
            Wave::Pluck => WaveForm::Pluck,
            Wave::Glottal => WaveForm::Glottal,
        };
        LayerForm {
            wave,
            freq: layer.freq,
            duty: layer.duty,
            pit: unless(layer.pit, default.pit),
            jumps: layer
                .jumps
                .iter()
                .map(|jump| JumpForm {
                    at: jump.at,
                    semitones: jump.semitones,
                })
                .collect(),
            vibrato: layer.vibrato.map(|vibrato| VibratoForm {
                depth: vibrato.depth,
                rate: vibrato.rate,
                after: vibrato.after,
            }),
            repeat: layer.repeat,
            at: unless(layer.at, default.at),
            attack: unless(layer.attack, default.attack),
            hold: unless(layer.hold, default.hold),
            decay: unless(layer.decay, default.decay),
            struck: unless(layer.struck, default.struck),
            curve: unless(layer.curve, default.curve),
            tremolo: layer.tremolo.map(|tremolo| TremoloForm {
                depth: tremolo.depth,
                rate: tremolo.rate,
            }),
            level: unless(layer.level, default.level),
            lowpass: layer.lowpass,
            resonance: layer.resonance,
            highpass: layer.highpass,
            crush_rate: layer.crush_rate,
            crush_bits: layer.crush_bits,
            drive: layer.drive,
            pan: unless(layer.pan, default.pan),
            bright: layer.bright,
            scoop: layer.scoop,
            breath: layer.breath,
            formants: layer.formants.iter().flatten().copied().collect(),
            partials: layer.partials.clone(),
            unison: layer.unison,
            pluck: layer.pluck,
            singer: layer.singer.clone(),
        }
    }
}

impl SoundForm {
    fn from_sound(sound: &Sound) -> Result<SoundForm, Error> {
        let default = Sound::new("", Vec::new());
        let root = match sound.root {
            None => None,
            Some(key) => Some(pitch_name(key).ok_or(Error {
                layer: None,
                field: "root",
                problem: Problem::NotAPitch,
            })?),
        };
        Ok(SoundForm {
            id: sound.id.clone(),
            seed: sound.seed.clone(),
            root,
            apart: sound.apart,
            gain: unless(sound.gain, default.gain),
            variations: unless(sound.variations, default.variations),
            lfe: sound.lfe,
            jitter: sound.jitter.map(|jitter| JitterForm {
                pitch: jitter.pitch,
                time: jitter.time,
                filter: jitter.filter,
            }),
            echo: sound.echo,
            reverb: sound.reverb,
            layer: sound.layers.iter().map(LayerForm::from_layer).collect(),
        })
    }
}

/// A sound as a `[[sound]]` entry, its defaults left out (see the module's notes).
impl Serialize for Sound {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        SoundForm::from_sound(self)
            .map_err(ser::Error::custom)?
            .serialize(serializer)
    }
}

/// A move: a plain number if it does not move, or else `{ from, to }` or `{ from, to, over }`.
impl Serialize for Move {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.over.is_none() && self.from == self.to {
            return serializer.serialize_f64(self.from);
        }
        let fields = 2 + usize::from(self.over.is_some());
        let mut table = serializer.serialize_struct("Move", fields)?;
        table.serialize_field("from", &self.from)?;
        table.serialize_field("to", &self.to)?;
        match self.over {
            Some(over) => table.serialize_field("over", &over)?,
            None => table.skip_field("over")?,
        }
        table.end()
    }
}
