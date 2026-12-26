//! `cargo xtask voice-bench [NODES]`: what a voice of the networks costs (`ascmearc-neural`), on
//! one thread: 10 s of song by 1, 8, and 32 voices in turn, 8 frames at a time as the music's render
//! thread asks for them, on weights of no meaning, with the shape of the singers' own unless
//! `NODES` says how many nodes; then the filter that lies on a made voice, at every step
//! and at none, and a phrase of 6 s by the performer, all its draws made. It prints the share of
//! real time and the slowest block. Nothing is played.

use std::time::Instant;

use ascmearc_neural::{
    Asked, Desk, Filter, HOP, Network, Note, Performer, RATE, Shape, Sieve, Singer, Voice, Wish,
};

/// Frames a block.
const BLOCK: usize = 8;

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
    for count in [1, 8, 32] {
        // Until its first frame is out a voice has nothing to make a sound of: that is not timed.
        let before = Voice::late(&network).div_ceil(sound.len());
        let voice = |seed| {
            let mut voice = Voice::new(&network, (before + blocks) * BLOCK, seed);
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
            "{count:2} voices of {nodes} nodes: {:5.2} % of one thread, the slowest block {:.2} ms of {:.1}",
            100.0 * times.iter().sum::<f64>() / (blocks as f64 * long),
            1000.0 * times.iter().copied().fold(0.0, f64::max),
            1000.0 * long,
        );
    }
    filter();
    phrase()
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
        manner: &[0.0; 16],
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
