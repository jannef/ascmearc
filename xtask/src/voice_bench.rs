//! `cargo xtask voice-bench [NODES]`: what a voice of the networks costs (`ascmearc-neural`), on
//! one thread: 10 s of song by 1, 8, and 32 voices in turn, and by one whose vowels are made
//! clearer, 8 frames at a time as the music's render thread asks for them, on weights of no meaning,
//! with the shape of the singers' own unless `NODES` says how many nodes; then a whole breath of
//! 10 s with words and one without, and a phrase of 6 s by the performer in 4, 8, and 16 draws, all made. It
//! prints the share of real time and the slowest block. Nothing is played.

use std::sync::Arc;
use std::time::Instant;

use ascmearc_music::sing::{Artist, Line, Mouth, Performance, Studio, Take};
use ascmearc_music::told::Usual;
use ascmearc_neural::{
    Asked, Colour, Desk, Dip, HOP, Loudness, Moment, Network, Note, Peak, Performer, Pose, Poser,
    RATE, Reach, Said, Shape, Sign, Singer, Sizes, Speech, Voice, Wish,
};

/// Frames a block.
const BLOCK: usize = 8;

/// A performer as large as today's.
const SHAPE: Shape = Shape {
    manner: 16,
    place: 8,
    nodes: 128,
    layers: 2,
    parts: 8,
    reach: Reach {
        leap: 12,
        own: 8,
        straight: false,
    },
};

/// A mouth of no meaning.
const POSE: Pose = Pose {
    hertz: 440.0,
    open: 0.6,
    round: 0.0,
    tilt: 6.0,
    lowpass: 9000.0,
    highpass: 40.0,
    gain: 0.0,
    peaks: [Peak {
        hertz: 1000.0,
        width: 200.0,
        level: 0.0,
    }; 6],
    dips: [Dip {
        hertz: 1800.0,
        gain: -1.0,
        q: 2.0,
    }; 3],
};

pub fn run(args: &[String]) -> Result<(), String> {
    let nodes = match args {
        [] => 144,
        [nodes] => {
            (nodes.parse().ok().filter(|n| *n > 0)).ok_or("NODES is a whole number over 0")?
        }
        _ => return Err("usage: cargo xtask voice-bench [NODES]".into()),
    };
    let singer = Singer::new(1.0, [0.0; 4], &[0.0; 16]);
    let sizes = singer.sizes(nodes, 7);
    let network = Network::new(sizes, &vec![0.001; sizes.weights()]).ok_or("no network")?;
    let wish = Wish {
        hertz: 440.0,
        level: 22.0,
        bright: -12.0,
        voiced: 1.0,
        vowels: [1.0, 0.0, 0.0, 0.0, 0.0],
        life: 1.0,
        breath: 0.0,
    };
    let long = (BLOCK * HOP) as f64 / f64::from(RATE);
    let blocks = (10.0 / long) as usize;
    let mut desk = Desk::new(&network);
    let mut sound = [0.0; BLOCK * HOP];
    // Vowels on their way to a clearer mouth's, or not.
    for (count, coloured) in [(1, false), (8, false), (32, false), (1, true)] {
        // Until its first frame is out a voice has nothing to make a sound of: that is not timed.
        let before = Voice::late(&network, &singer).div_ceil(sound.len());
        let voice = |seed| {
            let song = (before + blocks) * BLOCK;
            let mut voice = Voice::new(&network, song, seed);
            if coloured {
                let (pose, share) = (POSE, 0.5);
                voice = voice.coloured(vec![Colour { pose, share }; song]);
            }
            for _ in 0..before {
                voice.sing(&network, &singer, &[wish; BLOCK], &mut sound, &mut desk);
            }
            voice
        };
        let mut voices: Vec<Voice> = (0..count).map(voice).collect();
        let mut times = Vec::new();
        for _ in 0..blocks {
            let start = Instant::now();
            for voice in &mut voices {
                voice.sing(&network, &singer, &[wish; BLOCK], &mut sound, &mut desk);
            }
            times.push(start.elapsed().as_secs_f64());
        }
        println!(
            "{count:2} voices of {nodes} nodes{}: {:5.2} % of one thread, the slowest block {:.2} ms of {:.1}",
            if coloured { ", coloured" } else { "" },
            100.0 * times.iter().sum::<f64>() / (blocks as f64 * long),
            1000.0 * times.iter().copied().fold(0.0, f64::max),
            1000.0 * long,
        );
    }
    breaths()?;
    [4, 8, 16].into_iter().try_for_each(phrase)
}

/// A breath of 10 s as a singer with words has it, 40 consonants in it, and as a string player.
fn breaths() -> Result<(), String> {
    // A sound each eighth of a second, a vowel and an n in turn.
    let one = |k: usize| Said {
        sign: Sign::of(["a", "n"][k % 2]).unwrap_or_default(),
        from: 0.125 * k as f32,
        to: 0.125 * (k + 1) as f32,
        strong: k.is_multiple_of(4),
    };
    let line = |words: bool| Line {
        notes: vec![Note {
            on: 0.0,
            off: 10.0,
            key: 69.0,
        }],
        manner: vec![0.0; 16],
        vibrato: Vec::new(),
        tones: Vec::new(),
        course: Vec::new(),
        dynamics: Vec::new(),
        back: Vec::new(),
        loud: 0.0,
        vowels: vec![[1.0, 0.0, 0.0, 0.0, 0.0]],
        said: (0..if words { 80 } else { 0 })
            .map(|k| (one(k), 0.0))
            .collect(),
        end: 10.0,
        seed: 1,
    };
    let performance = Performance {
        first: -0.1,
        moments: vec![
            Moment {
                key: 69.0,
                level: 0.0,
                bright: 0.0,
            };
            1020
        ],
    };
    for (name, nodes, words) in [("a singer", 144, true), ("a string player", 144, false)] {
        let artist = artist(nodes, words)?;
        let (mut studio, mut sound) = (Studio::new(&artist), Vec::new());
        let begun = Instant::now();
        let mut take = Take::new(&artist, &line(words), &performance).ok_or("no take")?;
        let (mut slowest, mut first) = (begun.elapsed().as_secs_f64(), None);
        loop {
            let start = Instant::now();
            let more = take.go_on(&artist, &mut studio, &mut sound);
            slowest = slowest.max(start.elapsed().as_secs_f64());
            if !sound.is_empty() && first.is_none() {
                first = Some(begun.elapsed().as_secs_f64());
            }
            if !more {
                break;
            }
        }
        println!(
            "a breath of 10 s by {name}: {:.2} % of one thread, the first sample after {:.0} ms, the slowest piece {:.2} ms",
            100.0 * begun.elapsed().as_secs_f64() * f64::from(RATE) / sound.len() as f64,
            1000.0 * first.unwrap_or(0.0),
            1000.0 * slowest,
        );
    }
    Ok(())
}

/// How they say words, by networks of today's sizes.
fn speech() -> Option<Speech> {
    let network = |[inputs, nodes, layers, outputs]: [usize; 4]| {
        let sizes = Sizes {
            inputs,
            nodes,
            layers,
            outputs,
        };
        Network::new(sizes, &vec![0.001; sizes.weights()]).map(Arc::new)
    };
    Speech::new(network([49, 48, 2, 1])?, network([73, 96, 5, 110])?)
}

/// Someone of no meaning, of the size of today's.
fn artist(nodes: usize, words: bool) -> Result<Artist, String> {
    let singer = Singer::new(1.0, [0.0; 4], &[0.0; 16]);
    let sizes = singer.sizes(nodes, 7);
    let mouth = || {
        Some(Mouth {
            poser: Poser::new(16, 128, &vec![0.001; Poser::weights(16, 128)])?.into(),
            place: vec![0.0; 16],
            speech: speech()?.into(),
            clearer: [0.5, 1.0],
        })
    };
    Ok(Artist {
        voice: Network::new(sizes, &vec![0.001; sizes.weights()])
            .ok_or("no voice")?
            .into(),
        singer,
        performer: Performer::new(SHAPE, &vec![0.001; SHAPE.weights()])
            .ok_or("no performer")?
            .into(),
        place: vec![0.0; SHAPE.place],
        brighter: 1.0,
        stray: 0.5,
        usual: [[22.0, -12.0]; 5],
        breath: 0.0,
        low: [[[46.0, -9.0], [54.0, 0.0]], [[45.0, 0.5], [52.0, 1.0]]],
        mouth: match words {
            true => Some(mouth().ok_or("no mouth")?),
            false => None,
        },
        manner: Vec::new(),
        zero: Usual::default(),
        higher: 0.0,
        full: None,
        dynamics: None,
        highest: 127.0,
        uneven: [0.0; 2],
        gain: 0.0,
        apart: 0.0,
    })
}

/// The performer, on notes that no weight has a meaning for: none of its draws is true, so it makes
/// them all.
fn phrase(draws: usize) -> Result<(), String> {
    let performer = Performer::new(SHAPE, &vec![0.001; SHAPE.weights()]).ok_or("no performer")?;
    let note = |k: u8| Note {
        on: 0.1 + 0.5 * f32::from(k),
        off: 0.6 + 0.5 * f32::from(k),
        key: if k.is_multiple_of(2) { 60.0 } else { 84.0 },
    };
    let notes: Vec<Note> = (0..11).map(note).collect();
    let start = Instant::now();
    let asked = Asked {
        manner: &[0.0; 11 * 16],
        loudness: Loudness::Untold,
        vibrato: &[],
        course: &[],
        place: &[0.0; 8],
        loud: 0.0,
        brighter: 1.0,
        stray: 0.5,
        draws,
    };
    let mut phrase = (performer.begin(&notes, 600, &asked, 1)).ok_or("no phrase")?;
    phrase.draw(&performer, usize::MAX);
    let sung = phrase.sung().ok_or("nothing sung")?;
    println!(
        "a phrase of {:.1} s by the performer: {:.1} ms for all of {draws} draws",
        sung.len() as f64 / 100.0,
        1000.0 * start.elapsed().as_secs_f64(),
    );
    Ok(())
}
