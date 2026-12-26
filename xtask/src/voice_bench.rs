//! `cargo xtask voice-bench [NODES]`: what a voice of the networks costs (`ascmearc-neural`), on
//! one thread: 10 s of song by 1, 8, and 32 voices in turn, and by one whose vowels are made
//! clearer, 8 frames at a time as the music's render thread asks for them, on weights of no meaning,
//! with the shape of the singers' own unless `NODES` says how many nodes; then the filter that lies
//! on a made voice, at every step and at none, what a breath's consonants ask of it, and a phrase of
//! 6 s by the performer, all its draws made. It prints the share of real time and the slowest block.
//! Nothing is played.

use std::time::Instant;

use ascmearc_neural::{
    Asked, Bends, Breath, Colour, Consonant, Desk, Dip, Filter, HOP, Held, Network, Note, Peak,
    Performer, Pose, RATE, Shape, Sieve, Singer, Voice, Wish,
};

/// Frames a block.
const BLOCK: usize = 8;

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
        let before = Voice::late(&network).div_ceil(sound.len());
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
    filter();
    consonants();
    phrase()
}

/// What 40 consonants of a breath of 10 s, each with a nose and a hiss, ask of the filter, at every
/// step; and all that is done for them.
fn consonants() {
    let made = Consonant {
        mouth: [[2000.0, 0.5, 20.0]; 5],
        into: 0.045,
        out: 0.045,
        shut: 0.012,
        nose: Some([270.0, -1.0, 100.0]),
        dip: [1800.0, 500.0],
        noise: [7800.0, 0.3, -26.0, 5500.0],
        ..Consonant::default()
    };
    let one = |k: u8| Held {
        made,
        at: 0.25 * f32::from(k),
        to: 0.25 * f32::from(k) + 0.2,
        pace: 1.0,
        ..Held::default()
    };
    let held: Vec<Held> = (0..40).map(one).collect();
    let bends = Bends::new(&held, 10.0, 1.0, 1);
    let steps = 10 * RATE as usize / Filter::STEP;
    let start = Instant::now();
    let bent = (0..steps).filter(|step| {
        let t = (step * Filter::STEP) as f32 / RATE as f32;
        bends.gains(t, &POSE).is_some()
    });
    let bent = bent.count();
    let took = start.elapsed().as_secs_f64();
    println!(
        "40 consonants in 10 s: {:.3} % of one thread, {:.1} us for each of the {bent} steps they change",
        10.0 * took,
        1e6 * took / bent as f64,
    );

    let start = Instant::now();
    let poses = vec![POSE; 10 * RATE as usize / HOP];
    if let Some(mut breath) = Breath::new(&held, [9.0, 10.0], 1.0, 1, poses) {
        let (mut sound, mut sieve) = ([0.25; Filter::STEP], Sieve::new());
        (0..steps).for_each(|_| breath.pass(&mut sound, &mut sieve));
    }
    println!(
        "the whole of it with their hisses, laid on the voice: {:.3} % of one thread",
        10.0 * start.elapsed().as_secs_f64(),
    );
}

/// The filter on 10 s of a voice.
fn filter() {
    let mut sieve = Sieve::new();
    for (name, gains) in [
        ("every step", Some([0.5; Filter::GAINS])),
        ("no step", None),
    ] {
        let mut filter = Filter::new();
        let steps = 10 * RATE as usize / Filter::STEP;
        let mut sound = [0.25; Filter::STEP];
        let start = Instant::now();
        for _ in 0..steps {
            filter.pass(&mut sound, gains.as_ref(), &mut sieve);
        }
        let share = 100.0 * start.elapsed().as_secs_f64() / 10.0;
        println!("a voice filtered at {name}: {share:.3} % of one thread");
    }
}

/// The performer, on notes that no weight has a meaning for: none of its draws is true, so it makes
/// them all.
fn phrase() -> Result<(), String> {
    let shape = Shape {
        manner: 16,
        place: 8,
        nodes: 256,
        layers: 3,
        parts: 8,
    };
    let performer = Performer::new(shape, &vec![0.001; shape.weights()]).ok_or("no performer")?;
    let note = |k: u8| Note {
        on: 0.1 + 0.5 * f32::from(k),
        off: 0.6 + 0.5 * f32::from(k),
        key: if k.is_multiple_of(2) { 60.0 } else { 84.0 },
    };
    let notes: Vec<Note> = (0..11).map(note).collect();
    let start = Instant::now();
    let asked = Asked {
        manner: &[0.0; 11 * 16],
        place: &[0.0; 8],
        loud: 0.0,
        brighter: 1.0,
        stray: 0.5,
        draws: 16,
    };
    let mut phrase = (performer.begin(&notes, 600, &asked, 1)).ok_or("no phrase")?;
    phrase.draw(&performer, usize::MAX);
    let sung = phrase.sung().ok_or("nothing sung")?;
    println!(
        "a phrase of {:.1} s by the performer: {:.0} ms at most",
        sung.len() as f64 / 100.0,
        1000.0 * start.elapsed().as_secs_f64(),
    );
    Ok(())
}
