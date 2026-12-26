//! `live prove WEIGHTS SONG TORCH OUT [BITS]` writes the song as sung here (OUT.y, OUT.x: raw floats) with PyTorch's chance;
//! BITS: the weights rounded to so many.
//! `live perform PERFORMER BREATHS [ROUNDS]`: the performer against PyTorch, and what 16 draws of every breath cost.
//! `live time WEIGHTS SONG... [--voices N] [--copies N] [--shadows N] [--nodes N --depth N] [--bits N] [--cold]`

use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use live::net::Weights;
use live::performer::{Breath, DRAWS, Performer, Reader};
use live::sound::{Desk, OUTPUTS, RATE, Tables};
use live::voice::{SAMPLES, Shadow, Song, Voice};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("prove") => prove(&args[1..]),
        Some("time") => time(&args[1..]),
        Some("perform") => perform(&args[1..]),
        _ => eprintln!(
            "live prove WEIGHTS SONG TORCH OUT [BITS] | live time WEIGHTS SONG... | live perform PERFORMER BREATHS (src/main.rs)"
        ),
    }
}

fn read(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

fn write(path: String, x: &[f32]) {
    std::fs::write(
        path,
        x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(),
    )
    .unwrap();
}

fn prove(args: &[String]) {
    let mut w = Weights::read(&read(&args[0]));
    if let Some(bits) = args.get(4) {
        w.round(bits.parse().unwrap());
    }
    let song = Arc::new(Song::read(&read(&args[1]), w.inputs));
    let theirs = floats(&read(&args[2]));
    let tables = Arc::new(Tables::new(song.size));
    let mut voice = Voice::new(&w, song.clone(), tables, None);
    let (mut desk, mut x, mut y) = (Desk::default(), vec![], vec![]);
    while !voice.over(&w) {
        let mut block = [0.0; SAMPLES];
        voice.block(&w, &mut desk, &mut block, Some(&mut x));
        y.extend_from_slice(&block);
    }
    y.drain(..Voice::delay(&w));
    let (net, sound) = theirs.split_at(song.frames * OUTPUTS);
    y.truncate(sound.len());
    let worst = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max)
    };
    println!("weights {}, frames ahead {}", w.count(), w.ahead());
    println!(
        "the network's numbers: at most {:.2e} apart (the largest is {:.2})",
        worst(&x, net),
        worst(net, &vec![0.0; net.len()])
    );
    println!(
        "the sound: at most {:.2e} apart (the loudest is {:.3}); the guard touched {:?}",
        worst(&y, sound),
        worst(sound, &vec![0.0; sound.len()]),
        voice.sound.touched
    );
    write(format!("{}.x", args[3]), &x);
    write(format!("{}.y", args[3]), &y);
}

fn time(args: &[String]) {
    let (mut files, mut asked, mut cold) = (vec![], std::collections::BTreeMap::new(), false);
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        match a.strip_prefix("--") {
            Some("cold") => cold = true,
            Some(name) => drop(asked.insert(name, rest.next().unwrap().parse::<usize>().unwrap())),
            None => files.push(a),
        }
    }
    let ask = |name: &str, usual: usize| asked.get(name).copied().unwrap_or(usual);
    let mut w = Weights::read(&read(files[0]));
    if asked.contains_key("nodes") || asked.contains_key("depth") {
        w = Weights::made_up(w.inputs, ask("nodes", w.nodes), ask("depth", 7), w.outputs);
    }
    if asked.contains_key("bits") {
        w.round(ask("bits", 8) as u32);
    }
    let songs: Vec<_> = files[1..]
        .iter()
        .map(|f| Arc::new(Song::read(&read(f), w.inputs)))
        .collect();
    let tables: Vec<_> = songs
        .iter()
        .map(|s| Arc::new(Tables::new(s.size)))
        .collect();
    let (voices, copies, shadows) = (ask("voices", 1), ask("copies", 0), ask("shadows", 0));
    let mut desk = Desk::default();
    let begun = Instant::now();
    let mut all: Vec<_> = (0..voices)
        .map(|k| {
            let mut v = Voice::new(
                &w,
                songs[k % songs.len()].clone(),
                tables[k % songs.len()].clone(),
                Some(k as u64 + 1),
            );
            for c in 0..copies {
                v.copy(
                    tables[(k + c + 1) % songs.len()].clone(),
                    (100 * k + c) as u64,
                    1.0 + 0.004 * (c as f32 - 0.5),
                );
            }
            v
        })
        .collect();
    let mut lines: Vec<Vec<_>> = (0..voices)
        .map(|_| {
            (0..shadows)
                .map(|c| {
                    Shadow::new(
                        900.0 + 500.0 * c as f32,
                        40.0,
                        (0.3 + 0.1 * c as f32) / RATE as f32,
                    )
                })
                .collect()
        })
        .collect();
    let bytes: usize = all.iter().map(Voice::bytes).sum();
    let silent = Voice::delay(&w) / SAMPLES;
    let (mut blocks, mut first, mut hash) = (vec![], 0.0, 0xcbf2_9ce4_8422_2325u64);
    let mut stroll = vec![1u8; if cold { 64 << 20 } else { 0 }];
    while !all[0].over(&w) {
        stroll
            .iter_mut()
            .step_by(64)
            .for_each(|b| *b = b.wrapping_add(1));
        black_box(&stroll);
        let now = Instant::now();
        let mut y = [0.0; SAMPLES];
        for (v, lines) in all.iter_mut().zip(&mut lines) {
            if lines.is_empty() {
                v.block(&w, &mut desk, &mut y, None);
            } else {
                let mut own = [0.0; SAMPLES];
                v.block(&w, &mut desk, &mut own, None);
                y.iter_mut().zip(&own).for_each(|(y, o)| *y += o);
                lines.iter_mut().for_each(|l| l.add(&own, &mut y));
            }
        }
        blocks.push(now.elapsed().as_secs_f64());
        if blocks.len() == silent + 1 {
            first = begun.elapsed().as_secs_f64();
        }
        for v in &y {
            hash = (hash ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3);
        }
    }
    let long = SAMPLES as f64 / RATE as f64;
    // Before the first sound only the network works: that part is not the everyday one.
    let mut sung = blocks[silent + 1..].to_vec();
    let mean = sung.iter().sum::<f64>() / sung.len() as f64;
    sung.sort_by(f64::total_cmp);
    println!(
        "{voices} voices, {copies} copies and {shadows} shadows each, {} weights: {:.2} % of a thread; a block of {:.0} ms: middle {:.0} us, 99th of 100 {:.0}, worst {:.0}; {} kB a voice; first sound after {:.1} ms; {hash:016x}",
        w.count(),
        100.0 * mean / long,
        1000.0 * long,
        1e6 * sung[sung.len() / 2],
        1e6 * sung[sung.len() * 99 / 100],
        1e6 * sung[sung.len() - 1],
        bytes / voices / 1000,
        1000.0 * first,
    );
}

fn perform(args: &[String]) {
    let net = Performer::read(&read(&args[0]));
    let bytes = read(&args[1]);
    let mut r = Reader(&bytes);
    let mut worst = 0.0f32;
    let breaths: Vec<_> = (0..r.count())
        .map(|_| {
            let b = Breath::read(&mut r);
            let curves = r.floats(3 * (b.steps() + 3));
            let n = r.count();
            worst = worst.max(b.prove(&net, curves.as_chunks::<3>().0, &r.floats(n)));
            b
        })
        .collect();
    let rounds: u64 = args.get(2).map_or(20, |n| n.parse().unwrap());
    let (mut hash, mut off, mut longest) = (0xcbf2_9ce4_8422_2325u64, 0.0, 0.0f64);
    let (mut shortest, mut draws) = ([0u32; 3], 0);
    let begun = Instant::now();
    for round in 0..rounds {
        for (k, b) in breaths.iter().enumerate() {
            let now = Instant::now();
            let (x, stray, drawn) = black_box(b.sing(&net, 1000 * round + k as u64, 0.0));
            draws += drawn;
            longest = longest.max(now.elapsed().as_secs_f64());
            off += stray;
            for v in x.iter().flatten() {
                hash = (hash ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3);
            }
            for note in b.notes.iter().filter(|n| n[1] - n[0] < 20.0) {
                let far = Breath::off(note, &x);
                shortest[0] += 1;
                shortest[1] += u32::from(far > 0.5);
                shortest[2] += u32::from(far > 1.0);
            }
        }
    }
    let spent = begun.elapsed().as_secs_f64();
    let sung = rounds as f64 * breaths.iter().map(|b| b.steps() as f64 / 50.0).sum::<f64>();
    println!(
        "{} weights; PyTorch's numbers at most {worst:.1e} apart; {:.1} draws a breath, {DRAWS} at most: {:.2} % of a thread, the longest breath {:.1} ms; astray {:.3} semitones a breath; of {} notes under 0.2 s {} over 50 cents off, {} over 100; {hash:016x}",
        net.count(),
        draws as f64 / (rounds as f64 * breaths.len() as f64),
        100.0 * spent / sung,
        1000.0 * longest,
        off / (rounds as f32 * breaths.len() as f32),
        shortest[0],
        shortest[1],
        shortest[2],
    );
}
