//! Slots: the different renderings one sound keeps.
//!
//! Slot `k` of a sound is rendered with a seed that is a hash of the sound's id (or its `seed`,
//! when it names one) and `k`. The seed gives the slot's noise and its jitter draws. Slot 0
//! draws no jitter: it is the sound as written, and the one the golden tests hold.
//!
//! A slot's draws do not make another sound to be checked again: they are three factors (a
//! `Shift`) that the voice multiplies the written numbers by as it reads them. The loader
//! checks the sound at the factors' extremes (`check.rs`), and every draw lies between them.

use crate::noise::Rng;
use crate::sound::{Jitter, Layer, Move, Sound};
use crate::stats::Fnv;
use alloc::vec::Vec;

/// A slot's seed: FNV-1a over the id's bytes, a zero byte, and the slot's number (four bytes,
/// low first). Never a hash of an address or of a map's order, so it is the same everywhere.
pub fn seed(id: &str, slot: u32) -> u64 {
    let mut hash = Fnv::new();
    for &byte in id.as_bytes() {
        hash.byte(byte);
    }
    hash.byte(0);
    for byte in slot.to_le_bytes() {
        hash.byte(byte);
    }
    hash.finish()
}

/// The generator stream a slot's jitter is drawn from: past every layer's, as a layer's noise
/// takes the stream of the layer's number.
const JITTER_STREAM: usize = 64;

/// What a slot's draws do to a sound's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shift {
    /// Every `freq` is multiplied by this.
    pub(crate) pitch: f64,
    /// Every time is multiplied by this.
    pub(crate) time: f64,
    /// Every `lowpass` and `highpass` is multiplied by this.
    pub(crate) filter: f64,
}

impl Shift {
    /// The sound as written. (A multiplication by one changes no bit.)
    pub(crate) const NONE: Shift = Shift {
        pitch: 1.0,
        time: 1.0,
        filter: 1.0,
    };

    /// The shift at these shares (−1 to 1) of the jitter's three ranges.
    pub(crate) fn at(jitter: &Jitter, pitch: f64, time: f64, filter: f64) -> Shift {
        Shift {
            pitch: libm::exp2(jitter.pitch * pitch / 12.0),
            time: 1.0 + jitter.time * time,
            filter: libm::exp2(jitter.filter * filter / 12.0),
        }
    }

    /// The shift of `sound`'s slot `slot`: none for slot 0 and for a sound without jitter.
    pub(crate) fn of(sound: &Sound, slot: u32) -> Shift {
        match &sound.jitter {
            Some(jitter) if slot > 0 => {
                let mut rng = Rng::new(seed(sound.seed_name(), slot), JITTER_STREAM);
                let (pitch, time, filter) = (rng.unit(), rng.unit(), rng.unit());
                Shift::at(jitter, pitch, time, filter)
            }
            _ => Shift::NONE,
        }
    }
}

/// `layer` with a slot's shift worked into its numbers: what the voice renders and what the
/// loader checks. Every time is stretched (`at`, the envelope, every `over`, the vibrato's
/// `after`); a `freq` moves by the pitch's ratio and a filter's corner by the filter's.
///
/// **The jumps are left out**: they are a `Vec`, and this runs where nothing may allocate.
/// Whoever reads them takes the written ones and multiplies each `at` by `shift.time`. So are
/// the partials, whose `attack` and `decay` are stretched the same way where they are read.
pub(crate) fn scaled(layer: &Layer, shift: &Shift) -> Layer {
    let scale = |value: &Move, ratio: f64| Move {
        from: value.from * ratio,
        to: value.to * ratio,
        over: value.over.map(|over| over * shift.time),
    };
    Layer {
        wave: layer.wave,
        freq: layer.freq.as_ref().map(|freq| scale(freq, shift.pitch)),
        duty: layer.duty.as_ref().map(|duty| scale(duty, 1.0)),
        pit: layer.pit,
        jumps: Vec::new(),
        vibrato: layer.vibrato.map(|vibrato| crate::sound::Vibrato {
            after: vibrato.after * shift.time,
            ..vibrato
        }),
        repeat: layer.repeat,
        at: layer.at * shift.time,
        attack: layer.attack * shift.time,
        hold: layer.hold * shift.time,
        decay: layer.decay * shift.time,
        struck: layer.struck,
        curve: layer.curve,
        tremolo: layer.tremolo,
        level: layer.level,
        lowpass: layer.lowpass.as_ref().map(|low| scale(low, shift.filter)),
        resonance: layer.resonance,
        highpass: layer
            .highpass
            .as_ref()
            .map(|high| scale(high, shift.filter)),
        crush_rate: layer.crush_rate.as_ref().map(|crush| scale(crush, 1.0)),
        crush_bits: layer.crush_bits,
        drive: layer.drive,
        pan: layer.pan,
        bright: layer.bright,
        scoop: layer.scoop.map(|scoop| crate::sound::Scoop {
            over: scoop.over * shift.time,
            ..scoop
        }),
        breath: layer.breath.map(|breath| crate::sound::Breath {
            onset: breath.onset.map(|onset| crate::sound::Onset {
                fall: onset.fall * shift.time,
                ..onset
            }),
            ..breath
        }),
        formants: layer.formants,
        // Left out as the jumps are: the voice reads the written ones, times `shift.time`.
        partials: Vec::new(),
        unison: layer.unison,
        // A string rings as long in every slot: its `ring` is the string's, not the sound's
        // timing.
        pluck: layer.pluck,
        // Left out as well: its vowels are a `Vec`.
        singer: None,
    }
}

/// The sound's length in seconds under `shift`: its longest layer's end.
pub(crate) fn length(sound: &Sound, shift: &Shift) -> f64 {
    sound
        .layers
        .iter()
        .map(|layer| scaled(layer, shift).end())
        .fold(0.0, f64::max)
        + sound.tail()
}
