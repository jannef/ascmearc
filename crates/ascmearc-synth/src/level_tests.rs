//! A patch's level (docs/design/music.md §9.3): it brings a patch to the reference, it is the
//! same number in steps as at once, it follows the reference, and a reference or a
//! window out of its range is refused.

use crate::check::Problem;
use crate::level::{LEVEL_RATE, Level, STEP};
use crate::player::LEVEL;
use crate::sound::{Category, Layer, Move, Sound, Wave};
use crate::tail_samples;

/// A sine patch at A4 with a 20 ms decay: what music's tests play.
fn sine() -> Sound {
    let mut sound = Sound::new(
        "sine",
        Category::Interface,
        vec![Layer {
            freq: Some(Move::fixed(440.0)),
            attack: 0.002,
            decay: 0.02,
            ..Layer::new(Wave::Sine)
        }],
    );
    sound.spatial = false;
    sound.root = Some(69);
    sound
}

#[test]
fn a_sine_reaches_the_reference() {
    let level = Level::new(&sine(), -23.0, 0.4).expect("a patch").measure();
    // A sine at full scale reads −3.01 LKFS as one channel; centred it is √½ in each ear, which
    // reads 3 dB less: so about −23 + 6 dB.
    assert!((level - (-23.0 + 6.0)).abs() < 1.5, "{level}");
    // The same bits everywhere: music's golden hashes rest on this number.
    assert_eq!(level.to_bits(), 13848646767331130298, "{level}");
}

#[test]
fn steps_are_bounded_and_give_the_level_at_once() {
    let sound = sine();
    let at_once = Level::new(&sound, -23.0, 0.4).expect("a patch").measure();
    let mut level = Level::new(&sound, -23.0, 0.4).expect("a patch");
    let frames = (u64::from(LEVEL_RATE) + tail_samples(&sound, f64::from(LEVEL_RATE))) as usize;
    let mut steps = 0;
    let stepped = loop {
        steps += 1;
        if let Some(level) = level.step() {
            break level;
        }
    };
    // Rendering, then measuring, each STEP frames a step, and one more for the number.
    assert_eq!(steps, 2 * frames.div_ceil(STEP) + 1);
    assert_eq!(stepped.to_bits(), at_once.to_bits());
    assert_eq!(level.step().map(f64::to_bits), Some(at_once.to_bits()));
}

#[test]
fn a_louder_reference_raises_the_level_by_as_much() {
    let low = Level::new(&sine(), -23.0, 0.4).expect("a patch").measure();
    let high = Level::new(&sine(), -6.0, 0.4).expect("a patch").measure();
    assert!((high - low - 17.0).abs() < 1e-9, "{low} {high}");
    assert!(LEVEL.holds(high));
}

#[test]
fn a_reference_or_window_out_of_range_is_refused() {
    for (reference, window, field) in [(0.0, 0.4, "reference"), (-23.0, 2.0, "window")] {
        let error = Level::new(&sine(), reference, window).expect_err("refused");
        assert_eq!(error.field, field);
        assert!(matches!(error.problem, Problem::OutOfRange { .. }));
    }
    let mut unrooted = sine();
    unrooted.root = None;
    assert!(Level::new(&unrooted, -23.0, 0.4).is_err());
}
