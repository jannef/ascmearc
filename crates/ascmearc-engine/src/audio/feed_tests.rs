//! The feed: a frame's `Audio` forwarded as the commands a mixer gets, in an order that works;
//! what is sent only when it changes; what waits for a full ring and what does not; and the
//! seam to the sound end to end.

use super::feed::Feed;
use super::mix::Command;
use super::test_support::{Mixer, buffer, mixer, params, run};
use crate::frontend::{Audio, AudioParams, BUS_WORLD, BUSES, Play, SoundSet, Speakers};
use std::sync::Arc;

fn levels() -> AudioParams {
    AudioParams {
        master: 1.0,
        buses: [1.0; BUSES],
        mute_unfocused: true,
        speakers: Speakers::Auto,
    }
}

fn play(buffer: u32) -> Play {
    Play {
        buffer,
        delay: 0.0,
        gain: 1.0,
        pan: -1.0,
        width: 1.0,
        bus: BUS_WORLD,
        priority: 5,
        group: buffer,
        instances: 4,
        duck: 1.0,
    }
}

/// A frame through the feed with a ring that takes everything: the commands, in order.
fn sent(feed: &mut Feed, audio: &Audio, focused: bool) -> Vec<Command> {
    let mut commands = Vec::new();
    feed.frame(audio, focused, |command| {
        commands.push(command);
        true
    });
    commands
}

/// The commands' kinds, to read an order by.
fn kinds(commands: &[Command]) -> String {
    let kinds = commands.iter().map(|command| match command {
        Command::Mix(_) => "mix".to_string(),
        Command::Levels { .. } => "levels".to_string(),
        Command::Hush(hushed) => format!("hush:{hushed}"),
        Command::Speakers(speakers) => format!("speakers:{speakers:?}"),
        Command::Play(play) => format!("play:{}", play.buffer),
        Command::Stop => "stop".to_string(),
    });
    kinds.collect::<Vec<_>>().join(" ")
}

#[test]
fn a_frame_is_its_commands_in_an_order_that_works() {
    let mut feed = Feed::new();
    let audio = Audio {
        params: levels(),
        mix: Some(params()),
        sounds: Some(SoundSet {
            kind: 1,
            bytes: Arc::from(vec![1, 2, 3]),
        }),
        plays: vec![play(80), play(70)],
        stop: true,
        streams: Vec::new(),
    };
    // The numbers before anything that needs them; the stop before the plays of the frame
    // that asks for it. The sound set is not the feed's.
    let commands = sent(&mut feed, &audio, true);
    assert_eq!(kinds(&commands), "mix levels stop play:80 play:70");
    // A play is forwarded as it came: its seconds, its buffer's number.
    assert_eq!(commands[3], Command::Play(play(80)));
    assert_eq!(feed.dropped(), 0);
}

#[test]
fn levels_the_hush_and_the_speakers_are_sent_when_they_change() {
    let mut feed = Feed::new();
    let audio = || Audio {
        params: levels(),
        ..Audio::default()
    };
    assert_eq!(kinds(&sent(&mut feed, &audio(), true)), "levels");
    assert_eq!(kinds(&sent(&mut feed, &audio(), true)), "");
    let mut quieter = audio();
    quieter.params.buses[3] = 0.5;
    assert_eq!(kinds(&sent(&mut feed, &quieter, true)), "levels");
    // A level that is no number is sent once, for the mixer to refuse.
    let mut broken = audio();
    broken.params.master = f32::NAN;
    assert_eq!(kinds(&sent(&mut feed, &broken, true)), "levels");
    assert_eq!(kinds(&sent(&mut feed, &broken, true)), "");

    // The focus is the host's: lost with the setting on, the mix is hushed; found, it is not.
    let mut feed = Feed::new();
    let mut commands = Vec::new();
    let mut frame = |audio: Audio, focused: bool| commands.extend(sent(&mut feed, &audio, focused));
    frame(audio(), false);
    frame(audio(), false);
    frame(audio(), true);
    let mut unmuted = audio();
    unmuted.params.mute_unfocused = false;
    frame(unmuted, false);
    let mut mono = audio();
    mono.params.speakers = Speakers::Mono;
    frame(mono.clone(), true);
    frame(mono, true);
    assert_eq!(
        kinds(&commands),
        "levels hush:true hush:false speakers:Mono"
    );
}

#[test]
fn a_full_ring_keeps_what_must_arrive_and_drops_the_plays() {
    let mut feed = Feed::new();
    let audio = Audio {
        params: levels(),
        mix: Some(params()),
        plays: vec![play(1), play(2)],
        stop: true,
        ..Audio::default()
    };
    // Room for one: the numbers go, the rest waits, and the plays are dropped.
    let mut room = 1;
    let mut commands = Vec::new();
    feed.frame(&audio, true, |command| {
        if room == 0 {
            return false;
        }
        room -= 1;
        commands.push(command);
        true
    });
    assert_eq!(kinds(&commands), "mix");
    assert_eq!(feed.dropped(), 2);
    // The next frame, with room: what waited goes first, in its order, and then this frame's
    // plays. The numbers are not sent twice.
    let next = Audio {
        params: levels(),
        plays: vec![play(3)],
        ..Audio::default()
    };
    assert_eq!(kinds(&sent(&mut feed, &next, true)), "levels stop play:3");
    // A play that finds the ring full drops those behind it too.
    let mut room = 1;
    let crowd = Audio {
        params: levels(),
        plays: vec![play(4), play(5), play(6)],
        ..Audio::default()
    };
    let mut commands = Vec::new();
    feed.frame(&crowd, true, |command| {
        if room == 0 {
            return false;
        }
        room -= 1;
        commands.push(command);
        true
    });
    assert_eq!(kinds(&commands), "play:4");
    assert_eq!(feed.dropped(), 4);
}

/// A device reopened is a new mixer, and the client sends its numbers only when they change:
/// the feed sends the new mixer the last ones, with the levels, the hush, and the speakers, and
/// a play sounds.
#[test]
fn a_new_mixer_gets_everything_again() {
    let mut first = mixer(48000);
    buffer(&mut first, 0, &[0.5; 4800]);
    let mut feed = Feed::new();
    let mut audio = Audio {
        params: levels(),
        mix: Some(params()),
        ..Audio::default()
    };
    audio.params.speakers = Speakers::Mono;
    feed.frame(&audio, false, |command| {
        first.command(command);
        true
    });

    // The new mixer, at another rate, with nothing sent to it yet.
    let mut second = Mixer::new(44100, 2).expect("a rate and channels a mixer takes");
    buffer(&mut second, 0, &[0.5; 4410]);
    feed.reopened();
    let next = Audio {
        mix: None,
        plays: vec![play(0)],
        ..audio
    };
    let mut commands = Vec::new();
    feed.frame(&next, false, |command| {
        commands.push(command);
        second.command(command);
        true
    });
    assert_eq!(
        kinds(&commands),
        "mix levels hush:true speakers:Mono play:0"
    );
    assert_eq!(second.counts().refused, 0);
    assert_eq!(second.sounding(), 1);
    // Sent once: the frame after sends nothing it has.
    let quiet = Audio {
        plays: Vec::new(),
        ..next
    };
    assert_eq!(kinds(&sent(&mut feed, &quiet, false)), "");
}

/// The seam to the sound: a frame's `Audio` through the feed into a mixer, which plays the
/// buffer its set-up thread was handed under the play's number.
#[test]
fn the_seam_to_the_sound() {
    let mut mixer = mixer(48000);
    buffer(&mut mixer, 12, &[0.5; 4800]);
    let mut feed = Feed::new();
    let audio = Audio {
        params: AudioParams {
            master: 0.5,
            ..levels()
        },
        plays: vec![Play {
            delay: 0.002,
            ..play(12)
        }],
        ..Audio::default()
    };
    feed.frame(&audio, true, |command| {
        mixer.command(command);
        true
    });
    let out = run(&mut mixer, 2000, 256);
    // Two milliseconds are 96 frames, behind the limiter's 72; the master is on its way down
    // to a half over 20 ms.
    let first = out.iter().position(|frame| frame[0] != 0.0);
    assert_eq!(first, Some(96 + 72));
    assert_eq!(out[1999], [0.25, 0.0]);
}
