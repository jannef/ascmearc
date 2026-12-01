//! The mixer through its two doors, commands and stream events: what a play is in the output,
//! to the sample and often to the bit; every level moving without a jump and in the same
//! seconds at every rate; and the whole mix the same bits in any cut into blocks.

use super::duck::DUCKS;
use super::mix::{Command, Counts, Mixer, Play, SLOTS};
use super::ramp::Ramp;
use super::stream::{Change, QUEUE, StreamEvent};
use super::test_support::{
    Step, buffer, largest_step, left, mixer, mixer_with, params, play, run, run_script, start, tone,
};
use crate::frontend::{
    BUS_ALERTS, BUS_AMBIENCE, BUS_COMBAT, BUS_INTERFACE, BUS_MAGIC, BUS_MUSIC, BUS_WORLD, BUSES,
};
use ascmearc_synth::{render, stats};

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

/// A streaming voice's samples at the level the tests start one at.
fn half(samples: &[f32]) -> Vec<f32> {
    samples.iter().map(|sample| sample * 0.5).collect()
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|sample| sample.to_bits()).collect()
}

fn refused(mixer: &Mixer) -> u32 {
    mixer.counts().refused
}

/// What crosses to the audio thread can cross: an output moves the mixer there, and sends it
/// commands and events through its queues.
#[test]
fn the_mixer_and_what_it_is_handed_can_change_threads() {
    fn crosses<T: Send + 'static>() {}
    crosses::<Mixer>();
    crosses::<Command>();
    crosses::<StreamEvent>();
    crosses::<super::mix::Garbage>();
}

#[test]
fn a_mixer_without_its_numbers_plays_nothing() {
    let mut mixer = Mixer::new(RATE);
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
    assert_eq!(mixer.sounding(), (0, 0));
}

#[test]
fn a_mixer_with_numbers_and_no_levels_is_silent() {
    let mut mixer = Mixer::new(RATE);
    mixer.command(Command::Mix(params()));
    buffer(&mut mixer, 0, &flat(0.5, 0.01, RATE));
    mixer.command(Command::Play(play(0)));
    assert_eq!(mixer.sounding(), (1, 0));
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
    assert_eq!(mixer.sounding(), (0, 0));
    assert_eq!(mixer.counts(), Counts::default());
}

#[test]
fn a_delay_is_counted_to_the_sample() {
    for delay in [1, 99, 256, 1000] {
        let mut mixer = mixer(RATE);
        let samples = flat(0.25, 0.01, RATE);
        buffer(&mut mixer, 0, &samples);
        mixer.command(Command::Play(Play { delay, ..play(0) }));
        let heard = left(&run(&mut mixer, 2000, 300));
        let first = heard.iter().position(|&sample| sample != 0.0);
        assert_eq!(first, Some(LATE + delay as usize));
    }
}

#[test]
fn pan_is_constant_power_and_gain_is_linear() {
    let samples = flat(0.5, 0.01, RATE);
    for (pan, gain) in [
        (-1.0, 1.0),
        (-0.6, 0.5),
        (0.0, 1.0),
        (0.3, 0.25),
        (1.0, 0.8),
    ] {
        let mut mixer = mixer(RATE);
        buffer(&mut mixer, 0, &samples);
        mixer.command(Command::Play(Play {
            pan,
            gain,
            ..play(0)
        }));
        let [heard_left, heard_right] = run(&mut mixer, 200, 64)[LATE + 10];
        let angle = (f64::from(pan) + 1.0) * std::f64::consts::FRAC_PI_4;
        assert!((f64::from(heard_left) - 0.5 * f64::from(gain) * angle.cos()).abs() < 1e-7);
        assert!((f64::from(heard_right) - 0.5 * f64::from(gain) * angle.sin()).abs() < 1e-7);
        let power = heard_left * heard_left + heard_right * heard_right;
        assert!((power - 0.25 * gain * gain).abs() < 1e-6, "{pan}: {power}");
    }
    // The middle is the same in both ears, and a pan past an end is the end.
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &samples);
    mixer.command(Command::Play(Play {
        pan: 0.0,
        ..play(0)
    }));
    let frame = run(&mut mixer, 200, 64)[LATE + 10];
    assert!((frame[0] - frame[1]).abs() < 1e-7);
    let mut mixer = self::mixer(RATE);
    buffer(&mut mixer, 0, &samples);
    mixer.command(Command::Play(Play {
        pan: -7.0,
        ..play(0)
    }));
    assert_eq!(run(&mut mixer, 200, 64)[LATE + 10], [0.5, 0.0]);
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
    for rate in [8000, 44100, 48000, 96000, 192_000] {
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
    assert_eq!(mixer.sounding(), (1, 0));

    // Its equal: the first gives way, over 8 ms (384 frames), while the newcomer sounds.
    mixer.command(Command::Play(play(1)));
    assert_eq!(mixer.sounding(), (2, 0));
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
    assert_eq!(mixer.sounding(), (1, 0));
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
    assert_eq!(mixer.sounding(), (4, 0));
    let heard = left(&run(&mut mixer, 1000, 256));
    assert_eq!(heard[LATE + 500], 0.5);
    assert_eq!(mixer.sounding(), (3, 0));
}

#[test]
fn a_voice_told_to_go_before_it_began_never_sounds() {
    let mut numbers = params();
    numbers.voices = 1;
    let mut mixer = mixer_with(RATE, numbers);
    buffer(&mut mixer, 0, &flat(0.5, 0.1, RATE));
    buffer(&mut mixer, 1, &flat(0.25, 0.1, RATE));
    mixer.command(Command::Play(Play {
        delay: 500,
        duck: 0.5,
        ..play(0)
    }));
    mixer.command(Command::Play(Play {
        delay: 600,
        ..play(1)
    }));
    let heard = left(&run(&mut mixer, 3000, 256));
    assert!(heard.iter().all(|&sample| sample == 0.0 || sample == 0.25));
    assert_eq!(
        heard.iter().position(|&sample| sample != 0.0),
        Some(LATE + 600)
    );
}

#[test]
fn stop_fades_every_play_and_leaves_the_streams() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.25, 1.0, RATE));
    mixer.command(Command::Play(play(0)));
    mixer.command(Command::Play(Play {
        delay: 5000,
        ..play(0)
    }));
    let sound = tone(440.0, 1.0);
    assert!(mixer.stream(start(&mixer, 0, 1, &sound)));
    run(&mut mixer, 1000, 256);
    assert_eq!(mixer.sounding(), (2, 1));
    mixer.command(Command::Stop);
    let out = run(&mut mixer, 384, 256);
    assert_eq!(mixer.sounding(), (0, 1));
    // The play fell a 384th of its level a frame; the tone under it moves far less in one.
    assert!(largest_step(&out) < 0.25 / 384.0 + 0.06);
    let out = run(&mut mixer, 10000, 256);
    assert!(
        out.iter().any(|frame| frame[0].abs() > 0.4),
        "the stream plays on"
    );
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
            delay,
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
        // The alerts' bus is not one a duck holds: untouched, to the bit.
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

#[test]
fn a_forgotten_buffer_comes_back_once_nothing_plays_it() {
    let mut mixer = mixer(RATE);
    let samples = flat(0.5, 0.05, RATE);
    buffer(&mut mixer, 7, &samples);
    mixer.command(Command::Play(play(7)));
    run(&mut mixer, 100, 64);
    assert!(mixer.garbage().is_none());
    mixer.command(Command::Forget { slot: 7 });
    // Still playing: it is kept, and plays on to its end; but it starts no more.
    assert!(mixer.garbage().is_none());
    mixer.command(Command::Play(play(7)));
    assert_eq!(refused(&mixer), 1);
    let heard = left(&run(&mut mixer, 2400, 64));
    assert_eq!(heard[2000], 0.5);
    assert_eq!(mixer.sounding(), (0, 0));
    let garbage = mixer.garbage().expect("the buffer");
    assert_eq!(garbage.slot, 7);
    assert_eq!(*garbage.samples, *samples);
    assert!(mixer.garbage().is_none());
    // The slot is free again.
    buffer(&mut mixer, 7, &samples);
    mixer.command(Command::Play(play(7)));
    assert_eq!(mixer.sounding(), (1, 0));
}

#[test]
fn a_buffer_the_mixer_does_not_take_comes_straight_back() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &[0.5; 10]);
    for (slot, samples) in [
        (0, vec![0.25; 4]),
        (SLOTS as u16, vec![0.25; 4]),
        (1, vec![]),
    ] {
        let back = mixer.command(Command::Buffer {
            slot,
            samples: samples.clone().into(),
        });
        let back = back.expect("not taken");
        assert_eq!((back.slot, &*back.samples), (slot, &*samples));
    }
    assert_eq!(refused(&mixer), 3);
    mixer.command(Command::Forget { slot: 1 });
    mixer.command(Command::Forget { slot: 9999 });
    assert_eq!(refused(&mixer), 5);
    mixer.command(Command::Forget { slot: 0 });
    mixer.command(Command::Forget { slot: 0 });
    assert_eq!(refused(&mixer), 6);
    assert!(mixer.garbage().is_some());
    assert!(mixer.garbage().is_none());
}

#[test]
fn a_command_with_a_number_out_of_range_does_nothing() {
    let mut mixer = mixer(RATE);
    buffer(&mut mixer, 0, &flat(0.5, 0.1, RATE));
    let bad = [
        Play { slot: 1, ..play(0) },
        Play {
            slot: u16::MAX,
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
            bus: BUSES as u8,
            ..play(0)
        },
        Play {
            delay: 10 * RATE + 1,
            ..play(0)
        },
        Play {
            duck: f32::NAN,
            ..play(0)
        },
    ];
    for (index, play) in bad.into_iter().enumerate() {
        mixer.command(Command::Play(play));
        assert_eq!(refused(&mixer) as usize, index + 1, "{play:?}");
    }
    assert_eq!(mixer.sounding(), (0, 0));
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
    assert_eq!(refused(&mixer), 10);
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
    numbers.streams = 100_000;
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
    assert_eq!(mixer.sounding(), (128, 0));
    assert_eq!(mixer.counts().dropped, 72);
    let out = run(&mut mixer, 2000, 256);
    assert!(out.iter().flatten().all(|sample| sample.abs() <= 1.0));
    assert!(out.iter().any(|frame| frame[0] == 1.0));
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
fn an_odd_sample_at_the_end_is_silence() {
    let mut mixer = mixer(RATE);
    let mut out = [9.0; 7];
    mixer.process(&mut out);
    assert_eq!(out, [0.0; 7]);
    assert_eq!(mixer.clock(), 3);
    mixer.process(&mut []);
    assert_eq!(mixer.clock(), 3);
}

// Streaming voices.

#[test]
fn a_stream_starts_on_its_frame_and_is_the_synthesisers_samples() {
    let sound = tone(440.0, 0.05);
    let rendered = half(&render(&sound, RATE, 9).expect("a sound"));
    for (at, block) in [(0, 256), (1000, 256), (1001, 64), (12345, 4096), (77, 1)] {
        let mut mixer = mixer(RATE);
        assert!(mixer.stream(start(&mixer, at, 9, &sound)));
        let heard = left(&run(&mut mixer, 20000, block));
        let from = at as usize + LATE;
        assert!(heard[..from].iter().all(|&sample| sample == 0.0), "{at}");
        assert_eq!(
            bits(&heard[from..from + rendered.len()]),
            bits(&rendered),
            "{at}"
        );
        assert!(
            heard[from + rendered.len()..]
                .iter()
                .all(|&sample| sample == 0.0)
        );
        // A note needs no "off": its place is free when it has made its last sample.
        assert_eq!(mixer.sounding(), (0, 0));
        assert_eq!(mixer.counts(), Counts::default());
    }
}

#[test]
fn a_late_event_is_applied_on_the_next_frame_and_counted() {
    let sound = tone(440.0, 0.05);
    let rendered = half(&render(&sound, RATE, 9).expect("a sound"));
    let mut mixer = mixer(RATE);
    run(&mut mixer, 500, 256);
    assert!(mixer.stream(start(&mixer, 10, 9, &sound)));
    // And one out of order behind one that is not yet due: it waits its turn, and is late.
    assert!(mixer.stream(start(&mixer, 2000, 9, &sound)));
    assert!(mixer.stream(start(&mixer, 1500, 9, &sound)));
    let heard = left(&run(&mut mixer, 1000, 256));
    assert_eq!(mixer.counts().late, 1);
    assert_eq!(bits(&heard[LATE..LATE + 800]), bits(&rendered[..800]));
    run(&mut mixer, 1000, 256);
    assert_eq!(mixer.counts().late, 2);
    assert_eq!(mixer.sounding(), (0, 3));
}

#[test]
fn a_level_moves_a_voice_in_a_line_from_its_frame() {
    let sound = tone(220.0, 1.0);
    let rendered = render(&sound, RATE, 4).expect("a sound");
    let mut mixer = mixer(RATE);
    assert!(mixer.stream(start(&mixer, 0, 4, &sound)));
    // A swell and a fall, the second sent before the first has arrived.
    let level = |at, gain, over| StreamEvent {
        at,
        change: Change::Level { key: 4, gain, over },
    };
    assert!(mixer.stream(level(1000, 0.125, 4800)));
    assert!(mixer.stream(level(3000, 0.8, 100)));
    // Another key's event does not reach it.
    assert!(mixer.stream(StreamEvent {
        at: 3000,
        change: Change::Level {
            key: 5,
            gain: 0.0,
            over: 0
        },
    }));
    let heard = left(&run(&mut mixer, 6000, 256));
    let mut ramp = Ramp::at(0.5);
    for (frame, &sample) in rendered[..6000 - LATE].iter().enumerate() {
        match frame {
            1000 => ramp.aim(0.125, 4800),
            3000 => ramp.aim(0.8, 100),
            _ => {}
        }
        let expected = sample * ramp.advance();
        assert_eq!(
            heard[frame + LATE].to_bits(),
            expected.to_bits(),
            "frame {frame}"
        );
    }
}

#[test]
fn a_track_level_is_over_the_voices_on_it_and_stays_as_it_was_left() {
    let sound = tone(220.0, 1.0);
    let rendered = render(&sound, RATE, 4).expect("a sound");
    let mut mixer = mixer(RATE);
    let on_track = |mixer: &Mixer, at, track| {
        let mut event = start(mixer, at, 4, &sound);
        if let Change::Start(start) = &mut event.change {
            start.track = track;
        }
        event
    };
    let level = |at, track, gain, over| StreamEvent {
        at,
        change: Change::Track { track, gain, over },
    };
    assert!(mixer.stream(on_track(&mixer, 0, 1)));
    assert!(mixer.stream(level(500, 1, 0.5, 1000)));
    assert!(mixer.stream(level(500, 2, 0.0, 0)));
    assert!(mixer.stream(level(500, 9, 0.0, 0)));
    let heard = left(&run(&mut mixer, 3000, 256));
    assert_eq!(refused(&mixer), 1);
    assert_eq!(heard[LATE + 400].to_bits(), (rendered[400] * 0.5).to_bits());
    // Half way: 501 of the 1000 steps, the first on the event's own frame.
    assert!((heard[LATE + 1000] - rendered[1000] * 0.5 * 0.7495).abs() < 1e-6);
    assert_eq!(
        heard[LATE + 2000].to_bits(),
        (rendered[2000] * 0.25).to_bits()
    );

    // A voice started later on a track is under the level the track was left at.
    run(&mut mixer, 60000, 256);
    assert_eq!(mixer.sounding(), (0, 0));
    assert!(mixer.stream(on_track(&mixer, 70000, 1)));
    assert!(mixer.stream(on_track(&mixer, 130_000, 2)));
    let heard = left(&run(&mut mixer, 120_000, 256));
    assert_eq!(
        heard[7000 + LATE + 2000].to_bits(),
        (rendered[2000] * 0.25).to_bits()
    );
    assert!(heard[67000 + LATE..].iter().all(|&sample| sample == 0.0));
}

#[test]
fn a_track_level_moves_while_nothing_sounds() {
    let sound = tone(220.0, 0.1);
    let rendered = render(&sound, RATE, 4).expect("a sound");
    let mut mixer = mixer(RATE);
    assert!(mixer.stream(StreamEvent {
        at: 0,
        change: Change::Track {
            track: 3,
            gain: 0.5,
            over: 1000
        },
    }));
    let mut event = start(&mixer, 2000, 4, &sound);
    if let Change::Start(start) = &mut event.change {
        start.track = 3;
    }
    assert!(mixer.stream(event));
    let heard = left(&run(&mut mixer, 3000, 256));
    assert_eq!(
        heard[2000 + LATE + 400].to_bits(),
        (rendered[400] * 0.25).to_bits()
    );
}

#[test]
fn an_ended_voice_fades_and_frees_its_place() {
    let sound = tone(220.0, 3.0);
    let mut mixer = mixer(RATE);
    for key in [1, 2, 2] {
        assert!(mixer.stream(start(&mixer, 0, key, &sound)));
    }
    let end = |at, key, over| StreamEvent {
        at,
        change: Change::End { key, over },
    };
    assert!(mixer.stream(end(1000, 2, 480)));
    // Ended again, it keeps its first fade; and a level no longer moves it.
    assert!(mixer.stream(end(1100, 2, 100_000)));
    assert!(mixer.stream(StreamEvent {
        at: 1100,
        change: Change::Level {
            key: 2,
            gain: 1.0,
            over: 0
        },
    }));
    run(&mut mixer, 1479, 256);
    assert_eq!(mixer.sounding(), (0, 3));
    run(&mut mixer, 1, 256);
    assert_eq!(mixer.sounding(), (0, 1));

    // With no time, it is gone on its frame; and silence ends them all.
    assert!(mixer.stream(start(&mixer, 2000, 3, &sound)));
    assert!(mixer.stream(end(2100, 3, 0)));
    run(&mut mixer, 620, 256);
    assert_eq!(mixer.sounding(), (0, 2));
    run(&mut mixer, 1, 256);
    assert_eq!(mixer.sounding(), (0, 1));
    assert!(mixer.stream(StreamEvent {
        at: 3000,
        change: Change::Silence { over: 48 },
    }));
    let out = run(&mut mixer, 3000, 256);
    assert_eq!(mixer.sounding(), (0, 0));
    assert!(
        out[900 + LATE + 48..]
            .iter()
            .all(|frame| *frame == [0.0; 2])
    );
}

#[test]
fn streams_and_plays_never_take_each_others_places() {
    let mut numbers = params();
    numbers.voices = 1;
    numbers.streams = 2;
    let mut mixer = mixer_with(RATE, numbers);
    buffer(&mut mixer, 0, &flat(0.1, 1.0, RATE));
    mixer.command(Command::Play(play(0)));
    let sound = tone(220.0, 1.0);
    for key in 0..3 {
        assert!(mixer.stream(start(&mixer, 0, key, &sound)));
    }
    run(&mut mixer, 1, 1);
    // The third note made the oldest give way; the play was not asked.
    assert_eq!(mixer.sounding(), (1, 3));
    run(&mut mixer, 384, 256);
    assert_eq!(mixer.sounding(), (1, 2));
    mixer.command(Command::Play(Play {
        priority: 9,
        ..play(0)
    }));
    run(&mut mixer, 384, 256);
    assert_eq!(mixer.sounding(), (1, 2));
    assert_eq!(mixer.counts(), Counts::default());
}

#[test]
fn a_part_of_one_instance_is_monophonic_each_note_fading_the_last() {
    let mut mixer = mixer(RATE);
    let mono = |mixer: &Mixer, at, key, freq| {
        let mut event = start(mixer, at, key, &tone(freq, 1.0));
        if let Change::Start(start) = &mut event.change {
            start.group = 77;
            start.instances = 1;
        }
        event
    };
    assert!(mixer.stream(mono(&mixer, 0, 1, 220.0)));
    assert!(mixer.stream(mono(&mixer, 4800, 2, 330.0)));
    run(&mut mixer, 4800, 256);
    assert_eq!(mixer.sounding(), (0, 1));
    let out = run(&mut mixer, 384, 256);
    assert_eq!(mixer.sounding(), (0, 1));
    // No click where the notes meet: the two sines move 0.015 and 0.022 a frame at most.
    assert!(largest_step(&out) < 0.04);
}

#[test]
fn the_queue_holds_what_is_not_due_and_says_when_it_is_full() {
    let mut mixer = mixer(RATE);
    let later = |at| StreamEvent {
        at,
        change: Change::Silence { over: 0 },
    };
    assert_eq!(mixer.stream_room(), QUEUE);
    for index in 0..QUEUE {
        assert!(mixer.stream(later(1000 + index as u64)));
    }
    assert_eq!(mixer.stream_room(), 0);
    assert!(!mixer.stream(later(5000)));
    assert_eq!(mixer.counts().overflowed, 1);
    run(&mut mixer, 1100, 256);
    assert_eq!(mixer.stream_room(), 100);
    // Round the ring's end.
    for index in 0..100 {
        assert!(mixer.stream(later(2000 + index)));
    }
    run(&mut mixer, 2000, 256);
    assert_eq!(mixer.stream_room(), QUEUE);
}

#[test]
fn a_stream_event_with_a_number_out_of_range_does_nothing() {
    let sound = tone(220.0, 0.1);
    let mut mixer = mixer(RATE);
    let mut bad = Vec::new();
    for change in 0..4 {
        let mut event = start(&mixer, 0, 1, &sound);
        if let Change::Start(start) = &mut event.change {
            match change {
                0 => start.bus = 7,
                1 => start.track = 4,
                2 => start.gain = f32::NAN,
                _ => start.pan = f32::NAN,
            }
        }
        bad.push(event);
    }
    bad.push(StreamEvent {
        at: 0,
        change: Change::Level {
            key: 1,
            gain: -1.0,
            over: 0,
        },
    });
    bad.push(StreamEvent {
        at: 0,
        change: Change::Track {
            track: 0,
            gain: f32::INFINITY,
            over: 0,
        },
    });
    for event in bad {
        assert!(mixer.stream(event));
    }
    run(&mut mixer, 10, 256);
    assert_eq!(refused(&mixer), 6);
    assert_eq!(mixer.sounding(), (0, 0));
}

// The whole mix.

/// A little of everything: plays that wait, duck, give way and are stopped, levels that
/// move, the focus lost and found, a few notes with their levels and tracks moving, and
/// enough of it at once that the limiter works.
fn everything(mixer: &mut Mixer) -> Vec<(u64, Step)> {
    buffer(mixer, 0, &wedge(3000));
    buffer(mixer, 1, &flat(0.4, 0.2, RATE));
    buffer(mixer, 2, &wedge(9000));
    let low = tone(110.0, 0.4);
    let high = tone(660.0, 0.2);
    let stream = |at, change| Step::Stream(StreamEvent { at, change });
    let mut levels = [1.0; BUSES];
    levels[usize::from(BUS_MUSIC)] = 0.5;
    levels[usize::from(BUS_AMBIENCE)] = 0.7;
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
                delay: 333,
                pan: -0.3,
                bus: BUS_COMBAT,
                ..play(2)
            }),
        ),
        (0, Step::Stream(start(mixer, 100, 1, &low))),
        (0, Step::Stream(start(mixer, 1777, 2, &high))),
        (
            0,
            stream(
                2500,
                Change::Level {
                    key: 1,
                    gain: 0.3,
                    over: 3000,
                },
            ),
        ),
        (
            0,
            stream(
                4000,
                Change::Track {
                    track: 0,
                    gain: 0.6,
                    over: 1234,
                },
            ),
        ),
        (500, Step::Levels(0.8, levels)),
        (
            901,
            Step::Play(Play {
                bus: BUS_MAGIC,
                duck: 0.3,
                delay: 77,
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
        (6000, Step::Stream(start(mixer, 6500, 3, &high))),
        (6000, stream(7000, Change::End { key: 3, over: 500 })),
        (9000, Step::Stop),
        (9100, stream(9100, Change::Silence { over: 300 })),
    ];
    // A crowd, loud enough together to pass the ceiling.
    for index in 0..30 {
        let crowd = Play {
            gain: 0.9,
            pan: index as f32 / 15.0 - 1.0,
            bus: BUS_ALERTS,
            priority: (index % 4) as u8,
            instances: 30,
            delay: index * 13,
            ..play(1)
        };
        script.push((3000, Step::Play(crowd)));
    }
    script.sort_by_key(|(at, _)| *at);
    script
}

fn whole_mix(blocks: &[usize]) -> Vec<f32> {
    let mut mixer = mixer(RATE);
    let script = everything(&mut mixer);
    let out = run_script(&mut mixer, script, 12000, blocks);
    assert_eq!(mixer.sounding(), (0, 0), "it all ends");
    out
}

#[test]
fn the_mix_is_the_same_bits_in_any_cut_into_blocks() {
    let whole = whole_mix(&[12000]);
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
        let cut = whole_mix(blocks);
        let differs = (whole.iter().zip(&cut)).position(|(a, b)| a.to_bits() != b.to_bits());
        assert_eq!(differs, None, "in blocks of {blocks:?}");
    }
}

/// The mix of [`everything`] is these bits: on this machine twice, and on every platform (the
/// arithmetic is IEEE in a fixed order, and the two transcendental calls are libm's).
#[test]
fn the_mix_is_the_same_bits_every_time_and_everywhere() {
    let first = whole_mix(&[256]);
    assert_eq!(stats::hash(&first), stats::hash(&whole_mix(&[256])));
    assert_eq!(
        stats::hash(&first),
        15_781_781_321_684_925_089,
        "the mix changed"
    );
}
