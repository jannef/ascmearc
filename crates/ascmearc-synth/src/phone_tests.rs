//! The mouth between and on the sounds of words.

use crate::phone::{Held, Phone, Said, Words};
use crate::sound::Formants;

/// The mouth's formants at `time` in "ama" or "ana": a consonant pointing at `place` with `lean`,
/// held from 0.2 to 0.3 s between two vowels whose second formants are `vowels`.
fn mouth(time: f64, (place, lean): (f64, f64), vowels: [f64; 2]) -> Formants {
    let vowel = |second| [500.0, second, 2800.0, 3500.0, 4950.0].map(|hertz| [hertz, 0.0, 80.0]);
    let phone = Phone {
        mouth: [280.0, place, 2450.0, 4000.0, 5000.0].map(|hertz| [hertz, lean, 12.0]),
        into: 0.05,
        out: 0.05,
        shut: 0.01,
        nose: [270.0, -5.0, 100.0],
        dip: [1000.0, 300.0],
    };
    let held = Held {
        from: 0.2,
        to: 0.3,
        pace: 1.0,
        phone,
    };
    let mut words = Words::new(Said {
        glide: (0.2, 0.1, vowels.map(vowel)),
        held: [Some(held), None],
    });
    let mut shape = words.vowel(time);
    let first = shape[0][0];
    words.bend(&mut shape, (1.0, 1.0), (first, 220.0, 48000.0));
    shape
}

/// Where the consonant lets go, the second formant is its locus equation's of the vowel after it;
/// where it closed, of the vowel before; and away from it each vowel is itself.
#[test]
fn a_consonant_leans_on_the_vowels_beside_it() {
    let (slope, intercept) = (0.42, 1211.0);
    let consonant = (intercept / (1.0 - slope), slope);
    for vowels in [[1150.0, 700.0], [700.0, 2000.0]] {
        let at = |time| mouth(time, consonant, vowels)[1][0];
        let locus = |vowel: f64| slope * vowel + intercept;
        for (time, expected) in [
            (0.1, vowels[0]),
            (0.2, locus(vowels[0])),
            (0.3, locus(vowels[1])),
            (0.4, vowels[1]),
        ] {
            assert!((at(time) - expected).abs() < 0.01, "{time}: {}", at(time));
        }
    }
}

/// Nothing jumps: in a millisecond no formant moves far and no level falls much.
#[test]
fn the_mouth_never_jumps() {
    let at = |k: u32| mouth(f64::from(k) / 1000.0, (900.0, 0.89), [1150.0, 1700.0]);
    for k in 100..400 {
        for (a, b) in at(k).iter().zip(at(k + 1)) {
            assert!((a[0] - b[0]).abs() < 0.035 * a[0], "{k}: {a:?} {b:?}");
            assert!((a[1] - b[1]).abs() < 2.5, "{k}: {a:?} {b:?}");
        }
    }
    assert_eq!(at(250)[1][1], -12.0);
}
