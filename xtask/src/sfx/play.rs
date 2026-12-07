//! `cargo xtask sfx ID... --play`: the named sounds through the engine's own output, as the
//! game plays them (docs/design/audio.md §8.4, §8.5): the set packed and rendered on the
//! engine's set-up thread at the system's default device's rate, mixed by its mixer, with the
//! mix file's numbers and the game's default volume. Each sound's slots in turn, then it stops.
//!
//! This **makes sound** on the default output device. It is for a person at the machine.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ascmearc_core::content::{SoundLimits, SoundMix};
use ascmearc_engine::audio::device::Cpal;
use ascmearc_engine::audio::{Line, Output};
use ascmearc_engine::frontend::{
    Audio, AudioParams, BUS_ALERTS, BUS_COMBAT, BUS_INTERFACE, BUS_MAGIC, BUS_MUSIC, BUS_WORLD,
    BUSES, Buffer, BufferMaker, InputEvent, MixParams, Play, SoundSet, Speakers, Step,
};
use ascmearc_sfx::{Category, GameSound, set};
use ascmearc_synth::Sound;

/// The game's default volume: 60 % (docs/design/audio.md §7), as `(percent / 100)²`.
const MASTER: f32 = 0.36;
/// How long a device has to open, and the set's buffers to be made, before a sound is played.
const OPEN: Duration = Duration::from_secs(5);
/// Silence between two sounds.
const GAP: Duration = Duration::from_millis(400);

/// The synthesiser's maker behind the seam (the game's is `crates/ascmearc/src/audio/makers.rs`).
#[derive(Debug, Default)]
struct Maker(set::Maker);

impl BufferMaker for Maker {
    fn load(&mut self, bytes: &[u8]) -> Result<u32, String> {
        self.0.load(bytes).map_err(|error| error.to_string())
    }

    fn begin(&mut self, buffer: u32, rate: u32) -> bool {
        self.0.begin(buffer, rate)
    }

    fn step(&mut self) -> Step<Buffer> {
        match self.0.step() {
            set::Step::More => Step::More,
            set::Step::Failed(why) => Step::Failed(why.to_string()),
            set::Step::Done(rendering) => Step::Done(Buffer {
                channels: rendering.channels as u8,
                lfe: rendering.feed,
                samples: rendering.samples,
            }),
        }
    }
}

fn bus(category: Category) -> u8 {
    match category {
        Category::Interface => BUS_INTERFACE,
        Category::World => BUS_WORLD,
        Category::Combat => BUS_COMBAT,
        Category::Magic => BUS_MAGIC,
        Category::Alerts => BUS_ALERTS,
        // `run` leaves the patches out: never played here.
        Category::Music => BUS_MUSIC,
    }
}

/// The mixer's numbers, as the game makes them (`crates/ascmearc/src/audio/mod.rs`).
fn mix_params(mix: &SoundMix, limits: &SoundLimits) -> MixParams {
    let mut spares = [false; BUSES];
    for &category in &mix.duck.spares {
        spares[usize::from(bus(category))] = true;
    }
    MixParams {
        voices: mix.voices.count,
        steal_fade: mix.voices.steal_fade as f32,
        smooth: mix.levels.smooth as f32,
        duck_attack: mix.duck.attack as f32,
        duck_release: mix.duck.release as f32,
        spares,
        limiter_ceiling: 10f64.powf(mix.limiter.ceiling / 20.0) as f32,
        limiter_lookahead: mix.limiter.lookahead as f32,
        limiter_release: mix.limiter.release as f32,
        wake: mix.setup.wake as f32,
        cache_mb: limits.cache_mb as f32,
        resume_fade: mix.music.resume_fade as f32,
        // No music is played here: the web's worklet alone reads it.
        music_kib: 0,
        ahead: ascmearc_engine::frontend::RenderAhead::OFF,
    }
}

fn levels() -> AudioParams {
    AudioParams {
        master: MASTER,
        buses: [1.0; BUSES],
        mute_unfocused: false,
        speakers: Speakers::Auto,
    }
}

/// Plays every slot of `sounds`, one after another, on the default output device.
pub fn play(sounds: &[GameSound], mix: &SoundMix, limits: &SoundLimits) -> Result<(), String> {
    let placed = sounds;
    let sounds: Vec<Sound> = placed.iter().map(|sound| sound.sound.clone()).collect();
    let mut output = Output::start(Cpal::new(), Box::new(Maker::default()), Vec::new())?;
    let mut news = Vec::new();
    let mut log = |line: Line| match line {
        Line::Info(line) => println!("audio: {line}"),
        Line::Error(line) => println!("audio: error: {line}"),
    };
    output.frame(
        &Audio {
            params: levels(),
            mix: Some(mix_params(mix, limits)),
            ..Audio::default()
        },
        true,
    );
    let until = Instant::now() + OPEN;
    let rate = loop {
        output.news(&mut news, &mut log);
        if let Some(rate) = news.iter().find_map(|event| match event {
            InputEvent::AudioOpened { rate } => Some(*rate),
            _ => None,
        }) {
            break rate;
        }
        if Instant::now() >= until {
            return Err("sfx --play: no audio device opened".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let set = SoundSet {
        kind: set::KIND,
        bytes: Arc::from(set::pack(&sounds, &mix.loudness, &[])),
    };
    let audio = |plays: Vec<Play>, sounds: Option<SoundSet>| Audio {
        params: levels(),
        sounds,
        plays,
        ..Audio::default()
    };
    output.frame(&audio(Vec::new(), Some(set)), true);
    // The set is rendered on the set-up thread, in its order; a play before its buffer is
    // there is dropped, so give it the time the whole set takes at this rate, and some.
    let seconds: f64 = (sounds.iter())
        .map(|sound| sound.length() * f64::from(sound.variations.max(1)))
        .sum();
    std::thread::sleep(GAP + Duration::from_secs_f64(seconds * f64::from(rate) / 4.8e6));
    for (index, (sound, placed)) in sounds.iter().zip(placed).enumerate() {
        for slot in 0..sound.variations.max(1) {
            let buffer = set::number(&sounds, index, slot).ok_or("no buffer")?;
            println!("playing {}.{slot} at {rate} Hz", sound.id);
            let play = Play {
                buffer,
                delay: 0.0,
                gain: 1.0,
                pan: 0.0,
                width: 1.0,
                bus: bus(placed.mix.category),
                priority: u8::try_from(placed.mix.priority).unwrap_or(u8::MAX),
                group: u32::try_from(index).unwrap_or(u32::MAX),
                instances: u8::try_from(placed.mix.instances).unwrap_or(u8::MAX),
                duck: 1.0,
            };
            output.frame(&audio(vec![play], None), true);
            let end = Instant::now() + Duration::from_secs_f64(sound.length()) + GAP;
            while Instant::now() < end {
                output.news(&mut news, &mut log);
                output.frame(&audio(Vec::new(), None), true);
                std::thread::sleep(Duration::from_millis(16));
            }
        }
    }
    output.stop();
    Ok(())
}
