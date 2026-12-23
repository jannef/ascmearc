// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The sounds' noise probe (docs/design/audio.md §8.2; `ascmearc_sfx`'s `files/render_tests.rs`
//! checks the steady sounds exactly): a sound with a noise
//! drawn every sample is another draw at another rate, so it is held to itself only over many
//! draws. Each seed draws every such sound's noise anew (`<seed name>#<seed>`) and renders it at
//! 44.1 and 96 kHz besides 48; the sample is the share of those renderings within 1 dB of the
//! 48 kHz one's loudness, in every plane, and within a tenth of its brightness.

use ascmearc_sfx::files::Sounds;
use ascmearc_simulation::content::Content;
use ascmearc_synth::stats::Stats;
use ascmearc_synth::{Loudness, Sound, Wave, render};
use std::sync::{Arc, LazyLock};

/// The game's sounds, loaded once for every seed.
static SOUNDS: LazyLock<Option<Sounds>> = LazyLock::new(|| crate::sfx::shipped().ok());

/// The rate the sounds are made for, and the others they are held to it at.
const RATE: u32 = 48000;
const OTHER_RATES: [u32; 2] = [44100, 96000];

/// Whether a layer of the sound draws a new noise value every sample.
fn redrawn(sound: &Sound) -> bool {
    (sound.layers.iter()).any(|layer| match layer.wave {
        Wave::White => layer.freq.is_none(),
        Wave::Pink | Wave::Brown => true,
        _ => false,
    })
}

/// Each plane's loudness as the layers made it, in LUFS, and its centroid, in Hz.
fn measure(sound: &Sound, rate: u32, mix: &Loudness) -> Option<Vec<(f64, f64)>> {
    let rendering = render(sound, rate, 0, mix).ok()?;
    let window = mix.window_for(sound.length());
    let scale = 20.0 * rendering.scale.log10();
    (0..rendering.planes())
        .map(|plane| {
            let stats = Stats::of(rendering.plane(plane), rate, window);
            Some((stats.loudness? - scale, stats.centroid))
        })
        .collect()
}

/// Seed `seed`'s renderings of every sound with a redrawn noise at each other rate: whether
/// each is held to the one at 48 kHz.
pub(super) fn held(_: &Arc<Content>, seed: u64) -> Option<Vec<bool>> {
    let sounds = SOUNDS.as_ref()?;
    let mix = sounds.mix().loudness;
    let mut held = Vec::new();
    for sound in sounds.all().iter().map(|s| &s.sound).filter(|s| redrawn(s)) {
        let mut drawn = sound.clone();
        drawn.seed = Some(format!("{}#{seed}", sound.seed_name()));
        let at_48 = measure(&drawn, RATE, &mix)?;
        for rate in OTHER_RATES {
            let other = measure(&drawn, rate, &mix)?;
            held.push(
                other
                    .iter()
                    .zip(&at_48)
                    .all(|(o, h)| (o.0 - h.0).abs() < 1.0 && (o.1 - h.1).abs() < 0.1 * h.1),
            );
        }
    }
    Some(held)
}
