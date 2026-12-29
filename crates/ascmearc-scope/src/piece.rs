//! A track from the game's own engine: a piece of `assets/music/`, as it stands in this checkout, sung and played by the
//! game's networks through its player, its hall, and its mixer, ahead of the ear on threads of its own. Its samples are those
//! of `cargo xtask music PIECE.abc --wav --quality high`.

use crate::track::{Fill, Frame, Track, Writer};
use ascmearc_audio::{Command, Mixer, Supply};
use ascmearc_engine::{BUS_MUSIC, BUSES, Mark, MixParams, RenderAhead, Stream};
use ascmearc_music::{Band, MusicStream, Quality, TimedScore, Workshop};
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::Defaults;
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_score::report::Compiled;
use ascmearc_sfx::files::Sounds;
use ascmearc_sfx::files::music::{MusicLimits, PerformanceFile, pack_for_game};
use ascmearc_synth::Hall;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const RATE: u32 = 48_000;
/// Music quality High, as the game's WAVs are.
const QUALITY: Quality = Quality::Tier(2);
/// Frames made at once.
const BLOCK: usize = 512;

/// A bar line: where it is heard, in seconds of the track, and its name (`12`, `12@2` on its second pass).
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub at: f64,
    pub name: String,
}

/// The bar that `at` is in.
pub fn bar_at(bars: &[Bar], at: f64) -> Option<&str> {
    let after = bars.partition_point(|bar| bar.at <= at);
    Some(&bars[after.checked_sub(1)?].name)
}

fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The files of a folder of the checkout, by name.
fn folder(dir: &str) -> Result<Vec<(String, PathBuf)>, String> {
    let entries = std::fs::read_dir(checkout().join(dir)).map_err(|e| format!("{dir}: {e}"))?;
    let paths = entries.filter_map(|entry| Some(entry.ok()?.path()));
    let named = |path: PathBuf| Some((path.file_name()?.to_str()?.to_string(), path));
    let mut files: Vec<_> = paths.filter_map(named).collect();
    files.sort();
    Ok(files)
}

/// The ids of the game's pieces.
pub fn ids() -> Vec<String> {
    let files = folder("assets/music").unwrap_or_default();
    let ids = files
        .iter()
        .filter_map(|(name, _)| name.strip_suffix(".abc"));
    ids.map(str::to_string).collect()
}

/// The commit that the checkout stands at, and whether something in it is changed.
pub fn commit() -> Option<String> {
    let git = |words: &[&str]| {
        let mut git = std::process::Command::new("git");
        let out = git.arg("-C").arg(checkout()).args(words).output().ok()?;
        let text = String::from_utf8(out.stdout).ok()?;
        out.status.success().then(|| text.trim().to_string())
    };
    let changed = !git(&["status", "--porcelain"])?.is_empty();
    let more = if changed { " and changes" } else { "" };
    Some(format!("{}{more}", git(&["rev-parse", "HEAD"])?))
}

fn sounds() -> Result<Sounds, String> {
    let dir = "data/sounds";
    let files = folder(&format!("assets/{dir}"))?;
    let texts: Result<Vec<_>, String> = (files.iter())
        .filter(|(name, _)| name.ends_with(".toml"))
        .map(|(name, path)| Ok((format!("{dir}/{name}"), read(path)?)))
        .collect();
    let texts = texts?;
    Sounds::load(texts.iter().map(|(path, text)| (&**path, &**text))).map_err(|e| e.to_string())
}

/// The mixer's numbers, as the game has them.
fn params(sounds: &Sounds) -> MixParams {
    let mix = sounds.mix();
    MixParams {
        voices: mix.voices.count,
        steal_fade: mix.voices.steal_fade as f32,
        smooth: mix.levels.smooth as f32,
        duck_attack: mix.duck.attack as f32,
        duck_release: mix.duck.release as f32,
        spares: [false; BUSES],
        limiter_ceiling: 10f64.powf(mix.limiter.ceiling / 20.0) as f32,
        limiter_lookahead: mix.limiter.lookahead as f32,
        limiter_release: mix.limiter.release as f32,
        wake: mix.setup.wake as f32,
        cache_mb: sounds.limits().cache_mb as f32,
        resume_fade: mix.music.resume_fade as f32,
        ahead: RenderAhead::OFF,
    }
}

type Music = MusicStream<Arc<[u8]>, Band<Arc<[u8]>>>;

/// The stream as the mixer takes it.
struct Playing(Music);

impl Stream for Playing {
    fn rears(&self) -> bool {
        self.0.rears()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        self.0.render(out)
    }

    fn set(&mut self, _: u16, _: f32) {}

    fn mark(&self) -> Mark {
        Mark(ascmearc_sfx::music::words(self.0.mark()))
    }
}

/// The piece `id`: its track, empty, its bars, and what fills the track.
pub fn open(id: &str) -> Result<(Arc<Track>, Vec<Bar>, Fill), String> {
    let music = checkout().join("assets/music");
    let text = |name: &str| read(&music.join(name));
    let (abc, perf) = (text(&format!("{id}.abc"))?, text(&format!("{id}.toml"))?);
    let defaults = text("defaults.toml")?;
    let blame = |error: &dyn std::fmt::Display| format!("{id}: {error}");
    let sources = Sources::new(&abc, &perf, &defaults);
    let numbers: Defaults = toml::from_str(&defaults).map_err(|e| blame(&e))?;
    let file: PerformanceFile = toml::from_str(&perf).map_err(|e| blame(&e))?;
    let compiled = compile_piece(&sources, file.score.get_ref(), &numbers, &Limits::DEFAULT)
        .map_err(|e| blame(&e))?;
    file.join(&compiled.score, &sources)
        .map_err(|e| blame(&e))?;
    let (sounds, limits) = (sounds()?, MusicLimits::from_toml(&text("limits.toml")?)?);
    let packed = pack_for_game(&compiled.score, file.play.get_ref(), &sounds, &limits);
    let packed = packed.map_err(|e| blame(&e))?;
    let timed = TimedScore::build(&packed, RATE, QUALITY).map_err(|e| blame(&e))?;
    let timed = timed.shared();

    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let band = Band::new(cores.min(4));
    let stream = MusicStream::with_crew(timed.clone(), None, band).map_err(|e| blame(&e))?;
    let files: Result<Vec<_>, String> = (folder("assets/music/networks")?.into_iter())
        .map(|(name, path)| Ok((name, std::fs::read(&path).map_err(|e| blame(&e))?)))
        .collect();
    let files = files?;
    let files: Vec<_> = files
        .iter()
        .map(|(name, file)| (&**name, &**file))
        .collect();
    let cast = sounds.cast(&files, 2).map_err(|e| blame(&e))?;
    let workshop = Workshop::new(cores.saturating_sub(2).max(1), || {});
    let stream = stream.sung_with(cast, &workshop).map_err(|e| blame(&e))?;

    let params = params(&sounds);
    let hold = u64::from(timed.rate_divisor());
    let late = (f64::from(params.limiter_lookahead) * f64::from(RATE)).ceil() as u64;
    // Once through, and a piece that goes round once more, so that its seam is heard.
    let frames = if timed.looped() {
        (timed.loop_start() + 2 * timed.loop_length() + 1) * hold
    } else {
        let hall = |reverb| Hall::tail(&reverb, f64::from(timed.rate()));
        (timed.end() + timed.hall().map_or(0, hall)) * hold + late
    };
    let first = (stream.opening() * hold + late) as f64 / f64::from(RATE);
    let (track, writer) = Track::new(RATE, frames as usize);
    let fill = move || {
        let _workshop = workshop;
        render(stream, &params, writer)
    };
    Ok((track, bars(&compiled, first), Box::new(fill)))
}

fn bars(compiled: &Compiled, first: f64) -> Vec<Bar> {
    let bar = |bar: &ascmearc_score::expand::Bar| {
        let at = compiled.score.tempo.seconds_at(bar.start)?;
        let name = compiled.position(bar.start);
        Some(Bar {
            at: first + at.num() as f64 / at.den() as f64,
            name: name.trim_end_matches(":1").to_string(),
        })
    };
    compiled.report.bars.iter().filter_map(bar).collect()
}

/// All of `stream` through the game's mixer, until the track is full or nobody has it.
fn render(stream: Music, params: &MixParams, mut writer: Writer) -> Result<(), String> {
    let mut mixer: Mixer<Arc<[f32]>> = Mixer::new(RATE, 2).ok_or("no mixer at that rate")?;
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    mixer.command(Command::Mix(*params));
    let start = Supply::Start {
        slot: 0,
        serial: 1,
        stream: Box::new(Playing(stream)) as Box<dyn Stream>,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.0,
    };
    (mixer.supply(start)).map_err(|_| "the mixer refused the stream")?;
    let mut block: [Frame; BLOCK] = [[0.0; 2]; BLOCK];
    while !writer.full() && !writer.abandoned() {
        mixer.process(block.as_flattened_mut());
        writer.write(&block);
    }
    writer.finish();
    Ok(())
}
