//! The ramp: it arrives exactly and on time, moves one way without a jump, and counts frames
//! the same in any cut.

use super::ramp::{Ramp, frames};

#[test]
fn a_ramp_arrives_exactly_after_its_frames_and_stays() {
    for (from, to, count) in [
        (0.0, 1.0, 960),
        (1.0, 0.0, 353),
        (0.3, 0.7, 1),
        (0.9, 0.1, 7),
    ] {
        let mut ramp = Ramp::at(from);
        ramp.aim(to, count);
        let values: Vec<f32> = (0..count + 5).map(|_| ramp.advance()).collect();
        let arrival = count as usize - 1;
        assert!(values[..arrival].iter().all(|&value| value != to));
        assert!(values[arrival..].iter().all(|&value| value == to));
        assert!(ramp.steady());
    }
}

#[test]
fn a_ramp_moves_one_way_in_equal_steps() {
    let mut ramp = Ramp::at(0.2);
    ramp.aim(1.0, 882);
    let mut last = 0.2_f32;
    for _ in 0..882 {
        let value = ramp.advance();
        let step = value - last;
        assert!(step > 0.0, "{last} then {value}");
        assert!((step - 0.8 / 882.0).abs() < 1e-6, "{step}");
        last = value;
    }
}

#[test]
fn a_ramp_sent_elsewhere_midway_goes_on_from_where_it_is() {
    let mut ramp = Ramp::at(0.0);
    ramp.aim(1.0, 100);
    for _ in 0..40 {
        ramp.advance();
    }
    let here = ramp.value();
    assert!((here - 0.4).abs() < 1e-6);
    ramp.aim(0.0, 50);
    let next = ramp.advance();
    assert!(
        (here - next - 0.4 / 50.0).abs() < 1e-6,
        "{here} then {next}"
    );
}

#[test]
fn a_ramp_of_no_frames_is_there_at_once_and_a_bad_target_is_not_taken() {
    let mut ramp = Ramp::at(0.25);
    ramp.aim(0.75, 0);
    assert_eq!(ramp.value(), 0.75);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        ramp.aim(bad, 10);
        assert_eq!(ramp.value(), 0.75);
        assert!(ramp.steady());
    }
}

#[test]
fn skipping_frames_is_stepping_them() {
    let mut stepped = Ramp::at(1.0);
    stepped.aim(0.1, 300);
    let mut skipped = stepped;
    for _ in 0..123 {
        stepped.advance();
    }
    skipped.skip(123);
    assert_eq!(stepped, skipped);
    assert_eq!(stepped.value().to_bits(), skipped.value().to_bits());
    skipped.skip(1000);
    assert_eq!(skipped.value(), 0.1);
}

#[test]
fn seconds_are_frames_at_the_devices_rate() {
    assert_eq!(frames(0.02, 44100), 882);
    assert_eq!(frames(0.02, 48000), 960);
    assert_eq!(frames(0.02, 96000), 1920);
    assert_eq!(frames(0.0015, 48000), 72);
    assert_eq!(frames(0.0, 48000), 0);
    for none in [-1.0, f32::NAN, f32::NEG_INFINITY] {
        assert_eq!(frames(none, 48000), 0);
    }
    assert_eq!(frames(f32::INFINITY, 48000), 0);
    assert_eq!(frames(1e30, 48000), u32::MAX);
}
