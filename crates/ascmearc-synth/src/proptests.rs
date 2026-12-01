//! What the synthesiser guarantees for every sound the loader accepts, in every slot, at every
//! rate from 8 to 192 kHz (docs/design/audio.md §4.8, §8.2), over sounds generated across the
//! whole vocabulary.

use proptest::prelude::*;

use crate::check::{range, validate};
use crate::filter::DC_HZ;
use crate::loudness::{self, Loudness, momentary};
use crate::sound::{
    Category, Curve, Jitter, Jump, Layer, Limits, Move, Sound, Tremolo, Vibrato, Wave,
};
use crate::stats::hash;
use crate::voice::{TAIL, Voice, render};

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

/// A move in hertz over `range`, by ratio: (from, to, whether it moves, its `over`).
type Sweep = (f64, f64, bool, Option<f64>);

fn sweep() -> impl Strategy<Value = Sweep> {
    (share(), share(), any::<bool>(), prop::option::of(share()))
}

/// A layer's filter and its rough stage: (lowpass and its resonance, highpass, crush_rate,
/// crush_bits, drive).
#[allow(clippy::type_complexity)]
fn stages() -> impl Strategy<
    Value = (
        Option<(Sweep, Option<f64>)>,
        Option<Sweep>,
        Option<Sweep>,
        Option<u32>,
        Option<f64>,
    ),
> {
    (
        prop::option::of((sweep(), prop::option::of(share()))),
        prop::option::of(sweep()),
        prop::option::of(sweep()),
        prop::option::of(1_u32..=16),
        prop::option::of(share()),
    )
}

/// A layer over the whole vocabulary: the oscillator and the envelope, then the stages.
fn staged() -> impl Strategy<Value = Layer> {
    (layer(), stages()).prop_map(|(mut layer, (lowpass, highpass, crush, bits, drive))| {
        let span = match layer.repeat {
            Some(repeat) => layer.length().min(1.0 / repeat),
            None => layer.length(),
        };
        let moved = |(from, to, moves, over): Sweep, range: crate::check::Range| {
            let from = pitch(range.min, range.max, from);
            Move {
                from,
                to: if moves {
                    pitch(range.min, range.max, to)
                } else {
                    from
                },
                over: over
                    .filter(|_| moves)
                    .map(|share| (share * span).clamp(range::OVER.min, span)),
            }
        };
        if let Some((corner, resonance)) = lowpass {
            layer.lowpass = Some(moved(corner, range::CORNER));
            layer.resonance = resonance.map(|share| within(range::RESONANCE, share));
        }
        layer.highpass = highpass.map(|corner| moved(corner, range::CORNER));
        layer.crush_rate = crush.map(|clock| moved(clock, range::CRUSH_RATE));
        layer.crush_bits = bits;
        layer.drive = drive.map(|share| within(range::DRIVE, share));
        layer
    })
}

fn noisy(sound: &Sound) -> bool {
    sound.layers.iter().any(|layer| !layer.wave.pitched())
}

prop_compose! {
    /// A sound the loader accepts, over the whole vocabulary. Its jitter is drawn freely and
    /// kept where the loader accepts it: where it would take a number out of its range (the
    /// least attack, made shorter) the sound keeps its slots only if a noise tells them apart.
    fn sound()(
        layers in prop::collection::vec(staged(), 1..=4),
        category in prop::sample::select(vec![
            Category::Interface,
            Category::World,
            Category::Combat,
            Category::Magic,
            Category::Alerts,
        ]),
        (priority, instances, variations) in (0_u32..=9, 1_u32..=8, 1_u32..=8),
        (cooldown, gain, duck) in (share(), share(), share()),
        spatial in any::<bool>(),
        jitter in prop::option::of((share(), share(), share(), share())),
        id in "[a-z_]{1,12}",
    ) -> Sound {
        let mut sound = Sound {
            priority,
            instances,
            cooldown: within(range::COOLDOWN, cooldown),
            spatial,
            gain: within(range::GAIN, gain),
            duck: within(range::DUCK, duck),
            variations,
            jitter: jitter.map(|(pitch, time, filter, gain)| Jitter {
                pitch: within(range::JITTER_SEMITONES, pitch),
                time: within(range::JITTER_TIME, time),
                filter: within(range::JITTER_SEMITONES, filter),
                gain: within(range::JITTER_GAIN, gain),
            }),
            ..Sound::new(&id, category, layers)
        };
        if validate(&sound, &Limits::DEFAULT).is_err() {
            sound.jitter = None;
            if !noisy(&sound) {
                sound.variations = 1;
            }
        }
        sound
    }
}

fn rate() -> impl Strategy<Value = u32> {
    prop_oneof![
        prop::sample::select(vec![8000_u32, 11025, 22050, 44100, 48000, 96000, 192_000]),
        8000_u32..=192_000,
    ]
}

/// The mix's loudness numbers, over their ranges.
fn mix() -> impl Strategy<Value = Loudness> {
    (share(), share(), share(), share()).prop_map(|(reference, ceiling, shortest, longest)| {
        let shortest = within(loudness::range::WINDOW, shortest);
        Loudness {
            reference: within(loudness::range::REFERENCE, reference),
            ceiling: within(loudness::range::CEILING, ceiling),
            window: [
                shortest,
                shortest + longest * (loudness::range::WINDOW.max - shortest),
            ],
        }
    })
}

fn decibels_to_gain(decibels: f64) -> f64 {
    10.0_f64.powf(decibels / 20.0)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// §4.8's list, for the finished rendering.
    #[test]
    fn a_rendering_keeps_its_promises(
        sound in sound(),
        rate in rate(),
        slot in 0_u32..8,
        mix in mix(),
    ) {
        prop_assert_eq!(validate(&sound, &Limits::DEFAULT), Ok(()), "the generator's own fault");
        prop_assert_eq!(mix.validate(), Ok(()), "the generator's own fault");
        let slot = slot % sound.variations;
        let rendering = render(&sound, rate, slot, &mix).expect("an accepted sound renders");
        let samples = &rendering.samples;

        // Its length is the slot's and the tail, to the sample.
        let voice = Voice::slot(&sound, rate, slot).expect("an accepted sound");
        prop_assert_eq!(samples.len(), voice.samples());
        let seconds = samples.len() as f64 / f64::from(rate);
        let wanted = voice.seconds() + TAIL;
        // (To a rounding: the length is a sum of products, and so is this check of it.)
        let over = seconds - wanted;
        prop_assert!(over > -1.0e-9 && over < 1.0 / f64::from(rate) + 1.0e-9, "{} s over", over);
        if slot == 0 {
            prop_assert_eq!(voice.seconds(), sound.length());
        }

        // Every sample is finite, and none is a subnormal; the first and the last are zero.
        for (index, &sample) in samples.iter().enumerate() {
            prop_assert!(sample.is_finite() && !sample.is_subnormal(), "{} at {}", sample, index);
        }
        prop_assert_eq!(samples[0], 0.0);
        prop_assert_eq!(samples[samples.len() - 1], 0.0);

        // The peak is at most the ceiling times the sound's gain (to an f32's rounding).
        let peak = samples.iter().fold(0.0_f64, |peak, &s| peak.max(f64::from(s).abs()));
        let ceiling = decibels_to_gain(mix.ceiling + sound.gain);
        prop_assert!(peak <= ceiling * (1.0 + 1.0e-6), "peak {} over {}", peak, ceiling);

        match rendering.loudness {
            // Silence is silence, exactly: no NaN, no scale but zero.
            None => {
                prop_assert_eq!(rendering.scale, 0.0);
                prop_assert!(samples.iter().all(|&sample| sample == 0.0));
            }
            // What is heard sits at the reference and the sound's gain, or under them where
            // the ceiling held its peak.
            Some(was) => {
                prop_assert!(was.is_finite() && rendering.scale > 0.0);
                let window = mix.window_for(voice.seconds());
                let now = momentary(samples, rate, window).expect("it is heard");
                let aim = mix.reference + sound.gain;
                prop_assert!(now <= aim + 0.01, "{} LUFS over {}", now, aim);
                if peak < ceiling * 0.999 {
                    prop_assert!((now - aim).abs() < 0.01, "{} LUFS, not {}", now, aim);
                }
            }
        }

        // The same inputs give the same bits.
        let again = render(&sound, rate, slot, &mix).expect("again");
        prop_assert_eq!(hash(&again.samples), hash(samples));
    }

    /// The streaming voice: what it makes before the loudness stage.
    #[test]
    fn a_voice_keeps_its_promises(
        sound in sound(),
        rate in rate(),
        slot in 0_u32..8,
        cuts in prop::collection::vec(1_usize..2000, 1..8),
    ) {
        let slot = slot % sound.variations;
        let mut voice = Voice::slot(&sound, rate, slot).expect("an accepted sound");
        let mut whole = vec![0.0; voice.samples()];
        voice.render(&mut whole);
        prop_assert!(voice.finished());

        // Finite and bounded: no stage can blow up. (A layer is at most a few times full
        // scale after its filters at full resonance; a drive never passes ±1.)
        let bound = LAYER_PEAK * sound.layers.len() as f32;
        for (index, &sample) in whole.iter().enumerate() {
            prop_assert!(sample.is_finite() && sample.abs() < bound, "{} at {}", sample, index);
        }
        prop_assert_eq!(whole[0], 0.0);
        prop_assert_eq!(whole[whole.len() - 1], 0.0);

        // The mean. The blocker's output adds up to what its integrator still holds when the
        // buffer ends, over twice its gain: at most the layers' own peak, times the blocker's
        // time constant over the buffer's length. The tail's fade can take at most the tail,
        // at twice that peak, from the sum. Nothing for a long sound; for a short one, what a
        // short buffer can know of a mean.
        let mut bare = Voice::slot(&sound, rate, slot).expect("an accepted sound");
        let mut layers = vec![0.0; whole.len()];
        bare.render_layers(&mut layers);
        let before = layers.iter().fold(0.0_f64, |peak, &s| peak.max(f64::from(s).abs()));
        let count = whole.len() as f64;
        let mean = whole.iter().map(|&s| f64::from(s)).sum::<f64>() / count;
        let gain = (std::f64::consts::PI * DC_HZ / f64::from(rate)).tan();
        let tail = (TAIL * f64::from(rate)).ceil() + 1.0;
        // (The band's top can make up to 3.5 times a peak of what it is given.)
        let share = 3.5 * (1.0 / (2.0 * gain * count) + 2.0 * tail / count);
        prop_assert!(
            mean.abs() <= before * (share + 1.0e-6),
            "mean {} of a peak of {} before the blocker, in {} samples", mean, before, count
        );

        // However the rendering is cut into blocks, the samples are the same, and past its
        // end a voice is silent.
        let mut voice = Voice::slot(&sound, rate, slot).expect("an accepted sound");
        let mut blocks = Vec::with_capacity(whole.len());
        let mut cut = cuts.iter().cycle();
        while !voice.finished() {
            let mut block = vec![1.0; *cut.next().expect("a cycle")];
            voice.render(&mut block);
            blocks.extend_from_slice(&block);
        }
        prop_assert!(blocks[whole.len()..].iter().all(|&sample| sample == 0.0));
        blocks.truncate(whole.len());
        prop_assert_eq!(hash(&blocks), hash(&whole));
        let mut after = [1.0; 64];
        voice.render(&mut after);
        prop_assert_eq!(after, [0.0; 64]);
    }

    #[test]
    fn the_renderer_accepts_exactly_what_the_loader_does(
        mut sound in sound(),
        field in 0_usize..14,
        factor in prop_oneof![Just(0.0), Just(f64::NAN), 0.0..4.0, 1.0e3..1.0e6],
        extra in 0_usize..6,
    ) {
        // One number of an accepted sound, pushed about: often out of its range, not always.
        let layer = &mut sound.layers[0];
        let scaled = |value: Option<Move>| value.map(|value| Move { from: value.from * factor, ..value });
        match field {
            0 => layer.attack *= factor,
            1 => layer.decay *= factor,
            2 => layer.hold = factor,
            3 => layer.level = -factor,
            4 => layer.freq = scaled(layer.freq),
            5 => layer.at = factor,
            6 => layer.lowpass = scaled(layer.lowpass),
            7 => layer.highpass = scaled(layer.highpass),
            8 => layer.crush_rate = scaled(layer.crush_rate),
            9 => layer.resonance = layer.resonance.map(|q| q * factor),
            10 => layer.drive = Some(factor),
            11 => layer.crush_bits = Some(factor.min(1.0e9) as u32),
            12 => sound.gain = factor,
            _ => sound.jitter = Some(Jitter { pitch: 0.0, time: factor, filter: 0.0, gain: 0.0 }),
        }
        // And up to nine layers: a voice holds eight.
        let first = sound.layers[0].clone();
        sound.layers.extend(std::iter::repeat_n(first, extra));
        let verdict = validate(&sound, &Limits::CEILING);
        let rendered = render(&sound, 48000, 0, &Loudness::DEFAULT);
        // (As text: a NaN in an error is not equal to itself.)
        let text = |error: &crate::check::Error| error.to_string();
        prop_assert_eq!(rendered.as_ref().err().map(text), verdict.as_ref().err().map(text));
        if let Ok(rendered) = rendered {
            prop_assert!(rendered.samples.iter().all(|sample| sample.is_finite()));
        }
    }
}

/// A voice's bound for each layer, before the loudness stage: a noise is a filtered draw,
/// bounded in practice and not by a small number in principle, and a low-pass at full
/// resonance lifts what is at its corner eight times.
const LAYER_PEAK: f32 = 64.0;
