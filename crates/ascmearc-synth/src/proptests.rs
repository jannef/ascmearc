//! What the synthesiser guarantees for every sound the loader accepts, in every slot, at every
//! rate from 8 to 768 kHz (docs/design/audio.md §4.8, §8.2), over sounds generated across the
//! whole vocabulary.

use proptest::prelude::*;

use crate::bank;
use crate::check::{range, validate};
use crate::filter::DC_HZ;
use crate::loudness::{self, Loudness, momentary, momentary_stereo};
use crate::sound::{
    Breath, Curve, Echo, Formant, Growl, Jitter, Jump, Layer, Life, Limits, Move, Onset, Part,
    Partial, Pluck, Reverb, Say, Scoop, Singer, Sound, Tremolo, Unison, Vibrato, Vowel, Wave,
};
use crate::stats::hash;
use crate::test_support::LIMITS;
use crate::test_support::{bits, stepped};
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

/// A sound's space and sides (§4.9): an echo, a room, an LFE feed, and each layer's pan, each
/// drawn now and then.
#[allow(clippy::type_complexity)]
fn spaces() -> impl Strategy<
    Value = (
        Option<Echo>,
        Option<Reverb>,
        Option<f64>,
        Vec<Option<f64>>,
        Option<String>,
    ),
> {
    let five = || (share(), share(), share(), share(), share());
    let echo = five().prop_map(|(delay, feedback, mix, lowpass, spread)| Echo {
        delay: within(range::ECHO_DELAY, delay),
        feedback: within(range::ECHO_FEEDBACK, feedback),
        mix: within(range::ECHO_MIX, mix),
        lowpass: pitch(range::ECHO_LOWPASS.min, range::ECHO_LOWPASS.max, lowpass),
        spread: if spread < 0.3 {
            0.0
        } else {
            within(range::SIDE, spread)
        },
    });
    let reverb = five().prop_map(|(size, decay, damp, mix, width)| Reverb {
        size: within(range::REVERB_SIZE, size),
        decay: within(range::REVERB_DECAY, decay),
        damp: pitch(range::REVERB_DAMP.min, range::REVERB_DAMP.max, damp),
        mix: within(range::REVERB_MIX, mix),
        width: if width < 0.3 {
            0.0
        } else {
            within(range::REVERB_WIDTH, width)
        },
    });
    (
        prop::option::weighted(0.25, echo),
        prop::option::weighted(0.25, reverb),
        prop::option::weighted(0.25, share().prop_map(|share| within(range::LFE, share))),
        prop::collection::vec(
            prop::option::weighted(0.2, share().prop_map(|share| within(range::SIDE, share))),
            5,
        ),
        prop::option::weighted(0.1, "[a-z_]{1,12}"),
    )
}

fn noisy(sound: &Sound) -> bool {
    sound.layers.iter().any(|layer| !layer.wave.pitched())
}

prop_compose! {
    /// A sound the loader accepts, over the whole vocabulary. Its jitter is drawn freely and
    /// kept where the loader accepts it: where it would take a number out of its range (the
    /// least attack, made shorter) the sound keeps its slots only if a noise tells them apart.
    fn sound()(
        layers in prop::collection::vec(staged(), 1..=5),
        (echo, reverb, lfe, pans, seed) in spaces(),
        variations in 1_u32..=8,
        gain in share(),
        jitter in prop::option::of((share(), share(), share())),
        id in "[a-z_]{1,12}",
        root in prop::option::of(0_u8..=127),
    ) -> Sound {
        let mut sound = Sound {
            gain: within(range::GAIN, gain),
            variations,
            jitter: jitter.map(|(pitch, time, filter)| Jitter {
                pitch: within(range::JITTER_SEMITONES, pitch),
                time: within(range::JITTER_TIME, time),
                filter: within(range::JITTER_SEMITONES, filter),
            }),
            echo,
            reverb,
            lfe,
            seed,
            root,
            ..Sound::new(&id, layers)
        };
        for (layer, pan) in sound.layers.iter_mut().zip(pans) {
            layer.pan = pan.unwrap_or(0.0);
        }
        // An echo's and a room's tails can be longer than a sound may be.
        if validate(&sound, &LIMITS).is_err() {
            sound.echo = None;
            sound.reverb = None;
        }
        if validate(&sound, &LIMITS).is_err() {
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
        prop::sample::select(vec![
            8000_u32, 11025, 22050, 44100, 48000, 96000, 192_000, 384_000, 768_000,
        ]),
        8000_u32..=768_000,
    ]
}

/// The mix's loudness numbers, over their ranges.
fn mix() -> impl Strategy<Value = Loudness> {
    (share(), share(), share(), share(), share(), share()).prop_map(
        |(reference, ceiling, shortest, longest, trim, crossover)| {
            let shortest = within(loudness::range::WINDOW, shortest);
            Loudness {
                reference: within(loudness::range::REFERENCE, reference),
                ceiling: within(loudness::range::CEILING, ceiling),
                window: [
                    shortest,
                    shortest + longest * (loudness::range::WINDOW.max - shortest),
                ],
                trim: within(loudness::range::TRIM, trim),
                crossover: within(loudness::range::CROSSOVER, crossover),
            }
        },
    )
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
        prop_assert_eq!(validate(&sound, &LIMITS), Ok(()), "the generator's own fault");
        prop_assert_eq!(mix.validate(), Ok(()), "the generator's own fault");
        let slot = slot % sound.variations;
        let rendering = render(&sound, rate, slot, &mix).expect("an accepted sound renders");
        prop_assert_eq!(rendering.channels, if sound.stereo() { 2 } else { 1 });
        prop_assert_eq!(rendering.feed, sound.lfe.is_some());
        let frames = rendering.frames();
        prop_assert_eq!(rendering.samples.len(), frames * rendering.planes());

        // Its length is the slot's and the tail, to the sample: at most that for a sound with
        // an echo or a room, whose silent end is cut.
        let voice = Voice::slot(&sound, rate, slot).expect("an accepted sound");
        if sound.spaced() {
            prop_assert!(frames <= voice.samples());
        } else {
            prop_assert_eq!(frames, voice.samples());
            let seconds = frames as f64 / f64::from(rate);
            let wanted = voice.seconds() + TAIL;
            // (To a rounding: the length is a sum of products, and so is this check of it.)
            let over = seconds - wanted;
            prop_assert!(over > -1.0e-9 && over < 1.0 / f64::from(rate) + 1.0e-9, "{} s over", over);
        }
        if slot == 0 {
            prop_assert_eq!(voice.seconds(), sound.length());
        }

        // Every sample of every plane is finite, and none is a subnormal; the first and the
        // last of each are zero.
        for (index, &sample) in rendering.samples.iter().enumerate() {
            prop_assert!(sample.is_finite() && !sample.is_subnormal(), "{} at {}", sample, index);
        }
        for plane in 0..rendering.planes() {
            let plane = rendering.plane(plane);
            prop_assert_eq!(plane[0], 0.0);
            prop_assert_eq!(plane[frames - 1], 0.0);
        }

        // The peak of what is heard (each ear, the feed added) is at most the ceiling times
        // the sound's gain (to an f32's rounding).
        let heard = rendering.heard();
        let peak = heard
            .iter()
            .flatten()
            .fold(0.0_f64, |peak, &s| peak.max(f64::from(s).abs()));
        let ceiling = decibels_to_gain(mix.ceiling + sound.gain);
        prop_assert!(peak <= ceiling * (1.0 + 1.0e-6), "peak {} over {}", peak, ceiling);

        match rendering.loudness.lufs() {
            // Silence is silence, exactly: no NaN, no scale but zero.
            None => {
                prop_assert_eq!(rendering.scale, 0.0);
                prop_assert!(rendering.samples.iter().all(|&sample| sample == 0.0));
            }
            // What is heard sits at the reference and the sound's gain, or under them where
            // the ceiling held its peak.
            Some(was) => {
                prop_assert!(was.is_finite() && rendering.scale > 0.0);
                let window = mix.window_for(voice.seconds());
                let now = match heard.as_slice() {
                    [one] => momentary(one, rate, window),
                    [left, right] => momentary_stereo(left, right, rate, window),
                    _ => None,
                }
                .expect("it is heard");
                let aim = mix.reference + sound.gain;
                prop_assert!(now <= aim + 0.01, "{} LUFS over {}", now, aim);
                if peak < ceiling * 0.999 {
                    prop_assert!((now - aim).abs() < 0.01, "{} LUFS, not {}", now, aim);
                }
            }
        }

        // The same inputs give the same bits, made again the maker's way: the voice in blocks
        // and the finish in steps.
        let (steps, _) = stepped(&sound, rate, slot, &mix);
        prop_assert!(bits(&steps) == bits(&rendering), "the finish in steps differs");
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
        let whole = planes(&sound, rate, slot, &[usize::MAX]);
        let count = whole[0].len();

        // Finite, bounded, and no subnormal (§4.4): no stage can blow up or ring down through
        // the slow numbers. (A layer is at most a few times full scale after its filters at
        // full resonance; a drive never passes ±1. An echo and a room make more of it: their
        // bound is the space's.)
        let bound = LAYER_PEAK * sound.layers.len() as f32 * space_bound(&sound) as f32;
        for plane in &whole {
            for (index, &sample) in plane.iter().enumerate() {
                prop_assert!(
                    sample.is_finite() && sample.abs() < bound && !sample.is_subnormal(),
                    "{} at {}",
                    sample,
                    index
                );
            }
            prop_assert_eq!(plane[0], 0.0);
            prop_assert_eq!(plane[count - 1], 0.0);
        }

        // The mean of each channel. The blocker's output adds up to what its integrator still
        // holds when the buffer ends, over twice its gain: at most the peak it was given,
        // times the blocker's time constant over the buffer's length. The tail's fade can take
        // at most the tail, at twice that peak, from the sum. Nothing for a long sound; for a
        // short one, what a short buffer can know of a mean.
        let mut bare = Voice::slot(&sound, rate, slot).expect("an accepted sound");
        let mut left = vec![0.0; count];
        let mut right = sound.stereo().then(|| vec![0.0; count]);
        bare.render_spaced(&mut left, right.as_deref_mut());
        let before = left
            .iter()
            .chain(right.iter().flatten())
            .fold(0.0_f64, |peak, &s| peak.max(f64::from(s).abs()));
        let gain = (core::f64::consts::PI * DC_HZ / f64::from(rate)).tan();
        let tail = (TAIL * f64::from(rate)).ceil() + 1.0;
        // (The band's top can make up to 3.5 times a peak of what it is given.)
        let share = 3.5 * (1.0 / (2.0 * gain * count as f64) + 2.0 * tail / count as f64);
        for plane in &whole[..if sound.stereo() { 2 } else { 1 }] {
            let mean = plane.iter().map(|&s| f64::from(s)).sum::<f64>() / count as f64;
            prop_assert!(
                mean.abs() <= before * (share + 1.0e-6),
                "mean {} of a peak of {} before the blocker, in {} samples", mean, before, count
            );
        }

        // However the rendering is cut into blocks, the samples are the same in every plane,
        // and past its end a voice is silent.
        let blocks = planes(&sound, rate, slot, &cuts);
        for (blocks, whole) in blocks.iter().zip(&whole) {
            prop_assert!(blocks[count..].iter().all(|&sample| sample == 0.0));
            prop_assert_eq!(hash(&blocks[..count]), hash(whole));
        }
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
            _ => sound.jitter = Some(Jitter { pitch: 0.0, time: factor, filter: 0.0 }),
        }
        // And up to nine layers: a voice holds eight.
        let first = sound.layers[0].clone();
        sound.layers.extend(core::iter::repeat_n(first, extra));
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

/// Every plane of a voice's rendering (with the mix's crossover for a feed), made in blocks
/// of the `cuts`' sizes in turn, past its end by up to a block.
fn planes(sound: &Sound, rate: u32, slot: u32, cuts: &[usize]) -> Vec<Vec<f32>> {
    let mut voice = Voice::slot(sound, rate, slot)
        .and_then(|voice| voice.fed(Loudness::DEFAULT.crossover))
        .expect("an accepted sound");
    let mut planes = vec![Vec::new(); voice.channels() + usize::from(voice.has_feed())];
    let mut cut = cuts.iter().cycle();
    while !voice.finished() {
        let size = (*cut.next().expect("a cycle")).min(voice.samples());
        let mut blocks = vec![vec![1.0_f32; size]; planes.len()];
        let (left, rest) = blocks.split_at_mut(1);
        let (right, feed) = if voice.channels() == 2 {
            let (right, feed) = rest.split_at_mut(1);
            (Some(right[0].as_mut_slice()), feed)
        } else {
            (None, rest)
        };
        voice.render_planes(&mut left[0], right, feed.first_mut().map(Vec::as_mut_slice));
        for (plane, block) in planes.iter_mut().zip(&blocks) {
            plane.extend_from_slice(block);
        }
    }
    planes
}

/// How many times the layers' peak a sound's echo and room can make, at most: an echo's
/// repeats add up to `mix / (1 - feedback)` in an ear (times √2 when spread); a room's six
/// combs each to their input over `1 - feedback` (the largest feedback is the shortest
/// comb's), three all-passes of gain ½ each to twice what they are given, and a wide room's
/// two shares to twice.
fn space_bound(sound: &Sound) -> f64 {
    let echo = sound.echo.map_or(1.0, |echo| {
        1.0 + core::f64::consts::SQRT_2 * echo.mix / (1.0 - echo.feedback)
    });
    let room = sound.reverb.map_or(1.0, |reverb| {
        let shortest = 0.025 * reverb.size;
        let feedback = 10.0_f64.powf(-3.0 * shortest / reverb.decay);
        1.0 + 2.0 * reverb.mix / 6.0_f64.sqrt() * 6.0 / (1.0 - feedback) * 8.0
    });
    echo * room
}

/// A vowel's formants.
const FORMS: crate::Formants = [
    [800.0, 0.0, 80.0],
    [1150.0, -4.0, 90.0],
    [2800.0, -20.0, 120.0],
    [3500.0, -36.0, 130.0],
    [4950.0, -60.0, 140.0],
];

/// What [`sound`] leaves out, drawn freely onto a sound's first layer: a section's copies, a
/// pluck, a singer, a brightness, a scoop, a breath with its q and onset, a formant, and a partial. The
/// list codec carries numbers; it does not check them.
fn extras() -> impl Strategy<Value = (u32, [bool; 7], [f64; 18])> {
    (
        any::<u32>(),
        prop::array::uniform7(any::<bool>()),
        prop::array::uniform18(-1.0e6_f64..1.0e6),
    )
}

fn with_extras(mut sound: Sound, (voices, on, x): (u32, [bool; 7], [f64; 18])) -> Sound {
    let layer = &mut sound.layers[0];
    layer.bright = on[0].then_some(x[0]);
    layer.scoop = on[1].then_some(Scoop {
        semitones: x[1],
        over: x[2],
    });
    layer.breath = on[2].then_some(Breath {
        level: x[3],
        centre: x[4],
        q: on[3].then_some(x[5]),
        onset: on[3].then_some(Onset {
            level: x[6],
            fall: x[7],
        }),
    });
    layer.formants[0] = on[4].then_some(Formant {
        freq: x[8],
        gain: x[9],
        q: x[10],
    });
    if on[5] {
        layer.partials.push(Partial {
            ratio: x[11],
            level: x[12],
            attack: x[13],
            decay: on[6].then_some(x[14]),
        });
        layer.pluck = Some(Pluck {
            ring: x[0],
            damp: x[1],
            bright: x[2],
            lowest: x[3],
        });
    }
    layer.singer = on[5].then_some(Box::new(Singer {
        part: Part::Alto,
        vowel: Vowel::Ooh,
        formants: Some(FORMS),
        ring: x[4],
        top: x[13],
        mouth: x[5],
        tuning: x[6],
        late: x[7],
        swell: x[8],
        waver: x[9],
        size: x[12],
        width: 1.0 + x[5],
        partial: x[10],
        vowels: vec![Say {
            at: x[4].abs(),
            vowel: Vowel::Eh,
            over: x[7] + 0.05,
            formants: Some(FORMS),
        }],
        life: Life {
            level: x[10],
            jitter: 0.1 * x[5],
            ..Life::STILL
        },
        growl: Growl {
            depth: x[11],
            ..Growl::NONE
        },
        ..Singer::new(Part::Alto, Vowel::Ooh)
    }));
    layer.unison = on[6].then_some(Unison {
        voices,
        detune: x[15],
        spread: x[16],
        phase: x[17],
    });
    sound
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// The list codec ([`bank`]) gives back every sound it was given, field for field.
    #[test]
    fn a_list_of_sounds_round_trips(
        sounds in prop::collection::vec((sound(), extras()), 0..4),
    ) {
        let sounds: Vec<Sound> = sounds.into_iter().map(|(s, e)| with_extras(s, e)).collect();
        let bytes = bank::write(&sounds);
        prop_assert_eq!(bank::read(&bytes), Ok(sounds));
    }

    /// Every cut of a list's bytes is refused, and any bytes at all, damaged or drawn, are
    /// read or refused without a panic.
    #[test]
    fn damaged_lists_are_refused(
        sounds in prop::collection::vec(sound(), 1..3),
        cut in any::<prop::sample::Index>(),
        noise in prop::collection::vec(any::<u8>(), 0..256),
        at in any::<prop::sample::Index>(),
    ) {
        let bytes = bank::write(&sounds);
        let cut = cut.index(bytes.len());
        prop_assert!(bank::read(&bytes[..cut]).is_err(), "cut at {}", cut);
        let _ = bank::read(&noise);
        let mut damaged = bytes;
        let at = at.index(damaged.len());
        for (byte, n) in damaged[at..].iter_mut().zip(&noise) {
            *byte ^= n;
        }
        let _ = bank::read(&damaged);
    }
}

/// A case of `a_voice_keeps_its_promises` that wrote subnormals, kept by hand: a quiet low sine
/// through a low-pass at its floor, hard right, at an odd rate.
#[test]
fn a_quiet_low_pass_rings_down_with_no_subnormal() {
    let mut layer = Layer::new(Wave::Sine);
    layer.freq = Some(Move::fixed(81.0));
    layer.attack = 0.0005;
    layer.hold = 0.0;
    layer.decay = 0.002;
    layer.level = -40.0;
    layer.lowpass = Some(Move::fixed(20.0));
    layer.pan = 1.0;
    let sound = Sound {
        gain: -24.0,
        ..Sound::new("a", vec![layer])
    };
    assert_eq!(validate(&sound, &LIMITS), Ok(()));
    for plane in planes(&sound, 425_923, 0, &[1]) {
        assert!(plane.iter().all(|s| s.is_finite() && !s.is_subnormal()));
    }
}
