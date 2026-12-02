//! The sound set as bytes, and "buffer `n` of this set at this rate" (docs/design/audio.md
//! §2.1, §2.4): what crosses from the game to the host's set-up thread, which knows no sound.
//!
//! [`pack`] writes every sound, the mix's [`Loudness`], and the muffled renderings once; a
//! [`Maker`] reads them back ([`Maker::load`]) and renders one buffer at a time **in steps**
//! ([`Maker::begin`], [`Maker::step`]), so that whoever drives it can take a message between
//! two. A buffer is a sound's variation slot: the set's buffers are each sound's slots in turn,
//! in the order the sounds were packed, so `(sound, slot)` is a number on both sides
//! ([`number`]). The order is the packer's: the client packs the interface's sounds first, so
//! they are rendered first.
//!
//! **Muffled renderings** (docs/design/audio.md §5.4) come after every sound's own: each
//! [`Muffled`] is a sound of the set at a muffle's corner ([`Voice::muffled`]), all its slots in
//! turn, in the order packed ([`muffled_number`]). The client packs one for each sound a `heard`
//! rule plays and each of the mix's muffle classes.
//!
//! **The same bits as [`render`](crate::render)**: a buffer is made by the voice `render` runs,
//! filled in blocks of at most [`BLOCK`] frames (any cut into blocks gives the same samples),
//! and finished as `render` finishes it. The finish (the loudness measured over the whole
//! buffer, the scale, a spaced sound's trim) is a [`Finish`] stepped in blocks of the same
//! size, so that no step of the maker, the fill's or the finish's, works on more than a block.
//!
//! **The format** ([`KIND`]): little-endian; a `u32` count of sounds, then each sound's fields
//! in the order of its type's declaration (a string as a `u32` byte length and UTF-8, an
//! option as a `0` or `1` byte before its value, a list as a `u32` count, a float as its
//! `f64` bits), then the loudness, then a `u32` count of muffled renderings, each a sound's
//! `u32` place and its corner's `f64`. The reader refuses bytes that end early, run on, or name a
//! value no field has; the maker checks every sound again when it makes its voice.

use crate::finish::Finish;
use crate::loudness::Loudness;
use crate::sound::{
    Breath, Category, Curve, Echo, Formant, Jitter, Jump, Layer, MAX_FORMANTS, Move, Onset,
    Partial, Pluck, Reverb, Scoop, Sound, Tremolo, Unison, Vibrato, Wave,
};
use crate::voice::{self, Rendering, Voice};

/// The format's number, which the seam's sound set carries for the maker to check. 2: the
/// muffled renderings. 3: a layer's `bright`, `scoop`, `breath`, and `formants`. 4: a layer's
/// partials. 5: a layer's `unison` and `pluck`.
pub const KIND: u16 = 5;

/// The most frames one step renders.
pub const BLOCK: usize = 4096;

/// A muffled rendering of the set (§5.4): the sound at `sound` among the set's, every slot of
/// it, through a low-pass at `corner` Hz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Muffled {
    pub sound: u32,
    pub corner: f64,
}

/// The sound set's bytes: `sounds` in their order, the mix's loudness, and the `muffled`
/// renderings.
pub fn pack(sounds: &[Sound], loudness: &Loudness, muffled: &[Muffled]) -> Vec<u8> {
    let mut out = Out(Vec::new());
    out.len(sounds.len());
    for sound in sounds {
        out.sound(sound);
    }
    out.loudness(loudness);
    out.len(muffled.len());
    for muffled in muffled {
        out.u32(muffled.sound);
        out.f64(muffled.corner);
    }
    out.0
}

/// The slots of every sound of `sounds`.
fn slots(sounds: &[Sound]) -> u64 {
    (sounds.iter())
        .map(|sound| u64::from(sound.variations.max(1)))
        .sum()
}

/// The number of buffer `slot` of the muffled rendering at `entry` among `muffled`, after every
/// sound's own slots, or `None` if there is no such rendering, sound, or slot.
pub fn muffled_number(
    sounds: &[Sound],
    muffled: &[Muffled],
    entry: usize,
    slot: u32,
) -> Option<u32> {
    let sound = sounds.get(muffled.get(entry)?.sound as usize)?;
    if slot >= sound.variations.max(1) {
        return None;
    }
    let mut before = slots(sounds);
    for earlier in &muffled[..entry] {
        before += u64::from(sounds.get(earlier.sound as usize)?.variations.max(1));
    }
    u32::try_from(before + u64::from(slot)).ok()
}

/// The number of buffer `slot` of the sound at `index` among `sounds` (the set's order), or
/// `None` if there is no such sound or slot.
pub fn number(sounds: &[Sound], index: usize, slot: u32) -> Option<u32> {
    let sound = sounds.get(index)?;
    if slot >= sound.variations.max(1) {
        return None;
    }
    let before: u64 = sounds[..index]
        .iter()
        .map(|sound| u64::from(sound.variations.max(1)))
        .sum();
    u32::try_from(before + u64::from(slot)).ok()
}

/// A set read back: its sounds, its loudness, and its muffled renderings. Its buffers are
/// counted from the sounds, not listed, so a damaged variation count asks for no memory.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub sounds: Vec<Sound>,
    pub loudness: Loudness,
    pub muffled: Vec<Muffled>,
}

impl Set {
    /// Reads a set's bytes ([`pack`]'s).
    pub fn read(bytes: &[u8]) -> Result<Set, String> {
        let mut input = In { bytes, at: 0 };
        let count = input.len()?;
        let mut sounds = Vec::new();
        for _ in 0..count {
            sounds.push(input.sound()?);
        }
        let loudness = input.loudness()?;
        let count = input.len()?;
        let mut muffled = Vec::new();
        for _ in 0..count {
            let sound = input.u32()?;
            if sound as usize >= sounds.len() {
                return Err(format!(
                    "a muffled rendering names sound {sound}: the set has {}",
                    sounds.len()
                ));
            }
            let corner = input.f64()?;
            muffled.push(Muffled { sound, corner });
        }
        if input.at != bytes.len() {
            return Err(format!(
                "the sound set runs on: {} bytes after its end",
                bytes.len() - input.at
            ));
        }
        Ok(Set {
            sounds,
            loudness,
            muffled,
        })
    }

    /// How many buffers the set has (`u32::MAX` at the most).
    pub fn buffers(&self) -> u32 {
        let muffled: u64 = (self.muffled.iter())
            .map(|m| u64::from(self.sounds[m.sound as usize].variations.max(1)))
            .sum();
        u32::try_from(slots(&self.sounds) + muffled).unwrap_or(u32::MAX)
    }

    /// Buffer `n`'s sound, slot, and muffle's corner (none for a sound's own slots).
    pub fn buffer(&self, n: u32) -> Option<(&Sound, u32, Option<f64>)> {
        let mut n = n;
        for sound in &self.sounds {
            let slots = sound.variations.max(1);
            if n < slots {
                return Some((sound, n, None));
            }
            n -= slots;
        }
        for muffled in &self.muffled {
            let sound = &self.sounds[muffled.sound as usize];
            let slots = sound.variations.max(1);
            if n < slots {
                return Some((sound, n, Some(muffled.corner)));
            }
            n -= slots;
        }
        None
    }
}

/// What one step of a [`Maker`] says.
#[derive(Debug)]
pub enum Step {
    /// More steps to go.
    More,
    /// The buffer, whole.
    Done(Rendering),
    /// It cannot be made: why.
    Failed(String),
}

/// Renders a set's buffers, one at a time and in steps (§2.4): the seam's buffer maker, without
/// the seam.
#[derive(Debug, Default)]
pub struct Maker {
    set: Option<Set>,
    job: Option<Job>,
    /// Why the buffer begun cannot be made, for its first step to say.
    failed: Option<String>,
}

/// The buffer begun: its voice, its samples, and how far they are made; once every frame is
/// filled, the samples move into its finish.
#[derive(Debug)]
struct Job {
    buffer: u32,
    rate: u32,
    voice: Voice,
    samples: Vec<f32>,
    made: usize,
    finish: Option<Finish>,
}

impl Maker {
    /// Takes a set's bytes in place of the one it had; how many buffers it has.
    pub fn load(&mut self, bytes: &[u8]) -> Result<u32, String> {
        (self.job, self.failed) = (None, None);
        let set = Set::read(bytes)?;
        let buffers = set.buffers();
        self.set = Some(set);
        Ok(buffers)
    }

    /// Begins buffer `buffer` at `rate` Hz. `false`: no set, or no such buffer in it. A buffer
    /// whose voice cannot be made (a sound or a rate the renderer refuses) begins, and its
    /// first step says why.
    pub fn begin(&mut self, buffer: u32, rate: u32) -> bool {
        (self.job, self.failed) = (None, None);
        let Some(set) = &self.set else { return false };
        let Some((sound, slot, muffle)) = set.buffer(buffer) else {
            return false;
        };
        self.job = Some(
            match voice::voice_for(sound, rate, slot, &set.loudness, muffle) {
                Ok(voice) => Job {
                    buffer,
                    rate,
                    samples: vec![0.0; voice::planar_len(&voice)],
                    voice,
                    made: 0,
                    finish: None,
                },
                Err(error) => {
                    self.failed = Some(format!("sound `{}`: {error}", sound.id));
                    return true;
                }
            },
        );
        true
    }

    /// The next step of the buffer begun: [`BLOCK`] frames filled, then the finish's steps of
    /// [`BLOCK`] frames each ([`Finish::step`]), the last of which gives the buffer. With
    /// nothing begun, it fails.
    pub fn step(&mut self) -> Step {
        if let Some(why) = self.failed.take() {
            return Step::Failed(why);
        }
        let (Some(set), Some(job)) = (&self.set, &mut self.job) else {
            return Step::Failed("no buffer begun".into());
        };
        let frames = job.voice.samples();
        if job.made < frames {
            let count = BLOCK.min(frames - job.made);
            job.voice.fill(&mut job.samples, job.made, count);
            job.made += count;
            return Step::More;
        }
        let finish = match &mut job.finish {
            Some(finish) => finish,
            None => {
                let Some((sound, ..)) = set.buffer(job.buffer) else {
                    return Step::Failed(format!("no buffer {}", job.buffer));
                };
                let samples = std::mem::take(&mut job.samples);
                job.finish.insert(Finish::new(
                    &job.voice,
                    samples,
                    sound,
                    job.rate,
                    &set.loudness,
                ))
            }
        };
        match finish.step() {
            None => Step::More,
            Some(rendering) => {
                self.job = None;
                Step::Done(rendering)
            }
        }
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

    fn loudness(&mut self, loudness: &Loudness) {
        self.f64(loudness.reference);
        self.f64(loudness.ceiling);
        self.f64(loudness.window[0]);
        self.f64(loudness.window[1]);
        self.f64(loudness.trim);
        self.f64(loudness.crossover);
    }
}

/// The reader.
struct In<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl In<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let end = self
            .at
            .checked_add(N)
            .filter(|&end| end <= self.bytes.len());
        let Some(end) = end else {
            return Err(format!("the sound set ends early, at byte {}", self.at));
        };
        let mut out = [0; N];
        out.copy_from_slice(&self.bytes[self.at..end]);
        self.at = end;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take::<1>()?[0])
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    /// A count, no larger than the bytes left could hold: a damaged count asks for no memory.
    fn len(&mut self) -> Result<usize, String> {
        let len = usize::try_from(self.u32()?).unwrap_or(usize::MAX);
        if len > self.bytes.len() - self.at {
            return Err(format!("the sound set's count {len} is past its end"));
        }
        Ok(len)
    }

    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_bits(u64::from_le_bytes(self.take()?)))
    }

    fn bool(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(format!("{other} is not a yes or a no in the sound set")),
        }
    }

    fn str(&mut self) -> Result<String, String> {
        let len = self.len()?;
        let bytes = &self.bytes[self.at..self.at + len];
        self.at += len;
        String::from_utf8(bytes.to_vec()).map_err(|_| "a name in the sound set is not UTF-8".into())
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

    fn loudness(&mut self) -> Result<Loudness, String> {
        Ok(Loudness {
            reference: self.f64()?,
            ceiling: self.f64()?,
            window: [self.f64()?, self.f64()?],
            trim: self.f64()?,
            crossover: self.f64()?,
        })
    }
}
