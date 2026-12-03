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
//! [`Muffled`] is a sound of the set at a muffle's corner
//! ([`ascmearc_synth::Voice::muffled`]), all its slots in turn, in the order packed
//! ([`muffled_number`]). The client packs one for each sound a `heard` rule plays and each of
//! the mix's muffle classes.
//!
//! **The same bits as [`render`](ascmearc_synth::render)**: a buffer is the synthesiser's
//! [`InSteps`], which fills the voice `render` runs in blocks of at most [`BLOCK`] frames and
//! then finishes it as `render` does, a block a step, so that no step of the maker works on
//! more than a block.
//!
//! The set carries the synthesiser's sounds only: the mixer's fields of a sound ([`crate::Mix`])
//! stay on the game's side, which plays a buffer by its number.
//!
//! **The format** ([`KIND`]): little-endian; the sounds as a `u32` byte length and a list of
//! [`ascmearc_synth::bank`]'s, which carries its own version (a sound's fields are
//! [`bank::KIND`]'s, not this one's), then the loudness (six `f64`s, its fields in order), then
//! a `u32` count of muffled renderings, each a sound's `u32` place and its corner's `f64`. The
//! reader refuses bytes that end early, run on, or name a value no field has; the maker checks
//! every sound again when it makes its voice.

use ascmearc_synth::{InSteps, Loudness, Rendering, Sound, bank};

pub use ascmearc_synth::finish::BLOCK;

/// The format's number, which the seam's sound set carries for the maker to check. 2: the
/// muffled renderings. 3: a layer's `bright`, `scoop`, `breath`, and `formants`. 4: a layer's
/// partials. 5: a layer's `unison` and `pluck`. 6: the sounds as a [`bank`] list, with its own
/// version: a sound's fields change [`bank::KIND`] from here on, not this. 7: the list after
/// its byte length (the set moved out of the synthesiser, which keeps the list's codec only).
pub const KIND: u16 = 7;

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
    let list = bank::write(sounds);
    out.len(list.len());
    out.0.extend_from_slice(&list);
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
        let size = input.len()?;
        let sounds = bank::read(&bytes[input.at..input.at + size])?;
        input.at += size;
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
    job: Option<InSteps>,
    /// Why the buffer begun cannot be made, for its first step to say.
    failed: Option<String>,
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
        match InSteps::new(sound, rate, slot, &set.loudness, muffle) {
            Ok(steps) => self.job = Some(steps),
            Err(error) => self.failed = Some(format!("sound `{}`: {error}", sound.id)),
        }
        true
    }

    /// The next step of the buffer begun: [`BLOCK`] frames filled, then the finish's steps of
    /// [`BLOCK`] frames each ([`InSteps::step`]), the last of which gives the buffer. With
    /// nothing begun, it fails.
    pub fn step(&mut self) -> Step {
        if let Some(why) = self.failed.take() {
            return Step::Failed(why);
        }
        let Some(steps) = &mut self.job else {
            return Step::Failed("no buffer begun".into());
        };
        match steps.step() {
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

/// The writer.
struct Out(Vec<u8>);

impl Out {
    fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn len(&mut self, len: usize) {
        self.u32(u32::try_from(len).unwrap_or(u32::MAX));
    }

    fn f64(&mut self, value: f64) {
        self.0.extend_from_slice(&value.to_bits().to_le_bytes());
    }
}

/// The reader.
struct In<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl In<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let end = (self.at.checked_add(N)).filter(|&end| end <= self.bytes.len());
        let Some(end) = end else {
            return Err(format!("the bytes end early, at byte {}", self.at));
        };
        let mut out = [0; N];
        out.copy_from_slice(&self.bytes[self.at..end]);
        self.at = end;
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    /// A count or a length, no larger than the bytes left could hold: a damaged one asks for
    /// no memory.
    fn len(&mut self) -> Result<usize, String> {
        let len = usize::try_from(self.u32()?).unwrap_or(usize::MAX);
        if len > self.bytes.len() - self.at {
            return Err(format!("a count of {len} is past the bytes' end"));
        }
        Ok(len)
    }

    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_bits(u64::from_le_bytes(self.take()?)))
    }
}
