//! A list of [`Sound`]s as bytes, and back: the one codec of a sound's numbers, for whoever
//! carries sounds to another thread or another program. The sound set ([`crate::set`], the
//! game's effects with their mix's loudness and muffled renderings) writes its sounds with it,
//! and so does a packed piece of music and a timed score (`ascmearc-music`, its patches).
//!
//! **Its own version** ([`KIND`]): the bytes begin with it, and [`read`] refuses another, so
//! a container that holds a list does not need to bump its own format when a sound's fields
//! change, and a container's own change (the sound set's loudness, say) leaves every other
//! container's bytes alone.
//!
//! **The format**: little-endian; [`KIND`] as a `u16`, a `u32` count of sounds, then each
//! sound's fields in the order of its type's declaration (a string as a `u32` byte length and
//! UTF-8, an option as a `0` or `1` byte before its value, a list as a `u32` count, a float as
//! its `f64` bits, an enumeration as a byte). The reader refuses bytes that end early, run on,
//! or name a value no field has, and a count larger than the bytes left asks for no memory.
//! It does not check the sounds' numbers: [`validate`](crate::validate) and
//! [`validate_patch`](crate::validate_patch) do.

use crate::sound::{
    Breath, Category, Curve, Echo, Formant, Jitter, Jump, Layer, MAX_FORMANTS, Move, Onset,
    Partial, Pluck, Reverb, Scoop, Sound, Tremolo, Unison, Vibrato, Wave,
};

/// The format's number, which the bytes begin with. 1: the fields of the sound set's `KIND` 5
/// (a layer's `unison` and `pluck` the last added). Bump it when a sound's fields change.
pub const KIND: u16 = 1;

/// The bytes of `sounds`, in their order.
pub fn write(sounds: &[Sound]) -> Vec<u8> {
    let mut out = Out(Vec::new());
    out.sounds(sounds);
    out.0
}

/// The sounds of [`write`]'s bytes, all of them: bytes that run on past the list are refused.
pub fn read(bytes: &[u8]) -> Result<Vec<Sound>, String> {
    let mut input = In { bytes, at: 0 };
    let sounds = input.sounds()?;
    if input.at != bytes.len() {
        return Err(format!(
            "the list of sounds runs on: {} bytes after its end",
            bytes.len() - input.at
        ));
    }
    Ok(sounds)
}

impl Out {
    /// The list: its kind, its count, and each sound.
    pub(crate) fn sounds(&mut self, sounds: &[Sound]) {
        self.0.extend_from_slice(&KIND.to_le_bytes());
        self.len(sounds.len());
        for sound in sounds {
            self.sound(sound);
        }
    }
}

impl In<'_> {
    /// A list [`Out::sounds`] wrote, refused if it is of another kind.
    pub(crate) fn sounds(&mut self) -> Result<Vec<Sound>, String> {
        let kind = u16::from_le_bytes(self.take()?);
        if kind != KIND {
            return Err(format!("a list of sounds of kind {kind}, not {KIND}"));
        }
        let count = self.len()?;
        let mut sounds = Vec::new();
        for _ in 0..count {
            sounds.push(self.sound()?);
        }
        Ok(sounds)
    }
}

/// The writer, which the sound set's writer shares.
pub(crate) struct Out(pub(crate) Vec<u8>);

impl Out {
    pub(crate) fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    pub(crate) fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn len(&mut self, len: usize) {
        self.u32(u32::try_from(len).unwrap_or(u32::MAX));
    }

    pub(crate) fn f64(&mut self, value: f64) {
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
        self.u8(sound.category as u8);
        self.u32(sound.priority);
        self.u32(sound.instances);
        self.f64(sound.cooldown);
        self.bool(sound.spatial);
        self.f64(sound.gain);
        self.f64(sound.duck);
        self.u32(sound.variations);
        self.option(sound.jitter, |out, jitter| {
            for value in [jitter.pitch, jitter.time, jitter.filter, jitter.gain] {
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
    }
}

/// The reader, which the sound set's reader shares.
pub(crate) struct In<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) at: usize,
}

impl In<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let end = self
            .at
            .checked_add(N)
            .filter(|&end| end <= self.bytes.len());
        let Some(end) = end else {
            return Err(format!("the bytes end early, at byte {}", self.at));
        };
        let mut out = [0; N];
        out.copy_from_slice(&self.bytes[self.at..end]);
        self.at = end;
        Ok(out)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take::<1>()?[0])
    }

    pub(crate) fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    /// A count, no larger than the bytes left could hold: a damaged count asks for no memory.
    pub(crate) fn len(&mut self) -> Result<usize, String> {
        let len = usize::try_from(self.u32()?).unwrap_or(usize::MAX);
        if len > self.bytes.len() - self.at {
            return Err(format!("a count of {len} is past the bytes' end"));
        }
        Ok(len)
    }

    pub(crate) fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_bits(u64::from_le_bytes(self.take()?)))
    }

    fn bool(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(format!("{other} is not a yes or a no")),
        }
    }

    fn str(&mut self) -> Result<String, String> {
        let len = self.len()?;
        let bytes = &self.bytes[self.at..self.at + len];
        self.at += len;
        String::from_utf8(bytes.to_vec()).map_err(|_| "a name is not UTF-8".into())
    }

    fn option<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        Ok(if self.bool()? {
            Some(read(self)?)
        } else {
            None
        })
    }

    fn moving(&mut self) -> Result<Move, String> {
        Ok(Move {
            from: self.f64()?,
            to: self.f64()?,
            over: self.option(Self::f64)?,
        })
    }

    fn sound(&mut self) -> Result<Sound, String> {
        let id = self.str()?;
        let category = match self.u8()? {
            0 => Category::Interface,
            1 => Category::World,
            2 => Category::Combat,
            3 => Category::Magic,
            4 => Category::Alerts,
            5 => Category::Music,
            other => return Err(format!("sound `{id}`: no category {other}")),
        };
        let (priority, instances) = (self.u32()?, self.u32()?);
        let (cooldown, spatial, gain, duck) = (self.f64()?, self.bool()?, self.f64()?, self.f64()?);
        let variations = self.u32()?;
        let jitter = self.option(|input| {
            Ok(Jitter {
                pitch: input.f64()?,
                time: input.f64()?,
                filter: input.f64()?,
                gain: input.f64()?,
            })
        })?;
        let mut layers = Vec::new();
        for _ in 0..self.len()? {
            layers.push(self.layer().map_err(|why| format!("sound `{id}`: {why}"))?);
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
        Ok(Sound {
            id,
            category,
            priority,
            instances,
            cooldown,
            spatial,
            gain,
            duck,
            variations,
            jitter,
            layers,
            seed,
            echo,
            reverb,
            lfe,
            root,
        })
    }

    fn layer(&mut self) -> Result<Layer, String> {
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
            other => return Err(format!("no wave {other}")),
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
        let curve = match self.u8()? {
            0 => Curve::Exp,
            1 => Curve::Linear,
            other => return Err(format!("no curve {other}")),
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
        })
    }

    fn formants(&mut self) -> Result<[Option<Formant>; MAX_FORMANTS], String> {
        let count = self.len()?;
        if count > MAX_FORMANTS {
            return Err(format!("{count} formants, more than {MAX_FORMANTS}"));
        }
        let mut formants = [None; MAX_FORMANTS];
        for place in &mut formants[..count] {
            *place = Some(Formant {
                freq: self.f64()?,
                gain: self.f64()?,
                q: self.f64()?,
            });
        }
        Ok(formants)
    }

    fn partials(&mut self) -> Result<Vec<Partial>, String> {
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
