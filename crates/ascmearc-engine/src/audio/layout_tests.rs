//! The device's channels (§6.7, §8.3): which layout a count and the Speakers setting make; each
//! slot holding the layout's channel, sample for sample against a mix of the three written out
//! here, and every other slot exact zeros; the limiter over all of a layout's channels by one
//! gain; and a change of speakers mid-flight, faded and clean.

use super::layout::Layout;
use super::mix::Command;
use super::test_support::{Mixer, device, mixer_on, params, planes, play, run_device};
use crate::frontend::{Play, Speakers};
use std::f32::consts::FRAC_1_SQRT_2;

const RATE: u32 = 48000;
const LATE: usize = 72;
const SPEAKERS: [Speakers; 5] = [
    Speakers::Auto,
    Speakers::Mono,
    Speakers::Stereo,
    Speakers::TwoOne,
    Speakers::FiveOne,
];

#[test]
fn the_count_guesses_and_the_setting_overrides_what_fits() {
    use Layout::{FiveOne, Mono, Stereo, TwoOne};
    // Device channels, then the layout under each of `SPEAKERS`.
    let table: [(usize, [Layout; 5]); 7] = [
        (1, [Mono, Mono, Mono, Mono, Mono]),
        (2, [Stereo, Mono, Stereo, Stereo, Stereo]),
        (3, [TwoOne, Mono, Stereo, TwoOne, TwoOne]),
        (4, [Stereo, Mono, Stereo, TwoOne, Stereo]),
        (5, [Stereo, Mono, Stereo, TwoOne, Stereo]),
        (6, [FiveOne, Mono, Stereo, TwoOne, FiveOne]),
        (8, [FiveOne, Mono, Stereo, TwoOne, FiveOne]),
    ];
    for (channels, layouts) in table {
        for (speakers, layout) in SPEAKERS.into_iter().zip(layouts) {
            assert_eq!(
                Layout::choose(speakers, channels),
                layout,
                "{speakers:?} on {channels}"
            );
        }
    }
}

/// A play of a stereo buffer with a feed, each plane one value, centred at width 1: inside, the
/// left is `l × √½`, the right `r × √½`, and the feed `f × √½`.
fn three(mixer: &mut Mixer, [l, r, f]: [f32; 3]) {
    let plane = |value: f32| vec![value; 48000];
    planes(mixer, 0, &[&plane(l), &plane(r), &plane(f)], true);
    mixer.command(Command::Play(Play {
        pan: 0.0,
        ..play(0)
    }));
}

/// What each slot of a device of `channels` holds in `layout`, written out.
fn expected(layout: Layout, channels: usize, [l, r, f]: [f32; 3]) -> Vec<f32> {
    let (l, r, f) = (l * FRAC_1_SQRT_2, r * FRAC_1_SQRT_2, f * FRAC_1_SQRT_2);
    let mut slots = vec![0.0; channels];
    match layout {
        Layout::Mono => {
            slots[0] = (l + r) * 0.5 + f;
            if channels > 1 {
                slots[1] = slots[0];
            }
        }
        Layout::Stereo => {
            slots[0] = l + f;
            slots[1] = r + f;
        }
        Layout::TwoOne => {
            slots[0] = l;
            slots[1] = r;
            slots[2] = f;
        }
        Layout::FiveOne => {
            slots[0] = l;
            slots[1] = r;
            slots[3] = f;
        }
    }
    slots
}

#[test]
fn each_slot_holds_its_layouts_channel_and_every_other_slot_exact_zeros() {
    let inside = [0.25, -0.125, 0.2];
    for channels in [1, 2, 3, 4, 6, 8] {
        for speakers in SPEAKERS {
            let layout = Layout::choose(speakers, channels);
            let mut mixer = device(RATE, channels, speakers, params());
            assert_eq!(mixer.layout(), layout);
            three(&mut mixer, inside);
            let out = run_device(&mut mixer, 2000, 256);
            let want = expected(layout, channels, inside);
            for (frame, device) in out.chunks_exact(channels).enumerate() {
                let want = if frame < LATE {
                    vec![0.0; channels]
                } else {
                    want.clone()
                };
                assert_eq!(
                    device
                        .iter()
                        .map(|sample| sample.to_bits())
                        .collect::<Vec<_>>(),
                    want.iter()
                        .map(|sample| sample.to_bits())
                        .collect::<Vec<_>>(),
                    "{speakers:?} on {channels}, frame {frame}"
                );
            }
        }
    }
}

/// The limiter sees what the device is given, every channel by one gain: a peak in the feed
/// alone lowers both ears, and their balance does not move.
#[test]
fn a_peak_in_the_feed_alone_lowers_both_ears() {
    let ceiling = params().limiter_ceiling;
    for channels in [3, 6] {
        let mut mixer = mixer_on(RATE, channels, params());
        three(&mut mixer, [0.5, 0.25, 4.0]);
        let out = run_device(&mut mixer, 3000, 256);
        let frame = &out[2500 * channels..2501 * channels];
        let feed = frame[if channels == 3 { 2 } else { 3 }];
        assert!(feed <= ceiling && feed > ceiling * 0.999, "{feed}");
        let gain = feed / (4.0 * FRAC_1_SQRT_2);
        assert!((frame[0] - 0.5 * FRAC_1_SQRT_2 * gain).abs() < 1e-6);
        assert!((frame[1] - 0.25 * FRAC_1_SQRT_2 * gain).abs() < 1e-6);
    }
}

/// §6.7: a change of the Speakers setting with the same device opens nothing: the output fades
/// out over `smooth`, holds silence until the limiter holds nothing of the old layout, changes,
/// and fades in. No step is larger than the fades' own, and the new layout's zeros are exact
/// from its first frame.
#[test]
fn a_change_of_speakers_fades_out_and_in_and_is_clean_from_its_first_frame() {
    let inside = [0.25, -0.125, 0.2];
    let smooth = 960;
    for (channels, from, to) in [
        (2, Speakers::Auto, Speakers::Mono),
        (6, Speakers::Auto, Speakers::Stereo),
        (6, Speakers::TwoOne, Speakers::FiveOne),
        (3, Speakers::Mono, Speakers::Auto),
    ] {
        let mut mixer = device(RATE, channels, from, params());
        let before = Layout::choose(from, channels);
        let after = Layout::choose(to, channels);
        three(&mut mixer, inside);
        run_device(&mut mixer, 1000, 256);
        mixer.command(Command::Speakers(to));
        let out = run_device(&mut mixer, 3500, 256);
        let frames: Vec<&[f32]> = out.chunks_exact(channels).collect();
        // The fade out, in the old layout: its last frame is silence.
        let old = expected(before, channels, inside);
        for (frame, device) in frames[LATE..LATE + smooth].iter().enumerate() {
            let fade = 1.0 - (frame + 1) as f32 / smooth as f32;
            for (slot, (&heard, &want)) in device.iter().zip(&old).enumerate() {
                assert!((heard - want * fade).abs() < 1e-6, "{frame} {slot}");
            }
        }
        // Silence until the old layout has left the limiter (the fade's last frame and a
        // look-ahead more go in); then the new one, which fades in.
        let first = smooth + 2 * LATE;
        for device in &frames[LATE + smooth..first] {
            assert!(device.iter().all(|&sample| sample == 0.0));
        }
        let new = expected(after, channels, inside);
        assert_eq!(mixer.layout(), after);
        for (frame, device) in frames.iter().enumerate().skip(first) {
            let fade = ((frame + 1 - first) as f32 / smooth as f32).min(1.0);
            for (slot, (&heard, &want)) in device.iter().zip(&new).enumerate() {
                if want == 0.0 {
                    assert_eq!(heard.to_bits(), 0, "{frame} {slot}: exact zeros");
                } else {
                    assert!(
                        (heard - want * fade).abs() < 1e-6,
                        "{frame} {slot}: {heard}"
                    );
                }
            }
        }
        // And settled in the new layout, to the bit.
        let last = frames.last().expect("frames");
        assert_eq!(
            last.iter()
                .map(|sample| sample.to_bits())
                .collect::<Vec<_>>(),
            new.iter()
                .map(|sample| sample.to_bits())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn a_setting_that_makes_the_same_layout_changes_nothing() {
    let inside = [0.25, -0.125, 0.2];
    let mut plain = mixer_on(RATE, 2, params());
    let mut told = mixer_on(RATE, 2, params());
    three(&mut plain, inside);
    three(&mut told, inside);
    let mut a = run_device(&mut plain, 500, 256);
    let mut b = run_device(&mut told, 500, 256);
    // Stereo is what two channels guess; 5.1 does not fit and falls back to it.
    told.command(Command::Speakers(Speakers::Stereo));
    told.command(Command::Speakers(Speakers::FiveOne));
    a.extend(run_device(&mut plain, 2500, 256));
    b.extend(run_device(&mut told, 2500, 256));
    assert_eq!(a, b);
    // Changed and changed back before the fade ended: it fades back in from where it was.
    told.command(Command::Speakers(Speakers::Mono));
    let out = run_device(&mut told, 300, 256);
    told.command(Command::Speakers(Speakers::Auto));
    let back = run_device(&mut told, 2000, 256);
    assert_eq!(told.layout(), Layout::Stereo);
    assert_eq!(&back[back.len() - 2..], &a[a.len() - 2..]);
    let step = |samples: &[f32]| {
        (samples.as_chunks::<2>().0.windows(2))
            .map(|pair| (pair[1][0] - pair[0][0]).abs())
            .fold(0.0, f32::max)
    };
    let line = (0.25 + 0.2) * FRAC_1_SQRT_2 / 960.0;
    assert!(step(&out) <= line * 1.01 && step(&back) <= line * 1.01);
}
