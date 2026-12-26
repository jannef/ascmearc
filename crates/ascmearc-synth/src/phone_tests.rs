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
        ..Phone::default()
    };
    let held = Held {
        from: 0.2,
        to: 0.3,
        pace: 1.0,
        last: false,
        phone,
    };
    let mut words = Words::new(
        Said {
            glide: (0.2, 0.1, vowels.map(vowel)),
            held: [Some(held), None],
        },
        0,
    );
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

/// `phone` alone, held from 0.2 s for `hold` at `pace`, over one vowel.
fn alone(phone: Phone, hold: f64, pace: f64) -> Words {
    let vowel = [500.0, 1150.0, 2800.0, 3500.0, 4950.0].map(|hertz| [hertz, 0.0, 80.0]);
    let (from, to) = (0.2, 0.2 + hold);
    let held = Held {
        from,
        to,
        pace,
        last: false,
        phone,
    };
    Words::new(
        Said {
            glide: (0.0, 0.0, [vowel; 2]),
            held: [Some(held), None],
        },
        0,
    )
}

/// The rolled r beats a whole number of times, some 25 a second; a short one beats less, and shuts
/// less.
#[test]
fn a_rolled_r_beats_as_often_as_it_has_time_for() {
    let phone = Phone {
        mouth: [450.0, 1450.0, 2500.0, 4000.0, 5000.0].map(|hertz| [hertz, 0.0, 0.0]),
        beats: [25.0, 15.0, 0.0, 0.43],
        ..Phone::default()
    };
    for (hold, pace, beats, depth) in [
        (0.13, 1.0, 3, 15.0),
        (0.09, 0.5, 2, 7.5),
        (0.01, 0.1, 1, 1.5),
        // A last one is longer, and shuts no more.
        (0.13, 2.0, 3, 15.0),
    ] {
        let mut words = alone(phone, hold, pace);
        let levels: Vec<f64> = (0..=1000)
            .map(|k| {
                let mut shape = words.vowel(0.2 + hold * f64::from(k) / 1000.0);
                words.bend(&mut shape, (1.0, 1.0), (500.0, 220.0, 48000.0));
                shape[1][1]
            })
            .collect();
        let shut = (levels.windows(2))
            .filter(|w| w[0] >= -depth / 2.0 && w[1] < -depth / 2.0)
            .count();
        let least = levels.iter().copied().fold(0.0, f64::min);
        assert_eq!(shut, beats, "{hold}");
        assert!((least + depth).abs() < 0.05, "{hold}: {least}");
    }
}

/// A stop is silent while it is shut, and hisses only as it lets go.
#[test]
fn a_stop_bursts_as_it_lets_go() {
    let phone = Phone {
        mouth: [200.0, 1600.0, 2600.0, 4000.0, 5000.0].map(|hertz| [hertz, 0.0, 70.0]),
        shut: 0.008,
        noise: [4500.0, 0.0, -30.0, 3000.0],
        burst: 0.012,
        ..Phone::default()
    };
    let mut words = alone(phone, 0.06, 1.0);
    let mut loudest = |from: f64, to: f64| {
        let mut most: f64 = 0.0;
        for reading in 0..((to - from) * 1500.0) as u32 {
            let mut shape = words.vowel(from + f64::from(reading) / 1500.0);
            words.bend(&mut shape, (1.0, 1.0), (500.0, 220.0, 48000.0));
            for _ in 0..32 {
                let mut out = [0.0];
                words.lanes(&[0.0], &mut out, 1.0);
                most = most.max(out[0].abs());
            }
        }
        most
    };
    assert_eq!(loudest(0.19, 0.246), 0.0);
    assert!(loudest(0.249, 0.262) > 0.02);
    assert!(loudest(0.28, 0.3) < 0.001);
}

/// A dark singer brings the upper formants out beside a consonant, and is dark again on the vowel; a
/// bright one stays as they are.
#[test]
fn a_dark_voice_is_clear_beside_a_consonant() {
    let phone = Phone {
        mouth: [[500.0, 1.0, 0.0]; 5],
        into: 0.05,
        out: 0.05,
        clear: [0.0, -8.0, -14.0, -20.0, -18.0],
        ..Phone::default()
    };
    let words = alone(phone, 0.08, 1.0);
    let level = |own: f64, time: f64| {
        let mut words = words;
        let mut shape = words.vowel(time);
        shape[3][1] = own;
        words.bend(&mut shape, (1.0, 1.0), (500.0, 220.0, 48000.0));
        shape[3][1]
    };
    assert_eq!(
        [0.1, 0.28, 0.4].map(|time| level(-40.0, time)),
        [-40.0, -20.0, -40.0]
    );
    assert_eq!([0.1, 0.28, 0.4].map(|time| level(-8.0, time)), [-8.0; 3]);
}

/// An r after a stop opens the mouth only as that lets go, however slowly it comes by itself.
#[test]
fn a_stop_stays_shut_before_an_r() {
    let lose = |loss: f64, shut| Phone {
        mouth: [[500.0, 1.0, loss]; 5],
        shut,
        ..Phone::default()
    };
    let mut words = alone(lose(70.0, 0.008), 0.06, 1.0);
    let held = |from, to, phone| {
        Some(Held {
            from,
            to,
            pace: 1.0,
            last: false,
            phone,
        })
    };
    let vowel = words.vowel(0.0);
    words.say(Said {
        glide: (0.0, 0.0, [vowel; 2]),
        held: [
            held(0.2, 0.26, lose(70.0, 0.008)),
            held(0.26, 0.32, lose(7.0, 0.06)),
        ],
    });
    let mut lost = |time| {
        let mut shape = words.vowel(time);
        words.bend(&mut shape, (1.0, 1.0), (500.0, 220.0, 48000.0));
        -shape[0][1]
    };
    assert_eq!([lost(0.25), lost(0.26)], [70.0, 7.0]);
}

/// An h takes the voice away and gives the mouth breath in its place, and the vowel its voice back.
#[test]
fn an_h_is_breath_for_voice() {
    let phone = Phone {
        mouth: [[500.0, 1.0, 0.0]; 5],
        shut: 0.01,
        breath: [-20.0, 1.0],
        ..Phone::default()
    };
    let mut words = alone(phone, 0.08, 1.0);
    let mut given = |time: f64| {
        let mut shape = words.vowel(time);
        words.bend(&mut shape, (1.0, 1.0), (500.0, 220.0, 48000.0));
        // The voice in one lane and silence in the other: what they share is the breath.
        let x: Vec<[f64; 2]> = (0..32).map(|_| words.breathe([1.0, 0.0])).collect();
        let air = x.iter().map(|x| x[1] * x[1]).sum::<f64>() / 32.0;
        (x[31][0] - x[31][1], air.sqrt())
    };
    assert_eq!(given(0.1), (1.0, 0.0));
    given(0.24);
    let (voiced, air) = given(0.24);
    assert!(
        voiced.abs() < 1e-9 && (0.03..0.09).contains(&air),
        "{voiced} {air}"
    );
    given(0.35);
    let (voiced, air) = given(0.35);
    assert!((voiced - 1.0).abs() < 1e-9 && air == 0.0, "{voiced} {air}");
}

/// From an h into an l the voice comes back as the breath goes: nothing jumps where one ends and the
/// other begins.
#[test]
fn an_h_hands_its_breath_over_to_a_consonant() {
    let phone = |breath| Phone {
        mouth: [[500.0, 1.0, 0.0]; 5],
        shut: 0.01,
        breath,
        ..Phone::default()
    };
    let mut words = alone(phone([0.0; 2]), 0.08, 1.0);
    let held = |from: f64, breath| {
        Some(Held {
            from,
            to: from + 0.08,
            pace: 1.0,
            last: false,
            phone: phone(breath),
        })
    };
    let (h, l, next) = (
        held(0.2, [-20.0, 1.0]),
        held(0.28, [0.0; 2]),
        held(0.5, [0.0; 2]),
    );
    let vowel = words.vowel(0.0);
    let mut last: f64 = 1.0;
    // A reading each 32 samples, and the pair moves on when the l begins.
    for k in 260..480 {
        let time = f64::from(k) * 32.0 / 48000.0;
        let held = if time < 0.28 { [h, l] } else { [l, next] };
        words.say(Said {
            glide: (0.0, 0.0, [vowel; 2]),
            held,
        });
        let mut shape = words.vowel(time);
        words.bend(&mut shape, (1.0, 1.0), (500.0, 220.0, 48000.0));
        let given = (0..32).map(|_| words.breathe([1.0, 0.0])).last();
        let voice = given.map_or(0.0, |[voice, air]| voice - air);
        assert!((voice - last).abs() < 0.11, "{time}: {last} to {voice}");
        last = voice;
    }
    assert!((last - 1.0).abs() < 1e-9);
}

/// White noise is as strong in the ear's band at every rate.
#[test]
fn a_breath_is_as_loud_at_every_rate() {
    let phone = Phone {
        mouth: [[500.0, 1.0, 0.0]; 5],
        shut: 0.01,
        breath: [-20.0, 1.0],
        ..Phone::default()
    };
    // The same draw of the noise, at each rate.
    let draw = |rate: f64| {
        let mut words = alone(phone, 0.08, 1.0);
        let mut shape = words.vowel(0.24);
        words.bend(&mut shape, (1.0, 1.0), (500.0, 220.0, rate));
        let [draw] = words.breathe([0.0]);
        draw * draw / rate
    };
    assert!((draw(96000.0) / draw(48000.0) - 1.0).abs() < 1e-9);
}
