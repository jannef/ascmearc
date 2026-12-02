//! The mixer through its doors: what a play is in the output, to the sample and often to the
//! bit; stereo buffers by the matrix and the feed; every level moving without a jump and in the
//! same seconds at every rate; what it lets go of, each item with its name, and never dropped;
//! and the whole mix the same bits in any cut into blocks.

use super::duck::DUCKS;
use super::mix::{Command, Counts, Garbage, MISSES, RATES, REFUSALS, Supply, TABLE};
use super::test_support::{
    Mixer, Step, buffer, hash, largest_step, left, mixer, mixer_on, mixer_with, params, planes,
    play, run, run_script, seconds,
};
use crate::frontend::{
    BUS_ALERTS, BUS_AMBIENCE, BUS_COMBAT, BUS_INTERFACE, BUS_MAGIC, BUS_MUSIC, BUS_WORLD, BUSES,
    Play, Speakers,
};
use std::f32::consts::FRAC_1_SQRT_2;
use std::sync::Arc;

const RATE: u32 = 48000;
/// The limiter's look-ahead at 48 kHz: how late everything comes out.
const LATE: usize = 72;

/// A buffer that is never the same sample twice, and starts and ends at zero as a rendering
/// does.
fn wedge(length: usize) -> Vec<f32> {
    (0..length)
        .map(|index| {
            let rise = index.min(length - 1 - index) as f32;
            if rise == 0.0 {
                0.0
            } else {
                rise * 0.001 * if index % 2 == 0 { 1.0 } else { -0.5 }
            }
        })
        .collect()
}

/// A buffer of one value: what a level does to it is read straight off the output.
fn flat(value: f32, seconds: f32, rate: u32) -> Vec<f32> {
    vec![value; (seconds * rate as f32) as usize]
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|sample| sample.to_bits()).collect()
}

fn refused(mixer: &Mixer) -> u32 {
    mixer.counts().refused
}

/// Everything ready to leave, as a ring with room for all of it would take it.
fn garbage(mixer: &mut Mixer) -> Vec<Garbage<Arc<[f32]>>> {
    let mut taken = Vec::new();
    mixer.garbage(|item| {
        taken.push(item);
        Ok(())
    });
    taken
}

/// The misses reported, as a ring with room would take them.
fn misses(mixer: &mut Mixer) -> Vec<u32> {
    let mut taken = Vec::new();
    mixer.misses(|number| {
        taken.push(number);
        true
    });
    taken
}

/// What crosses to the audio thread can cross: an output moves the mixer there and hands it
/// commands and buffers through its rings, and the garbage comes back the same way.
#[test]
fn the_mixer_and_what_it_is_handed_can_change_threads() {
    fn crosses<T: Send + 'static>() {}
    crosses::<Mixer>();
    crosses::<Command>();
    crosses::<Supply<Arc<[f32]>>>();
    crosses::<Garbage<Arc<[f32]>>>();
}

#[test]
fn a_mixer_is_made_for_every_rate_hardware_offers_and_for_no_other() {
    assert_eq!(RATES, (8000, 768_000));
    for rate in [
        8000, 11025, 44100, 48000, 192_000, 352_800, 384_000, 705_600, 768_000,
    ] {
        let mixer = Mixer::new(rate, 2).expect("a rate hardware offers");
        assert_eq!(mixer.rate(), rate);
    }
    for (rate, channels) in [(7999, 2), (768_001, 2), (1_000_000, 2), (0, 2), (48000, 0)] {
        assert!(
            Mixer::new(rate, channels).is_none(),
            "{rate} Hz, {channels}"
        );
    }
}

#[test]
fn a_mixer_without_its_numbers_plays_nothing() {
    let mut mixer = Mixer::new(RATE, 2).expect("a mixer");
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    buffer(&mut mixer, 0, &flat(0.5, 0.01, RATE));
    mixer.command(Command::Play(play(0)));
    assert_eq!(refused(&mixer), 1);
    assert!(
        run(&mut mixer, 1000, 256)
            .iter()
            .all(|frame| *frame == [0.0; 2])
    );
    assert_eq!(mixer.clock(), 1000);
    assert_eq!(mixer.sounding(), 0);
}

#[test]
fn a_mixer_with_numbers_and_no_levels_is_silent() {
    let mut mixer = Mixer::new(RATE, 2).expect("a mixer");
    mixer.command(Command::Mix(params()));
    buffer(&mut mixer, 0, &flat(0.5, 0.01, RATE));
    mixer.command(Command::Play(play(0)));
    assert_eq!(mixer.sounding(), 1);
    assert!(
        run(&mut mixer, 1000, 256)
            .iter()
            .all(|frame| *frame == [0.0; 2])
    );
}

#[test]
fn a_play_is_its_buffer_a_lookahead_later_to_the_bit() {
    let mut mixer = mixer(RATE);
    assert_eq!(mixer.latency() as usize, LATE);
    let samples = wedge(500);
    buffer(&mut mixer, 3, &samples);
    mixer.command(Command::Play(play(3)));
    let out = run(&mut mixer, 1000, 256);
    let heard = left(&out);
    assert!(heard[..LATE].iter().all(|&sample| sample == 0.0));
    assert_eq!(bits(&heard[LATE..LATE + 500]), bits(&samples));
    assert!(heard[LATE + 500..].iter().all(|&sample| sample == 0.0));
    // Hard left: nothing on the right.
    assert!(out.iter().all(|frame| frame[1] == 0.0));
    assert_eq!(mixer.sounding(), 0);
    assert_eq!(mixer.counts(), Counts::default());
}

#[test]
fn a_delay_is_counted_to_the_sample() {
    for rate in [RATE, 44100, 768_000] {
        for delay in [1, 99, 256, 1000] {
            let mut mixer = mixer(rate);
            let late = mixer.latency() as usize;
            buffer(&mut mixer, 0, &flat(0.25, 0.01, RATE));
            mixer.command(Command::Play(Play {
                delay: seconds(delay, rate),
                ..play(0)
            }));
            let heard = left(&run(&mut mixer, 2000 + late, 300));
            let first = heard.iter().position(|&sample| sample != 0.0);
            assert_eq!(first, Some(late + delay as usize), "{rate} Hz");
        }
    }
}

#[test]
fn pan_is_constant_power_and_gain_is_linear() {
    let samples = flat(0.5, 0.01, RATE);
    let heard = |pan: f32, gain: f32| {
        let mut mixer = mixer(RATE);
        buffer(&mut mixer, 0, &samples);
        mixer.command(Command::Play(Play {
            pan,
            gain,
            ..play(0)
        }));
        run(&mut mixer, 200, 64)[LATE + 10]
    };
    for (pan, gain) in [
        (-1.0, 1.0),
        (-0.6, 0.5),
        (0.0, 1.0),
        (0.3, 0.25),
        (1.0, 0.8),
    ] {
        let [heard_left, heard_right] = heard(pan, gain);
        let angle = (f64::from(pan) + 1.0) * std::f64::consts::FRAC_PI_4;
        assert!((f64::from(heard_left) - 0.5 * f64::from(gain) * angle.cos()).abs() < 1e-7);
        assert!((f64::from(heard_right) - 0.5 * f64::from(gain) * angle.sin()).abs() < 1e-7);
        let power = heard_left * heard_left + heard_right * heard_right;
        assert!((power - 0.25 * gain * gain).abs() < 1e-6, "{pan}: {power}");
    }
    // The middle is `√½` in both ears, to the bit; each end is the one ear exactly, and a pan
    // past an end is the end.
    assert_eq!(heard(0.0, 1.0), [0.5 * FRAC_1_SQRT_2; 2]);
    assert_eq!(heard(-0.0, 1.0), [0.5 * FRAC_1_SQRT_2; 2]);
    assert_eq!(heard(-1.0, 1.0), [0.5, 0.0]);
    assert_eq!(heard(1.0, 1.0), [0.0, 0.5]);
    assert_eq!(heard(-7.0, 1.0), [0.5, 0.0]);
    assert_eq!(heard(7.0, 1.0), [0.0, 0.5]);
    // A pan and its mirror are the same two numbers swapped, to the bit.
    for step in 1..=200 {
        let pan = step as f32 / 200.0;
        let [a, b] = heard(pan, 1.0);
        let [c, d] = heard(-pan, 1.0);
        assert_eq!(
            [a.to_bits(), b.to_bits()],
            [d.to_bits(), c.to_bits()],
            "{pan}"
        );
    }
}

/// §6.2: a stereo buffer is placed by one 2×2 matrix of its pan and its width, and its feed by
/// the gain and `√½` alone.
#[test]
fn a_stereo_buffer_is_placed_by_its_pan_and_its_width() {
    let ears = |left: &[f32], right: &[f32], play: Play| {
        let mut mixer = mixer(RATE);
        planes(&mut mixer, 0, &[left, right], false);
        mixer.command(Command::Play(play));
        run(&mut mixer, 1000, 256)
    };
    let (a, b) = (flat(0.5, 0.01, RATE), flat(0.25, 0.01, RATE));
    // Width 1, hard to a side: that side's own ear, exactly.
    let out = ears(
        &a,
        &b,
        Play {
            pan: -1.0,
            ..play(0)
        },
    )[LATE + 10];
    assert_eq!(out, [0.5, 0.0]);
    let out = ears(
        &a,
        &b,
        Play {
            pan: 1.0,
            ..play(0)
        },
    )[LATE + 10];
    assert_eq!(out, [0.0, 0.25]);
    // Width 1 in the middle: each ear its own, times `√½`.
    let out = ears(
        &a,
        &b,
        Play {
            pan: 0.0,
            ..play(0)
        },
    )[LATE + 10];
    assert_eq!(out, [0.5 * FRAC_1_SQRT_2, 0.25 * FRAC_1_SQRT_2]);
    // Width 0: each ear hears the mid.
    let mid = Play {
        pan: 0.0,
        width: 0.0,
        ..play(0)
    };
    let out = ears(&a, &b, mid)[LATE + 10];
    assert_eq!(out, [0.375 * FRAC_1_SQRT_2; 2]);
    // Half way: `a = 3/4`, `b = 1/4` of the ears, then the pan.
    let half = Play {
        pan: 0.0,
        width: 0.5,
        gain: 2.0,
        ..play(0)
    };
    let [left, right] = ears(&a, &b, half)[LATE + 10];
    let gain = 2.0 * FRAC_1_SQRT_2;
    assert!((left - gain * (0.75 * 0.5 + 0.25 * 0.25)).abs() < 1e-7);
    assert!((right - gain * (0.25 * 0.5 + 0.75 * 0.25)).abs() < 1e-7);
    // A width past its ends is the end; no number is no play.
    let wide = ears(
        &a,
        &b,
        Play {
            width: 9.0,
            ..play(0)
        },
    );
    assert_eq!(wide, ears(&a, &b, play(0)));
    let mut mixer = mixer(RATE);
    planes(&mut mixer, 0, &[&a, &b], false);
    mixer.command(Command::Play(Play {
        width: f32::NAN,
        ..play(0)
    }));
    assert_eq!((refused(&mixer), mixer.sounding()), (1, 0));
}

/// §8.3: a centred stereo buffer whose ears are the same samples comes out exactly as the
/// mono buffer of those samples, at width 1 and at width 0, and the two ears of a centred play
/// are equal bits.
#[test]
fn a_centred_stereo_buffer_of_one_signal_is_the_mono_buffer_to_the_bit() {
    let samples = wedge(3000);
    let centred = |gain: f32| Play {
        pan: 0.0,
        gain,
        ..play(0)
    };
    for gain in [1.0, 0.3, 1.7] {
        let mut mono = mixer(RATE);
        buffer(&mut mono, 0, &samples);
        mono.command(Command::Play(centred(gain)));
        let mono = run(&mut mono, 3200, 256);
        assert!(
            mono.iter()
                .all(|[left, right]| left.to_bits() == right.to_bits())
        );
        assert!(mono.iter().any(|frame| frame[0] != 0.0));
        for width in [1.0, 0.0] {
            let mut stereo = mixer(RATE);
            planes(&mut stereo, 0, &[&samples, &samples], false);
            stereo.command(Command::Play(Play {
                width,
                ..centred(gain)
            }));
            let stereo = run(&mut stereo, 3200, 256);
            let differs = (mono.iter().zip(&stereo))
                .position(|(a, b)| a.map(f32::to_bits) != b.map(f32::to_bits));
            assert_eq!(differs, None, "gain {gain}, width {width}");
        }
    }
}

/// The feed goes to the LFE channel times the play's gain and `√½`, wherever the play is
/// panned and however wide; on a stereo device it is folded into both ears.
#[test]
fn the_feed_is_not_moved_by_the_pan() {
    let silent = flat(0.0, 0.01, RATE);
    let feed = flat(0.5, 0.01, RATE);
    for (pan, width) in [(-1.0, 1.0), (0.0, 0.0), (0.7, 0.3), (1.0, 1.0)] {
        for channels in [&[&silent[..]][..], &[&silent, &silent]] {
            let mut mixer = mixer(RATE);
            let mut all = channels.to_vec();
            all.push(&feed);
            planes(&mut mixer, 0, &all, true);
            mixer.command(Command::Play(Play {
                pan,
                width,
                gain: 0.5,
                ..play(0)
            }));
            let out = run(&mut mixer, 1000, 256)[LATE + 10];
            assert_eq!(out, [0.5 * 0.5 * FRAC_1_SQRT_2; 2], "{pan} {width}");
        }
    }
}

#[test]
fn each_bus_has_its_level_and_the_master_is_over_all() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.5, 0.5, RATE));
    let mut levels = [1.0; BUSES];
    levels[usize::from(BUS_COMBAT)] = 0.5;
    mixer.command(Command::Levels {
        master: 0.5,
        buses: levels,
    });
    run(&mut mixer, 2000, 256);
    for (bus, expected) in [(BUS_WORLD, 0.25), (BUS_COMBAT, 0.125), (BUS_MUSIC, 0.25)] {
        mixer.command(Command::Stop);
        run(&mut mixer, 1000, 256);
        mixer.command(Command::Play(Play { bus, ..play(0) }));
        assert_eq!(run(&mut mixer, 500, 256)[400], [expected, 0.0], "bus {bus}");
    }
}

/// The frames, counted from a level change, after which the output first holds `value`.
fn arrival(heard: &[f32], value: f32) -> Option<usize> {
    heard.iter().position(|&sample| sample == value)
}

#[test]
fn a_level_arrives_in_the_same_seconds_at_every_rate_and_block_size() {
    for rate in [8000, 44100, 48000, 96000, 192_000, 384_000, 768_000] {
        for block in [1, 64, 256, 4096] {
            let mut mixer = mixer(rate);
            let late = mixer.latency() as usize;
            buffer(&mut mixer, 0, &flat(0.5, 0.2, rate));
            mixer.command(Command::Play(play(0)));
            run(&mut mixer, late + 100, block);
            mixer.command(Command::Levels {
                master: 0.25,
                buses: [1.0; BUSES],
            });
            let heard = left(&run(&mut mixer, rate as usize / 10, block));
            let heard = &heard[late..];
            // 20 ms: there on that frame, half way at 10 ms, and never a jump on the way.
            let frames = (0.02 * f64::from(rate)).round() as usize;
            assert_eq!(
                arrival(heard, 0.125),
                Some(frames - 1),
                "{rate} Hz, {block}"
            );
            let half = heard[frames / 2 - 1];
            assert!((half - 0.3125).abs() < 1e-5, "{rate} Hz, {block}: {half}");
            let step = 0.375 / frames as f32;
            let steps = heard[..frames + 10]
                .windows(2)
                .map(|pair| pair[0] - pair[1]);
            assert!(
                steps
                    .clone()
                    .all(|change| (0.0..=step * 1.01).contains(&change))
            );
        }
    }
}

#[test]
fn the_focus_fade_goes_out_and_comes_back_without_a_jump() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.5, 1.0, RATE));
    mixer.command(Command::Play(play(0)));
    run(&mut mixer, 1000, 256);
    mixer.command(Command::Hush(true));
    let out = run(&mut mixer, 2000, 256);
    assert_eq!(arrival(&left(&out)[LATE..], 0.0), Some(959));
    assert!(largest_step(&out) <= 0.5 / 960.0 * 1.01);
    mixer.command(Command::Hush(false));
    let out = run(&mut mixer, 2000, 256);
    assert_eq!(arrival(&left(&out)[LATE..], 0.5), Some(959));
    assert!(largest_step(&out) <= 0.5 / 960.0 * 1.01);
}

/// #2468: the focus lost and got back within a fade, again and again, a command at the start
/// of any block (a window clicked away from and back to): the fade turns where it is and the
/// mix never jumps by more than a frame of the fade.
#[test]
fn a_focus_that_flickers_turns_the_fade_where_it_is_without_a_jump() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.5, 2.0, RATE));
    mixer.command(Command::Play(play(0)));
    let mut out = run(&mut mixer, 1000, 256);
    for (hushed, frames) in [
        (true, 300),
        (false, 100),
        (true, 700),
        (false, 64),
        (true, 2000),
    ] {
        mixer.command(Command::Hush(hushed));
        out.extend(run(&mut mixer, frames, 64));
    }
    assert!(largest_step(&out[1000..]) <= 0.5 / 960.0 * 1.01);
    assert_eq!(*left(&out).last().expect("frames"), 0.0);
}

#[test]
fn a_voice_that_gives_way_fades_over_the_steal_fade_and_is_never_cut() {
    let mut numbers = params();
    numbers.voices = 1;
    let mut mixer = mixer_with(RATE, numbers);
    buffer(&mut mixer, 0, &flat(0.5, 1.0, RATE));
    buffer(&mut mixer, 1, &flat(0.25, 1.0, RATE));
    mixer.command(Command::Play(play(0)));
    run(&mut mixer, 1000, 256);

    // Weaker than what sounds: dropped, and nothing changes.
    mixer.command(Command::Play(Play {
        priority: 4,
        ..play(1)
    }));
    assert_eq!(mixer.counts().dropped, 1);
    assert_eq!(mixer.sounding(), 1);

    // Its equal: the first gives way, over 8 ms (384 frames), while the newcomer sounds.
    mixer.command(Command::Play(play(1)));
    assert_eq!(mixer.sounding(), 2);
    let heard = left(&run(&mut mixer, 1000, 256));
    let heard = &heard[LATE..];
    for (frame, &sample) in heard[..384].iter().enumerate() {
        let fade = 1.0 - (frame + 1) as f32 / 384.0;
        assert!(
            (sample - (0.25 + 0.5 * fade)).abs() < 1e-6,
            "frame {frame}: {sample}"
        );
    }
    assert!(heard[383..].iter().all(|&sample| sample == 0.25));
    assert_eq!(mixer.sounding(), 1);
}

#[test]
fn a_group_at_its_instances_gives_up_its_own_voice() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.125, 1.0, RATE));
    buffer(&mut mixer, 1, &flat(0.25, 1.0, RATE));
    // Another group's voice, weaker than everything: it is not the one that goes.
    mixer.command(Command::Play(Play {
        priority: 0,
        ..play(1)
    }));
    for _ in 0..3 {
        mixer.command(Command::Play(Play {
            instances: 2,
            ..play(0)
        }));
    }
    assert_eq!(mixer.sounding(), 4);
    let heard = left(&run(&mut mixer, 1000, 256));
    assert_eq!(heard[LATE + 500], 0.5);
    assert_eq!(mixer.sounding(), 3);
}

#[test]
fn a_voice_told_to_go_before_it_began_never_sounds() {
    let mut numbers = params();
    numbers.voices = 1;
    let mut mixer = mixer_with(RATE, numbers);
    buffer(&mut mixer, 0, &flat(0.5, 0.1, RATE));
    buffer(&mut mixer, 1, &flat(0.25, 0.1, RATE));
    mixer.command(Command::Play(Play {
        delay: seconds(500, RATE),
        duck: 0.5,
        ..play(0)
    }));
    mixer.command(Command::Play(Play {
        delay: seconds(600, RATE),
        ..play(1)
    }));
    let heard = left(&run(&mut mixer, 3000, 256));
    assert!(heard.iter().all(|&sample| sample == 0.0 || sample == 0.25));
    assert_eq!(
        heard.iter().position(|&sample| sample != 0.0),
        Some(LATE + 600)
    );
    // And one with no delay, stopped before a frame was made, makes none.
    let mut mixer = mixer_with(RATE, numbers);
    buffer(&mut mixer, 0, &flat(0.5, 0.1, RATE));
    mixer.command(Command::Play(play(0)));
    mixer.command(Command::Stop);
    assert!(
        run(&mut mixer, 1000, 256)
            .iter()
            .all(|frame| *frame == [0.0; 2])
    );
    assert_eq!(mixer.sounding(), 0);
}

#[test]
fn stop_fades_every_play() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.25, 1.0, RATE));
    mixer.command(Command::Play(play(0)));
    mixer.command(Command::Play(Play {
        delay: seconds(5000, RATE),
        ..play(0)
    }));
    run(&mut mixer, 1000, 256);
    assert_eq!(mixer.sounding(), 2);
    mixer.command(Command::Stop);
    let out = run(&mut mixer, 384, 256);
    assert_eq!(mixer.sounding(), 0);
    assert!(largest_step(&out) <= 0.25 / 384.0 * 1.01);
    // The fade's last frames are still in the limiter's look-ahead; then silence.
    let out = run(&mut mixer, 10000, 256);
    assert!(out[LATE..].iter().all(|frame| *frame == [0.0; 2]));
}

#[test]
fn a_duck_holds_the_other_buses_down_from_the_plays_first_sample() {
    for delay in [0, 1000] {
        let mut mixer = mixer(RATE);
        buffer(&mut mixer, 0, &flat(0.5, 2.0, RATE));
        buffer(&mut mixer, 1, &vec![0.0; 4800]);
        mixer.command(Command::Play(play(0)));
        mixer.command(Command::Play(Play {
            bus: BUS_ALERTS,
            pan: 1.0,
            ..play(0)
        }));
        run(&mut mixer, 1000, 256);
        let thunder = Play {
            bus: BUS_MAGIC,
            duck: 0.25,
            delay: seconds(delay, RATE),
            ..play(1)
        };
        mixer.command(Command::Play(thunder));
        let out = run(&mut mixer, 30000, 256);
        let world = &left(&out)[LATE + delay as usize..];
        // Down over 10 ms (480 frames) to the duck, back over 0.4 s (19200), in lines.
        assert_eq!(world[0], 0.5);
        assert!((world[240] - 0.5 * 0.625).abs() < 1e-6);
        assert_eq!(world[480], 0.125);
        assert!((world[480 + 9600] - 0.5 * 0.625).abs() < 1e-6);
        assert_eq!(world[480 + 19200], 0.5);
        assert!(world[480 + 19200..].iter().all(|&sample| sample == 0.5));
        assert!(largest_step(&out) <= 0.375 / 480.0 * 1.01);
        // The alerts' bus is one a duck spares: untouched, to the bit.
        assert!(out[LATE..].iter().all(|frame| frame[1] == 0.5));
    }
}

#[test]
fn a_play_never_ducks_its_own_bus() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.5, 1.0, RATE));
    mixer.command(Command::Play(Play {
        bus: BUS_MAGIC,
        ..play(0)
    }));
    mixer.command(Command::Play(Play {
        bus: BUS_MAGIC,
        pan: 1.0,
        duck: 0.1,
        ..play(0)
    }));
    let out = run(&mut mixer, 10000, 256);
    assert!(out[LATE..].iter().all(|frame| *frame == [0.5, 0.5]));
}

#[test]
fn ducks_past_the_table_are_counted_and_their_plays_still_sound() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.01, 0.1, RATE));
    for _ in 0..DUCKS + 2 {
        mixer.command(Command::Play(Play {
            duck: 0.5,
            instances: 99,
            ..play(0)
        }));
    }
    let heard = left(&run(&mut mixer, 1000, 256));
    assert_eq!(mixer.counts().unducked, 2);
    assert!((heard[LATE + 100] - 0.01 * (DUCKS + 2) as f32).abs() < 1e-6);
}

// What it lets go of.

#[test]
fn a_forgotten_buffer_comes_back_by_its_number_once_nothing_plays_it() {
    let mut mixer = mixer(RATE);
    let samples: Arc<[f32]> = flat(0.5, 0.05, RATE).into();
    let supply = Supply::Buffer {
        number: 7,
        channels: 1,
        lfe: false,
        samples: Arc::clone(&samples),
    };
    assert!(mixer.supply(supply).is_ok());
    mixer.command(Command::Play(play(7)));
    run(&mut mixer, 100, 64);
    assert!(garbage(&mut mixer).is_empty());
    assert!(mixer.supply(Supply::Forget { number: 7 }).is_ok());
    // Still playing: it is kept, and plays on to its end; but it starts no more.
    assert!(garbage(&mut mixer).is_empty());
    mixer.command(Command::Play(play(7)));
    assert_eq!(mixer.counts().missed, 1);
    let heard = left(&run(&mut mixer, 2400, 64));
    assert_eq!(heard[2000], 0.5);
    assert_eq!(mixer.sounding(), 0);
    let back = garbage(&mut mixer);
    assert_eq!(back.len(), 1);
    let Garbage::Buffer {
        number,
        samples: back,
    } = &back[0]
    else {
        panic!("{back:?}");
    };
    assert_eq!(*number, 7);
    assert!(Arc::ptr_eq(back, &samples), "the same buffer, not a copy");
    assert!(garbage(&mut mixer).is_empty());
    // The place is free again.
    buffer(&mut mixer, 7, &samples);
    mixer.command(Command::Play(play(7)));
    assert_eq!(mixer.sounding(), 1);
}

/// §2.6: an item the garbage ring cannot take stays where it is, does not sound, and is offered
/// again; nothing after it is offered before it. The work is the items, not the table.
#[test]
fn garbage_the_ring_cannot_take_stays_and_is_offered_again() {
    let mut mixer = mixer(RATE);
    for number in [3, 1, 4000] {
        buffer(&mut mixer, number, &flat(0.5, 0.01, RATE));
        assert!(mixer.supply(Supply::Forget { number }).is_ok());
    }
    // A refused one, too: its number is held.
    let refused: Arc<[f32]> = vec![0.25; 8].into();
    let supply = Supply::Buffer {
        number: 1,
        channels: 1,
        lfe: false,
        samples: Arc::clone(&refused),
    };
    assert!(mixer.supply(supply).is_ok());
    let mut offered = Vec::new();
    let mut room = 2;
    mixer.garbage(|item| {
        let name = match &item {
            Garbage::Buffer { number, .. } => format!("buffer {number}"),
            Garbage::Refused { number, .. } => format!("refused {number}"),
            Garbage::Stream { .. } => panic!("no stream here"),
        };
        offered.push(name);
        if room == 0 {
            return Err(item);
        }
        room -= 1;
        Ok(())
    });
    // The refused first, then the forgotten, the last forgotten first; the third was refused
    // by the ring and stays, and the one behind it was not offered.
    assert_eq!(offered, ["refused 1", "buffer 4000", "buffer 1"]);
    // It cannot be played, and its place cannot be filled, while it waits.
    mixer.command(Command::Play(play(1)));
    assert_eq!(mixer.sounding(), 0);
    let again = Supply::Buffer {
        number: 1,
        channels: 1,
        lfe: false,
        samples: Arc::clone(&refused),
    };
    assert!(mixer.supply(again).is_ok());
    let back = garbage(&mut mixer);
    assert_eq!(
        back.iter()
            .map(|item| match item {
                Garbage::Buffer { number, .. } => (false, *number),
                Garbage::Refused { number, .. } => (true, *number),
                Garbage::Stream { .. } => panic!("no stream here"),
            })
            .collect::<Vec<_>>(),
        [(true, 1), (false, 1), (false, 3)]
    );
    assert!(garbage(&mut mixer).is_empty());
}

/// A whole table forgotten at once (a new sound set) comes back in one call, each buffer once,
/// with no voice reading it.
#[test]
fn a_whole_table_forgotten_comes_back_each_buffer_once() {
    let mut mixer = mixer(RATE);
    let samples: Arc<[f32]> = vec![0.5; 4].into();
    for number in 0..TABLE as u32 {
        let supply = Supply::Buffer {
            number,
            channels: 1,
            lfe: false,
            samples: Arc::clone(&samples),
        };
        assert!(mixer.supply(supply).is_ok());
    }
    for number in 0..TABLE as u32 {
        assert!(mixer.supply(Supply::Forget { number }).is_ok());
    }
    let mut numbers: Vec<u32> = (garbage(&mut mixer).into_iter())
        .map(|item| match item {
            Garbage::Buffer { number, .. } => number,
            Garbage::Refused { .. } => panic!("none refused"),
            Garbage::Stream { .. } => panic!("no stream here"),
        })
        .collect();
    numbers.sort_unstable();
    assert_eq!(numbers, (0..TABLE as u32).collect::<Vec<_>>());
    assert!(garbage(&mut mixer).is_empty() && mixer.let_go().is_none());
}

#[test]
fn a_buffer_the_mixer_does_not_take_comes_back_with_its_name() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &[0.5; 10]);
    let offers: [(u32, u8, bool, Vec<f32>); 6] = [
        // Its place is held.
        (0, 1, false, vec![0.25; 4]),
        // Outside the table.
        (TABLE as u32, 1, false, vec![0.25; 4]),
        // No frames.
        (1, 1, false, vec![]),
        // No rendering has three channels, or none.
        (2, 3, false, vec![0.25; 6]),
        (2, 0, true, vec![0.25; 6]),
        // Planes of unequal length.
        (2, 2, true, vec![0.25; 7]),
    ];
    for (number, channels, lfe, samples) in offers.clone() {
        let supply = Supply::Buffer {
            number,
            channels,
            lfe,
            samples: samples.into(),
        };
        assert!(mixer.supply(supply).is_ok());
    }
    assert_eq!(refused(&mixer), 6);
    let back = garbage(&mut mixer);
    let names: Vec<(u32, Vec<f32>)> = (back.into_iter())
        .map(|item| match item {
            Garbage::Refused { number, samples } => (number, samples.to_vec()),
            Garbage::Stream { .. } => panic!("no stream here"),
            Garbage::Buffer { .. } => panic!("only refusals"),
        })
        .collect();
    let offered: Vec<(u32, Vec<f32>)> = (offers.into_iter())
        .map(|(number, _, _, samples)| (number, samples))
        .collect();
    assert_eq!(names, offered);
    // Its own buffer is still there.
    mixer.command(Command::Play(play(0)));
    assert_eq!(mixer.sounding(), 1);
    // A forget of nothing does nothing.
    for number in [1, 9999, TABLE as u32] {
        assert!(mixer.supply(Supply::Forget { number }).is_ok());
    }
    assert_eq!(refused(&mixer), 9);
}

#[test]
fn with_no_room_to_keep_a_refusal_the_supply_is_given_back_untouched() {
    let mut mixer = mixer(RATE);
    let bad = |number: u32| Supply::Buffer {
        number,
        channels: 1,
        lfe: false,
        samples: Arc::from(vec![0.0_f32; 0]),
    };
    for number in 0..REFUSALS as u32 {
        assert!(mixer.can_supply());
        assert!(mixer.supply(bad(number)).is_ok());
    }
    assert!(!mixer.can_supply());
    let Err(Supply::Buffer { number, .. }) = mixer.supply(bad(99)) else {
        panic!("given back");
    };
    assert_eq!(number, 99);
    // A forget needs no room.
    assert!(mixer.supply(Supply::Forget { number: 5 }).is_ok());
    assert_eq!(garbage(&mut mixer).len(), REFUSALS);
    assert!(mixer.can_supply());
}

/// §2.6: when the device closes the mixer lets go of everything it holds, one item a call,
/// each with its name: what sounds, what is forgotten, what it refused.
#[test]
fn let_go_hands_back_everything_it_holds() {
    let mut mixer = mixer(RATE);
    for number in [0, 9, TABLE as u32 - 1] {
        buffer(&mut mixer, number, &flat(0.5, 0.5, RATE));
    }
    mixer.command(Command::Play(play(9)));
    run(&mut mixer, 100, 64);
    assert!(mixer.supply(Supply::Forget { number: 9 }).is_ok());
    let refusal = Supply::Buffer {
        number: 0,
        channels: 1,
        lfe: false,
        samples: Arc::from(vec![0.0_f32; 3]),
    };
    assert!(mixer.supply(refusal).is_ok());
    let mut back = Vec::new();
    while let Some(item) = mixer.let_go() {
        back.push(match item {
            Garbage::Buffer { number, .. } => (false, number),
            Garbage::Refused { number, .. } => (true, number),
            Garbage::Stream { .. } => panic!("no stream here"),
        });
    }
    assert_eq!(
        back,
        [(true, 0), (false, 0), (false, 9), (false, TABLE as u32 - 1)]
    );
    assert_eq!(mixer.sounding(), 0);
    assert!(mixer.let_go().is_none());
    assert!(garbage(&mut mixer).is_empty());
    // It holds nothing, and takes buffers again.
    buffer(&mut mixer, 9, &flat(0.5, 0.5, RATE));
    mixer.command(Command::Play(play(9)));
    assert_eq!(mixer.sounding(), 1);
}

/// docs/design/audio.md §10, PR 6b: a play that comes before its buffer is ready is dropped, not
/// kept: the buffer that arrives after it sounds at the next play, and never late.
#[test]
fn a_play_before_its_buffer_is_ready_is_dropped() {
    let mut mixer = mixer(RATE);
    mixer.command(Command::Play(play(3)));
    assert_eq!((mixer.counts().missed, mixer.sounding()), (1, 0));
    buffer(&mut mixer, 3, &flat(0.5, 0.05, RATE));
    let heard = left(&run(&mut mixer, 2400, 64));
    assert!(heard.iter().all(|&sample| sample == 0.0), "nothing late");
    assert_eq!(mixer.sounding(), 0);
    mixer.command(Command::Play(play(3)));
    assert_eq!(mixer.sounding(), 1);
    assert!(left(&run(&mut mixer, 2400, 64)).contains(&0.5));
}

/// §2.6: a missing buffer is reported once, not once a play; a report the ring cannot take is
/// dropped, and the next play reports it again.
#[test]
fn a_missed_buffer_is_reported_once() {
    let mut mixer = mixer(RATE);
    for _ in 0..100 {
        mixer.command(Command::Play(play(5)));
    }
    assert_eq!(mixer.counts().missed, 100);
    assert_eq!(misses(&mut mixer), [5]);
    mixer.command(Command::Play(play(5)));
    assert!(misses(&mut mixer).is_empty());

    // The ring full: none, and the next play reports.
    mixer.command(Command::Play(play(6)));
    let mut tried = 0;
    mixer.misses(|_| {
        tried += 1;
        false
    });
    assert_eq!(tried, 1);
    mixer.command(Command::Play(play(6)));
    assert_eq!(misses(&mut mixer), [6]);

    // Once a buffer has come under the number, a miss of it is news again.
    buffer(&mut mixer, 5, &flat(0.5, 0.01, RATE));
    assert!(mixer.supply(Supply::Forget { number: 5 }).is_ok());
    assert_eq!(garbage(&mut mixer).len(), 1);
    mixer.command(Command::Play(play(5)));
    assert_eq!(misses(&mut mixer), [5]);

    // More missed numbers than are kept between two calls: the rest are reported later.
    for number in 100..100 + MISSES as u32 + 3 {
        mixer.command(Command::Play(play(number)));
    }
    assert_eq!(misses(&mut mixer).len(), MISSES);
    for number in 100..100 + MISSES as u32 + 3 {
        mixer.command(Command::Play(play(number)));
    }
    assert_eq!(misses(&mut mixer), [164, 165, 166]);
    // A number outside the table is no buffer at all: refused, not missed.
    mixer.command(Command::Play(play(TABLE as u32)));
    assert!(misses(&mut mixer).is_empty());
    assert_eq!(refused(&mixer), 1);
}

#[test]
fn a_command_with_a_number_out_of_range_does_nothing() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.5, 0.1, RATE));
    let bad = [
        Play {
            buffer: u32::MAX,
            ..play(0)
        },
        Play {
            gain: f32::NAN,
            ..play(0)
        },
        Play {
            gain: f32::INFINITY,
            ..play(0)
        },
        Play {
            gain: -0.5,
            ..play(0)
        },
        Play {
            pan: f32::NAN,
            ..play(0)
        },
        Play {
            pan: f32::INFINITY,
            ..play(0)
        },
        Play {
            width: f32::NAN,
            ..play(0)
        },
        Play {
            width: f32::INFINITY,
            ..play(0)
        },
        Play {
            bus: BUSES as u8,
            ..play(0)
        },
        Play {
            delay: 10.001,
            ..play(0)
        },
        Play {
            delay: -0.001,
            ..play(0)
        },
        Play {
            delay: f32::NAN,
            ..play(0)
        },
        Play {
            duck: f32::NAN,
            ..play(0)
        },
        Play {
            duck: f32::NEG_INFINITY,
            ..play(0)
        },
    ];
    for (index, play) in bad.into_iter().enumerate() {
        mixer.command(Command::Play(play));
        assert_eq!(refused(&mixer) as usize, index + 1, "{play:?}");
    }
    assert_eq!(mixer.sounding(), 0);
    // No instances is the pool's rule, not a bad number: dropped.
    mixer.command(Command::Play(Play {
        instances: 0,
        ..play(0)
    }));
    assert_eq!(mixer.counts().dropped, 1);

    // A level that is no level leaves that level where it was, and the others move.
    let mut levels = [0.5; BUSES];
    levels[usize::from(BUS_WORLD)] = f32::NAN;
    mixer.command(Command::Levels {
        master: -1.0,
        buses: levels,
    });
    assert_eq!(refused(&mixer), 15);
    mixer.command(Command::Play(play(0)));
    mixer.command(Command::Play(Play {
        bus: BUS_COMBAT,
        pan: 1.0,
        ..play(0)
    }));
    assert_eq!(run(&mut mixer, 2000, 256)[1500], [0.5, 0.25]);
}

#[test]
fn the_numbers_are_held_within_their_ranges() {
    let mut numbers = params();
    numbers.voices = 100_000;
    numbers.steal_fade = f32::NAN;
    numbers.smooth = -3.0;
    numbers.duck_attack = f32::INFINITY;
    numbers.limiter_lookahead = 5.0;
    numbers.limiter_ceiling = 7.0;
    numbers.limiter_release = f32::NAN;
    let mut mixer = mixer_with(RATE, numbers);
    // The look-ahead is the longest there is room for, 10 ms.
    assert_eq!(mixer.latency(), 480);
    buffer(&mut mixer, 0, &flat(0.5, 0.01, RATE));
    for _ in 0..200 {
        mixer.command(Command::Play(Play {
            instances: 255,
            ..play(0)
        }));
    }
    // 64 sound; with no time to fade, the ones that gave way hold their places until the
    // next frame is made, and when those are full the newcomers are dropped.
    assert_eq!(mixer.sounding(), 128);
    assert_eq!(mixer.counts().dropped, 72);
    let out = run(&mut mixer, 2000, 256);
    assert!(out.iter().flatten().all(|sample| sample.abs() <= 1.0));
    assert!(out.iter().any(|frame| frame[0] == 1.0));
}

/// A gain or a level past [`GAIN_MAX`](super::mix::GAIN_MAX) is held at it, so finite numbers
/// can never make the sum infinite (which the limiter would take as silence).
#[test]
fn gains_past_their_ceiling_are_held_at_it() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.5, 0.1, RATE));
    mixer.command(Command::Levels {
        master: 3e38,
        buses: [3e38; BUSES],
    });
    for _ in 0..24 {
        mixer.command(Command::Play(Play {
            gain: f32::MAX,
            instances: 24,
            ..play(0)
        }));
    }
    let ceiling = params().limiter_ceiling;
    let out = run(&mut mixer, 3000, 256);
    assert!(out.iter().flatten().all(|sample| sample.abs() <= ceiling));
    assert!(out[2000][0] > ceiling * 0.999, "{:?}", out[2000]);
}

#[test]
fn the_limiter_holds_the_ceiling_under_a_full_pool() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.9, 0.2, RATE));
    for index in 0..24 {
        let pan = index as f32 / 12.0 - 1.0;
        mixer.command(Command::Play(Play {
            pan,
            instances: 24,
            ..play(0)
        }));
    }
    let ceiling = params().limiter_ceiling;
    let out = run(&mut mixer, 12000, 256);
    assert!(out.iter().flatten().all(|sample| sample.abs() <= ceiling));
    assert!(out[5000][0] > ceiling * 0.999 || out[5000][1] > ceiling * 0.999);
}

#[test]
fn samples_past_the_last_whole_frame_are_silence() {
    let mut mixer = mixer(RATE);
    let mut out = [9.0; 7];
    mixer.process(&mut out);
    assert_eq!(out, [0.0; 7]);
    assert_eq!(mixer.clock(), 3);
    mixer.process(&mut []);
    assert_eq!(mixer.clock(), 3);
    let mut mixer = mixer_on(RATE, 6, params());
    let mut out = [9.0; 17];
    mixer.process(&mut out);
    assert_eq!(out, [0.0; 17]);
    assert_eq!(mixer.clock(), 2);
}

// The whole mix.

/// A little of everything: mono and stereo buffers, with and without a feed, plays that wait,
/// duck, give way and are stopped, pans and widths, levels that move, the focus lost and found,
/// the speakers changed and changed back, and enough of it at once that the limiter works.
fn everything(mixer: &mut Mixer) -> Vec<(u64, Step)> {
    buffer(mixer, 0, &wedge(3000));
    buffer(mixer, 1, &flat(0.4, 0.2, RATE));
    buffer(mixer, 2, &wedge(9000));
    let low: Vec<f32> = wedge(4000).iter().map(|sample| sample * 0.7).collect();
    planes(
        mixer,
        3,
        &[&wedge(4000), &flat(-0.2, 4000.0 / 48000.0, RATE), &low],
        true,
    );
    planes(mixer, 4, &[&wedge(2500), &low[..2500]], true);
    let mut levels = [1.0; BUSES];
    levels[usize::from(BUS_MUSIC)] = 0.5;
    levels[usize::from(BUS_AMBIENCE)] = 0.7;
    let at = |frames: u32| seconds(frames, RATE);
    let mut script = vec![
        (
            0,
            Step::Play(Play {
                pan: 0.2,
                ..play(0)
            }),
        ),
        (
            0,
            Step::Play(Play {
                delay: at(333),
                pan: -0.3,
                bus: BUS_COMBAT,
                ..play(2)
            }),
        ),
        (
            0,
            Step::Play(Play {
                delay: at(100),
                pan: 0.4,
                width: 0.6,
                gain: 0.8,
                bus: BUS_AMBIENCE,
                ..play(3)
            }),
        ),
        (500, Step::Levels(0.8, levels)),
        (
            901,
            Step::Play(Play {
                bus: BUS_MAGIC,
                duck: 0.3,
                delay: at(77),
                gain: 1.5,
                ..play(1)
            }),
        ),
        (1500, Step::Hush(true)),
        (1900, Step::Hush(false)),
        (
            2600,
            Step::Play(Play {
                bus: BUS_INTERFACE,
                pan: 0.9,
                instances: 1,
                ..play(0)
            }),
        ),
        (
            2777,
            Step::Play(Play {
                bus: BUS_INTERFACE,
                pan: 0.9,
                instances: 1,
                ..play(0)
            }),
        ),
        (5000, Step::Speakers(Speakers::Mono)),
        (
            6000,
            Step::Play(Play {
                pan: -0.5,
                width: 0.0,
                bus: BUS_MUSIC,
                ..play(4)
            }),
        ),
        (7500, Step::Speakers(Speakers::Auto)),
        (9000, Step::Stop),
    ];
    // A crowd, loud enough together to pass the ceiling.
    for index in 0..30 {
        let crowd = Play {
            gain: 0.9,
            pan: index as f32 / 15.0 - 1.0,
            bus: BUS_ALERTS,
            priority: (index % 4) as u8,
            instances: 30,
            delay: at(index * 13),
            ..play(1)
        };
        script.push((3000, Step::Play(crowd)));
    }
    script.sort_by_key(|(at, _)| *at);
    script
}

fn whole_mix(channels: usize, blocks: &[usize]) -> Vec<f32> {
    let mut mixer = mixer_on(RATE, channels, params());
    let script = everything(&mut mixer);
    let out = run_script(&mut mixer, script, 12000, blocks);
    assert_eq!(mixer.sounding(), 0, "it all ends");
    out
}

#[test]
fn the_mix_is_the_same_bits_in_any_cut_into_blocks() {
    for channels in [2, 3] {
        let whole = whole_mix(channels, &[12000]);
        let ceiling = params().limiter_ceiling;
        assert!(whole.iter().all(|sample| sample.abs() <= ceiling));
        assert!(
            whole.iter().any(|&sample| sample > ceiling * 0.999),
            "the limiter worked"
        );
        for blocks in [
            &[1][..],
            &[7],
            &[64],
            &[256],
            &[441],
            &[1024, 3, 129, 1, 500],
        ] {
            let cut = whole_mix(channels, blocks);
            let differs = (whole.iter().zip(&cut)).position(|(a, b)| a.to_bits() != b.to_bits());
            assert_eq!(differs, None, "{channels} channels in blocks of {blocks:?}");
        }
    }
}

/// The mix of [`everything`] is these bits: on this machine twice, and on every platform (the
/// arithmetic is IEEE in a fixed order, and the two transcendental calls are libm's).
#[test]
fn the_mix_is_the_same_bits_every_time_and_everywhere() {
    for (channels, expected) in [
        (2, 11_401_315_388_713_012_293),
        (3, 5_245_131_807_429_178_240),
    ] {
        let first = whole_mix(channels, &[256]);
        assert_eq!(hash(&first), hash(&whole_mix(channels, &[256])));
        assert_eq!(
            hash(&first),
            expected,
            "the mix on {channels} channels changed"
        );
    }
}
