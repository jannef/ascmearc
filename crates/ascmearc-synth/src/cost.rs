//! What a note voice of a patch costs the audio thread, against the planning voice: the number a
//! voice budget can weigh each sounding note by, so that it counts work and not voices (a voice of
//! two 16-partial banks costs nearly four times a plain one).
//!
//! **The unit** is [`UNIT`], the planning voice **as measured**: the two-layer patch of
//! `tests/pool_cost.rs` (a saw with a vibrato through a moving resonant low-pass, and a pulse). A
//! budget in planning voices therefore means work, and a dearer patch spends more of it.
//!
//! **The model** adds a voice's own work and each layer's stages, every stage at its worst: every
//! partial of a bank sounding, every unison copy, a moving corner's coefficients worked every
//! sample (`bright` always, as under a hairpin), a band-limited wave's pitch moving every sample
//! (its correction worked again). The prices are `tests/pool_cost.rs`'s measurements of each stage
//! alone (`the_stages_cost`: release, 80 voices at 48 kHz, an Apple M5 Pro, a quiet machine), in
//! thousandths of the planning voice, rounded up. Measured alone, stages add up to more than a
//! whole voice costs (the processor overlaps them), so the model is an upper bound: it prices the
//! planning voice itself above [`UNIT`] (its moving low-pass is a moving corner's full price).
//! Integers only: a fact of the data, the same on every machine.
//!
//! **Lanes** (`lanes.rs`): a patch whose copies are spread is two lanes, and its second lane
//! is priced on top: its own band's top and DC blocker, the second ear's sum and each copy's
//! second gain, and each stage's second state (a moving corner's coefficients are worked once
//! for both). A rough stage is a whole stage again.

use crate::note;
use crate::sound::{Layer, Move, Sound, Wave};

/// The planning voice, as measured: the unit of the budget.
pub const UNIT: u32 = 1000;

/// A note voice's own work: its control grid (its ramps, its channel's gain and pan), its band's
/// top and DC blocker, its pan, its place in the sum. A sine alone, less its layer and wave:
/// measured 423 for the three.
const VOICE: u32 = 280;
/// A layer's own: its envelope, its pitch on the grid, its place in the voice (a second sine
/// layer: measured 213 with its wave).
const LAYER: u32 = 100;
/// One oscillator: the plain wave, or a pluck's loop.
const WAVE: u32 = 110;
/// Each unison copy past the first (measured 55).
const COPY: u32 = 60;
/// One partial of a bank, in place of the wave: a sine of its own (measured 198).
const PARTIAL: u32 = 225;
/// A band-limited wave (a saw, a pulse: a square is a pulse) whose pitch moves (a vibrato, a
/// scoop, a `freq` move, jumps) works its correction every sample (measured 280 for a vibrato).
const MOVING_EDGE: u32 = 310;
/// Any other wave whose pitch moves.
const MOVING: u32 = 60;
/// A low-pass or a high-pass at a fixed corner (measured 73, and 150 for both).
const FILTER: u32 = 80;
/// A corner that moves (a written move, or `bright`) works a `tan` (and for `bright` an `exp2`)
/// a sample, on top of the filter (measured 391 for a moving low-pass, 325 for `bright`).
const MOVING_CORNER: u32 = 320;
/// One formant's bell (measured 71).
const FORMANT: u32 = 75;
/// A breath: a draw and its band (measured 44).
const BREATH: u32 = 50;
/// A singer's six resonances, unsteady pitch, and life (a growl with every control on: measured 1.83 to
/// 1.96 for the whole voice), and the words it sings (measured 1.18 for a plain voice, priced 1.41).
const SINGER: u32 = 6 * FORMANT + 160;
/// A tremolo (measured 128).
const TREMOLO: u32 = 130;
/// A crush or a drive (not measured; a patch has none yet): priced as a tremolo.
const ROUGH: u32 = 130;

/// A second lane's own work: its band's top and DC blocker, its ear of the place, and each copy's
/// second gain (eight spread copies: measured 76).
const LANE: u32 = 80;
/// A filter's or a `bright`'s second state (measured 35 for a fixed corner, 64 for a moving
/// one and 71 for `bright`, whose coefficients are worked once).
const FILTER_LANE: u32 = 75;
/// A formant's second state (measured under 5).
const FORMANT_LANE: u32 = 20;

/// What one note voice of `patch` costs, in thousandths of the planning voice ([`UNIT`]).
pub fn cost(patch: &Sound) -> u32 {
    let lanes = note::stereo(patch);
    let stages = patch.layers.iter().map(|l| layer(l, lanes)).sum::<u32>();
    VOICE + if lanes { LANE } else { 0 } + stages
}

fn layer(layer: &Layer, two: bool) -> u32 {
    let wave = if layer.partials.is_empty() {
        WAVE + COPY * layer.unison.map_or(0, |u| u.voices.saturating_sub(1))
    } else {
        PARTIAL * count(layer.partials.len())
    };
    let edge = matches!(layer.wave, Wave::Saw | Wave::Pulse | Wave::Glottal);
    let moves = layer.vibrato.is_some()
        || layer.scoop.is_some()
        || layer.singer.is_some()
        || !layer.jumps.is_empty()
        || layer.freq.is_some_and(|f| f.from != f.to);
    let moving = match (moves, edge) {
        (false, _) => 0,
        (true, true) => MOVING_EDGE,
        (true, false) => MOVING,
    };
    let moved = |corner: &Move| corner.from != corner.to;
    let filters = [
        layer.lowpass.map(|c| moved(&c) || layer.bright.is_some()),
        layer.highpass.map(|c| moved(&c)),
    ];
    let formants = count(layer.formants.iter().flatten().count());
    let rough = layer.crush_rate.is_some() || layer.drive.is_some();
    let on = |yes: bool, price: u32| if yes { price } else { 0 };
    let lane = |price: u32| on(two, price);
    let filter = |moves: bool| FILTER + on(moves, MOVING_CORNER) + lane(FILTER_LANE);
    LAYER
        + wave
        + moving
        + filters.into_iter().flatten().map(filter).sum::<u32>()
        + (FORMANT + lane(FORMANT_LANE)) * formants
        + on(layer.breath.is_some(), BREATH)
        + on(layer.singer.is_some(), SINGER + lane(6 * FORMANT_LANE))
        + on(layer.tremolo.is_some(), TREMOLO)
        + on(rough, ROUGH + lane(ROUGH))
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A section player's own work on top of its voice (`section.rs`): its drift worked at each
/// grid point, its seat in the pan.
const PLAYER: u32 = 20;

/// What one of a section's players of `patch` costs ([`cost`] of [`crate::section::soloist`],
/// one lane, and the player's own work), in thousandths of the planning voice.
pub fn player(patch: &Sound) -> u32 {
    cost(&crate::section::soloist(patch)) + PLAYER
}
