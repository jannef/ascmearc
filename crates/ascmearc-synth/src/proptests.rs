//! What the synthesiser guarantees for every sound the loader accepts, at every rate from 8 to
//! 192 kHz and every seed (docs/design/audio.md §4.8, §8.2), over generated sounds.
//!
//! The mean (the DC blocker's) and the peak's ceiling (the loudness measure's) join when those
//! stages do.

use proptest::prelude::*;

use crate::check::{range, validate};
use crate::sound::{Curve, Jump, Layer, Limits, Move, Sound, Tremolo, Vibrato, Wave};
use crate::stats::hash;
use crate::voice::{TAIL, Voice, render, samples};

const WAVES: [Wave; 9] = [
    Wave::Sine,
    Wave::Triangle,
    Wave::Saw,
    Wave::Pulse,
    Wave::White,
    Wave::Pink,
    Wave::Brown,
    Wave::Lfsr,
    Wave::LfsrShort,
];

/// A share of a range, 0 to 1 with both ends drawn often: the ends are where things break.
fn share() -> impl Strategy<Value = f64> {
    prop_oneof![1 => Just(0.0), 1 => Just(1.0), 8 => 0.0..=1.0]
}

fn within(range: crate::check::Range, share: f64) -> f64 {
    (range.min + share * (range.max - range.min)).clamp(range.min, range.max)
}

/// A frequency `share` of the way from `low` to `high`, by ratio.
fn pitch(low: f64, high: f64, share: f64) -> f64 {
    (low * (high / low).powf(share)).clamp(low, high)
}

/// The envelope's draws: (at, attack, hold, decay), as shares of what a short sound uses.
fn times() -> impl Strategy<Value = (f64, f64, f64, f64)> {
    (share(), share(), share(), share()).prop_map(|(at, attack, hold, decay)| {
        (
            at * 0.05,
            range::ATTACK.min + attack * 0.03,
            hold * 0.05,
            range::DECAY.min + decay * 0.08,
        )
    })
}

/// What moves a pitch: (jumps as (share of the span, semitones), vibrato).
#[allow(clippy::type_complexity)]
fn swings() -> impl Strategy<Value = (Vec<(f64, f64)>, Option<(f64, f64, f64)>)> {
    (
        prop::collection::vec((0.0..1.0, -12.0..=12.0), 0..=4),
        prop::option::of((share(), share(), share())),
    )
}

prop_compose! {
    /// A layer the loader accepts, over the whole vocabulary of the oscillator and the
    /// envelope. A `wide` one takes its pitch from the whole range and leaves the jumps and
    /// the vibrato out; the other keeps the pitch where two octaves of them still fit.
    fn layer()(
        wave in prop::sample::select(WAVES.to_vec()),
        (at, attack, hold, decay) in times(),
        linear in any::<bool>(),
        level in share(),
        tremolo in prop::option::of((share(), share())),
        clocked in any::<bool>(),
        wide in any::<bool>(),
        (from, to) in (share(), share()),
        moves in any::<bool>(),
        over in prop::option::of(share()),
        pit in any::<bool>(),
        repeat in prop::option::of(share()),
        (jumps, vibrato) in swings(),
        duty in prop::option::of((share(), share(), prop::option::of(share()))),
    ) -> Layer {
        let mut layer = Layer {
            at,
            attack,
            hold,
            decay,
            curve: if linear { Curve::Linear } else { Curve::Exp },
            level: within(range::LEVEL, level),
            tremolo: tremolo.map(|(depth, rate)| Tremolo {
                depth: within(range::TREMOLO_DEPTH, depth),
                rate: within(range::TREMOLO_RATE, rate),
            }),
            repeat: repeat.map(|repeat| within(range::REPEAT, repeat)),
            ..Layer::new(wave)
        };
        let span = match layer.repeat {
            Some(repeat) => layer.length().min(1.0 / repeat),
            None => layer.length(),
        };
        let timed = |share: f64| (share * span).clamp(range::OVER.min, span);
        if wave == Wave::Pulse {
            layer.duty = duty.map(|(from, to, over)| Move {
                from: within(range::DUTY, from),
                to: within(range::DUTY, to),
                over: over.map(timed),
            });
        }
        if !wave.needs_freq() && !clocked {
            return layer;
        }
        let (low, high) = if wide { (range::FREQ.min, range::FREQ.max) } else { (81.0, 3950.0) };
        let from = pitch(low, high, from);
        let to = if moves { pitch(low, high, to) } else { from };
        layer.freq = Some(Move { from, to, over: over.filter(|_| moves).map(timed) });
        layer.pit = pit;
        if !wide {
            let mut ats: Vec<f64> = jumps.iter().map(|&(at, _)| at * span).collect();
            ats.sort_by(f64::total_cmp);
            ats.dedup();
            layer.jumps = ats
                .into_iter()
                .zip(&jumps)
                .map(|(at, &(_, semitones))| Jump { at, semitones })
                .collect();
            layer.vibrato = vibrato.map(|(depth, rate, after)| Vibrato {
                depth: within(range::VIBRATO_DEPTH, depth),
                rate: within(range::VIBRATO_RATE, rate),
                after: after * 0.05,
            });
        }
        layer
    }
}

fn sound() -> impl Strategy<Value = Sound> {
    prop::collection::vec(layer(), 1..=4).prop_map(|layers| Sound { layers })
}

fn rate() -> impl Strategy<Value = u32> {
    prop_oneof![
        prop::sample::select(vec![8000_u32, 11025, 22050, 44100, 48000, 96000, 192_000]),
        8000_u32..=192_000,
    ]
}

/// A noise is a filtered draw, bounded in practice and not by a small number in principle: 8
/// is eleven times its RMS. A pitched wave's peak is under 1.3.
const LAYER_PEAK: f32 = 8.0;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn a_rendering_keeps_its_promises(
        sound in sound(),
        rate in rate(),
        seed in any::<u64>(),
        cuts in prop::collection::vec(1_usize..2000, 1..8),
    ) {
        prop_assert_eq!(validate(&sound, &Limits::DEFAULT), Ok(()), "the generator's own fault");
        let rendered = render(&sound, rate, seed).expect("an accepted sound renders");

        // Its length is the sound's and the tail, to the sample.
        prop_assert_eq!(rendered.len(), samples(&sound, rate));
        let seconds = rendered.len() as f64 / f64::from(rate);
        let wanted = sound.length() + TAIL;
        prop_assert!(seconds >= wanted && seconds - wanted < 1.0 / f64::from(rate));

        // Every sample is finite and bounded; the first and the last are zero; nothing sounds
        // after the sound's end.
        let bound = LAYER_PEAK * sound.layers.len() as f32;
        for (index, &sample) in rendered.iter().enumerate() {
            prop_assert!(sample.is_finite() && sample.abs() < bound, "{} at {}", sample, index);
        }
        prop_assert_eq!(rendered[0], 0.0);
        prop_assert_eq!(rendered[rendered.len() - 1], 0.0);
        let end = (sound.length() * f64::from(rate)).ceil() as usize + 1;
        prop_assert!(rendered[end..].iter().all(|&sample| sample == 0.0));

        // The same inputs give the same bits, however the rendering is cut into blocks, and
        // past its end a voice is silent.
        prop_assert_eq!(hash(&render(&sound, rate, seed).expect("again")), hash(&rendered));
        let mut voice = Voice::new(&sound, rate, seed).expect("an accepted sound");
        let mut blocks = Vec::with_capacity(rendered.len());
        let mut cut = cuts.iter().cycle();
        while !voice.finished() {
            let mut block = vec![1.0; *cut.next().expect("a cycle")];
            voice.render(&mut block);
            blocks.extend_from_slice(&block);
        }
        prop_assert!(blocks[rendered.len()..].iter().all(|&sample| sample == 0.0));
        blocks.truncate(rendered.len());
        prop_assert_eq!(hash(&blocks), hash(&rendered));
        let mut after = [1.0; 64];
        voice.render(&mut after);
        prop_assert_eq!(after, [0.0; 64]);

        // Another seed is another noise.
        let drawn = |layer: &Layer| matches!(layer.wave, Wave::White | Wave::Pink | Wave::Brown);
        if sound.layers.iter().any(drawn) {
            let other = render(&sound, rate, seed ^ 1).expect("another seed");
            prop_assert_ne!(hash(&other), hash(&rendered));
        }
    }

    #[test]
    fn the_renderer_accepts_exactly_what_the_loader_does(
        mut sound in sound(),
        field in 0_usize..6,
        factor in prop_oneof![Just(0.0), Just(f64::NAN), 0.0..4.0, 1.0e3..1.0e6],
        extra in 0_usize..6,
    ) {
        // One number of an accepted sound, pushed about: often out of its range, not always.
        let layer = &mut sound.layers[0];
        match field {
            0 => layer.attack *= factor,
            1 => layer.decay *= factor,
            2 => layer.hold = factor,
            3 => layer.level = -factor,
            4 => layer.freq = layer.freq.map(|freq| Move { from: freq.from * factor, ..freq }),
            _ => layer.at = factor,
        }
        // And up to nine layers: a voice holds eight.
        let first = sound.layers[0].clone();
        sound.layers.extend(std::iter::repeat_n(first, extra));
        let verdict = validate(&sound, &Limits::CEILING);
        let rendered = render(&sound, 48000, 0);
        // (As text: a NaN in an error is not equal to itself.)
        let text = |error: &crate::check::Error| error.to_string();
        prop_assert_eq!(rendered.as_ref().err().map(text), verdict.as_ref().err().map(text));
        if let Ok(rendered) = rendered {
            prop_assert!(rendered.iter().all(|sample| sample.is_finite()));
        }
    }
}
