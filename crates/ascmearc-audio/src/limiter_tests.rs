//! The limiter's promises (`limiter.rs`), each as a test: the ceiling holds for any input,
//! nothing under it is touched, the look-ahead, the attack, and the release are what they are
//! defined to be, and it lets go.

use super::limiter::{LOOKAHEAD_MAX, Limits};
/// The tests' limiter is a stereo one; the mixer's has three channels, which change nothing
/// but the peak a frame's gain is measured on (`the_largest_of_any_count_of_channels_sets_the_gain`).
type Limiter = super::limiter::Limiter<2>;
use proptest::prelude::*;

const RATE: u32 = 48000;
/// −1 dBFS.
const CEILING: f32 = 0.891_250_9;

/// The design's numbers at 48 kHz: 1.5 ms ahead, 80 ms to let go.
fn limits() -> Limits {
    Limits {
        ceiling: CEILING,
        lookahead: 72,
        release: 3840,
    }
}

fn run(limiter: &mut Limiter, input: &[[f32; 2]]) -> Vec<[f32; 2]> {
    input.iter().map(|&frame| limiter.frame(frame)).collect()
}

/// A stereo signal that moves, peaking at `peak`.
fn signal(frames: usize, peak: f32) -> Vec<[f32; 2]> {
    (0..frames)
        .map(|frame| {
            let phase = frame as f32 * 0.05;
            [peak * phase.sin(), peak * 0.7 * (phase * 1.3).cos()]
        })
        .collect()
}

fn bits(frames: &[[f32; 2]]) -> Vec<[u32; 2]> {
    frames.iter().map(|frame| frame.map(f32::to_bits)).collect()
}

#[test]
fn a_signal_under_the_ceiling_comes_out_bit_for_bit_a_lookahead_later() {
    let mut limiter = Limiter::new(RATE, limits());
    // Right up to the ceiling, and on it.
    let mut input = signal(5000, CEILING);
    input[100] = [CEILING, -CEILING];
    let output = run(&mut limiter, &input);
    assert!(output[..72].iter().all(|frame| *frame == [0.0; 2]));
    assert_eq!(bits(&output[72..]), bits(&input[..5000 - 72]));
    assert_eq!(limiter.gain(), 1.0);
}

#[test]
fn the_gain_is_down_exactly_when_the_peak_comes_out_and_not_before_it_comes_in() {
    let mut limiter = Limiter::new(RATE, limits());
    // Silence, then one frame at twice the ceiling.
    for _ in 0..500 {
        limiter.frame([0.0; 2]);
        assert_eq!(limiter.gain(), 1.0);
    }
    let mut gains = Vec::new();
    let mut outputs = Vec::new();
    outputs.push(limiter.frame([2.0 * CEILING, 0.0]));
    gains.push(limiter.gain());
    for _ in 0..72 {
        outputs.push(limiter.frame([0.0; 2]));
        gains.push(limiter.gain());
    }
    // The attack is a straight line over the look-ahead: one part in 73 of the reduction a
    // frame, from the frame the peak comes in.
    for (frame, gain) in gains.iter().enumerate() {
        let line = 1.0 - 0.5 * (frame + 1) as f64 / 73.0;
        assert!(
            (gain - line).abs() < 1e-8,
            "frame {frame}: {gain}, not {line}"
        );
    }
    // It comes out 72 frames later, at the ceiling: not over it, and under it by no more
    // than the rounding of the gain (one part in 2³⁰).
    assert!(outputs[..72].iter().all(|frame| *frame == [0.0; 2]));
    let peak = outputs[72][0];
    assert!(peak <= CEILING, "{peak}");
    assert!(peak > CEILING * (1.0 - 1e-6), "{peak}");
}

#[test]
fn it_lets_go_over_the_release_and_then_passes_bits_again() {
    let mut limiter = Limiter::new(RATE, limits());
    // Far over the ceiling, so the reduction is nearly the full scale.
    let loud = vec![[100.0, -100.0]; 300];
    let output = run(&mut limiter, &loud);
    assert!(
        output
            .iter()
            .flatten()
            .all(|sample| sample.abs() <= CEILING)
    );
    assert!(limiter.gain() < 0.01);

    let quiet = signal(8000, 0.5);
    let output = run(&mut limiter, &quiet);
    // While it lets go the gain only rises, and no faster than the full scale over the
    // release (the attack's mean can not steepen it).
    let mut check = Limiter::new(RATE, limits());
    run(&mut check, &loud);
    let mut last = check.gain();
    let mut back = None;
    for (frame, &input) in quiet.iter().enumerate() {
        check.frame(input);
        let gain = check.gain();
        assert!(gain >= last, "frame {frame}: {last} then {gain}");
        assert!(
            gain - last <= 1.0 / 3840.0 + 1e-9,
            "frame {frame}: {last} then {gain}"
        );
        last = gain;
        if gain == 1.0 && back.is_none() {
            back = Some(frame);
        }
    }
    // Back at exactly 1 within the look-ahead (the last loud frame leaving), the release,
    // and the look-ahead again (the mean).
    let back = back.expect("it lets go");
    assert!(back <= 72 + 3840 + 72, "{back}");
    assert!(back >= 3840 - 72, "{back}");
    // And from there every sample is the input's, to the bit.
    assert_eq!(bits(&output[back + 72..]), bits(&quiet[back..8000 - 72]));
}

#[test]
fn a_steady_overload_is_held_at_the_ceiling() {
    let mut limiter = Limiter::new(RATE, limits());
    let output = run(&mut limiter, &vec![[3.0, -1.0]; 2000]);
    for frame in &output[72..] {
        assert!(
            frame[0] <= CEILING && frame[0] > CEILING * (1.0 - 1e-6),
            "{frame:?}"
        );
        // Both channels by the same gain: the picture between the ears does not move.
        assert!((frame[1] / frame[0] + 1.0 / 3.0).abs() < 1e-6, "{frame:?}");
    }
}

/// The mixer's limiter has three channels (the ears and the feed): a peak in any one lowers
/// every one by the same gain, and a frame of two channels and a zero is the stereo frame.
#[test]
fn the_largest_of_any_count_of_channels_sets_the_gain() {
    let mut three = super::limiter::Limiter::<3>::new(RATE, limits());
    let mut two = Limiter::new(RATE, limits());
    let input = signal(400, 3.0);
    for (frame, &[left, right]) in input.iter().enumerate() {
        let out = three.frame([left, right, 0.0]);
        let [a, b] = two.frame([left, right]);
        assert_eq!(
            out.map(f32::to_bits),
            [a, b, 0.0].map(f32::to_bits),
            "{frame}"
        );
    }
    let mut three = super::limiter::Limiter::<3>::new(RATE, limits());
    for _ in 0..200 {
        three.frame([0.5, -0.5, 2.0]);
    }
    let [left, right, feed] = three.frame([0.5, -0.5, 2.0]);
    assert!(feed <= CEILING && feed > CEILING * 0.999, "{feed}");
    assert_eq!(left, -right);
    assert!((left / 0.5 - feed / 2.0).abs() < 1e-6, "{left} {feed}");
}

#[test]
fn with_no_lookahead_it_is_there_at_once() {
    let mut limiter = Limiter::new(
        RATE,
        Limits {
            lookahead: 0,
            ..limits()
        },
    );
    assert_eq!(limiter.frame([0.5, 0.25]), [0.5, 0.25]);
    let out = limiter.frame([8.0, 0.0]);
    assert!(out[0] <= CEILING && out[0] > CEILING * (1.0 - 1e-6));
}

#[test]
fn numbers_out_of_range_are_held_within_it() {
    let room = (LOOKAHEAD_MAX * RATE as f32) as u32;
    let limiter = Limiter::new(
        RATE,
        Limits {
            ceiling: 4.0,
            lookahead: 1_000_000,
            release: 0,
        },
    );
    let held = limiter.limits();
    assert_eq!(held.ceiling, 1.0);
    assert_eq!(held.lookahead, room);
    assert_eq!(held.release, 1);
    for ceiling in [0.0, -0.5, f32::NAN, f32::INFINITY] {
        let limiter = Limiter::new(
            RATE,
            Limits {
                ceiling,
                ..limits()
            },
        );
        assert_eq!(limiter.limits().ceiling, 1.0);
    }
}

#[test]
fn the_same_numbers_again_change_nothing_and_new_ones_start_from_silence() {
    let input = signal(600, 3.0);
    let mut plain = Limiter::new(RATE, limits());
    let mut reset = Limiter::new(RATE, limits());
    let expected = run(&mut plain, &input);
    let mut output = run(&mut reset, &input[..300]);
    reset.set(limits());
    output.extend(run(&mut reset, &input[300..]));
    assert_eq!(bits(&output), bits(&expected));

    reset.set(Limits {
        ceiling: 0.5,
        ..limits()
    });
    assert_eq!(reset.gain(), 1.0);
    // What it held is gone: nothing measured against the old ceiling comes out under the new.
    let output = run(&mut reset, &vec![[0.25, 0.25]; 200]);
    assert!(output[..72].iter().all(|frame| *frame == [0.0; 2]));
    assert!(output[72..].iter().all(|frame| *frame == [0.25; 2]));
}

/// The four steps of `limiter.rs` the slow way, with no ring and no running sum: the gain the
/// limiter has after each frame of `input`, in parts of 2³⁰.
fn slow_gains(input: &[[f32; 2]], limits: Limits) -> Vec<u64> {
    let one = 1_u64 << 30;
    let look = limits.lookahead as usize;
    let rise = one.div_ceil(u64::from(limits.release));
    let need: Vec<u64> = input
        .iter()
        .map(|frame| {
            let peak = frame[0].abs().max(frame[1].abs());
            if peak <= limits.ceiling {
                one
            } else {
                (f64::from(limits.ceiling) / f64::from(peak) * one as f64) as u64
            }
        })
        .collect();
    let mut released = Vec::new();
    let mut last = one;
    for frame in 0..input.len() {
        let least = need[frame.saturating_sub(look)..=frame]
            .iter()
            .min()
            .expect("a window");
        last = (*least).min(last + rise);
        released.push(last);
    }
    (0..input.len())
        .map(|frame| {
            // Before the first frame every gain was 1.
            let missing = (look + 1).saturating_sub(frame + 1) as u64;
            let sum: u64 = released[frame.saturating_sub(look)..=frame].iter().sum();
            sum + missing * one
        })
        .collect()
}

/// Any sample at all: the ordinary, the huge, the tiny, and what is no number.
fn sample() -> impl Strategy<Value = f32> {
    prop_oneof![
        6 => -2.0f32..2.0,
        2 => -0.5f32..0.5,
        1 => any::<f32>(),
        1 => prop::sample::select(vec![
            f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX, f32::MIN, f32::MIN_POSITIVE,
            0.0, -0.0, 1.0, -1.0,
        ]),
    ]
}

fn any_limits() -> impl Strategy<Value = Limits> {
    (0.01f32..=1.0, 0u32..=480, 1u32..=6000).prop_map(|(ceiling, lookahead, release)| Limits {
        ceiling,
        lookahead,
        release,
    })
}

proptest! {
    /// Whatever goes in, with whatever numbers: nothing comes out over the ceiling, nothing
    /// that is not a number, and the limiter ends up passing bits again.
    #[test]
    fn nothing_passes_the_ceiling_and_it_recovers(
        input in prop::collection::vec([sample(), sample()], 1..600),
        limits in any_limits(),
    ) {
        let mut limiter = Limiter::new(RATE, limits);
        for &frame in &input {
            let out = limiter.frame(frame);
            for sample in out {
                prop_assert!(sample.is_finite());
                prop_assert!(sample.abs() <= limits.ceiling, "{} over {}", sample, limits.ceiling);
            }
            prop_assert!((0.0..=1.0).contains(&limiter.gain()));
        }
        // Silence for the look-ahead, the release, and the look-ahead again: it has let go.
        let settle = limits.lookahead * 2 + limits.release + 1;
        for _ in 0..settle {
            let out = limiter.frame([0.0; 2]);
            prop_assert!(out.iter().all(|sample| sample.abs() <= limits.ceiling));
        }
        prop_assert_eq!(limiter.gain(), 1.0);
        let quiet = [limits.ceiling, -limits.ceiling * 0.5];
        for _ in 0..=limits.lookahead {
            limiter.frame(quiet);
        }
        prop_assert_eq!(limiter.frame(quiet).map(f32::to_bits), quiet.map(f32::to_bits));
    }

    /// The gain is the definition's, frame for frame: the ring and the running sum compute
    /// the four steps and nothing else.
    #[test]
    fn the_gain_is_the_definitions(
        input in prop::collection::vec([-4.0f32..4.0, -4.0f32..4.0], 1..400),
        limits in any_limits(),
    ) {
        let mut limiter = Limiter::new(RATE, limits);
        let expected = slow_gains(&input, limits);
        let full = (u64::from(limits.lookahead) + 1) << 30;
        for (frame, &sum) in input.iter().zip(&expected) {
            limiter.frame(*frame);
            prop_assert_eq!(limiter.gain(), sum as f64 / full as f64);
        }
    }

    /// The gain never jumps: at most one part in `lookahead + 1` of the full scale a frame.
    #[test]
    fn the_gain_moves_in_lines(
        input in prop::collection::vec([-8.0f32..8.0, -8.0f32..8.0], 1..400),
        limits in any_limits(),
    ) {
        let mut limiter = Limiter::new(RATE, limits);
        let mut last = 1.0;
        for &frame in &input {
            limiter.frame(frame);
            let gain = limiter.gain();
            prop_assert!((gain - last).abs() <= 1.0 / f64::from(limits.lookahead + 1) + 1e-12);
            last = gain;
        }
    }

    /// A signal within the ceiling is never touched, whatever the numbers.
    #[test]
    fn under_the_ceiling_is_bit_for_bit(
        input in prop::collection::vec([-1.0f32..=1.0, -1.0f32..=1.0], 1..400),
        limits in any_limits(),
    ) {
        let mut limiter = Limiter::new(RATE, limits);
        let scaled: Vec<[f32; 2]> = input.iter()
            .map(|frame| frame.map(|sample| (sample * limits.ceiling).clamp(-limits.ceiling, limits.ceiling)))
            .collect();
        let look = limits.lookahead as usize;
        let output = run(&mut limiter, &scaled);
        for (frame, out) in output.iter().enumerate().skip(look) {
            prop_assert_eq!(out.map(f32::to_bits), scaled[frame - look].map(f32::to_bits));
        }
    }
}
