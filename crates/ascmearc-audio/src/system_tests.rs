//! The configuration a device is opened with (§6.5): its default when the mixer takes the
//! rate, else the nearest listed inside 8 000 to 768 000 Hz, else none; the block of about
//! 5 ms; and the device's layout from what its system says.

use super::layout::{Kind, Speaker};
use super::system::{Config, Listed, block_frames, nearest};

#[test]
fn the_default_configuration_is_opened_when_its_rate_is_inside() {
    for rate in [8000, 44100, 48000, 96000, 192_000, 384_000, 768_000] {
        assert_eq!(nearest(rate, 2, &[]), Some((rate, 2)));
    }
}

#[test]
fn a_default_rate_outside_opens_the_nearest_listed_inside() {
    let listed = [
        Listed {
            channels: 2,
            min: 44100,
            max: 1_000_000,
        },
        Listed {
            channels: 6,
            min: 8000,
            max: 48000,
        },
    ];
    // 1 000 000 Hz: the top of the range is the nearest rate a range lists.
    assert_eq!(nearest(1_000_000, 2, &listed), Some((768_000, 2)));
    // 4 000 Hz: 8 000, which only the six channels list.
    assert_eq!(nearest(4000, 2, &listed), Some((8000, 6)));
    // Equally near in two ranges: the default's channel count first.
    let both = [
        Listed {
            channels: 6,
            min: 768_000,
            max: 768_000,
        },
        Listed {
            channels: 2,
            min: 768_000,
            max: 768_000,
        },
    ];
    assert_eq!(nearest(1_000_000, 2, &both), Some((768_000, 2)));
}

#[test]
fn a_device_that_lists_nothing_inside_is_none() {
    assert_eq!(nearest(1_000_000, 2, &[]), None);
    let outside = [Listed {
        channels: 2,
        min: 800_000,
        max: 1_000_000,
    }];
    assert_eq!(nearest(1_000_000, 2, &outside), None);
}

#[test]
fn the_block_is_the_power_of_two_nearest_five_milliseconds() {
    for (rate, frames) in [
        (8000, 32),
        (44100, 256),
        (48000, 256),
        (96000, 512),
        (192_000, 1024),
        (384_000, 2048),
        (768_000, 4096),
    ] {
        assert_eq!(block_frames(rate), frames, "{rate}");
    }
}

#[test]
fn the_systems_positions_come_before_the_count() {
    use Speaker::{Centre, Left, Lfe, Right, SurroundLeft, SurroundRight, Unknown};
    let config = |channels: u16, positions: Option<Vec<Speaker>>| Config {
        rate: 48000,
        channels,
        positions,
    };
    // Four channels: quad by their count and by the positions; with no positions, plain
    // stereo.
    assert_eq!(config(4, None).layout().kind, Kind::Quad);
    assert_eq!(
        config(4, Some(vec![Left, Right, SurroundLeft, SurroundRight]))
            .layout()
            .kind,
        Kind::Quad
    );
    assert_eq!(
        config(4, Some(vec![Unknown; 4])).layout().kind,
        Kind::Stereo
    );
    // Six in the system's own order of 5.1.
    let layout = config(
        6,
        Some(vec![Left, Centre, Right, SurroundLeft, SurroundRight, Lfe]),
    )
    .layout();
    assert_eq!(
        (layout.kind, layout.left, layout.right, layout.lfe),
        (Kind::FiveOne, 0, 2, Some(5))
    );
    // Positions that do not match the count are not believed: the count guesses.
    assert_eq!(
        config(3, Some(vec![Left, Right])).layout().kind,
        Kind::TwoOne
    );
}
