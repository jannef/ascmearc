//! The game's own sounds, rendered (docs/design/audio.md §8.1, §8.2): each held by a hash of
//! every plane's bits and by what its numbers say, and each the same sound at every device
//! rate. Rendered with the shipped mix file's loudness, as the game renders them.
//!
//! The hashes are the same on every platform (§4.7): one snapshot holds the renderings on the
//! developer's Mac and on CI's Linux. When a hash changes, the numbers beside it say how the
//! sound changed. Updated deliberately, with the change named in the PR, never to make a
//! failing check pass.

use crate::test_support::builtin;
use ascmearc_synth::stats::{Stats, hash};
use ascmearc_synth::{Loudness, Rendering, Sound, Voice, Wave, render};
use std::fmt::Write;

/// The rate the goldens are made at, and the rates every sound is held to it at.
const RATE: u32 = 48000;
const OTHER_RATES: [u32; 2] = [44100, 96000];

/// How far a sound may be from itself at 48 kHz (§8.2): its loudness as its layers made it,
/// in dB, and its spectral centroid, as a share, in every plane.
const LOUDNESS_SLACK: f64 = 0.2;
const CENTROID_SLACK: f64 = 0.02;

/// The centroid's slack on a device slower than 48 kHz for a sound with steps in it (a pulse,
/// a saw, a clocked noise): a step's smoothing spans a sample there, longer than the 1/48 000 s
/// it spans at 48 kHz and above (the synthesiser's `osc.rs`), so its top is a little duller. The
/// frost's 8 kHz tinkle shows it most: 2.2 % at 44.1 kHz.
const STEPPED_SLOWER_SLACK: f64 = 0.04;

/// The slots a sound with a noise drawn every sample is rendered in, for each rate.
const DRAWS: u32 = 12;

fn sounds() -> (Vec<Sound>, Loudness) {
    let content = builtin();
    let sounds = content.sounds();
    (
        sounds.all().iter().map(|s| s.sound.clone()).collect(),
        sounds.mix().loudness,
    )
}

/// A rendering's planes, named: one channel, or two ears, then the feed.
fn planes(rendering: &Rendering) -> Vec<(&'static str, &[f32])> {
    let names: &[&str] = match (rendering.channels, rendering.feed) {
        (1, false) => &["mono"],
        (1, true) => &["mono", "feed"],
        (_, false) => &["left", "right"],
        (_, true) => &["left", "right", "feed"],
    };
    (names.iter().enumerate())
        .map(|(index, &name)| (name, rendering.plane(index)))
        .collect()
}

#[test]
fn the_games_sounds_render_to_the_same_bits() {
    let (sounds, mix) = sounds();
    let mut report = String::new();
    for sound in &sounds {
        let rendering = render(sound, RATE, 0, &mix).expect("the sound renders");
        let seconds = Voice::slot(sound, RATE, 0).expect("a voice").seconds();
        let window = mix.window_for(seconds);
        writeln!(report, "{}:", sound.id).expect("a string");
        for (name, plane) in planes(&rendering) {
            let stats = Stats::of(plane, RATE, window);
            writeln!(report, "  {name}: {:016x}\n    {stats}", hash(plane)).expect("a string");
        }
    }
    insta::assert_snapshot!(report);
}

/// Whether a layer of the sound draws a new noise value every sample: another draw at another
/// rate. (A clocked noise draws one a tick, at the same moments at every rate.)
fn redrawn(sound: &Sound) -> bool {
    (sound.layers.iter()).any(|layer| match layer.wave {
        Wave::White => layer.freq.is_none(),
        Wave::Pink | Wave::Brown => true,
        _ => false,
    })
}

/// Whether a layer of the sound has steps: a pulse, a saw, or a clocked noise.
fn stepped(sound: &Sound) -> bool {
    (sound.layers.iter()).any(|layer| match layer.wave {
        Wave::Pulse | Wave::Saw | Wave::Lfsr | Wave::LfsrShort => true,
        wave => !wave.pitched() && layer.freq.is_some(),
    })
}

/// Each plane's loudness as the layers made it (before the rendering was brought to the mix's
/// reference), in LUFS, and its centroid, in Hz.
fn measure(sound: &Sound, rate: u32, mix: &Loudness) -> Vec<(f64, f64)> {
    let rendering = render(sound, rate, 0, mix).expect("the sound renders");
    let window = mix.window_for(sound.length());
    let scale = 20.0 * rendering.scale.log10();
    planes(&rendering)
        .into_iter()
        .map(|(_, plane)| {
            let stats = Stats::of(plane, rate, window);
            (stats.loudness.expect("heard") - scale, stats.centroid)
        })
        .collect()
}

/// The mean and the variance of the mean of each plane's measures over `DRAWS` noises (one
/// draw when the sound has no noise drawn every sample).
fn measures(sound: &Sound, rate: u32, mix: &Loudness) -> Vec<[(f64, f64); 2]> {
    let draws = if redrawn(sound) { DRAWS } else { 1 };
    let all: Vec<Vec<(f64, f64)>> = (0..draws)
        .map(|draw| {
            let mut drawn = sound.clone();
            if draw > 0 {
                drawn.seed = Some(format!("{}#{draw}", sound.seed_name()));
            }
            measure(&drawn, rate, mix)
        })
        .collect();
    let n = f64::from(draws);
    (0..all[0].len())
        .map(|plane| {
            let stat = |pick: fn(&(f64, f64)) -> f64| {
                let mean = all.iter().map(|one| pick(&one[plane])).sum::<f64>() / n;
                let spread = (all.iter())
                    .map(|one| (pick(&one[plane]) - mean).powi(2))
                    .sum::<f64>()
                    / (n - 1.0).max(1.0);
                (mean, if draws > 1 { spread / n } else { 0.0 })
            };
            [stat(|m| m.0), stat(|m| m.1)]
        })
        .collect()
}

#[test]
fn the_games_sounds_are_the_same_sounds_at_every_rate() {
    // §8.2: the same length to a sample-period (before the trim of a spaced sound), and in
    // every plane the same loudness as the layers made it, within 0.2 dB, and the same
    // brightness, within 2 %. A noise drawn every sample is another draw at another rate, so a
    // sound with one is held by its means over twelve draws, to the slack or three standard
    // errors of the difference, whichever is more: a bias of the rate still shows (the
    // lightning's crack was 26 % brighter at 96 kHz before a drive's mean spanned a fixed time).
    let (sounds, mix) = sounds();
    for sound in &sounds {
        let id = &sound.id;
        let seconds = |rate| Voice::slot(sound, rate, 0).expect("a voice").seconds();
        let at_48 = measures(sound, RATE, &mix);
        for rate in OTHER_RATES {
            let slack = if rate < RATE && stepped(sound) {
                STEPPED_SLOWER_SLACK
            } else {
                CENTROID_SLACK
            };
            let off = seconds(rate) - seconds(RATE);
            assert!(off.abs() < 1.0 / 44100.0, "{id} at {rate}: {off} s longer");
            for (plane, (other, here)) in measures(sound, rate, &mix).iter().zip(&at_48).enumerate()
            {
                let [(loud, loud_var), (bright, bright_var)] = *other;
                let [(loud_48, loud_var_48), (bright_48, bright_var_48)] = *here;
                let held = LOUDNESS_SLACK.max(3.0 * (loud_var + loud_var_48).sqrt());
                assert!(
                    (loud - loud_48).abs() < held,
                    "{id} at {rate}, plane {plane}: made at {loud:.2} LUFS, not {loud_48:.2} \
                     (held to {held:.2})"
                );
                let held = (slack * bright_48).max(3.0 * (bright_var + bright_var_48).sqrt());
                assert!(
                    (bright - bright_48).abs() < held,
                    "{id} at {rate}, plane {plane}: centroid {bright:.0} Hz, not {bright_48:.0} \
                     (held to {held:.0})"
                );
            }
        }
    }
}

#[test]
fn the_lightning_is_the_owners_pick() {
    // docs/design/audio.md §9.2: "B5 storm", chosen by ear on #2312, its noise the one heard.
    let (sounds, _) = sounds();
    let sound = sounds
        .iter()
        .find(|sound| sound.id == "lightning")
        .expect("the lightning");
    assert_eq!(sound.seed.as_deref(), Some("lightning_b_rolling"));
    assert_eq!(
        (sound.gain, sound.lfe, sound.variations),
        (-0.69, Some(-6.0), 1)
    );
    let echo = sound.echo.expect("an echo");
    assert_eq!(
        (
            echo.delay,
            echo.feedback,
            echo.mix,
            echo.lowpass,
            echo.spread
        ),
        (0.29, 0.33, 0.55, 400.0, -0.7)
    );
    let reverb = sound.reverb.expect("a room");
    assert_eq!(
        (
            reverb.size,
            reverb.decay,
            reverb.damp,
            reverb.mix,
            reverb.width
        ),
        (2.0, 1.8, 1800.0, 0.8, 1.0)
    );
    let pans: Vec<f64> = sound.layers.iter().map(|layer| layer.pan).collect();
    assert_eq!(pans, [0.0, 0.0, -0.3, 0.3, 0.0]);
    // 2.15 s of layers, 2.03 s of echo, and 1.8 s of room.
    assert!((sound.length() - 5.98).abs() < 1.0e-9, "{}", sound.length());
}
