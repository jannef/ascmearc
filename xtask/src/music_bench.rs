//! `cargo xtask music --bench-ahead [--seconds S] [--threads N] [--rate HZ] [--quality Q]`
//! (#2451; docs/dev/music.md "Rendered ahead"): what the audio thread spends on the music, a
//! block at a time, with the stream rendered on it (just in time, as before) and read from a
//! ring the render thread keeps ahead (`audio/ahead.rs`, its voices on a band of `N` threads).
//! The built-in *Vorspiel*, from the middle of its first pass, through the engine's mixer, in blocks of 256 frames, each block
//! begun on the audio clock (slept to), for `S` seconds each way; it prints each way's time a
//! block (mean, 99th percentile, most) and, rendered ahead, the blocks that ran dry. Nothing
//! is played. A release build.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ascmearc_core::content::Content;
use ascmearc_engine::audio::ahead::Ahead;
use ascmearc_engine::audio::{Command, Mixer, Supply};
use ascmearc_engine::frontend::{BUS_MUSIC, BUSES, Mark, MixParams, RenderAhead, Stream};
use ascmearc_music::{Band, MusicStream, Part, Quality, Timed};
use ascmearc_synth::Crew;

/// Frames a block.
const BLOCK: usize = 256;

/// A piece as the mixer's stream.
struct Playing<C>(MusicStream<Arc<[u8]>, C>);

impl<C: Crew<Timed<Arc<[u8]>>> + Send> Stream for Playing<C> {
    fn rears(&self) -> bool {
        self.0.rears()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        self.0.render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        self.0.set(control, value);
    }

    fn mark(&self) -> Mark {
        Mark(self.0.mark().words())
    }
}

pub(crate) fn bench(
    seconds: u32,
    threads: usize,
    rate: u32,
    quality: Quality,
) -> Result<(), String> {
    let files = ascmearc_assets::files();
    let content = Content::load(&files).map_err(|e| format!("the content does not load: {e}"))?;
    let piece = (content.music().all().iter())
        .find(|piece| piece.id == "rheingold_vorspiel")
        .ok_or("no Vorspiel")?;
    let timed = Timed::build(&piece.packed, rate, quality)
        .map_err(|e| e.0)?
        .shared();
    println!(
        "the Vorspiel at {rate} Hz, tier {} ({} voices at its peak), {seconds} s each way, \
         blocks of {BLOCK}; {} cores",
        timed.tier(),
        timed.peak(),
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
    );
    // From the middle of its first pass, where the sections play (as the check's tiers are).
    let o = timed.origins();
    let mark = ascmearc_music::Mark {
        part: Part::First,
        frames: o.origin + o.q / 2,
        rate: timed.rate(),
    };
    let jit = MusicStream::at(timed.clone(), mark).map_err(|e| e.0)?;
    let times = run(Box::new(Playing(jit)), rate, seconds);
    report("on the audio thread", &times, rate, None);
    // How fast each crew renders it, as fast as it can: 10 s of the piece.
    for n in [1, 2, 4, threads] {
        let mut stream =
            MusicStream::with_crew(timed.clone(), Some(mark), Band::new(n)).map_err(|e| e.0)?;
        let mut out = vec![0.0_f32; 2 * BLOCK];
        let at = Instant::now();
        for _ in 0..10 * rate as usize / BLOCK {
            stream.render(&mut out);
        }
        let spent = at.elapsed().as_secs_f64();
        println!(
            "rendered by {n} thread(s): 10 s in {spent:.2} s ({:.1}× real time)",
            10.0 / spent
        );
    }
    let lead = content.sounds().mix().music.ahead.lead as f32;
    let mut ahead = Ahead::start().ok_or("no render thread")?;
    let band = Band::new(threads);
    let banded = MusicStream::with_crew(timed, Some(mark), band).map_err(|e| e.0)?;
    let reader = ahead.wrap(Box::new(Playing(banded)), rate, lead);
    let times = run(reader, rate, seconds);
    let (blocks, frames) = ahead.dry();
    let label = format!(
        "rendered {:.0} ms ahead on {threads} thread(s)",
        lead * 1000.0
    );
    report(&label, &times, rate, Some((blocks, frames)));
    Ok(())
}

/// Each block's time in `mixer.process`, the blocks begun on the audio clock.
fn run(stream: Box<dyn Stream>, rate: u32, seconds: u32) -> Vec<Duration> {
    let mut mixer: Mixer<Arc<[f32]>> = Mixer::new(rate, 2).expect("a mixer");
    mixer.command(Command::Mix(MixParams {
        voices: 24,
        steal_fade: 0.008,
        smooth: 0.02,
        duck_attack: 0.01,
        duck_release: 0.4,
        spares: [false; BUSES],
        limiter_ceiling: 0.89,
        limiter_lookahead: 0.0015,
        limiter_release: 0.08,
        wake: 0.25,
        cache_mb: 32.0,
        resume_fade: 0.25,
        music_kib: 16384,
        ahead: RenderAhead::OFF,
    }));
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    let start = Supply::Start {
        slot: 0,
        serial: 1,
        stream,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.0,
    };
    assert!(mixer.supply(start).is_ok(), "the start is taken");
    let blocks = seconds as usize * rate as usize / BLOCK;
    let period = Duration::from_secs_f64(BLOCK as f64 / f64::from(rate));
    let mut out = vec![0.0_f32; 2 * BLOCK];
    let mut times = Vec::with_capacity(blocks);
    let begun = Instant::now();
    for k in 0..blocks {
        let due = begun + period * k as u32;
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        let at = Instant::now();
        mixer.process(&mut out);
        times.push(at.elapsed());
    }
    while let Some(item) = mixer.let_go() {
        drop(item);
    }
    times
}

fn report(label: &str, times: &[Duration], rate: u32, dry: Option<(u64, u64)>) {
    let mut sorted = times.to_vec();
    sorted.sort_unstable();
    let micros = |d: Duration| d.as_secs_f64() * 1e6;
    let mean = sorted.iter().map(|&d| micros(d)).sum::<f64>() / sorted.len().max(1) as f64;
    let p99 = sorted[(sorted.len() * 99 / 100).min(sorted.len() - 1)];
    let most = sorted[sorted.len() - 1];
    let block = BLOCK as f64 / f64::from(rate) * 1e6;
    let late = times.iter().filter(|&&d| micros(d) > block).count();
    print!(
        "{label}: a block {mean:.1} µs on average, {:.1} µs at the 99th percentile, {:.1} µs \
         at most; {late} of {} blocks over their {block:.0} µs",
        micros(p99),
        micros(most),
        times.len()
    );
    match dry {
        Some((blocks, frames)) => println!("; ran dry {blocks} block(s), {frames} frames"),
        None => println!(),
    }
}
