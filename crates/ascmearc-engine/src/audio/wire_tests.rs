use super::mix::Command;
use super::wire::{LONGEST, read, read_all, read_stream, read_streams, write, write_stream};
use crate::frontend::{BUSES, MixParams, Play, Speakers, StreamCommand};
use std::sync::Arc;

fn mix() -> MixParams {
    MixParams {
        voices: 24,
        steal_fade: 0.008,
        smooth: 0.02,
        duck_attack: 0.01,
        duck_release: 0.4,
        spares: [false, false, true, false, true, false, true],
        limiter_ceiling: 0.891,
        limiter_lookahead: 0.0015,
        limiter_release: 0.08,
        wake: 0.25,
        cache_mb: 32.0,
        resume_fade: 0.375,
        music_kib: 70_000,
        ahead: crate::frontend::RenderAhead {
            lead: 0.075,
            spare_cores: 2,
            most_threads: 8,
        },
    }
}

fn play() -> Play {
    Play {
        buffer: 4095,
        delay: 0.012,
        gain: 0.7,
        pan: -0.25,
        width: 1.0,
        bus: 3,
        priority: 200,
        group: 77,
        instances: 2,
        duck: 0.5,
    }
}

fn every_command() -> Vec<Command> {
    let mut commands = vec![
        Command::Mix(mix()),
        Command::Levels {
            master: 0.36,
            buses: [1.0, 0.5, 0.25, 0.125, 1.0, 0.0, 0.75],
        },
        Command::Hush(true),
        Command::Hush(false),
        Command::Play(play()),
        Command::Stop,
    ];
    for speakers in [
        Speakers::Auto,
        Speakers::Mono,
        Speakers::Stereo,
        Speakers::TwoOne,
        Speakers::Quad,
        Speakers::FiveOne,
        Speakers::SevenOne,
    ] {
        commands.push(Command::Speakers(speakers));
    }
    commands
}

#[test]
fn every_command_reads_back_as_it_was_written() {
    for command in every_command() {
        let mut words = Vec::new();
        write(command, &mut words);
        assert!(words.len() <= LONGEST);
        assert_eq!(read(&words), Some((command, words.len())), "{command:?}");
    }
}

#[test]
fn a_batch_reads_back_in_order() {
    let commands = every_command();
    let mut words = Vec::new();
    for &command in &commands {
        write(command, &mut words);
    }
    let mut read_back = Vec::new();
    assert_eq!(read_all(&words, |c| read_back.push(c)), commands.len());
    assert_eq!(read_back, commands);
}

#[test]
fn a_number_crosses_by_its_bits() {
    // A level that is no number reaches the mixer as it was, for the mixer to refuse.
    let nan = f32::from_bits(0x7fc0_1234);
    let mut words = Vec::new();
    write(
        Command::Levels {
            master: nan,
            buses: [f32::NEG_INFINITY; BUSES],
        },
        &mut words,
    );
    let Some((Command::Levels { master, buses }, _)) = read(&words) else {
        panic!("not read back");
    };
    assert_eq!(master.to_bits(), nan.to_bits());
    assert!(buses.iter().all(|&b| b == f32::NEG_INFINITY));
}

#[test]
fn what_is_not_a_whole_command_is_not_done() {
    let mut words = Vec::new();
    write(Command::Play(play()), &mut words);
    // Cut short: not read, and nothing after it either.
    for cut in 0..words.len() {
        assert_eq!(read(&words[..cut]), None, "cut at {cut}");
    }
    // An unknown tag stops the batch.
    let mut batch = Vec::new();
    write(Command::Stop, &mut batch);
    batch.push(99);
    write(Command::Stop, &mut batch);
    assert_eq!(read_all(&batch, |_| {}), 1);
    // A byte field wider than a byte, a Speakers past the list, a hush that is not 0 or 1.
    let mut wide = words.clone();
    wide[6] = 256 + 3;
    assert_eq!(read(&wide), None);
    assert_eq!(read(&[4, 7]), None);
    assert_eq!(read(&[3, 2]), None);
}

fn every_stream_command() -> Vec<StreamCommand> {
    vec![
        StreamCommand::Play {
            slot: 0,
            piece: 70_000,
            bus: 5,
            gain: 1.0,
            fade: 0.25,
            at: None,
        },
        // A performance joined in the middle: both halves of each word of its mark.
        StreamCommand::Play {
            slot: 1,
            piece: 3,
            bus: 5,
            gain: 0.5,
            fade: 0.5,
            at: Some(crate::frontend::Mark([
                0x1234_5678_9abc_def0,
                1 << 32 | 1_000_000,
            ])),
        },
        StreamCommand::Gain {
            slot: 7,
            gain: 0.5,
            over: 2.0,
        },
        StreamCommand::Set {
            slot: 1,
            control: 65535,
            value: -1.5,
        },
        StreamCommand::Stop { slot: 2, fade: 0.1 },
        StreamCommand::Forget { piece: 3 },
    ]
}

#[test]
fn every_stream_command_reads_back_as_it_was_written_and_a_load_is_not_written() {
    let commands = every_stream_command();
    let mut words = Vec::new();
    for command in &commands {
        let mut one = Vec::new();
        assert!(write_stream(command, &mut one));
        assert_eq!(read_stream(&one), Some((command.clone(), one.len())));
        for cut in 0..one.len() {
            assert_eq!(read_stream(&one[..cut]), None, "{command:?} cut at {cut}");
        }
        words.extend(one);
    }
    let mut read_back = Vec::new();
    assert_eq!(read_streams(&words, |c| read_back.push(c)), commands.len());
    assert_eq!(read_back, commands);
    let load = StreamCommand::Load {
        piece: 1,
        kind: 1,
        bytes: Arc::from(&[1_u8, 2][..]),
    };
    let mut none = Vec::new();
    assert!(!write_stream(&load, &mut none));
    assert!(none.is_empty());
    // A slot wider than a byte, a control wider than 16 bits, and a mixer command's tag.
    assert_eq!(read_stream(&[17, 256, 0, 0]), None);
    assert_eq!(read_stream(&[18, 0, 65536, 0]), None);
    assert_eq!(read_stream(&[6]), None);
}
