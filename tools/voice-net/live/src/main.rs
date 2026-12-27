//! `live prove WEIGHTS SONG TORCH OUT [BITS]` writes the song as sung here (OUT.y, OUT.x: raw floats) with PyTorch's chance;
//! BITS: the weights rounded to so many.
//! `live perform PERFORMER BREATHS [ROUNDS]`: the performer against PyTorch, and what 16 draws of every breath cost.
//! `live crowd WEIGHTS SONG... [--voices N] [--threads N] [--together N] [--seconds N] [--whole 1] [--paced 1]`: many voices on
//! several threads, `together` of them in one step of the network; `paced`: so many blocks begin at their own time and the threads rest between, as in a game.
//! `live rate WEIGHTS SONG`: how far the sound moves if the network said only every other frame.
//! `live time WEIGHTS SONG... [--voices N] [--copies N] [--shadows N] [--nodes N --depth N] [--bits N] [--cold]`

use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

use live::net::Weights;
use live::performer::{Breath, DRAWS, Performer, Reader};
use live::sound::{Desk, OUTPUTS, RATE, Tables};
use live::voice::{SAMPLES, Shadow, Song, Voice, together};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("prove") => prove(&args[1..]),
        Some("time") => time(&args[1..]),
        Some("crowd") => crowd(&args[1..]),
        Some("rate") => rate(&args[1..]),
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
    match args.get(4).map(String::as_str) {
        Some("whole") => w.make_whole(),
        Some(bits) => w.round(bits.parse().unwrap()),
        None => {}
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

struct Asked<'a> {
    files: Vec<&'a String>,
    numbers: std::collections::BTreeMap<&'a str, usize>,
}

impl<'a> Asked<'a> {
    fn read(args: &'a [String]) -> Self {
        let (mut files, mut numbers) = (vec![], std::collections::BTreeMap::new());
        let mut rest = args.iter();
        while let Some(a) = rest.next() {
            match a.strip_prefix("--") {
                Some(name) => drop(numbers.insert(name, rest.next().unwrap().parse().unwrap())),
                None => files.push(a),
            }
        }
        Self { files, numbers }
    }

    fn of(&self, name: &str, usual: usize) -> usize {
        self.numbers.get(name).copied().unwrap_or(usual)
    }
}

/// The voices lie in fixed groups, a thread takes the next group nobody has, and the sum goes by the voices' order:
/// who sang what cannot be heard.
fn crowd(args: &[String]) {
    let asked = Asked::read(args);
    let mut w = Weights::read(&read(asked.files[0]));
    if asked.numbers.contains_key("nodes") {
        w = Weights::made_up(w.inputs, asked.of("nodes", 0), 7, w.outputs);
    }
    if asked.of("whole", 0) == 1 {
        w.make_whole();
    }
    let songs: Vec<_> = (asked.files[1..].iter())
        .map(|f| {
            let song = Song::read(&read(f), w.inputs);
            let tables = Arc::new(Tables::new(song.size));
            (Arc::new(song), tables)
        })
        .collect();
    let (voices, threads) = (asked.of("voices", 1), asked.of("threads", 1));
    let size = asked.of("together", 1);
    let long = SAMPLES as f64 / RATE as f64;
    let silent = Voice::delay(&w) / SAMPLES + 1;
    let burst = asked.of("paced", 0).max(1);
    let count = silent + (asked.of("seconds", 10) as f64 / long) as usize;
    let mut all: Vec<_> = (0..voices)
        .map(|k| {
            let (song, tables) = songs[k % songs.len()].clone();
            let voice = Voice::new(&w, song, tables, Some(k as u64 + 1));
            (voice, [0.0f32; SAMPLES])
        })
        .collect();
    let bytes: usize = all.iter().map(|v| v.0.bytes()).sum();
    let groups: Vec<_> = all.chunks_mut(size).map(Mutex::new).collect();
    let (next, over) = (AtomicUsize::new(0), AtomicBool::new(false));
    let gate = Barrier::new(threads);
    let work = |desk: &mut Desk| {
        while let Some(group) = groups.get(next.fetch_add(1, Relaxed)) {
            together(&w, desk, &mut group.lock().unwrap());
        }
    };
    let (mut blocks, mut hash) = (vec![], 0xcbf2_9ce4_8422_2325u64);
    std::thread::scope(|s| {
        for _ in 1..threads {
            s.spawn(|| {
                let mut desk = Desk::default();
                loop {
                    gate.wait();
                    if over.load(Relaxed) {
                        break;
                    }
                    work(&mut desk);
                    gate.wait();
                }
            });
        }
        let mut desk = Desk::default();
        let begun = Instant::now();
        for block in 0..count {
            let due = begun + Duration::from_secs_f64((block - block % burst) as f64 * long);
            if asked.of("paced", 0) > 0 {
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
            }
            let now = Instant::now();
            next.store(0, Relaxed);
            gate.wait();
            work(&mut desk);
            gate.wait();
            let mut y = [0.0f32; SAMPLES];
            for group in &groups {
                for (_, own) in group.lock().unwrap().iter() {
                    y.iter_mut().zip(own).for_each(|(y, o)| *y += o);
                }
            }
            blocks.push(now.elapsed().as_secs_f64());
            for v in &y {
                hash = (hash ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3);
            }
        }
        over.store(true, Relaxed);
        gate.wait();
    });
    let mut sung = blocks[silent..].to_vec();
    let mean = sung.iter().sum::<f64>() / sung.len() as f64;
    sung.sort_by(f64::total_cmp);
    let late = sung.iter().filter(|b| **b > long).count();
    println!(
        "{voices:4} voices {threads:2} threads {size:2} together: {:6.1} % of real time, {:.3} % of a thread a voice; middle {:.2} ms, worst {:.2} ms, {late} of {} late; {:.1} MB; {hash:016x}",
        100.0 * mean / long,
        100.0 * mean / long * threads as f64 / voices as f64,
        1000.0 * sung[sung.len() / 2],
        1000.0 * sung[sung.len() - 1],
        sung.len(),
        (bytes + 4 * w.count()) as f64 / 1e6,
    );
}

fn rate(args: &[String]) {
    let mut w = Weights::read(&read(&args[0]));
    let song = Arc::new(Song::read(&read(&args[1]), w.inputs));
    let tables = Arc::new(Tables::new(song.size));
    let sung = |w: &Weights, chance: u64| {
        let mut voice = Voice::new(w, song.clone(), tables.clone(), Some(chance));
        let (mut desk, mut x) = (Desk::default(), vec![]);
        while !voice.over(w) {
            voice.block(w, &mut desk, &mut [0.0; SAMPLES], Some(&mut x));
        }
        x
    };
    let sound = |x: &[f32]| {
        let breath = live::sound::Breath::Drawn(live::sound::Chance::new(1));
        let mut sound = live::sound::Sound::new(tables.clone(), song.start, breath, song.airy);
        let mut desk = Desk::default();
        let mut y = vec![0.0; song.frames * live::sound::HOP];
        for (t, (x, y)) in (x
            .as_chunks::<OUTPUTS>()
            .0
            .iter()
            .zip(y.as_chunks_mut::<{ live::sound::HOP }>().0))
        .enumerate()
        {
            let frame = live::sound::Frame {
                f0: song.f0[t],
                level: song.level[t],
                x: *x,
            };
            sound.push(&mut desk, frame, y);
        }
        y
    };
    let x = sung(&w, 1);
    let mut half = x.clone();
    for t in (1..song.frames - 1).step_by(2) {
        for k in 0..OUTPUTS {
            half[t * OUTPUTS + k] = 0.5 * (x[(t - 1) * OUTPUTS + k] + x[(t + 1) * OUTPUTS + k]);
        }
    }
    let (y, h, other) = (sound(&x), sound(&half), sound(&sung(&w, 2)));
    let power =
        |f: &dyn Fn(usize) -> f32| (0..y.len()).map(|i| f64::from(f(i)).powi(2)).sum::<f64>();
    let under = |z: &[f32]| 10.0 * (power(&|i| z[i] - y[i]) / power(&|i| y[i])).log10();
    w.make_whole();
    let whole = sound(&sung(&w, 1));
    println!(
        "the sound's change against the sound itself: every other frame drawn between its neighbours {:.1} dB; whole numbers {:.1} dB; other chance in the network {:.1} dB",
        under(&h),
        under(&whole),
        under(&other)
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
