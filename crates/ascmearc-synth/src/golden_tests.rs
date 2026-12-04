//! Golden renders of the plain waves and the design's `hit` (docs/design/audio.md §8.1): slot
//! 0 of each at 48 kHz, brought to the design's loudness, held by a hash of its samples' bits
//! and by what its numbers say. (The design's first sounds, with their filters and
//! `crush_bits`, are held the same way by `tests/form.rs`; the `hit` holds `crush_rate`,
//! `drive`, and the band limit a full-band noise is given before them.)
//!
//! The hash is the same on every platform (§4.7): one snapshot holds the rendering on the
//! developer's Mac and on CI's Linux. When a hash changes, the numbers beside it say how the
//! sound changed. Updated deliberately, with the change named in the PR, never to make a
//! failing check pass.

use core::fmt::Write;

use crate::loudness::Loudness;
use crate::stats::{Stats, hash};
use crate::test_support::patches;
use crate::voice::render;

#[test]
fn the_plain_waves_render_to_the_same_bits() {
    let mut report = String::new();
    for (name, sound) in patches() {
        let mix = Loudness::DEFAULT;
        let samples = render(&sound, 48000, 0, &mix)
            .expect("the patch renders")
            .samples;
        let stats = Stats::of(&samples, 48000, mix.window_for(sound.length()));
        writeln!(report, "{name}: {:016x}\n  {stats}", hash(&samples)).expect("a string");
    }
    insta::assert_snapshot!(report);
}

#[test]
fn the_hash_is_fnv_1a_over_the_samples_bytes() {
    // The published offset basis and prime.
    assert_eq!(hash(&[]), 0xcbf2_9ce4_8422_2325);
    let mut expected = 0xcbf2_9ce4_8422_2325_u64;
    for byte in 1.0_f32.to_bits().to_le_bytes() {
        expected = (expected ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    assert_eq!(hash(&[1.0]), expected);
    assert_ne!(hash(&[0.0]), hash(&[-0.0]), "the bits, not the values");
}

#[test]
fn the_numbers_of_a_known_signal() {
    // One second of a 1 kHz sine at half scale and a quarter of DC.
    let samples: Vec<f32> = (0..48000)
        .map(|n| {
            (0.25 + 0.5 * (core::f64::consts::TAU * 1000.0 * f64::from(n) / 48000.0).sin()) as f32
        })
        .collect();
    let stats = Stats::of(&samples, 48000, 0.4);
    assert_eq!(stats.samples, 48000);
    assert_eq!(stats.seconds, 1.0);
    assert!((stats.peak - 0.75).abs() < 1e-6);
    assert!((stats.dc - 0.25).abs() < 1e-6);
    assert!((stats.rms - (0.0625_f64 + 0.125).sqrt()).abs() < 1e-6);
    assert_eq!(stats.crossings, 2000);
    // The DC pulls the centre of mass down: a third of the power is at 0 Hz.
    assert!(
        (stats.centroid - 1000.0 * 0.125 / 0.1875).abs() < 5.0,
        "{}",
        stats.centroid
    );
}
