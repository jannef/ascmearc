//! A note: a patch played at a pitch, for a length.
//!
//! A [`NoteVoice`] is the streaming [`Voice`](crate::Voice) of a patch (a sound that passed
//! [`validate_patch`](crate::validate_patch): one channel, dry), with three differences:
//!
//! - **Transposed.** Every pitched layer's pitch, its moves and jumps with it, is times a
//!   ratio the player gives it each sample: `2^((pitch − root) / 12)` and the note's pitch
//!   ramps (`player.rs`). A noise's clock and every filter stay where they are written. The
//!   speaker's steps (`pit`) still snap the transposed pitch.
//! - **Held.** A layer's `hold` is replaced by "until the note's length has passed": the
//!   envelope rises over `attack`, holds, and from the note's end falls over `decay` from
//!   wherever it was (`control.rs`, `Envelope::note`). A move with no `over` runs for the
//!   note's length.
//! - **Expressed.** Its gain, its pan, and the ratio are the player's: a note voice makes one
//!   lane at the patch's own scale, or two (left and right) for a patch whose unison copies
//!   are spread (`lanes.rs`), each lane at the scale a centred copy has in it. So is its
//!   dynamic, the note's own gain in dB, which only a layer's `bright` reads (`brass.rs`).
//!
//! Its life is the note's length and its **tail**: the longest layer's `decay` and [`TAIL`],
//! rounded up to a whole sample. The tail's fade is the sound's raised cosine, so the first and the
//! last sample of a note are exactly zero. A note started at an **age** (a piece resumed) begins
//! its life there: what is a formula of the time (the envelope, the pitch, the ramps) is exact; a
//! phase is set from the opening pitch in one multiplication; a noise, a filter, and the DC blocker
//! start as at a note's start.
//!
//! Everything inside is `f64`, and a sample under 10⁻²⁰ is written as zero, so a voice puts out
//! zeros and numbers above 10⁻²⁰ and nothing between. Making one and running it allocate
//! nothing: a pluck's delay line is handed to it by the player, which made it with the pool.

use crate::filter::{self, BandTop, DcBlocker};
use crate::noise::Rng;
use crate::section::Vary;
use crate::singer::{Store, Throat};
use crate::sound::{PatchLimits, Sound};
use crate::unison;
use crate::voice::{LayerVoice, TAIL, fade};

/// One note of a patch, sounding, over `N` lanes (`lanes.rs`): one, or two for a patch whose
/// copies are spread. Each lane has its own band's top and DC blocker.
#[derive(Clone, Debug)]
pub(crate) struct NoteVoice<const N: usize = 1> {
    rate: f64,
    layers: [Option<LayerVoice<N>>; PatchLimits::CEILING.layers],
    top: Option<[BandTop; N]>,
    dc: [DcBlocker; N],
    /// The next sample's place in the note's life: its age at the start, then counting.
    life: u64,
    /// The life's length in samples: the note's and the tail's.
    span: u64,
    /// The tail in samples: `ceil((decay + TAIL) × rate)`.
    tail: u64,
    /// The patch's longest `decay`, in seconds.
    decay: f64,
    /// Seconds into the life where the tail's fade begins: the note's end and `decay`.
    end: f64,
}

/// The tail of a note of `patch` in seconds: its longest layer's `decay` and [`TAIL`].
pub fn tail_seconds(patch: &Sound) -> f64 {
    longest_decay(patch) + TAIL
}

/// The tail of a note of `patch` in samples at `rate`: [`tail_seconds`] rounded up.
pub fn tail_samples(patch: &Sound, rate: f64) -> u64 {
    libm::ceil(tail_seconds(patch) * rate) as u64
}

/// The tail of a note of `patch` in whole microseconds, [`tail_seconds`] rounded up: what a
/// count of voices in integers takes (`ascmearc_music`'s; a tail a little long only makes the
/// count more generous). A patch's tail is under a few seconds, far inside a `u32`.
pub fn tail_us(patch: &Sound) -> u32 {
    let us = tail_seconds(patch) * 1.0e6;
    let whole = us as u32;
    if f64::from(whole) < us {
        whole + 1
    } else {
        whole
    }
}

/// The samples of line a note of `patch` needs at `rate`: its pluck layers', one after
/// another, each sized from its `lowest` (0 for a patch with no pluck).
pub(crate) fn lines(patch: &Sound, rate: f64) -> usize {
    (patch.layers.iter())
        .map(|layer| LayerVoice::line_len(layer, rate))
        .sum()
}

/// The singers a note of `patch` has: its singing layers.
pub(crate) fn throats(patch: &Sound) -> usize {
    (patch.layers.iter())
        .filter(|layer| layer.singer.is_some())
        .count()
}

fn longest_decay(patch: &Sound) -> f64 {
    patch
        .layers
        .iter()
        .map(|layer| layer.decay)
        .fold(0.0, f64::max)
}

/// Whether a note of `patch` renders two lanes: a layer's copies are spread.
pub fn stereo(patch: &Sound) -> bool {
    patch.layers.iter().any(unison::spread)
}

/// A note in the lanes its patch asks for, chosen when it is made: the player matches on it
/// once a block, never a sample.
#[derive(Clone, Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "held in place in the pool: boxing would allocate on the audio thread"
)]
pub(crate) enum Note {
    Mono(NoteVoice<1>),
    Stereo(NoteVoice<2>),
}

impl Note {
    /// [`NoteVoice::new`], in two lanes when the patch is [`stereo`].
    pub(crate) fn new(
        patch: &Sound,
        rate: u32,
        seed: u64,
        (length, age): (u64, u64),
        vary: &Vary,
        throats: &mut [Throat],
    ) -> Note {
        if stereo(patch) {
            Note::Stereo(NoteVoice::new(
                patch,
                rate,
                seed,
                (length, age),
                vary,
                throats,
            ))
        } else {
            Note::Mono(NoteVoice::new(
                patch,
                rate,
                seed,
                (length, age),
                vary,
                throats,
            ))
        }
    }

    pub(crate) fn finished(&self) -> bool {
        match self {
            Note::Mono(voice) => voice.finished(),
            Note::Stereo(voice) => voice.finished(),
        }
    }

    pub(crate) fn release(&mut self) {
        match self {
            Note::Mono(voice) => voice.release(),
            Note::Stereo(voice) => voice.release(),
        }
    }

    pub(crate) fn hold_to(&mut self, length: u64) {
        match self {
            Note::Mono(voice) => voice.hold_to(length),
            Note::Stereo(voice) => voice.hold_to(length),
        }
    }

    pub(crate) fn level(&self) -> f64 {
        match self {
            Note::Mono(voice) => voice.level(),
            Note::Stereo(voice) => voice.level(),
        }
    }
}

impl<const N: usize> NoteVoice<N> {
    /// A note of `patch` (which passed `validate_patch`; this does not check it again) on a
    /// device at `rate` Hz, `length` samples long (at least 1), its noise from `seed`, started
    /// `age` samples into its life; `vary` is a section player's vibrato ([`Vary::NONE`]: as
    /// written). Its singers are made in `throats` ([`throats`] of them).
    pub(crate) fn new(
        patch: &Sound,
        rate: u32,
        seed: u64,
        (length, age): (u64, u64),
        vary: &Vary,
        throats: &mut [Throat],
    ) -> NoteVoice<N> {
        let rate = f64::from(rate);
        let length = length.max(1);
        let seconds = length as f64 / rate;
        let mut layers = [None; PatchLimits::CEILING.layers];
        let mut lines = 0;
        let mut places = throats.iter_mut().enumerate();
        for (index, (place, layer)) in layers.iter_mut().zip(&patch.layers).enumerate() {
            let rng = Rng::new(seed, index);
            let (mut voice, throat) = LayerVoice::note(layer, rate, rng, seconds, vary);
            if let (Some(throat), Some((index, place))) = (throat, places.next()) {
                *place = throat;
                voice.place_throat(index);
            }
            lines += voice.place_line(lines);
            *place = Some(voice);
        }
        let decay = longest_decay(patch);
        let tail = tail_samples(patch, rate);
        NoteVoice {
            rate,
            layers,
            top: BandTop::new(rate).map(|top| [top; N]),
            dc: [DcBlocker::new(rate); N],
            life: age,
            span: length.saturating_add(tail),
            tail,
            decay,
            end: seconds + decay,
        }
    }

    /// Whether every sample of its life has been made.
    pub(crate) fn finished(&self) -> bool {
        self.life >= self.span
    }

    /// Lets the note go now: every layer falls from where it is, and the life ends a tail
    /// later. A note already falling is left as it is.
    pub(crate) fn release(&mut self) {
        let now = self.life;
        let span = now.saturating_add(self.tail);
        if span >= self.span {
            return;
        }
        let seconds = now as f64 / self.rate;
        for layer in self.layers.iter_mut().flatten() {
            let release = seconds - layer.at();
            layer.release_at(release);
        }
        self.span = span;
        self.end = seconds + self.decay;
    }

    /// The note's length moved to `length` samples, later or sooner than it was: the samples a
    /// note made with that length has from here on (but for a move with no `over`, which runs for
    /// the length the note was made with). A note already falling is left as it is.
    pub(crate) fn hold_to(&mut self, length: u64) {
        let length = length.max(self.life).max(1);
        if self.life > self.span - self.tail {
            return;
        }
        let seconds = length as f64 / self.rate;
        for layer in self.layers.iter_mut().flatten() {
            let release = seconds - layer.at();
            layer.hold_to(release);
        }
        self.span = length.saturating_add(self.tail);
        self.end = seconds + self.decay;
    }

    /// How loud the note is now, 0 to 1: its loudest layer's envelope. What the player's
    /// stealing rule compares.
    pub(crate) fn level(&self) -> f64 {
        let time = self.life as f64 / self.rate;
        self.layers
            .iter()
            .flatten()
            .map(|layer| layer.envelope().shape(time - layer.at()))
            .fold(0.0, f64::max)
    }

    /// The next sample in each lane, its pitched layers' pitch times `ratio` and the note at
    /// `dynamic` dB, which a layer's `bright` follows (`brass.rs`); `store` holds its plucks'
    /// lines ([`lines`]) and its singers (the player's, so a note allocates nothing). Past its
    /// life, zero.
    #[inline(always)]
    pub(crate) fn next_at(&mut self, ratio: f64, dynamic: f64, store: &mut Store) -> [f64; N] {
        if self.life >= self.span {
            return [0.0; N];
        }
        let rate = self.rate;
        let time = self.life as f64 / rate;
        let mut sum = [0.0; N];
        for layer in self.layers.iter_mut().flatten() {
            let local = time - layer.at();
            if local < 0.0 || (local >= layer.envelope().length() && layer.settled(store)) {
                continue;
            }
            layer.set_dynamic(dynamic);
            let lanes = layer.sample(local, rate, ratio, store);
            for (sum, lane) in sum.iter_mut().zip(lanes) {
                *sum += lane;
            }
        }
        if let Some(top) = &mut self.top {
            for (sum, top) in sum.iter_mut().zip(top) {
                *sum = top.tick(*sum);
            }
        }
        let fade = fade(self.life, rate, self.end, self.span);
        self.life += 1;
        let mut out = sum;
        for (out, dc) in out.iter_mut().zip(&mut self.dc) {
            *out = filter::flush(dc.tick(*out) * fade);
        }
        out
    }
}

#[cfg(test)]
impl NoteVoice {
    /// The next sample, its pitched layers' pitch times `ratio`, at the dynamic of 0 dB;
    /// `lines` holds its plucks' lines. Past its life, zero.
    pub(crate) fn next(&mut self, ratio: f64, lines: &mut [f32]) -> f64 {
        self.next_at(ratio, 0.0, &mut Store::of(lines))[0]
    }
}
