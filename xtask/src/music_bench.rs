//! `cargo xtask music --bench-ahead [--seconds S] [--threads N] [--rate HZ] [--quality Q]`
//! (#2451; docs/dev/music.md "Rendered ahead"): what the audio thread spends on the music, a
//! block at a time, with the stream rendered on it (just in time, as before) and read from a
//! ring the render thread keeps ahead (`audio/ahead.rs`, its voices on a band of `N` threads).
//! The built-in *Vorspiel*, from the middle of its first pass, through the engine's mixer, in blocks of 256 frames, each block
//! begun on the audio clock (slept to), for `S` seconds each way; it prints each way's time a
//! block (mean, 99th percentile, most) and, rendered ahead, the blocks that ran dry. Nothing
//! is played. A release build.
//!
//! `--lead MS` and `--qos CLASS` measure the ring alone (#2468): the *Vorspiel* rendered `MS`
//! milliseconds ahead (the mix file's lead without it), its render thread and helpers at the
//! class named (`interactive`, as the game raises them; `default`, a thread no one set;
//! `background`, a starved app's), the clock thread interactive in each, as CoreAudio's is
//! real-time. Run it under load to count what runs dry.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ascmearc_core::content::Content;
use ascmearc_engine::audio::ahead::Ahead;
use ascmearc_engine::audio::priority::{self, Qos};
use ascmearc_engine::audio::{Command, Mixer, Supply};
use ascmearc_engine::frontend::{BUS_MUSIC, BUSES, Mark, MixParams, RenderAhead, Stream};
use ascmearc_music::{Band, MusicStream, Part, Quality, TimedScore};
use ascmearc_synth::Crew;

/// Frames a block.
const BLOCK: usize = 256;

/// A piece as the mixer's stream.
struct Playing<C>(MusicStream<Arc<[u8]>, C>);

impl<C: Crew<TimedScore<Arc<[u8]>>> + Send> Stream for Playing<C> {
    fn rears(&self) -> bool {
        self.0.rears()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        self.0.render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        ascmearc_music::seam::set(&mut self.0, control, value);
    }

    fn mark(&self) -> Mark {
        Mark(ascmearc_music::seam::words(self.0.mark()))
    }
}

/// `--lead` and `--qos`: the ring alone, at this lead and class.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Ring {
    pub lead: Option<u32>,
    pub qos: Option<Qos>,
}

/// A class by its flag's name.
pub(crate) fn qos(name: &str) -> Option<Qos> {
    match name {
        "interactive" => Some(Qos::Interactive),
        "default" => Some(Qos::Default),
        "background" => Some(Qos::Background),
        _ => None,
    }
}

/// What a render thread calls first, for each class.
fn starter(qos: Qos) -> fn() {
    match qos {
        Qos::Interactive => priority::raise,
        Qos::Default => || {
            priority::set(Qos::Default);
        },
        Qos::Background => || {
            priority::set(Qos::Background);
        },
    }
}

pub(crate) fn bench(
    seconds: u32,
    threads: usize,
    rate: u32,
    quality: Quality,
    ring: Ring,
) -> Result<(), String> {
    // The clock stands in for CoreAudio's real-time thread.
    priority::raise();
    let files = ascmearc_assets::files();
    let content = Content::load(&files).map_err(|e| format!("the content does not load: {e}"))?;
    let piece = (content.music().all().iter())
        .find(|piece| piece.id == "rheingold_vorspiel")
        .ok_or("no Vorspiel")?;
    let timed = TimedScore::build(&piece.packed, rate, quality)
        .map_err(|e| e.to_string())?
        .shared();
    println!(
        "the Vorspiel at {rate} Hz, tier {} ({} voices at its peak), {seconds} s each way, \
         blocks of {BLOCK}; {} cores",
        timed.tier(),
        timed.peak(),
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
    );
    // From the middle of its first pass, where the sections play (as the check's tiers are).
    let mark = ascmearc_music::Mark {
        part: Part::First,
        frames: timed.loop_start() + timed.loop_length() / 2,
        rate: timed.rate(),
    };
    let alone = ring.lead.is_some() || ring.qos.is_some();
    if !alone {
        let jit = MusicStream::at(timed.clone(), mark).map_err(|e| e.to_string())?;
        let (times, _) = run(Box::new(Playing(jit)), rate, seconds, &|| 0);
        report("on the audio thread", &times, rate, None);
    }
    // How fast each crew renders it, as fast as it can: 10 s of the piece.
    for n in [1, 2, 4, threads].into_iter().filter(|_| !alone) {
        let mut stream = MusicStream::with_crew(timed.clone(), Some(mark), Band::new(n))
            .map_err(|e| e.to_string())?;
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
    let lead = (ring.lead).map_or(content.sounds().mix().music.ahead.lead as f32, |ms| {
        ms as f32 / 1000.0
    });
    let qos = ring.qos.unwrap_or(Qos::Interactive);
    let mut ahead = Ahead::start_with(starter(qos)).ok_or("no render thread")?;
    let band = Band::with_start(threads, starter(qos));
    let banded = MusicStream::with_crew(timed, Some(mark), band).map_err(|e| e.to_string())?;
    let reader = ahead.wrap(Box::new(Playing(banded)), rate, lead);
    let (times, longest) = run(reader, rate, seconds, &|| ahead.dry().0);
    let (blocks, frames) = ahead.dry();
    let label = format!(
        "rendered {:.0} ms ahead on {threads} thread(s), {qos:?} class",
        lead * 1000.0
    );
    report(&label, &times, rate, Some((blocks, frames, longest)));
    Ok(())
}

/// Each block's time in `mixer.process`, the blocks begun on the audio clock; and the most
/// blocks in a row in which `dry` (the blocks run dry so far) rose.
fn run(
    stream: Box<dyn Stream>,
    rate: u32,
    seconds: u32,
    dry: &dyn Fn() -> u64,
) -> (Vec<Duration>, usize) {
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
    let (mut was, mut streak, mut longest) = (dry(), 0, 0);
    let begun = Instant::now();
    for k in 0..blocks {
        let due = begun + period * k as u32;
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        let at = Instant::now();
        mixer.process(&mut out);
        times.push(at.elapsed());
        let now = dry();
        streak = if now > was { streak + 1 } else { 0 };
        (was, longest) = (now, longest.max(streak));
    }
    while let Some(item) = mixer.let_go() {
        drop(item);
    }
    (times, longest)
}

fn report(label: &str, times: &[Duration], rate: u32, dry: Option<(u64, u64, usize)>) {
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
        Some((blocks, frames, longest)) => println!(
            "; ran dry {blocks} block(s), {frames} frames; at most {longest} block(s) in a row \
             ({:.0} ms)",
            longest as f64 * BLOCK as f64 / f64::from(rate) * 1e3
        ),
        None => println!(),
    }
}
