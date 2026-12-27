//! The web build's sound (docs/design/audio.md §6.6; docs/dev/client.md "The web's output"):
//! `audio.wasm`, the engine's mixer and the synthesiser built from `crates/ascmearc-worklet`
//! with no wasm-bindgen, and its three scripts, beside the page. The module must import its
//! memory and nothing else, at the first size its scripts make it with (`BASE_PAGES`).

use crate::{file_size, optimize_wasm, sizes, wasm_check, workspace_root};
use ascmearc_audio::{Command as Mix, Mixer, Supply, wire};
use ascmearc_engine::{
    BUS_INTERFACE, BUS_MAGIC, BUS_MUSIC, BUSES, Mark, MixParams, Play, Stream, StreamCommand,
};
use ascmearc_music::{MusicStream, Quality, TimedScore};
use ascmearc_sfx::set::{self, Maker, Step};
use ascmearc_synth::Sound;
use serde_json::json;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

/// The module's file in the site, and the scripts beside it (`crates/ascmearc-worklet/js/`).
pub const MODULE: &str = "audio.wasm";
pub const SCRIPTS: [&str; 3] = ["audio.js", "audio-worker.js", "audio-processor.js"];

/// How the module is built, unlike the game's own: for speed, and with WebAssembly's SIMD (never the
/// relaxed kind, whose samples may differ from one machine to the next).
const SETTINGS: [&str; 4] = [
    "--config",
    "profile.web.opt-level=3",
    "--config",
    "target.wasm32-unknown-unknown.rustflags=['-Ctarget-feature=+simd128']",
];

/// Builds the module. Before the site's folder is made: the `web` profile's build scripts land
/// in `<target>/web/build`, the folder the site is written to, which is emptied first.
pub fn compile() -> Result<(), String> {
    let root = workspace_root();
    crate::run(
        Command::new(env!("CARGO"))
            .current_dir(&root)
            .args([
                "build",
                "--profile",
                "web",
                "--locked",
                "--package",
                "ascmearc-worklet",
                "--target",
                "wasm32-unknown-unknown",
            ])
            .args(SETTINGS),
        "the audio module's build",
    )?;
    Ok(())
}

/// Puts the module built by [`compile`] into `out` with its scripts, checks it, and says its
/// sizes.
pub fn install(out: &Path) -> Result<String, String> {
    let root = workspace_root();
    let built = crate::target_dir()?.join("wasm32-unknown-unknown/web/ascmearc_worklet.wasm");
    let wasm = out.join(MODULE);
    std::fs::copy(&built, &wasm).map_err(|e| format!("cannot copy {}: {e}", built.display()))?;
    let raw = file_size(&wasm);
    optimize_wasm(&wasm, &["-O3", "--enable-simd"])?;
    let pages = base_pages()?;
    let bytes = std::fs::read(&wasm).map_err(|e| format!("cannot read {}: {e}", wasm.display()))?;
    wasm_check::only_memory(&bytes, pages)?;
    for script in SCRIPTS {
        let from = root.join("crates/ascmearc-worklet/js").join(script);
        let text = std::fs::read_to_string(&from)
            .map_err(|e| format!("cannot read {}: {e}", from.display()))?;
        if text.contains("BASE_PAGES") && !text.contains(&format!("const BASE_PAGES = {pages};")) {
            return Err(format!("{script}'s BASE_PAGES is not the module's {pages}"));
        }
        std::fs::write(out.join(script), text)
            .map_err(|e| format!("cannot write {script}: {e}"))?;
    }
    Ok(sizes(&wasm, raw))
}

/// `BASE_PAGES` of `crates/ascmearc-worklet/src/lib.rs`.
fn base_pages() -> Result<u64, String> {
    let lib = workspace_root().join("crates/ascmearc-worklet/src/lib.rs");
    let text = std::fs::read_to_string(&lib).map_err(|e| format!("cannot read lib.rs: {e}"))?;
    text.lines()
        .find_map(|line| line.strip_prefix("pub const BASE_PAGES: u32 = "))
        .and_then(|rest| rest.strip_suffix(';')?.parse().ok())
        .ok_or_else(|| "crates/ascmearc-worklet/src/lib.rs names no BASE_PAGES".into())
}

/// The smoke test's site (`xtask/web-audio-smoke.mjs`): the build's audio module and scripts
/// from `web`, the test's page and recorder, and its numbers with the desktop mixer's hashes.
pub fn test_site(web: &Path, site: &Path) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(site);
    std::fs::create_dir_all(site).map_err(|e| format!("cannot create {}: {e}", site.display()))?;
    let copy = |from: &Path, name: &str| {
        std::fs::copy(from.join(name), site.join(name))
            .map(|_| ())
            .map_err(|e| format!("cannot copy {name}: {e}"))
    };
    for name in SCRIPTS.iter().chain([&MODULE]) {
        copy(web, name)?;
    }
    let xtask = workspace_root().join("xtask");
    copy(&xtask, "web-audio-test.html")?;
    copy(&xtask, "web-audio-recorder.js")?;
    let spec = spec()?;
    std::fs::write(site.join("audio-test.json"), spec.to_string())
        .map_err(|e| format!("cannot write audio-test.json: {e}"))
}

/// The test's mixer numbers: the shipped mix file's, near enough (any valid numbers do: both
/// sides are given the same).
fn params() -> MixParams {
    let mut spares = [false; BUSES];
    spares[4] = true;
    MixParams {
        voices: 24,
        steal_fade: 0.008,
        smooth: 0.02,
        duck_attack: 0.01,
        duck_release: 0.4,
        spares,
        limiter_ceiling: 0.891_250_9,
        limiter_lookahead: 0.0015,
        limiter_release: 0.08,
        wake: 0.25,
        cache_mb: 32.0,
        resume_fade: 0.25,
        music_kib: 16384,
        ahead: ascmearc_engine::RenderAhead::OFF,
    }
}

fn play(buffer: u32, bus: u8, delay: f32, pan: f32, duck: f32) -> Play {
    Play {
        buffer,
        delay,
        gain: 0.8,
        pan,
        width: 1.0,
        bus,
        priority: 5,
        group: buffer,
        instances: 2,
        duck,
    }
}

fn words(commands: &[Mix]) -> Vec<u32> {
    let mut words = Vec::new();
    for &command in commands {
        wire::write(command, &mut words);
    }
    words
}

/// The numbers the page needs: the game's sound set, the commands, and for each offline case
/// the hash of the desktop mixer's samples.
fn spec() -> Result<serde_json::Value, String> {
    let from = workspace_root().join("assets/data/sounds");
    let (limits, loudness) = crate::sfx::numbers(&from)?;
    let sounds: Vec<_> = (crate::sfx::load(&from, &limits)?.into_iter())
        .map(|sound| sound.sound)
        .collect();
    let bytes = set::pack(&sounds, &loudness, &[]);
    let number = |id: &str| -> Result<u32, String> {
        let index = (sounds.iter().position(|sound| sound.id == id))
            .ok_or_else(|| format!("the game has no sound `{id}`"))?;
        set::number(&sounds, index, 0).ok_or_else(|| format!("no buffer of `{id}`"))
    };
    // A mono sound, a stereo one with a feed over it (it ducks), and the first again.
    let (beep, lightning) = (number("beep")?, number("lightning")?);
    let levels = Mix::Levels {
        master: 0.36,
        buses: [1.0; BUSES],
    };
    let commands = [
        levels,
        Mix::Mix(params()),
        Mix::Play(play(beep, BUS_INTERFACE, 0.0, 0.0, 1.0)),
        Mix::Play(play(lightning, BUS_MAGIC, 0.05, -0.3, 0.5)),
        Mix::Play(play(beep, BUS_INTERFACE, 0.2, 0.5, 1.0)),
    ];
    let (rate, frames) = (48000, 48000);
    let mut cases = Vec::new();
    for (channels, relay) in [(2, false), (6, false), (2, true)] {
        let samples = desktop(&sounds, &bytes, rate, channels, frames, &commands)?;
        let hash = format!("{:08x}", fnv(&samples));
        cases.push(json!({ "rate": rate, "channels": channels, "relay": relay, "hash": hash }));
    }
    // Thirty seconds of music: the fixture three times round its loop.
    let music = music_spec(rate, 30 * rate as usize)?;
    Ok(json!({
        "cacheMb": params().cache_mb,
        "music": music,
        "set": crate::pr_assets::base64(&bytes),
        "frames": frames,
        "commands": words(&commands),
        "cases": cases,
        "realtime": {
            "seconds": 1.0,
            "levels": words(&[levels, Mix::Mix(params())]),
            "play": words(&[Mix::Play(play(lightning, BUS_MAGIC, 0.0, 0.2, 1.0))]),
            "later": words(&[Mix::Play(play(lightning, BUS_MAGIC, 0.1, 0.2, 1.0))]),
        },
    }))
}

/// The music's case: the fixture piece packed as the game packs it, loaded and played in slot
/// 0 through the worker, and the desktop mixer's hash of the same stream (docs/design/music.md
/// §11.4).
fn music_spec(rate: u32, frames: usize) -> Result<serde_json::Value, String> {
    let music = crate::sfx::shipped_music()?;
    let piece = (music.all().iter())
        .find(|piece| piece.id == "fixture")
        .ok_or("the content has no music fixture")?;
    let play = StreamCommand::Play {
        slot: 0,
        piece: 0,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.0,
        at: None,
    };
    let mut play_words = Vec::new();
    wire::write_stream(&play, &mut play_words);
    let levels = [
        Mix::Levels {
            master: 1.0,
            buses: [1.0; BUSES],
        },
        Mix::Mix(params()),
    ];
    let channels = 2;
    let timed = TimedScore::build(&piece.packed, rate, Quality::Auto).map_err(|e| e.to_string())?;
    let stream = MusicStream::new(timed.shared()).map_err(|e| e.to_string())?;
    let mut mixer: Mixer<Arc<[f32]>, Box<dyn Stream>> =
        Mixer::new(rate, channels).ok_or("no mixer")?;
    let start = Supply::Start {
        slot: 0,
        serial: 1,
        stream: Box::new(Desk(stream)) as Box<dyn Stream>,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.0,
    };
    mixer
        .supply(start)
        .map_err(|_| "the mixer refused the stream")?;
    for &command in &levels {
        mixer.command(command);
    }
    // In quanta, as the worklet renders.
    let mut out = vec![0.0; frames * channels];
    for block in out.chunks_mut(128 * channels) {
        mixer.process(block);
    }
    Ok(json!({
        "piece": crate::pr_assets::base64(&ascmearc_music::request(Quality::Auto, &piece.packed)),
        "kind": 1,
        "musicKib": music.limits().music_kib,
        "play": play_words,
        "levels": words(&levels),
        "rate": rate,
        "frames": frames,
        "channels": channels,
        "hash": format!("{:08x}", fnv(&out)),
    }))
}

/// The desktop's stream of a piece, as the client's maker wraps it.
pub(crate) struct Desk(pub(crate) MusicStream<Arc<[u8]>>);

impl Stream for Desk {
    fn rears(&self) -> bool {
        self.0.rears()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        self.0.render(out)
    }

    fn set(&mut self, control: u16, value: f32) {
        ascmearc_sfx::music::set(&mut self.0, control, value);
    }

    fn mark(&self) -> Mark {
        Mark(ascmearc_sfx::music::words(self.0.mark()))
    }
}

/// The desktop's mixer over the set's buffers (made by the same maker), the commands done, and
/// `frames` mixed: interleaved.
fn desktop(
    sounds: &[Sound],
    bytes: &[u8],
    rate: u32,
    channels: usize,
    frames: usize,
    commands: &[Mix],
) -> Result<Vec<f32>, String> {
    let mut maker = Maker::default();
    maker.load(bytes).map_err(|error| error.to_string())?;
    let mut mixer: Mixer<Arc<[f32]>> = Mixer::new(rate, channels).ok_or("no mixer")?;
    let count: u32 = sounds.iter().map(|sound| sound.variations.max(1)).sum();
    for number in 0..count {
        if !maker.begin(number, rate) {
            return Err(format!("no buffer {number}"));
        }
        let rendering = loop {
            match maker.step() {
                Step::More => {}
                Step::Done(rendering) => break rendering,
                Step::Failed(why) => return Err(why.to_string()),
            }
        };
        let supply = Supply::Buffer {
            number,
            channels: rendering.channels as u8,
            lfe: rendering.feed,
            samples: rendering.samples.into(),
        };
        mixer
            .supply(supply)
            .map_err(|_| "the mixer refused a buffer")?;
    }
    for &command in commands {
        mixer.command(command);
    }
    let mut out = vec![0.0; frames * channels];
    mixer.process(&mut out);
    Ok(out)
}

/// FNV-1a over the samples' bits, as 32-bit words: what the test's page computes.
fn fnv(samples: &[f32]) -> u32 {
    samples.iter().fold(0x811c_9dc5, |hash, sample| {
        (hash ^ sample.to_bits()).wrapping_mul(0x0100_0193)
    })
}
