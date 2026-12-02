//! The files' form of the vocabulary (docs/design/audio.md §3.3), behind the crate's `serde`
//! feature: a [`Sound`] reads straight from a `[[sound]]` entry, so there is no second copy of
//! the vocabulary to drift.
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

use std::fmt;

use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, Visitor};

use crate::check::{Error, Problem};
use crate::sound::{
    Breath, Category, Curve, Echo, Formant, Jitter, Jump, Layer, MAX_FORMANTS, Move, Partial,
    Pluck, Reverb, Scoop, Sound, Tremolo, Unison, Vibrato, Wave,
};

/// A sound file: its `[[sound]]` entries, in the file's order.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    #[serde(rename = "sound", default)]
    pub sounds: Vec<Sound>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SoundForm {
    id: String,
    category: Category,
    priority: Option<u32>,
    instances: Option<u32>,
    cooldown: Option<f64>,
    spatial: Option<bool>,
    gain: Option<f64>,
    duck: Option<f64>,
    variations: Option<u32>,
    jitter: Option<JitterForm>,
    seed: Option<String>,
    #[serde(default)]
    layer: Vec<LayerForm>,
    echo: Option<Echo>,
    reverb: Option<Reverb>,
    lfe: Option<f64>,
    root: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JitterForm {
    #[serde(default)]
    pitch: f64,
    #[serde(default)]
    time: f64,
    #[serde(default)]
    filter: f64,
    #[serde(default)]
    gain: f64,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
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
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerForm {
    wave: WaveForm,
    freq: Option<Move>,
    duty: Option<Move>,
    pit: Option<bool>,
    #[serde(default)]
    jumps: Vec<JumpForm>,
    vibrato: Option<VibratoForm>,
    repeat: Option<f64>,
    at: Option<f64>,
    attack: Option<f64>,
    hold: Option<f64>,
    decay: Option<f64>,
    curve: Option<Curve>,
    tremolo: Option<TremoloForm>,
    level: Option<f64>,
    lowpass: Option<Move>,
    resonance: Option<f64>,
    highpass: Option<Move>,
    crush_rate: Option<Move>,
    crush_bits: Option<u32>,
    drive: Option<f64>,
    pan: Option<f64>,
    bright: Option<f64>,
    scoop: Option<Scoop>,
    breath: Option<Breath>,
    #[serde(default)]
    formants: Vec<Formant>,
    #[serde(default)]
    partials: Vec<Partial>,
    unison: Option<Unison>,
    pluck: Option<Pluck>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JumpForm {
    at: f64,
    semitones: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VibratoForm {
    depth: f64,
    rate: f64,
    #[serde(default)]
    after: f64,
}

#[derive(Deserialize)]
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
        let default = Sound::new("", self.category, Vec::new());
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
            category: self.category,
            priority: self.priority.unwrap_or(default.priority),
            instances: self.instances.unwrap_or(default.instances),
            cooldown: self.cooldown.unwrap_or(default.cooldown),
            spatial: self.spatial.unwrap_or(default.spatial),
            gain: self.gain.unwrap_or(default.gain),
            duck: self.duck.unwrap_or(default.duck),
            variations: self.variations.unwrap_or(default.variations),
            jitter: self.jitter.map(|jitter| Jitter {
                pitch: jitter.pitch,
                time: jitter.time,
                filter: jitter.filter,
                gain: jitter.gain,
            }),
            layers,
            seed: self.seed,
            echo: self.echo,
            reverb: self.reverb,
            lfe: self.lfe,
            root,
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
