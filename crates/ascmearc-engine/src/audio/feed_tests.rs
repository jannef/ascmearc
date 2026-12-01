//! The feed: a frame's `Audio` as the commands a mixer gets, what it refuses, what waits for
//! a full queue and what does not, and the seam to the sound end to end.

use super::feed::{Feed, Refused};
use super::mix::{Command, Mixer, SLOTS};
use super::test_support::{left, params, run};
use crate::frontend::{Audio, AudioParams, BUS_WORLD, BUSES, Buffer, Play};

const RATE: u32 = 48000;

fn levels() -> AudioParams {
    AudioParams {
        master: 1.0,
        buses: [1.0; BUSES],
        mute_unfocused: true,
    }
}

fn play(buffer: u32) -> Play {
    Play {
        buffer,
        delay: 0.0,
        gain: 1.0,
        pan: -1.0,
        bus: BUS_WORLD,
        priority: 5,
        group: buffer,
        instances: 4,
        duck: 1.0,
    }
}

fn buffer(id: u32, value: f32, length: usize) -> Buffer {
    Buffer {
        id,
        samples: vec![value; length],
    }
}

/// A frame through the feed with a queue that takes everything: the commands, in order.
fn sent(feed: &mut Feed, audio: Audio) -> Vec<Command> {
    let mut commands = Vec::new();
    feed.frame(audio, true, |command| {
        commands.push(command);
        Ok(())
    });
    commands
}

/// The commands' kinds, to read an order by.
fn kinds(commands: &[Command]) -> String {
    let kinds = commands.iter().map(|command| match command {
        Command::Mix(_) => "mix".to_string(),
        Command::Levels { .. } => "levels".to_string(),
        Command::Hush(hushed) => format!("hush:{hushed}"),
        Command::Buffer { slot, .. } => format!("buffer:{slot}"),
        Command::Forget { slot } => format!("forget:{slot}"),
        Command::Play(play) => format!("play:{}", play.slot),
        Command::Stop => "stop".to_string(),
    });
    kinds.collect::<Vec<_>>().join(" ")
}

#[test]
fn a_frame_is_its_commands_in_an_order_that_works() {
    let mut feed = Feed::new(RATE);
    let audio = Audio {
        params: levels(),
        mix: Some(params()),
        buffers: vec![buffer(70, 0.5, 100), buffer(80, 0.25, 100)],
        plays: vec![play(80), play(70)],
        stop: true,
        ..Audio::default()
    };
    // The numbers before anything that needs them; a buffer before its play; the stop
    // before the plays of the frame that asks for it.
    let commands = sent(&mut feed, audio);
    assert_eq!(
        kinds(&commands),
        "mix levels buffer:0 buffer:1 stop play:1 play:0"
    );
    assert_eq!(feed.refused(), Refused::default());
}

#[test]
fn levels_and_the_hush_are_sent_when_they_change() {
    let mut feed = Feed::new(RATE);
    let audio = || Audio {
        params: levels(),
        ..Audio::default()
    };
    assert_eq!(kinds(&sent(&mut feed, audio())), "levels");
    assert_eq!(kinds(&sent(&mut feed, audio())), "");
    let mut quieter = audio();
    quieter.params.buses[3] = 0.5;
    assert_eq!(kinds(&sent(&mut feed, quieter)), "levels");

    // The focus is the host's: lost with the setting on, the mix is hushed; found, it is not.
    let mut commands = Vec::new();
    let mut frame = |audio: Audio, focused: bool| {
        feed.frame(audio, focused, |command| {
            commands.push(command);
            Ok(())
        });
    };
    frame(audio(), false);
    frame(audio(), false);
    frame(audio(), true);
    let mut unmuted = audio();
    unmuted.params.mute_unfocused = false;
    frame(unmuted, false);
    assert_eq!(kinds(&commands), "levels hush:true hush:false");
}

#[test]
fn a_plays_seconds_are_frames_and_its_buffer_is_a_slot() {
    let mut feed = Feed::new(44100);
    sent(
        &mut feed,
        Audio {
            buffers: vec![buffer(5, 0.5, 10), buffer(900, 0.5, 10)],
            ..Audio::default()
        },
    );
    let asked = Play {
        delay: 0.01,
        gain: 0.7,
        pan: 0.3,
        bus: 2,
        priority: 9,
        group: 42,
        instances: 3,
        duck: 0.5,
        ..play(900)
    };
    let commands = sent(
        &mut feed,
        Audio {
            plays: vec![asked],
            ..Audio::default()
        },
    );
    let [Command::Play(got)] = &commands[..] else {
        panic!("{commands:?}");
    };
    let expected = super::mix::Play {
        slot: 1,
        delay: 441,
        gain: 0.7,
        pan: 0.3,
        bus: 2,
        priority: 9,
        group: 42,
        instances: 3,
        duck: 0.5,
    };
    assert_eq!(*got, expected);
}

#[test]
fn what_cannot_play_is_refused_here() {
    let mut feed = Feed::new(RATE);
    let mut broken = buffer(3, 0.5, 100);
    broken.samples[50] = f32::NAN;
    let mut endless = buffer(4, 0.5, 100);
    endless.samples[99] = f32::INFINITY;
    let commands = sent(
        &mut feed,
        Audio {
            buffers: vec![buffer(1, 0.5, 100), buffer(2, 0.5, 0), broken, endless],
            plays: vec![
                play(1),
                play(2),
                play(3),
                play(99),
                Play {
                    delay: f32::NAN,
                    ..play(1)
                },
                Play {
                    delay: -0.001,
                    ..play(1)
                },
                Play {
                    delay: 10.5,
                    ..play(1)
                },
            ],
            ..Audio::default()
        },
    );
    assert_eq!(kinds(&commands), "levels buffer:0 play:0");
    assert_eq!(
        feed.refused(),
        Refused {
            buffers: 3,
            plays: 6
        }
    );
}

#[test]
fn a_forgotten_slot_is_used_again_only_when_its_memory_is_back() {
    let mut feed = Feed::new(RATE);
    let mut mixer = Mixer::new(RATE);
    let frame = |feed: &mut Feed, mixer: &mut Mixer, audio: Audio| {
        let commands = sent(feed, audio);
        let order = kinds(&commands);
        for command in commands {
            assert!(mixer.command(command).is_none());
        }
        order
    };
    let audio = Audio {
        params: levels(),
        mix: Some(params()),
        buffers: vec![buffer(10, 0.5, 4800), buffer(11, 0.25, 4800)],
        plays: vec![play(10)],
        ..Audio::default()
    };
    frame(&mut feed, &mut mixer, audio);
    run(&mut mixer, 100, 64);

    // Forgotten while it plays, and a new buffer in the same frame: the new one gets a new
    // slot, since the old one's is still the mixer's.
    let audio = Audio {
        params: levels(),
        forget: vec![10, 777],
        buffers: vec![buffer(12, 0.125, 4800)],
        plays: vec![play(10), play(12)],
        ..Audio::default()
    };
    assert_eq!(
        frame(&mut feed, &mut mixer, audio),
        "forget:0 buffer:2 play:2"
    );
    assert_eq!(feed.refused().plays, 1);
    assert!(mixer.garbage().is_none());
    run(&mut mixer, 5000, 64);
    let garbage = mixer.garbage().expect("the forgotten buffer");
    assert_eq!(garbage.slot, 0);
    feed.garbage(garbage);

    // Now it is free, and the next buffer takes it.
    let audio = Audio {
        params: levels(),
        buffers: vec![buffer(13, 0.5, 100)],
        ..Audio::default()
    };
    assert_eq!(frame(&mut feed, &mut mixer, audio), "buffer:0");
}

#[test]
fn a_buffer_sent_again_under_its_id_replaces_the_old_one() {
    let mut feed = Feed::new(RATE);
    sent(
        &mut feed,
        Audio {
            buffers: vec![buffer(10, 0.5, 100)],
            ..Audio::default()
        },
    );
    let commands = sent(
        &mut feed,
        Audio {
            buffers: vec![buffer(10, 0.25, 100)],
            plays: vec![play(10)],
            ..Audio::default()
        },
    );
    assert_eq!(kinds(&commands), "forget:0 buffer:1 play:1");
}

#[test]
fn more_buffers_than_slots_are_refused() {
    let mut feed = Feed::new(RATE);
    let buffers = (0..SLOTS as u32 + 2).map(|id| buffer(id, 0.5, 1)).collect();
    let commands = sent(
        &mut feed,
        Audio {
            buffers,
            ..Audio::default()
        },
    );
    assert_eq!(commands.len(), 1 + SLOTS);
    assert_eq!(feed.refused().buffers, 2);
}

#[test]
fn a_full_queue_keeps_what_must_arrive_and_drops_the_plays() {
    let mut feed = Feed::new(RATE);
    let mut commands = Vec::new();
    // A queue with room for two commands a frame.
    let mut frame = |feed: &mut Feed, audio: Audio| {
        let mut room = 2;
        feed.frame(audio, true, |command| {
            if room == 0 {
                return Err(command);
            }
            room -= 1;
            commands.push(command);
            Ok(())
        });
    };
    let audio = Audio {
        params: levels(),
        mix: Some(params()),
        buffers: vec![buffer(1, 0.5, 10), buffer(2, 0.5, 10)],
        plays: vec![play(1)],
        ..Audio::default()
    };
    frame(&mut feed, audio);
    // The play's buffer is still waiting: the play is dropped, not sent ahead of it.
    assert_eq!(feed.waiting(), 2);
    assert_eq!(feed.refused().plays, 1);
    let next = Audio {
        params: levels(),
        plays: vec![play(2), play(1), play(2)],
        ..Audio::default()
    };
    frame(&mut feed, next);
    assert_eq!(feed.waiting(), 0);
    // The queue filled under the plays: the first of them was too late for it.
    assert_eq!(feed.refused().plays, 4);
    assert_eq!(kinds(&commands), "mix levels buffer:0 buffer:1");
}

#[test]
fn garbage_the_feed_did_not_ask_for_unmaps_the_slot() {
    let mut feed = Feed::new(RATE);
    let mut mixer = Mixer::new(RATE);
    // Something else put a buffer in slot 0: the mixer does not take the feed's.
    mixer.command(Command::Buffer {
        slot: 0,
        samples: vec![0.9; 10].into(),
    });
    let commands = sent(
        &mut feed,
        Audio {
            buffers: vec![buffer(10, 0.5, 100)],
            ..Audio::default()
        },
    );
    for command in commands {
        if let Some(garbage) = mixer.command(command) {
            feed.garbage(garbage);
        }
    }
    let commands = sent(
        &mut feed,
        Audio {
            plays: vec![play(10)],
            ..Audio::default()
        },
    );
    assert_eq!(kinds(&commands), "");
    assert_eq!(feed.refused().plays, 1);
}

#[test]
fn the_seam_to_the_sound() {
    let mut feed = Feed::new(RATE);
    let mut mixer = Mixer::new(RATE);
    let audio = Audio {
        params: levels(),
        mix: Some(params()),
        buffers: vec![buffer(1, 0.5, 480)],
        plays: vec![Play {
            delay: 0.005,
            gain: 0.5,
            ..play(1)
        }],
        ..Audio::default()
    };
    for command in sent(&mut feed, audio) {
        assert!(mixer.command(command).is_none());
    }
    let heard = left(&run(&mut mixer, 2000, 256));
    // The numbers came with the levels, so the levels take their 20 ms to arrive: the play,
    // 5 ms in, is under a master and a bus each a quarter of the way up.
    let first = mixer.latency() as usize + 240;
    assert!(heard[..first].iter().all(|&sample| sample == 0.0));
    let level = 241.0_f32 / 960.0;
    assert!(
        (heard[first] - 0.25 * level * level).abs() < 1e-6,
        "{}",
        heard[first]
    );
    assert!(heard[first + 480..].iter().all(|&sample| sample == 0.0));
}
