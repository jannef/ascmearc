//! `cargo xtask voice-bench [NODES]`: what a voice of the networks costs (`ascmearc-neural`), on
//! one thread: 10 s of song by 1, 8, and 32 voices in turn, 8 frames at a time as the music's render
//! thread asks for them, on weights of no meaning, with the shape of the singers' own unless
//! `NODES` says how many nodes. It prints the share of real time and the slowest block. Nothing is
//! played.

use std::time::Instant;

use ascmearc_neural::{Desk, HOP, Network, RATE, Singer, Voice, Wish};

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
    Ok(())
}
