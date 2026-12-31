//! The placer (`place.rs`): neutral touches nothing, the balance is the pan law's and glides,
//! the muffle is the muffled voice's low-pass and moves without a jump, and taken away it lets
//! the filter go.

use crate::place::{GLIDE, Placer};
use core::f64::consts::PI;

const RATE: u32 = 48_000;

/// `frames` of a sine at `freq` Hz in both ears, interleaved, from frame `from`.
fn sine(freq: f64, from: usize, frames: usize) -> Vec<f32> {
    (from..from + frames)
        .flat_map(|n| {
            let x = (libm::sin(2.0 * PI * freq * n as f64 / f64::from(RATE)) * 0.5) as f32;
            [x, x]
        })
        .collect()
}

/// Each ear's mean power over `out`.
fn power(out: &[f32]) -> [f64; 2] {
    let frames = (out.len() / 2) as f64;
    let mut sums = [0.0; 2];
    for frame in out.as_chunks::<2>().0 {
        for ear in 0..2 {
            sums[ear] += f64::from(frame[ear]) * f64::from(frame[ear]);
        }
    }
    sums.map(|s| s / frames)
}

/// `frames` of `freq` through `placer`, after it has settled for half a second.
fn settled(placer: &mut Placer, freq: f64, frames: usize) -> Vec<f32> {
    let mut warm = sine(freq, 0, RATE as usize / 2);
    placer.process(&mut warm);
    let mut out = sine(freq, RATE as usize / 2, frames);
    placer.process(&mut out);
    out
}

#[test]
fn a_neutral_placer_touches_no_sample() {
    let mut placer = Placer::new(RATE);
    assert!(placer.neutral());
    let input = sine(997.0, 0, 4096);
    let mut out = input.clone();
    placer.process(&mut out);
    assert_eq!(out, input);
    // Asked for the middle and no muffle, it stays so.
    placer.pan(0.0);
    placer.muffle(0.0);
    assert!(placer.neutral());
}

#[test]
fn the_balance_is_the_pan_law_and_glides() {
    let mut placer = Placer::new(RATE);
    placer.process(&mut [0.0; 2]);
    placer.pan(-1.0);
    // The first frame has moved a step only.
    let mut first = sine(440.0, 0, 1);
    let before = first.clone();
    placer.process(&mut first);
    assert!((first[0] - before[0]).abs() < 1e-3, "no jump");
    let out = settled(&mut placer, 440.0, 4800);
    let [l, r] = power(&out);
    // Hard left: the right ear silent, the left twice the power (√2 in gain).
    assert!(r < 1e-12, "{r}");
    let plain = power(&sine(440.0, 0, 4800))[0];
    assert!((l / plain - 2.0).abs() < 0.01, "{l} against {plain}");
    // Settled within the glide.
    let mut placer = Placer::new(RATE);
    placer.process(&mut [0.0; 2]);
    placer.pan(1.0);
    let mut out = sine(440.0, 0, (2.0 * GLIDE * f64::from(RATE)) as usize + 1);
    placer.process(&mut out);
    let last = out.len() - 2;
    assert_eq!(out[last], 0.0, "the left ear has arrived at silence");
}

#[test]
fn the_muffle_is_a_low_pass_at_its_corner() {
    let mut placer = Placer::new(RATE);
    placer.muffle(1200.0);
    let low = power(&settled(&mut placer, 200.0, 9600))[0];
    let high = power(&settled(&mut placer, 8000.0, 9600))[0];
    let plain = power(&sine(200.0, 0, 9600))[0];
    // Two poles at 1 200 Hz: 200 Hz passes, 8 kHz is down about 33 dB.
    assert!((low / plain - 1.0).abs() < 0.02, "{low} against {plain}");
    let db = 10.0 * libm::log10(high / plain);
    assert!((-36.0..-30.0).contains(&db), "{db} dB");
}

#[test]
fn the_muffle_moves_without_a_jump_and_lets_go() {
    let mut placer = Placer::new(RATE);
    placer.muffle(1200.0);
    let mut out = sine(3000.0, 0, RATE as usize / 4);
    placer.process(&mut out);
    // Each sample within what a 3 kHz sine of 0.5 moves in one, plus the filter's ring.
    let most = out
        .as_chunks::<2>()
        .0
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs())
        .fold(0.0_f32, f32::max);
    assert!(most < 0.25, "{most}");
    assert!(out.iter().all(|x| x.is_finite()));
    // Taken away, the corner climbs to the top and the filter is let go.
    placer.muffle(0.0);
    let mut out = sine(3000.0, 0, RATE as usize / 10);
    placer.process(&mut out);
    assert!(placer.neutral());
    let input = sine(3000.0, 0, 64);
    let mut out = input.clone();
    placer.process(&mut out);
    assert_eq!(out, input);
}

#[test]
fn a_number_that_is_not_finite_is_neutral() {
    let mut placer = Placer::new(RATE);
    placer.pan(f64::NAN);
    placer.muffle(f64::INFINITY);
    assert!(placer.neutral());
    // Out of range: held to it.
    placer.muffle(5.0);
    let out = settled(&mut placer, 1000.0, 4800);
    assert!(out.iter().all(|x| x.is_finite()));
}

#[test]
fn with_a_halls_rears_only_the_front_is_placed_and_neutral_touches_nothing() {
    // Four samples a frame (a piece with a hall): the front is placed as two-wide
    // frames are, to the bit, and the rears are left as they are.
    let front = sine(440.0, 0, 4800);
    let wide: Vec<f32> = (front.as_chunks::<2>().0.iter())
        .enumerate()
        .flat_map(|(n, &[l, r])| [l, r, n as f32 * 1e-4, -(n as f32) * 1e-4])
        .collect();
    let mut neutral = wide.clone();
    Placer::new(RATE).process_frames(&mut neutral, 4);
    assert_eq!(neutral, wide);
    let placed = || {
        let mut placer = Placer::new(RATE);
        placer.pan(-0.6);
        placer.muffle(1200.0);
        placer
    };
    let mut two = front.clone();
    placed().process(&mut two);
    let mut four = wide.clone();
    placed().process_frames(&mut four, 4);
    for (n, (&[l, r], &[a, b, c, d])) in (two.as_chunks::<2>().0.iter())
        .zip(four.as_chunks::<4>().0)
        .enumerate()
    {
        assert_eq!(
            (l.to_bits(), r.to_bits()),
            (a.to_bits(), b.to_bits()),
            "{n}"
        );
        assert_eq!([c, d], [wide[4 * n + 2], wide[4 * n + 3]], "{n}");
    }
}

#[test]
fn the_level_is_a_gain_on_both_ears_beside_the_balance_and_glides() {
    let mut placer = Placer::new(RATE);
    placer.level(0.5);
    // There at once before the first frame, and gone to after it.
    let mut first = [1.0; 2];
    placer.process(&mut first);
    assert_eq!(first, [0.5; 2]);
    placer.level(0.0);
    let mut next = [1.0; 2];
    placer.process(&mut next);
    assert!(next[0] > 0.49 && next[0] < 0.5, "{next:?}");
    placer.level(0.5);
    let plain = power(&sine(440.0, RATE as usize / 2, 4800))[0];
    let [l, r] = power(&settled(&mut placer, 440.0, 4800));
    assert!(
        (l / plain - 0.25).abs() < 1e-3 && l == r,
        "{l} {r} against {plain}"
    );
    placer.pan(1.0);
    let [l, r] = power(&settled(&mut placer, 440.0, 4800));
    assert!(l < 1e-12 && (r / plain - 0.5).abs() < 1e-3, "{l} {r}");
    placer.level(0.0);
    assert_eq!(power(&settled(&mut placer, 440.0, 4800)), [0.0; 2]);
    placer.pan(0.0);
    placer.level(f64::NAN);
    settled(&mut placer, 440.0, 4800);
    assert!(placer.neutral());
}
