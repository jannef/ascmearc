use super::mix::Command;
use super::wire::{LONGEST, read, read_all, write};
use crate::frontend::{BUSES, MixParams, Play, Speakers};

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
