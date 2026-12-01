//! The device's channels (§6.7, §8.3): which layout a count, the system's positions, and the
//! Speakers setting make; one test per layout of the owner's table (2026-12-01), each slot
//! holding the layout's channel, sample for sample against a mix written out here, and every
//! other slot exact zeros; the limiter over all of a layout's channels by one gain; and a change
//! of speakers mid-flight, faded and clean.

use super::layout::{Kind, Layout, Speaker};
use super::mix::Command;
use super::test_support::{Mixer, device, mixer_on, params, planes, play, run_device};
use crate::frontend::{BUSES, Play, Speakers};
use std::f32::consts::FRAC_1_SQRT_2;

const RATE: u32 = 48000;
const LATE: usize = 72;
const SPEAKERS: [Speakers; 7] = [
    Speakers::Auto,
    Speakers::Mono,
    Speakers::Stereo,
    Speakers::TwoOne,
    Speakers::Quad,
    Speakers::FiveOne,
    Speakers::SevenOne,
];
const INSIDE: [f32; 3] = [0.25, -0.125, 0.2];

#[test]
fn the_count_guesses_and_the_setting_overrides_what_fits() {
    use Kind::{FiveOne, FiveZero, Mono, Quad, SevenOne, Stereo, TwoOne};
    // Device channels, then the kind under each of `SPEAKERS`.
    let table: [(usize, [Kind; 7]); 10] = [
        (1, [Mono, Mono, Mono, Mono, Mono, Mono, Mono]),
        (2, [Stereo, Mono, Stereo, Stereo, Stereo, Stereo, Stereo]),
        (3, [TwoOne, Mono, Stereo, TwoOne, TwoOne, TwoOne, TwoOne]),
        (4, [Quad, Mono, Stereo, TwoOne, Quad, Quad, Quad]),
        (
            5,
            [FiveZero, Mono, Stereo, TwoOne, Quad, FiveZero, FiveZero],
        ),
        (6, [FiveOne, Mono, Stereo, TwoOne, Quad, FiveOne, FiveOne]),
        // Seven (6.1) and more than eight are no layout of the table: plain stereo.
        (7, [Stereo, Mono, Stereo, TwoOne, Quad, FiveOne, Stereo]),
        (8, [SevenOne, Mono, Stereo, TwoOne, Quad, FiveOne, SevenOne]),
        (12, [Stereo, Mono, Stereo, TwoOne, Quad, FiveOne, SevenOne]),
        (18, [Stereo, Mono, Stereo, TwoOne, Quad, FiveOne, SevenOne]),
    ];
    for (channels, kinds) in table {
        let guess = Layout::guess(channels);
        for (speakers, kind) in SPEAKERS.into_iter().zip(kinds) {
            let layout = Layout::choose(speakers, channels, guess);
            assert_eq!(layout.kind, kind, "{speakers:?} on {channels}");
            assert!(layout.fits(channels));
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

/// What each slot of a device of `channels` holds in `layout`, written out from the table of
/// §6.7 rather than from the layout's own code.
fn expected(layout: Layout, channels: usize, [l, r, f]: [f32; 3]) -> Vec<f32> {
    let (l, r, f) = (l * FRAC_1_SQRT_2, r * FRAC_1_SQRT_2, f * FRAC_1_SQRT_2);
    let mut slots = vec![0.0; channels];
    let (left, right) = (layout.left, layout.right);
    match layout.kind {
        Kind::Mono => {
            slots[left] = (l + r) * 0.5 + f;
            slots[right] = slots[left];
        }
        Kind::Stereo | Kind::Quad | Kind::FiveZero | Kind::SevenZero => {
            slots[left] = l + f;
            slots[right] = r + f;
        }
        Kind::TwoOne | Kind::FiveOne | Kind::SevenOne => {
            slots[left] = l;
            slots[right] = r;
            slots[layout.lfe.expect("a subwoofer's slot")] = f;
        }
    }
    slots
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|sample| sample.to_bits()).collect()
}

/// Plays [`INSIDE`] on `mixer` and checks every frame of a device of `channels` against
/// `want`, bit for bit (silence for the look-ahead).
fn check_device(channels: usize, mixer: &mut Mixer, want: &[f32], what: &str) {
    three(mixer, INSIDE);
    let out = run_device(mixer, 1200, 256);
    for (frame, device) in out.chunks_exact(channels).enumerate() {
        if frame < LATE {
            assert_eq!(
                bits(device),
                bits(&vec![0.0; channels]),
                "{what}, frame {frame}"
            );
        } else {
            assert_eq!(bits(device), bits(want), "{what}, frame {frame}");
        }
    }
}

/// A mixer at [`RATE`] on a device whose system says its channels are `positions`.
fn positioned(positions: &[Speaker]) -> Mixer {
    let channels = positions.len();
    let mut mixer = Mixer::for_device(RATE, channels, Layout::from_positions(positions))
        .expect("a device a mixer takes");
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    mixer.command(Command::Mix(params()));
    mixer
}

/// One layout of the owner's table, on the device the system describes by `positions` and, if
/// `guessed`, on a device of the same count that says nothing: what each slot holds, by hand,
/// with `l`, `r`, `f` the ears and the feed, `m` the mono fold, and `0` exact silence.
fn one_layout(positions: &[Speaker], kind: Kind, slots: &[&str], guessed: bool) {
    let [l, r, f] = INSIDE.map(|value| value * FRAC_1_SQRT_2);
    let want: Vec<f32> = slots
        .iter()
        .map(|slot| match *slot {
            "l" => l,
            "r" => r,
            "f" => f,
            "l+f" => l + f,
            "r+f" => r + f,
            "m" => (l + r) * 0.5 + f,
            "0" => 0.0,
            other => panic!("no slot {other}"),
        })
        .collect();
    let channels = positions.len();
    assert_eq!(want.len(), channels);
    assert_eq!(
        Layout::from_positions(positions).kind,
        kind,
        "{positions:?}"
    );
    let what = format!("{kind:?} as the system says ({positions:?})");
    check_device(channels, &mut positioned(positions), &want, &what);
    if guessed {
        assert_eq!(Layout::guess(channels).kind, kind);
        let what = format!("{kind:?} from the count");
        check_device(
            channels,
            &mut mixer_on(RATE, channels, params()),
            &want,
            &what,
        );
    }
}

use Speaker::{Centre as C, Left as L, Lfe as LFE, Right as R, Surround as S, Top as T};

#[test]
fn mono_is_the_mean_with_the_feed_added() {
    one_layout(&[C], Kind::Mono, &["m"], true);
}

#[test]
fn stereo_is_the_ears_with_the_feed_added_to_each() {
    one_layout(&[L, R], Kind::Stereo, &["l+f", "r+f"], true);
}

#[test]
fn two_one_puts_the_feed_in_slot_two() {
    one_layout(&[L, R, LFE], Kind::TwoOne, &["l", "r", "f"], true);
}

#[test]
fn quad_has_no_subwoofer_and_folds_the_feed_into_the_ears() {
    one_layout(&[L, R, S, S], Kind::Quad, &["l+f", "r+f", "0", "0"], true);
}

#[test]
fn five_zero_is_five_one_with_the_feed_folded_into_the_ears() {
    one_layout(
        &[L, R, C, S, S],
        Kind::FiveZero,
        &["l+f", "r+f", "0", "0", "0"],
        true,
    );
}

#[test]
fn five_one_puts_the_feed_in_slot_three_and_the_centre_and_rears_are_silent() {
    one_layout(
        &[L, R, C, LFE, S, S],
        Kind::FiveOne,
        &["l", "r", "0", "f", "0", "0"],
        true,
    );
}

#[test]
fn seven_zero_is_seven_one_with_the_feed_folded_into_the_ears() {
    one_layout(
        &[L, R, C, S, S, S, S],
        Kind::SevenZero,
        &["l+f", "r+f", "0", "0", "0", "0", "0"],
        false,
    );
}

#[test]
fn seven_one_puts_the_feed_in_slot_three_and_the_rest_are_silent() {
    one_layout(
        &[L, R, C, LFE, S, S, S, S],
        Kind::SevenOne,
        &["l", "r", "0", "f", "0", "0", "0", "0"],
        true,
    );
}

#[test]
fn heights_are_their_base_layout_with_the_heights_silent() {
    // 7.1.4.
    one_layout(
        &[L, R, C, LFE, S, S, S, S, T, T, T, T],
        Kind::SevenOne,
        &["l", "r", "0", "f", "0", "0", "0", "0", "0", "0", "0", "0"],
        false,
    );
    // 5.1.2.
    one_layout(
        &[L, R, C, LFE, S, S, T, T],
        Kind::FiveOne,
        &["l", "r", "0", "f", "0", "0", "0", "0"],
        false,
    );
}

#[test]
fn channels_with_no_positions_are_plain_stereo_on_the_first_two() {
    use Speaker::Unknown as U;
    // A studio interface's eight outputs, and eighteen.
    one_layout(
        &[U; 8],
        Kind::Stereo,
        &["l+f", "r+f", "0", "0", "0", "0", "0", "0"],
        false,
    );
    let mut slots = vec!["0"; 18];
    slots[0] = "l+f";
    slots[1] = "r+f";
    one_layout(&[U; 18], Kind::Stereo, &slots, false);
    // One channel with no position is mono.
    one_layout(&[U], Kind::Mono, &["m"], false);
}

#[test]
fn a_layout_the_table_does_not_know_is_plain_stereo_on_the_first_two() {
    use Speaker::{Other as O, Unknown as U};
    for positions in [
        // 3.0 (left, centre, right): the first two, whatever they are.
        &[L, C, R][..],
        // 4.1, 6.1, a centre pair, two lefts, positions the table has no use for.
        &[L, R, S, S, LFE],
        &[L, R, C, LFE, O, S, S],
        &[C, C],
        &[L, L, R],
        &[L, R, O, O],
        // Some positioned, some not.
        &[L, R, U, U, U, U],
    ] {
        let mut slots = vec!["0"; positions.len()];
        slots[0] = "l+f";
        slots[1] = "r+f";
        one_layout(positions, Kind::Stereo, &slots, false);
    }
}

#[test]
fn the_systems_order_puts_each_speaker_where_the_system_says() {
    // 5.1 in another order (left, centre, right, the rears, the subwoofer last), and stereo and
    // 2.1 with the ears swapped: the slots follow the positions, not the standard order.
    one_layout(
        &[L, C, R, S, S, LFE],
        Kind::FiveOne,
        &["l", "0", "r", "0", "0", "f"],
        false,
    );
    one_layout(&[R, L], Kind::Stereo, &["r+f", "l+f"], false);
    one_layout(&[R, L, LFE], Kind::TwoOne, &["r", "l", "f"], false);
}

#[test]
fn the_setting_overrides_the_systems_layout_and_auto_keeps_it() {
    let device = Layout::from_positions(&[L, C, R, S, S, LFE]);
    assert_eq!(Layout::choose(Speakers::Auto, 6, device), device);
    // A kind asked for is in the standard order, whatever the system said.
    let asked = Layout::choose(Speakers::FiveOne, 6, device);
    assert_eq!(asked, Layout::standard(Kind::FiveOne, 6).expect("fits"));
    assert_eq!((asked.left, asked.right, asked.lfe), (0, 1, Some(3)));
    // One the device has too few channels for is the device's own.
    assert_eq!(Layout::choose(Speakers::SevenOne, 6, device), device);
    // A layout naming a slot past the device is not taken: the count guesses.
    let five = Layout::standard(Kind::FiveOne, 6).expect("fits");
    let mixer: Mixer = Mixer::for_device(RATE, 2, five).expect("a mixer");
    assert_eq!(mixer.layout(), Layout::guess(2));
}

#[test]
fn each_slot_holds_its_layouts_channel_and_every_other_slot_exact_zeros() {
    for channels in [1, 2, 3, 4, 5, 6, 7, 8, 12] {
        for speakers in SPEAKERS {
            let layout = Layout::choose(speakers, channels, Layout::guess(channels));
            let mut mixer = device(RATE, channels, speakers, params());
            assert_eq!(mixer.layout(), layout);
            let want = expected(layout, channels, INSIDE);
            let what = format!("{speakers:?} on {channels}");
            check_device(channels, &mut mixer, &want, &what);
        }
    }
}

/// The limiter sees what the device is given, every channel by one gain: a peak in the feed
/// alone lowers both ears, and their balance does not move.
#[test]
fn a_peak_in_the_feed_alone_lowers_both_ears() {
    let ceiling = params().limiter_ceiling;
    for channels in [3, 6, 8] {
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
    let smooth = 960;
    for (channels, from, to) in [
        (2, Speakers::Auto, Speakers::Mono),
        (6, Speakers::Auto, Speakers::Stereo),
        (6, Speakers::TwoOne, Speakers::FiveOne),
        (3, Speakers::Mono, Speakers::Auto),
        (8, Speakers::Quad, Speakers::SevenOne),
        (8, Speakers::SevenOne, Speakers::TwoOne),
    ] {
        let guess = Layout::guess(channels);
        let mut mixer = device(RATE, channels, from, params());
        let before = Layout::choose(from, channels, guess);
        let after = Layout::choose(to, channels, guess);
        three(&mut mixer, INSIDE);
        run_device(&mut mixer, 1000, 256);
        mixer.command(Command::Speakers(to));
        let out = run_device(&mut mixer, 3500, 256);
        let frames: Vec<&[f32]> = out.chunks_exact(channels).collect();
        // The fade out, in the old layout: its last frame is silence.
        let old = expected(before, channels, INSIDE);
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
        let new = expected(after, channels, INSIDE);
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
        assert_eq!(bits(last), bits(&new));
    }
}

#[test]
fn a_setting_that_makes_the_same_layout_changes_nothing() {
    let mut plain = mixer_on(RATE, 2, params());
    let mut told = mixer_on(RATE, 2, params());
    three(&mut plain, INSIDE);
    three(&mut told, INSIDE);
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
    assert_eq!(told.layout(), Layout::guess(2));
    assert_eq!(&back[back.len() - 2..], &a[a.len() - 2..]);
    let step = |samples: &[f32]| {
        (samples.as_chunks::<2>().0.windows(2))
            .map(|pair| (pair[1][0] - pair[0][0]).abs())
            .fold(0.0, f32::max)
    };
    let line = (0.25 + 0.2) * FRAC_1_SQRT_2 / 960.0;
    assert!(step(&out) <= line * 1.01 && step(&back) <= line * 1.01);
}
