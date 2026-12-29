//! A note voice against its definition (docs/design/music.md §9.2): the sound it is with its
//! `hold` set to the note's length; a moved pitch; a note let go early; a note started at an
//! age.

use crate::note::{NoteVoice, tail_samples, tail_us};
use crate::patch_tests::sine;
use crate::section::Vary;
use crate::sound::{Curve, Jump, Layer, Move, Sound, Vibrato, Wave};
use crate::voice::Voice;

/// `count` samples of a note of `patch` at its root.
fn note(patch: &Sound, rate: u32, length: u64, age: u64, count: usize) -> Vec<f64> {
    let mut voice = NoteVoice::new(patch, rate, 3, (length, age), &Vary::NONE, &mut []);
    (0..count).map(|_| voice.next(1.0, &mut [])).collect()
}

/// Two patches whose every layer is written with numbers that are whole samples at 48 kHz, so
/// the note's end and the sound's `attack + hold` are the same moment to the bit.
fn patches() -> Vec<Sound> {
    let mut sine = sine();
    sine.layers[0].attack = 0.003_906_25;
    sine.layers[0].decay = 0.0625;
    let mut buzz = sine.clone();
    buzz.layers = vec![
        Layer {
            freq: Some(Move::fixed(220.0)),
            duty: Some(Move::fixed(0.3)),
            jumps: vec![Jump {
                at: 0.0625,
                semitones: 7.0,
            }],
            vibrato: Some(Vibrato {
                depth: 0.25,
                rate: 6.0,
                after: 0.03125,
            }),
            attack: 0.0625,
            decay: 0.125,
            curve: Curve::Linear,
            lowpass: Some(Move::over(6000.0, 900.0, 0.25)),
            resonance: Some(2.0),
            ..Layer::new(Wave::Pulse)
        },
        Layer {
            at: 0.015625,
            attack: 0.003_906_25,
            level: -12.0,
            decay: 0.25,
            highpass: Some(Move::fixed(2000.0)),
            ..Layer::new(Wave::White)
        },
    ];
    vec![sine, buzz]
}

#[test]
fn a_tail_in_microseconds_is_its_seconds_rounded_up() {
    let [sine, buzz] = <[Sound; 2]>::try_from(patches()).expect("two patches");
    // 0.0625 s of decay and the 5 ms: exact in microseconds, or one over its float.
    assert!(
        (67_500..=67_501).contains(&tail_us(&sine)),
        "{}",
        tail_us(&sine)
    );
    // The longest layer's decay, 0.25 s.
    assert!(
        (255_000..=255_001).contains(&tail_us(&buzz)),
        "{}",
        tail_us(&buzz)
    );
    let mut odd = sine.clone();
    odd.layers[0].decay = 0.1234567;
    // 128.4567 ms rounds up to 128 457 µs.
    assert_eq!(tail_us(&odd), 128_457);
}

#[test]
fn a_note_is_its_sound_held_for_the_notes_length() {
    for patch in patches() {
        for rate in [44100, 48000, 96000] {
            // The note's length as the sound's `attack + hold`, a whole number of samples.
            let seconds = 0.25;
            let length = (seconds * f64::from(rate)) as u64;
            let mut sound = patch.clone();
            for layer in &mut sound.layers {
                layer.hold = seconds - layer.at - layer.attack;
            }
            let mut voice = Voice::new(&sound, rate, 3).expect("the sound is accepted");
            let mut written = vec![0.0_f32; voice.samples()];
            voice.render(&mut written);
            let played = note(&patch, rate, length, 0, written.len() + 10);
            // The sound's own tail and the note's agree to a sample (they are rounded apart).
            let span = length + tail_samples(&patch, f64::from(rate));
            assert!(
                span.abs_diff(written.len() as u64) <= 1,
                "{}",
                patch.layers.len()
            );
            let peak = f64::from(written.iter().fold(0.0_f32, |peak, x| peak.max(x.abs())));
            // Up to the tail's fade, which the two place a sample apart at most.
            let faded = (sound.length() * f64::from(rate)) as usize;
            for (index, (&a, &b)) in written.iter().zip(&played).enumerate() {
                // A sound adds its layers as `f32`; a note keeps `f64` to the end.
                let within = if index < faded { 2e-6 } else { 1e-4 };
                assert!(
                    (f64::from(a) - b).abs() <= within * peak,
                    "{rate} Hz, sample {index}: {a} and {b}"
                );
            }
            assert!(played[span as usize..].iter().all(|&x| x == 0.0));
            assert_eq!(played[0], 0.0);
            assert_eq!(
                played[span as usize - 1],
                0.0,
                "the last sample of its life"
            );
        }
    }
}

#[test]
fn a_moved_pitch_and_a_filter_run_for_the_notes_length() {
    // A sweep with no `over` runs for the note, not for the patch's `hold`: the same sweep,
    // with `over` written as the note's length, is the same note.
    let mut patch = sine();
    patch.layers[0].freq = Some(Move::new(440.0, 880.0));
    patch.layers[0].lowpass = Some(Move::new(8000.0, 500.0));
    let mut written = patch.clone();
    written.layers[0].freq = Some(Move::over(440.0, 880.0, 0.5));
    written.layers[0].lowpass = Some(Move::over(8000.0, 500.0, 0.5));
    let a = note(&patch, 48000, 24000, 0, 30000);
    let b = note(&written, 48000, 24000, 0, 30000);
    assert_eq!(a, b);
}

#[test]
fn a_short_note_falls_from_where_its_rise_reached() {
    let mut patch = sine();
    patch.layers[0].attack = 0.01;
    patch.layers[0].decay = 0.02;
    patch.layers[0].curve = Curve::Linear;
    patch.layers[0].freq = Some(Move::fixed(3000.0));
    // A note of a quarter of the attack: its peak is about a quarter of a full note's.
    let rate = 48000;
    let short = note(&patch, rate, 120, 0, 2000);
    let full = note(&patch, rate, 4800, 0, 4800);
    let peak = |samples: &[f64]| samples.iter().fold(0.0_f64, |peak, x| peak.max(x.abs()));
    let share = peak(&short) / peak(&full[2400..]);
    assert!((0.2..0.3).contains(&share), "{share}");
}

/// A hammer's click is over after its own length: a longer note does not hold it, a shorter one or one let go does not
/// cut it, and with nothing else in it the note is then silent.
#[test]
fn a_struck_layer_falls_by_itself_however_long_the_note() {
    let mut patch = sine();
    let own = 0.0625;
    patch.layers = vec![Layer {
        attack: 0.0005,
        hold: 0.03125,
        decay: own - 0.03125 - 0.0005,
        struck: true,
        lowpass: Some(Move::new(9000.0, 3000.0)),
        ..Layer::new(Wave::White)
    }];
    let rate = 48000;
    let end = (own * f64::from(rate)) as usize;
    let long = note(&patch, rate, 48000, 0, 60_000);
    let peak = |samples: &[f64]| samples.iter().fold(0.0_f64, |peak, x| peak.max(x.abs()));
    assert!(peak(&long[..end / 2]) > 0.1);
    // What the filters still ring by is far under it.
    let after = peak(&long[end + 480..]);
    assert!(after < 1e-3, "{after}");
    let short = note(&patch, rate, 480, 0, 60_000);
    assert_eq!(short[..end], long[..end]);
    let mut released = NoteVoice::new(&patch, rate, 3, (48000, 0), &Vary::NONE, &mut []);
    for (index, sample) in long[..end].iter().enumerate() {
        if index == 480 {
            released.release();
        }
        assert_eq!(released.next(1.0, &mut []), *sample, "sample {index}");
    }
}

#[test]
fn a_released_note_falls_from_now() {
    let patch = sine();
    let rate = 48000;
    let mut voice = NoteVoice::new(&patch, rate, 3, (48000, 0), &Vary::NONE, &mut []);
    for _ in 0..4800 {
        voice.next(1.0, &mut []);
    }
    voice.release();
    let tail = tail_samples(&patch, f64::from(rate));
    let mut count = 0;
    while !voice.finished() {
        voice.next(1.0, &mut []);
        count += 1;
    }
    assert_eq!(count, tail);
    // The same as a note 4800 samples long.
    let mut released = NoteVoice::new(&patch, rate, 3, (48000, 0), &Vary::NONE, &mut []);
    let mut short = NoteVoice::new(&patch, rate, 3, (4800, 0), &Vary::NONE, &mut []);
    for index in 0..4800 + tail {
        if index == 4800 {
            released.release();
        }
        let (a, b) = (released.next(1.0, &mut []), short.next(1.0, &mut []));
        assert!((a - b).abs() < 1e-12, "sample {index}: {a} and {b}");
    }
}

#[test]
fn a_note_started_at_an_age_is_the_uninterrupted_note_from_there() {
    // A steady pitch: the phase is the one it would have had, so once the DC blocker has
    // settled from rest, the samples are the uninterrupted note's.
    let mut patch = sine();
    patch.layers[0].decay = 0.25;
    let rate = 48000;
    let (length, age) = (240_000, 100_000);
    let whole = note(&patch, rate, length, 0, 260_000);
    let resumed = note(&patch, rate, length, age, 260_000 - age as usize);
    let settled = 9600;
    for index in settled..resumed.len() {
        let (a, b) = (whole[age as usize + index], resumed[index]);
        assert!((a - b).abs() < 1e-3, "sample {index}: {a} and {b}");
    }
    // Its envelope is where the note's is: in its fall too.
    let late = note(&patch, rate, length, 241_000, 3000);
    let rms = |samples: &[f64]| {
        (samples.iter().map(|x| x * x).sum::<f64>() / samples.len() as f64).sqrt()
    };
    let level = rms(&late[1440..1920]) / rms(&whole[242_440..242_920]);
    assert!((level - 1.0).abs() < 0.01, "{level}");
    // A note started past its life makes nothing.
    let mut over = NoteVoice::new(&patch, rate, 3, (100, 100_000), &Vary::NONE, &mut []);
    assert!(over.finished());
    assert_eq!(over.next(1.0, &mut []), 0.0);
}
