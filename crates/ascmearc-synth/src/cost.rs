//! What a note voice of a patch costs the audio thread, against the planning voice
//! (docs/design/music.md §9.4; docs/dev/music.md "The budget"): the number the voice budget
//! weighs each sounding note by, so that `[music].budget` counts work and not voices (#2304: a
//! voice of two 16-partial banks costs nearly four times a plain one).
//!
//! **The unit** is [`UNIT`], the planning voice: the two-layer patch of `tests/pool_cost.rs` (a
//! saw with a vibrato through a moving resonant low-pass, and a pulse), which this model prices
//! at exactly `UNIT`. Its measured cost is what `[music].budget` was set from (half a core), so
//! the budget, in planning voices, means what it meant, and a dearer patch spends more of it.
//!
//! **The model** adds a voice's own work and each layer's stages, every stage at its worst: every
//! partial of a bank sounding, every unison copy, `bright` working its corner every sample (as
//! under a hairpin), a band-limited wave's pitch moving every sample (its correction worked
//! again). The numbers are `tests/pool_cost.rs`'s measurements of each stage alone
//! (`the_stages_cost`: release, 80 voices at 48 kHz, an Apple M5 Pro), in thousandths of the
//! planning voice, rounded up; `the_shipped_patches_cost` measures each shipped patch and
//! prints the model beside it, which is at or above every one (docs/dev/music.md has the
//! table). Integers only: a fact of the data, the same on every machine.

use crate::sound::{Layer, Sound, Wave};

/// The planning voice: the unit of the budget.
pub const UNIT: u32 = 1000;

/// A note voice's own work: its control grid (its ramps, its channel's gain and pan), its band's
/// top and DC blocker, its pan, its place in the sum. Measured 196.
const VOICE: u32 = 210;
/// A layer's own: its envelope, its pitch on the grid, its place in the voice.
const LAYER: u32 = 100;
/// One oscillator: the plain wave, or a pluck's loop (a sine layer alone, less the voice:
/// measured 211; a saw's 161, a pluck's 174).
const WAVE: u32 = 110;
/// Each unison copy past the first (measured 45).
const COPY: u32 = 50;
/// One partial of a bank, in place of the wave: a sine of its own (measured 220).
const PARTIAL: u32 = 225;
/// A band-limited wave (a saw, a pulse: a square is a pulse) whose pitch moves (a vibrato, a scoop, a
/// `freq` move, jumps) works its correction every sample (measured 310 for a vibrato).
const MOVING_EDGE: u32 = 310;
/// Any other wave whose pitch moves.
const MOVING: u32 = 60;
/// A low-pass or a high-pass (measured 60 and 52).
const FILTER: u32 = 60;
/// The low-pass's corner following a moving dynamic: a `tan` and an `exp2` a sample (measured 300).
const BRIGHT: u32 = 300;
/// One formant's bell (measured 51).
const FORMANT: u32 = 55;
/// A breath: a draw and its band (measured 45).
const BREATH: u32 = 50;
/// A tremolo (measured 125).
const TREMOLO: u32 = 130;
/// A crush or a drive (not measured; a patch has none yet): priced as a tremolo.
const ROUGH: u32 = 130;

/// What one note voice of `patch` costs, in thousandths of the planning voice ([`UNIT`]).
pub fn cost(patch: &Sound) -> u32 {
    VOICE + patch.layers.iter().map(layer).sum::<u32>()
}

fn layer(layer: &Layer) -> u32 {
    let wave = if layer.partials.is_empty() {
        WAVE + COPY * layer.unison.map_or(0, |u| u.voices.saturating_sub(1))
    } else {
        PARTIAL * count(layer.partials.len())
    };
    let edge = matches!(layer.wave, Wave::Saw | Wave::Pulse);
    let moves = layer.vibrato.is_some()
        || layer.scoop.is_some()
        || !layer.jumps.is_empty()
        || layer.freq.is_some_and(|f| f.from != f.to);
    let moving = match (moves, edge) {
        (false, _) => 0,
        (true, true) => MOVING_EDGE,
        (true, false) => MOVING,
    };
    let filters = FILTER
        * count(usize::from(layer.lowpass.is_some()) + usize::from(layer.highpass.is_some()));
    let on = |yes: bool, price: u32| if yes { price } else { 0 };
    LAYER
        + wave
        + moving
        + filters
        + FORMANT * count(layer.formants.iter().flatten().count())
        + on(layer.bright.is_some(), BRIGHT)
        + on(layer.breath.is_some(), BREATH)
        + on(layer.tremolo.is_some(), TREMOLO)
        + on(layer.crush_rate.is_some() || layer.drive.is_some(), ROUGH)
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}
