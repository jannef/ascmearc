//! A list of [`Sound`]s as bytes, and back: the one codec of a sound's numbers, for whoever carries
//! sounds to another thread or another program, or stores them inside a container of its own.
//!
//! **Its own version** ([`KIND`]): the bytes begin with it, and [`read()`] refuses another, so a
//! container that holds a list does not need to bump its own format when a sound's fields change,
//! and a container's own change leaves every other container's bytes alone.
//!
//! **The format**: little-endian; [`KIND`] as a `u16`, a `u32` count of sounds, then each
//! sound's fields in the order of its type's declaration (a string as a `u32` byte length and
//! UTF-8, an option as a `0` or `1` byte before its value, a list as a `u32` count, a float as
//! its `f64` bits, an enumeration as a byte). The reader refuses bytes that end early, run on,
//! or name a value no field has, and a count larger than the bytes left asks for no memory.
//! It does not check the sounds' numbers: [`validate`](crate::validate) and
//! [`validate_patch`](crate::validate_patch) do.

use crate::sound::{
    Apart, Breath, Curve, Echo, FORMANT_PLACES, FORMANTS, Formant, Jitter, Jump, Layer, Move,
    Onset, Part, Partial, Pluck, Reverb, Say, Scoop, Singer, Sound, Tremolo, Unison, Vibrato,
    Vowel, Wave,
};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// The format's number, which the bytes begin with. Bump it when a sound's fields change.
pub const KIND: u16 = 6;

/// The bytes of `sounds`, in their order.
pub fn write(sounds: &[Sound]) -> Vec<u8> {
    let mut out = Out(Vec::new());
    out.sounds(sounds);
    out.0
}

/// The sounds of [`write()`]'s bytes, all of them: bytes that run on past the list are refused.
pub fn read(bytes: &[u8]) -> Result<Vec<Sound>, Error> {
    let mut input = In { bytes, at: 0 };
    let sounds = input.sounds()?;
    if input.at != bytes.len() {
        return Err(Error::from(Damage::RunsOn {
            bytes: bytes.len() - input.at,
        }));
    }
    Ok(sounds)
}

/// Why [`read()`] refused its bytes. Its `Display` says it in words.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Error {
    /// The id of the sound the damage was found in, when it was in one of its layers.
    pub sound: Option<String>,
    /// What is wrong with the bytes.
    pub damage: Damage,
}

/// What is wrong with a list's bytes. More may be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Damage {
    /// The list is of another version of the format than [`KIND`].
    Kind {
        /// The version the bytes begin with.
        found: u16,
    },
    /// The bytes end before the list does.
    EndsEarly {
        /// Where the field that is cut short begins.
        at: usize,
    },
    /// Bytes follow the list's end.
    RunsOn {
        /// How many.
        bytes: usize,
    },
    /// A count or a length is larger than the bytes left could hold.
    Count {
        /// The count.
        count: usize,
    },
    /// A byte that should be a yes (1) or a no (0) is neither.
    NotYesOrNo {
        /// The byte.
        value: u8,
    },
    /// A name is not UTF-8.
    NotUtf8,
    /// A layer's wave is a number no [`Wave`] has.
    NoWave {
        /// The number.
        value: u8,
    },
    /// A layer's curve is a number no [`Curve`] has.
    NoCurve {
        /// The number.
        value: u8,
    },
    /// A singer's part or vowel is a number no [`Part`] or [`Vowel`] has.
    NoSinger {
        /// The number.
        value: u8,
    },
    /// A layer has more formants than [`FORMANT_PLACES`].
    Formants {
        /// How many.
        count: usize,
    },
}

impl From<Damage> for Error {
    fn from(damage: Damage) -> Error {
        Error {
            sound: None,
            damage,
        }
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if let Some(id) = &self.sound {
            write!(f, "sound `{id}`: ")?;
        }
        match self.damage {
            Damage::Kind { found } => write!(f, "a list of sounds of kind {found}, not {KIND}"),
            Damage::EndsEarly { at } => write!(f, "the bytes end early, at byte {at}"),
            Damage::RunsOn { bytes } => {
                write!(f, "the list of sounds runs on: {bytes} bytes after its end")
            }
            Damage::Count { count } => write!(f, "a count of {count} is past the bytes' end"),
            Damage::NotYesOrNo { value } => write!(f, "{value} is not a yes or a no"),
            Damage::NotUtf8 => write!(f, "a name is not UTF-8"),
            Damage::NoWave { value } => write!(f, "no wave {value}"),
            Damage::NoCurve { value } => write!(f, "no curve {value}"),
            Damage::NoSinger { value } => write!(f, "no singer's part or vowel {value}"),
            Damage::Formants { count } => {
                write!(f, "{count} formants, more than {FORMANT_PLACES}")
            }
        }
    }
}

impl core::error::Error for Error {}

impl Out {
    /// The list: its kind, its count, and each sound.
    fn sounds(&mut self, sounds: &[Sound]) {
        self.0.extend_from_slice(&KIND.to_le_bytes());
        self.len(sounds.len());
        for sound in sounds {
            self.sound(sound);
        }
    }
}

impl In<'_> {
    /// A list [`Out::sounds`] wrote, refused if it is of another kind.
    fn sounds(&mut self) -> Result<Vec<Sound>, Error> {
        let kind = u16::from_le_bytes(self.take()?);
        if kind != KIND {
            return Err(Damage::Kind { found: kind }.into());
        }
        let count = self.len()?;
        let mut sounds = Vec::new();
        for _ in 0..count {
            sounds.push(self.sound()?);
        }
        Ok(sounds)
    }
}

/// The writer.
struct Out(Vec<u8>);

impl Out {
    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn len(&mut self, len: usize) {
        self.u32(u32::try_from(len).unwrap_or(u32::MAX));
    }

    fn f64(&mut self, value: f64) {
        self.0.extend_from_slice(&value.to_bits().to_le_bytes());
    }

    fn bool(&mut self, value: bool) {
        self.u8(u8::from(value));
    }

    fn str(&mut self, value: &str) {
        self.len(value.len());
        self.0.extend_from_slice(value.as_bytes());
    }

    fn option<T>(&mut self, value: Option<T>, write: impl FnOnce(&mut Self, T)) {
        match value {
            Some(value) => {
                self.u8(1);
                write(self, value);
            }
            None => self.u8(0),
        }
    }

    fn moving(&mut self, value: Move) {
        self.f64(value.from);
        self.f64(value.to);
        self.option(value.over, Self::f64);
    }

    fn sound(&mut self, sound: &Sound) {
        self.str(&sound.id);
        self.f64(sound.gain);
        self.u32(sound.variations);
        self.option(sound.jitter, |out, jitter| {
            for value in [jitter.pitch, jitter.time, jitter.filter] {
                out.f64(value);
            }
        });
        self.len(sound.layers.len());
        for layer in &sound.layers {
            self.layer(layer);
        }
        self.option(sound.seed.as_deref(), Self::str);
        self.option(sound.echo, |out, echo| {
            for value in [
                echo.delay,
                echo.feedback,
                echo.mix,
                echo.lowpass,
                echo.spread,
            ] {
                out.f64(value);
            }
        });
        self.option(sound.reverb, |out, reverb| {
            for value in [
                reverb.size,
                reverb.decay,
                reverb.damp,
                reverb.mix,
                reverb.width,
            ] {
                out.f64(value);
            }
        });
        self.option(sound.lfe, Self::f64);
        self.option(sound.root, Self::u8);
        self.option(sound.apart, |out, apart| {
            for value in [apart.tuning, apart.onset, apart.level, apart.width] {
                out.f64(value);
            }
        });
    }

    fn layer(&mut self, layer: &Layer) {
        self.u8(layer.wave as u8);
        self.option(layer.freq, Self::moving);
        self.option(layer.duty, Self::moving);
        self.bool(layer.pit);
        self.len(layer.jumps.len());
        for jump in &layer.jumps {
            self.f64(jump.at);
            self.f64(jump.semitones);
        }
        self.option(layer.vibrato, |out, vibrato| {
            for value in [vibrato.depth, vibrato.rate, vibrato.after] {
                out.f64(value);
            }
        });
        self.option(layer.repeat, Self::f64);
        for value in [layer.at, layer.attack, layer.hold, layer.decay] {
            self.f64(value);
        }
        self.bool(layer.struck);
        self.u8(layer.curve as u8);
        self.option(layer.tremolo, |out, tremolo| {
            out.f64(tremolo.depth);
            out.f64(tremolo.rate);
        });
        self.f64(layer.level);
        self.option(layer.lowpass, Self::moving);
        self.option(layer.resonance, Self::f64);
        self.option(layer.highpass, Self::moving);
        self.option(layer.crush_rate, Self::moving);
        self.option(layer.crush_bits, Self::u32);
        self.option(layer.drive, Self::f64);
        self.f64(layer.pan);
        self.option(layer.bright, Self::f64);
        self.option(layer.scoop, |out, scoop| {
            out.f64(scoop.semitones);
            out.f64(scoop.over);
        });
        self.option(layer.breath, |out, breath| {
            out.f64(breath.level);
            out.f64(breath.centre);
            out.option(breath.q, Self::f64);
            out.option(breath.onset, |out, onset| {
                out.f64(onset.level);
                out.f64(onset.fall);
            });
        });
        let formants = layer.formants.iter().flatten();
        self.len(formants.clone().count());
        for formant in formants {
            for value in [formant.freq, formant.gain, formant.q] {
                self.f64(value);
            }
        }
        self.len(layer.partials.len());
        for partial in &layer.partials {
            self.f64(partial.ratio);
            self.f64(partial.level);
            self.f64(partial.attack);
            self.option(partial.decay, Self::f64);
        }
        self.option(layer.unison, |out, unison| {
            out.u32(unison.voices);
            for value in [unison.detune, unison.spread, unison.phase] {
                out.f64(value);
            }
        });
        self.option(layer.pluck, |out, pluck| {
            for value in [pluck.ring, pluck.damp, pluck.bright, pluck.lowest] {
                out.f64(value);
            }
        });
        self.option(layer.singer.clone(), |out, mut singer| {
            // One without its formants is written with zeros, which no check lets by.
            let none = [[0.0; 3]; FORMANTS];
            singer.formants.get_or_insert(none);
            for say in &mut singer.vowels {
                say.formants.get_or_insert(none);
            }

            out.u8(singer.part as u8);
            out.u8(singer.vowel as u8);
            out.u8(singer.life.octaves);
            out.u8(singer.growl.every);
            out.len(singer.vowels.len());
            for say in &singer.vowels {
                out.u8(say.vowel as u8);
            }
            singer.numbers(&mut |_, _, value, _| out.f64(*value));
        });
    }
}

/// The reader.
struct In<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl In<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Damage> {
        let end = self
            .at
            .checked_add(N)
            .filter(|&end| end <= self.bytes.len());
        let Some(end) = end else {
            return Err(Damage::EndsEarly { at: self.at });
        };
        let mut out = [0; N];
        out.copy_from_slice(&self.bytes[self.at..end]);
        self.at = end;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, Damage> {
        Ok(self.take::<1>()?[0])
    }

    fn u32(&mut self) -> Result<u32, Damage> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    /// A count, no larger than the bytes left could hold: a damaged count asks for no memory.
    fn len(&mut self) -> Result<usize, Damage> {
        let len = usize::try_from(self.u32()?).unwrap_or(usize::MAX);
        if len > self.bytes.len() - self.at {
            return Err(Damage::Count { count: len });
        }
        Ok(len)
    }

    fn f64(&mut self) -> Result<f64, Damage> {
        Ok(f64::from_bits(u64::from_le_bytes(self.take()?)))
    }

    fn bool(&mut self) -> Result<bool, Damage> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(Damage::NotYesOrNo { value }),
        }
    }

    fn str(&mut self) -> Result<String, Damage> {
        let len = self.len()?;
        let bytes = &self.bytes[self.at..self.at + len];
        self.at += len;
        String::from_utf8(bytes.to_vec()).map_err(|_| Damage::NotUtf8)
    }

    fn option<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, Damage>,
    ) -> Result<Option<T>, Damage> {
        Ok(if self.bool()? {
            Some(read(self)?)
        } else {
            None
        })
    }

    fn moving(&mut self) -> Result<Move, Damage> {
        Ok(Move {
            from: self.f64()?,
            to: self.f64()?,
            over: self.option(Self::f64)?,
        })
    }

    fn sound(&mut self) -> Result<Sound, Error> {
        let id = self.str()?;
        let gain = self.f64()?;
        let variations = self.u32()?;
        let jitter = self.option(|input| {
            Ok(Jitter {
                pitch: input.f64()?,
                time: input.f64()?,
                filter: input.f64()?,
            })
        })?;
        let mut layers = Vec::new();
        for _ in 0..self.len()? {
            let layer = self.layer().map_err(|damage| Error {
                sound: Some(id.clone()),
                damage,
            })?;
            layers.push(layer);
        }
        let seed = self.option(Self::str)?;
        let echo = self.option(|input| {
            Ok(Echo {
                delay: input.f64()?,
                feedback: input.f64()?,
                mix: input.f64()?,
                lowpass: input.f64()?,
                spread: input.f64()?,
            })
        })?;
        let reverb = self.option(|input| {
            Ok(Reverb {
                size: input.f64()?,
                decay: input.f64()?,
                damp: input.f64()?,
                mix: input.f64()?,
                width: input.f64()?,
            })
        })?;
        let lfe = self.option(Self::f64)?;
        let root = self.option(Self::u8)?;
        let apart = self.option(|input| {
            Ok(Apart {
                tuning: input.f64()?,
                onset: input.f64()?,
                level: input.f64()?,
                width: input.f64()?,
            })
        })?;
        Ok(Sound {
            id,
            gain,
            variations,
            jitter,
            layers,
            seed,
            echo,
            reverb,
            lfe,
            root,
            apart,
        })
    }

    fn layer(&mut self) -> Result<Layer, Damage> {
        let wave = match self.u8()? {
            0 => Wave::Sine,
            1 => Wave::Triangle,
            2 => Wave::Saw,
            3 => Wave::Pulse,
            4 => Wave::White,
            5 => Wave::Pink,
            6 => Wave::Brown,
            7 => Wave::Lfsr,
            8 => Wave::LfsrShort,
            9 => Wave::Pluck,
            10 => Wave::Glottal,
            value => return Err(Damage::NoWave { value }),
        };
        let freq = self.option(Self::moving)?;
        let duty = self.option(Self::moving)?;
        let pit = self.bool()?;
        let mut jumps = Vec::new();
        for _ in 0..self.len()? {
            jumps.push(Jump {
                at: self.f64()?,
                semitones: self.f64()?,
            });
        }
        let vibrato = self.option(|input| {
            Ok(Vibrato {
                depth: input.f64()?,
                rate: input.f64()?,
                after: input.f64()?,
            })
        })?;
        let repeat = self.option(Self::f64)?;
        let (at, attack, hold, decay) = (self.f64()?, self.f64()?, self.f64()?, self.f64()?);
        let struck = self.bool()?;
        let curve = match self.u8()? {
            0 => Curve::Exp,
            1 => Curve::Linear,
            value => return Err(Damage::NoCurve { value }),
        };
        let tremolo = self.option(|input| {
            Ok(Tremolo {
                depth: input.f64()?,
                rate: input.f64()?,
            })
        })?;
        Ok(Layer {
            wave,
            freq,
            duty,
            pit,
            jumps,
            vibrato,
            repeat,
            at,
            attack,
            hold,
            decay,
            struck,
            curve,
            tremolo,
            level: self.f64()?,
            lowpass: self.option(Self::moving)?,
            resonance: self.option(Self::f64)?,
            highpass: self.option(Self::moving)?,
            crush_rate: self.option(Self::moving)?,
            crush_bits: self.option(Self::u32)?,
            drive: self.option(Self::f64)?,
            pan: self.f64()?,
            bright: self.option(Self::f64)?,
            scoop: self.option(|input| {
                Ok(Scoop {
                    semitones: input.f64()?,
                    over: input.f64()?,
                })
            })?,
            breath: self.option(|input| {
                Ok(Breath {
                    level: input.f64()?,
                    centre: input.f64()?,
                    q: input.option(Self::f64)?,
                    onset: input.option(|input| {
                        Ok(Onset {
                            level: input.f64()?,
                            fall: input.f64()?,
                        })
                    })?,
                })
            })?,
            formants: self.formants()?,
            partials: self.partials()?,
            unison: self.option(|input| {
                Ok(Unison {
                    voices: input.u32()?,
                    detune: input.f64()?,
                    spread: input.f64()?,
                    phase: input.f64()?,
                })
            })?,
            pluck: self.option(|input| {
                Ok(Pluck {
                    ring: input.f64()?,
                    damp: input.f64()?,
                    bright: input.f64()?,
                    lowest: input.f64()?,
                })
            })?,
            singer: self.option(Self::singer)?,
        })
    }

    fn vowel(&mut self) -> Result<Vowel, Damage> {
        Ok(match self.u8()? {
            0 => Vowel::Ah,
            1 => Vowel::Ooh,
            2 => Vowel::Oh,
            3 => Vowel::Eh,
            4 => Vowel::Ee,
            value => return Err(Damage::NoSinger { value }),
        })
    }

    fn singer(&mut self) -> Result<Box<Singer>, Damage> {
        let part = match self.u8()? {
            0 => Part::Soprano,
            1 => Part::Alto,
            2 => Part::Tenor,
            3 => Part::Bass,
            value => return Err(Damage::NoSinger { value }),
        };
        let mut singer = Singer::new(part, self.vowel()?);
        singer.formants = Some([[0.0; 3]; FORMANTS]);
        singer.life.octaves = self.u8()?;
        singer.growl.every = self.u8()?;
        for _ in 0..self.len()? {
            singer.vowels.push(Say {
                at: 0.0,
                vowel: self.vowel()?,
                over: 0.0,
                formants: Some([[0.0; 3]; FORMANTS]),
            });
        }
        let mut damage = Ok(());
        singer.numbers(&mut |_, _, value, _| match self.f64() {
            Ok(read) => *value = read,
            Err(error) => damage = Err(error),
        });
        damage.map(|()| Box::new(singer))
    }

    fn formants(&mut self) -> Result<[Option<Formant>; FORMANT_PLACES], Damage> {
        let count = self.len()?;
        if count > FORMANT_PLACES {
            return Err(Damage::Formants { count });
        }
        let mut formants = [None; FORMANT_PLACES];
        for place in &mut formants[..count] {
            *place = Some(Formant {
                freq: self.f64()?,
                gain: self.f64()?,
                q: self.f64()?,
            });
        }
        Ok(formants)
    }

    fn partials(&mut self) -> Result<Vec<Partial>, Damage> {
        let mut partials = Vec::new();
        for _ in 0..self.len()? {
            partials.push(Partial {
                ratio: self.f64()?,
                level: self.f64()?,
                attack: self.f64()?,
                decay: self.option(Self::f64)?,
            });
        }
        Ok(partials)
    }
}
