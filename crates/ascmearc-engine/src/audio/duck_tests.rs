//! Ducking: a duck's shape, which buses it reaches, and that no number of them clicks.

use super::duck::{DUCKS, Duck, Ducks};
use proptest::prelude::*;

fn duck(bus: u8, depth: f32, start: u64) -> Duck {
    Duck {
        bus,
        depth,
        start,
        attack: 480,
        release: 19200,
    }
}

#[test]
fn a_duck_goes_down_over_the_attack_and_back_over_the_release() {
    let duck = duck(3, 0.25, 1000);
    assert_eq!(duck.level(0), 1.0);
    assert_eq!(duck.level(1000), 1.0);
    assert!((duck.level(1240) - 0.625).abs() < 1e-6);
    assert_eq!(duck.level(1480), 0.25);
    assert!((duck.level(1480 + 9600) - 0.625).abs() < 1e-6);
    assert_eq!(duck.level(1480 + 19200), 1.0);
    assert_eq!(duck.level(u64::MAX), 1.0);
}

#[test]
fn a_duck_holds_the_other_buses_and_never_its_own() {
    let mut ducks = Ducks::default();
    assert!(ducks.idle());
    assert!(ducks.begin(duck(3, 0.25, 0)));
    assert!(!ducks.idle());
    assert_eq!(ducks.gain(3, 480), 1.0);
    for bus in [0, 1, 2, 4, 5, 6] {
        assert_eq!(ducks.gain(bus, 480), 0.25);
    }
}

#[test]
fn the_deepest_duck_wins() {
    let mut ducks = Ducks::default();
    assert!(ducks.begin(duck(3, 0.5, 0)));
    assert!(ducks.begin(duck(2, 0.2, 0)));
    assert_eq!(ducks.gain(1, 480), 0.2);
    // Each is spared its own duck, not the other's.
    assert_eq!(ducks.gain(3, 480), 0.2);
    assert_eq!(ducks.gain(2, 480), 0.5);
}

#[test]
fn a_duck_that_ducks_nothing_is_not_begun() {
    let mut ducks = Ducks::default();
    for depth in [1.0, 1.5, -0.1, f32::NAN, f32::INFINITY] {
        assert!(!ducks.begin(duck(0, depth, 0)), "{depth}");
    }
    assert!(ducks.idle());
}

#[test]
fn a_duck_too_many_is_not_begun_and_a_finished_one_makes_room() {
    let mut ducks = Ducks::default();
    for index in 0..DUCKS {
        assert!(ducks.begin(duck(0, 0.5, index as u64)));
    }
    assert!(!ducks.begin(duck(0, 0.5, 100)));
    // The first is over 480 + 19200 frames after frame 0.
    ducks.retire(19679);
    assert!(!ducks.begin(duck(0, 0.5, 100)));
    ducks.retire(19680);
    assert!(ducks.begin(duck(0, 0.5, 19680)));
    ducks.retire(u64::MAX);
    assert!(ducks.idle());
}

#[test]
fn a_duck_of_no_time_takes_a_frame_each_way() {
    let mut ducks = Ducks::default();
    assert!(ducks.begin(Duck {
        attack: 0,
        release: 0,
        ..duck(0, 0.5, 10)
    }));
    let gains: Vec<f32> = (9..13).map(|frame| ducks.gain(1, frame)).collect();
    assert_eq!(gains, [1.0, 1.0, 0.5, 1.0]);
}

proptest! {
    /// However ducks overlap, a bus's gain moves no faster than the steepest single line among
    /// them, and stays between the deepest depth and 1.
    #[test]
    fn overlapping_ducks_never_jump(
        asked in prop::collection::vec((0u8..7, 0.0f32..0.99, 0u64..3000, 1u32..600, 1u32..3000), 1..12),
    ) {
        let mut ducks = Ducks::default();
        let mut steepest = 0.0_f32;
        let mut deepest = 1.0_f32;
        for &(bus, depth, start, attack, release) in &asked {
            if ducks.begin(Duck { bus, depth, start, attack, release }) {
                steepest = steepest.max((1.0 - depth) / attack.min(release) as f32);
                deepest = deepest.min(depth);
            }
        }
        for bus in 0..7 {
            let mut last = ducks.gain(bus, 0);
            for frame in 1..7000 {
                let gain = ducks.gain(bus, frame);
                prop_assert!((deepest..=1.0).contains(&gain));
                prop_assert!((gain - last).abs() <= steepest * 1.001 + 1e-6, "{last} then {gain}");
                last = gain;
            }
            prop_assert_eq!(last, 1.0);
        }
    }
}
