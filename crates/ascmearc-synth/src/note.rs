//! A note: a patch played at a pitch, for a length (docs/design/music.md §9.2).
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
//!   channel at the patch's own scale. So is its dynamic, the note's own gain in dB, which only
//!   a layer's `bright` reads (`brass.rs`).
//!
//! Its life is the note's length and its **tail**: the longest layer's `decay` and the 5 ms of
//! [`TAIL`] (audio §4.4), rounded up to a whole sample. The tail's fade is the sound's raised
//! cosine, so the first and the last sample of a note are exactly zero. A note started at an
//! **age** (a piece resumed, §11.6) begins its life there: what is a formula of the time
//! (the envelope, the pitch, the ramps) is exact; a phase is set from the opening pitch in one
//! multiplication; a noise, a filter, and the DC blocker start as at a note's start.
//!
//! Everything inside is `f64`, and a sample under 10⁻²⁰ is written as zero, so a voice puts out
//! zeros and numbers above 10⁻²⁰ and nothing between. Making one and running it allocate
//! nothing: a pluck's delay line is handed to it by the player, which made it with the pool.

use crate::filter::{self, BandTop, DcBlocker};
use crate::noise::Rng;
use crate::sound::{PatchLimits, Sound};
use crate::voice::{LayerVoice, TAIL, fade};

/// One note of a patch, sounding.
#[derive(Clone, Debug)]
pub(crate) struct NoteVoice {
    rate: f64,
    layers: [Option<LayerVoice>; PatchLimits::CEILING.layers],
    top: Option<BandTop>,
    dc: DcBlocker,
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

/// The samples of line a note of `patch` needs at `rate`: its pluck layers', one after
/// another, each sized from its `lowest` (0 for a patch with no pluck).
pub(crate) fn lines(patch: &Sound, rate: f64) -> usize {
    (patch.layers.iter())
        .map(|layer| LayerVoice::line_len(layer, rate))
        .sum()
}

fn longest_decay(patch: &Sound) -> f64 {
    patch
        .layers
        .iter()
        .map(|layer| layer.decay)
        .fold(0.0, f64::max)
}

impl NoteVoice {
    /// A note of `patch` (which passed `validate_patch`; this does not check it again) on a
    /// device at `rate` Hz, `length` samples long (at least 1), its noise from `seed`, started
    /// `age` samples into its life.
    pub(crate) fn new(patch: &Sound, rate: u32, seed: u64, length: u64, age: u64) -> NoteVoice {
        let rate = f64::from(rate);
        let length = length.max(1);
        let seconds = length as f64 / rate;
        let mut layers = [None; PatchLimits::CEILING.layers];
        let mut lines = 0;
        for (index, (place, layer)) in layers.iter_mut().zip(&patch.layers).enumerate() {
            let mut voice = LayerVoice::note(layer, rate, Rng::new(seed, index), seconds);
            lines += voice.place_line(lines);
            *place = Some(voice);
        }
        let decay = longest_decay(patch);
        let tail = tail_samples(patch, rate);
        NoteVoice {
            rate,
            layers,
            top: BandTop::new(rate),
            dc: DcBlocker::new(rate),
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

    /// The next sample, its pitched layers' pitch times `ratio`, at the dynamic of 0 dB;
    /// `lines` holds its plucks' lines. Past its life, zero.
    #[cfg(test)]
    pub(crate) fn next(&mut self, ratio: f64, lines: &mut [f32]) -> f64 {
        self.next_at(ratio, 0.0, lines)
    }

    /// The next sample, its pitched layers' pitch times `ratio` and the note at `dynamic` dB,
    /// which a layer's `bright` follows (`brass.rs`); `lines` holds its plucks' lines
    /// ([`lines`]: the player's, so a note allocates nothing). Past its life, zero.
    pub(crate) fn next_at(&mut self, ratio: f64, dynamic: f64, lines: &mut [f32]) -> f64 {
        if self.life >= self.span {
            return 0.0;
        }
        let rate = self.rate;
        let time = self.life as f64 / rate;
        let mut sum = 0.0;
        for layer in self.layers.iter_mut().flatten() {
            let local = time - layer.at();
            if local < 0.0 || (local >= layer.envelope().length() && layer.settled()) {
                continue;
            }
            layer.set_dynamic(dynamic);
            sum += layer.sample(local, rate, ratio, lines);
        }
        if let Some(top) = &mut self.top {
            sum = top.tick(sum);
        }
        let out = self.dc.tick(sum) * fade(self.life, rate, self.end, self.span);
        self.life += 1;
        filter::flush(out)
    }
}
