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
//! **The format** ([`KIND`]): little-endian; the sounds as a list of [`crate::bank`]'s, which
//! carries its own version (a sound's fields are [`crate::bank::KIND`]'s, not this one's),
//! then the loudness (six `f64`s, its fields in order), then a `u32` count of muffled
//! renderings, each a sound's `u32` place and its corner's `f64`. The reader refuses bytes that
//! end early, run on, or name a value no field has; the maker checks every sound again when it
//! makes its voice.

use crate::bank::{In, Out};
use crate::finish::Finish;
use crate::loudness::Loudness;
use crate::sound::Sound;
use crate::voice::{self, Rendering, Voice};

/// The format's number, which the seam's sound set carries for the maker to check. 2: the
/// muffled renderings. 3: a layer's `bright`, `scoop`, `breath`, and `formants`. 4: a layer's
/// partials. 5: a layer's `unison` and `pluck`. 6: the sounds as a [`crate::bank`] list, with
/// its own version: a sound's fields change [`crate::bank::KIND`] from here on, not this.
pub const KIND: u16 = 6;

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
    out.sounds(sounds);
    write_loudness(&mut out, loudness);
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
        let sounds = input.sounds()?;
        let loudness = read_loudness(&mut input)?;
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

fn write_loudness(out: &mut Out, loudness: &Loudness) {
    for value in [
        loudness.reference,
        loudness.ceiling,
        loudness.window[0],
        loudness.window[1],
        loudness.trim,
        loudness.crossover,
    ] {
        out.f64(value);
    }
}

fn read_loudness(input: &mut In) -> Result<Loudness, String> {
    Ok(Loudness {
        reference: input.f64()?,
        ceiling: input.f64()?,
        window: [input.f64()?, input.f64()?],
        trim: input.f64()?,
        crossover: input.f64()?,
    })
}
