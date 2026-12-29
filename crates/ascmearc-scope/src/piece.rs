//! A track from the game's own engine: a piece of `assets/music/`, as it stands in this checkout, sung and played by the
//! game's networks through its player, its hall, and its mixer, ahead of the ear on threads of its own. Its samples are those
//! of `cargo xtask music PIECE.abc --wav --quality high`.

use crate::staff::Text;
use crate::trace::{Made, Told};
use crate::track::{Fill, Frame, Track, Writer, hash};
use crate::voices::voices;
use crate::words::words;
use ascmearc_audio::{Command, Layout, Mixer, Supply};
use ascmearc_engine::{BUS_MUSIC, BUSES, Mark, MixParams, RenderAhead, Stream};
use ascmearc_music::sing::Off;
use ascmearc_music::{Band, Cast, Mark as Place, MusicStream, Part, Quality, TimedScore, Workshop};
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::Defaults;
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_score::report::Compiled;
use ascmearc_sfx::files::music::{MusicLimits, Orchestra, pack_for_game};
use ascmearc_sfx::files::{Folder, Sounds};
use ascmearc_synth::Hall;
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

/// Where the game's networks are.
const NETWORKS: &str = "assets/music/networks";
const RATE: u32 = 48_000;
/// Music quality High, as the game's WAVs are.
const QUALITY: Quality = Quality::Tier(2);
/// Frames made at once.
const BLOCK: usize = 512;
/// Seconds that a piece is played for before what is wanted of it: the hall is full of it by then.
const BEFORE: u64 = 2;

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

/// The game's sounds, with other `artists` if there are such.
fn sounds(artists: Option<&str>) -> Result<Sounds, String> {
    let dir = "data/sounds";
    let files = folder(&format!("assets/{dir}"))?;
    let texts: Result<Vec<_>, String> = (files.iter())
        .filter(|(name, _)| name.ends_with(".toml"))
        .map(|(name, path)| {
            let other = artists.filter(|_| name == "artists.toml");
            let text = other.map_or_else(|| read(path), |text| Ok(text.into()))?;
            Ok((format!("{dir}/{name}"), text))
        })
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

/// What the stream gave the mixer, in two channels as its limiter is given them, until it comes out of that.
type Given = Arc<Mutex<VecDeque<Frame>>>;

/// The stream as the mixer takes it.
struct Playing(Music, Given);

impl Stream for Playing {
    fn rears(&self) -> bool {
        self.0.rears()
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        let more = self.0.render(out);
        let mut given = self.1.lock().unwrap_or_else(PoisonError::into_inner);
        given.extend(
            out.chunks_exact(if self.rears() { 4 } else { 2 })
                .map(|frame| {
                    let rears = [2, 3].map(|k| frame.get(k).copied().unwrap_or(0.0));
                    let inner = [frame[0], frame[1], 0.0, rears[0], rears[1]];
                    let [left, right, ..] = Layout::plain(2).fold(inner);
                    [left, right]
                }),
        );
        more
    }

    fn set(&mut self, _: u16, _: f32) {}

    fn mark(&self) -> Mark {
        Mark(ascmearc_sfx::music::words(self.0.mark()))
    }
}

/// A piece on its way.
pub struct Piece {
    /// Empty yet.
    pub track: Arc<Track>,
    pub bars: Vec<Bar>,
    /// What fills the track.
    pub fill: Fill,
    /// For its trace.
    pub made: Arc<Made>,
    /// Of its networks and artists, if those are not the game's own.
    pub hash: Option<u64>,
}

/// The piece `id`, by the game's networks or by those of a folder.
pub fn open(id: &str, networks: Option<&Path>) -> Result<Piece, String> {
    let music = checkout().join("assets/music");
    let text = |name: &str| read(&music.join(name));
    let (abc, perf) = (text(&format!("{id}.abc"))?, text(&format!("{id}.toml"))?);
    let defaults = text("defaults.toml")?;
    let blame = |error: &dyn std::fmt::Display| format!("{id}: {error}");
    let sources = Sources::new(&abc, &perf, &defaults);
    let numbers: Defaults = toml::from_str(&defaults).map_err(|e| blame(&e))?;
    let orchestra = Orchestra::read(&text("orchestra.toml")?).map_err(|e| blame(&e))?;
    let mut file = orchestra.perform(&perf).map_err(|e| blame(&e))?;
    let compiled = compile_piece(&sources, file.score.get_ref(), &numbers, &Limits::DEFAULT)
        .map_err(|e| blame(&e))?;
    file.join(&compiled.score, &sources)
        .map_err(|e| blame(&e))?;
    let game = folder(NETWORKS)?;
    let game: Vec<_> = game.iter().map(|(name, _)| &**name).collect();
    let own = checkout().join(NETWORKS);
    let folder = Folder::read(networks.unwrap_or(&own), &game)?;
    let (sounds, limits) = (
        sounds(folder.artists.as_deref())?,
        MusicLimits::from_toml(&text("limits.toml")?)?,
    );
    let packed = pack_for_game(&compiled.score, file.play.get_ref(), &sounds, &limits);
    let packed = packed.map_err(|e| blame(&e))?;
    let timed = TimedScore::build(&packed, RATE, QUALITY).map_err(|e| blame(&e))?;
    let timed = timed.shared();

    let files = folder.files();
    let hash = networks.map(|_| {
        let artists = folder.artists.as_deref().unwrap_or_default();
        let bytes = files.iter().flat_map(|(_, file)| *file);
        hash(bytes.chain(artists.as_bytes()).map(|byte| u32::from(*byte)))
    });
    let told = Told::default();
    let cast = sounds.cast(&files, 2).map_err(|e| blame(&e))?;
    let cast = cast.told_sounds(told.teller());
    let (stream, workshop) = played(timed.clone(), cast.clone(), None).map_err(|e| blame(&e))?;

    let params = params(&sounds);
    let hold = u64::from(timed.rate_divisor());
    let late = u64::from(ascmearc_audio::ramp::frames(params.limiter_lookahead, RATE));
    // Once through, and a piece that goes round once more, so that its seam is heard.
    let frames = if timed.looped() {
        (timed.loop_start() + 2 * timed.loop_length() + 1) * hold
    } else {
        let hall = |reverb| Hall::tail(&reverb, f64::from(timed.rate()));
        (timed.end() + timed.hall().map_or(0, hall)) * hold + late
    };
    let first = (stream.opening() * hold + late) as f64 / f64::from(RATE);
    let (track, writer) = Track::new(RATE, frames as usize);
    let bars = bars(&compiled, first);
    let laid = stream.written(frames);
    let mut made = Made {
        words: words(&abc, &compiled),
        text: Text::new(&abc, &compiled),
        voices: Vec::new(),
        path: format!("assets/music/{id}.abc"),
        abc,
        compiled,
        playback: file.play.into_inner(),
        timed,
        cast,
        late,
        params,
        opening: stream.opening(),
        waits: Arc::default(),
        told: told.clone(),
    };
    made.voices = voices(&made, &laid);
    let made = Arc::new(made);
    let waits = Arc::clone(&made.waits);
    let goes = move |writer: &Writer| {
        while waits.load(Relaxed) && !writer.abandoned() {
            std::thread::sleep(Duration::from_millis(10));
        }
        !writer.abandoned()
    };
    let fill = move || {
        let _workshop = workshop;
        render(
            stream,
            (&params, [1.0; 2]),
            (writer, 0),
            (late, &told),
            goes,
        )
    };
    Ok(Piece {
        track,
        bars,
        fill: Box::new(fill),
        made,
        hash,
    })
}

/// A stream of `timed` from its start or from `place`, and those who make its breaths.
fn played(
    timed: TimedScore<Arc<[u8]>>,
    cast: Cast,
    place: Option<Place>,
) -> Result<(Music, Workshop), ascmearc_music::Error> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let stream = MusicStream::with_crew(timed, place, Band::new(cores.min(4)))?;
    let workshop = Workshop::new(cores.saturating_sub(2).max(1), || {});
    Ok((stream.sung_with(cast, &workshop)?, workshop))
}

/// What a piece is played again without.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Without {
    /// Voices, by their channels.
    pub voices: BTreeSet<u16>,
    /// [`STAGES`].
    pub stages: [bool; 4],
}

/// The stages that all voices can be heard without, and what is to be known of each.
pub const STAGES: [(&str, &str); 4] = [
    (
        "consonants' noise",
        "the hiss of an s, the burst of a t, the breath of an h; the voice sounds on under them",
    ),
    (
        "voice's noise",
        "the breath in the voices' and the instruments' own sound",
    ),
    (
        "singers' limiter",
        "what turns each voice down where it is louder than real ones are",
    ),
    (
        "mix's limiter",
        "the last one, over all; all is 6 dB softer without it, so that nothing is cut off",
    ),
];

/// How much softer the mix is in its limiter where that is to do nothing, and how much louder again after it.
const UNDER: [f32; 2] = [1.0 / 16.0, 8.0];

/// The piece played `without` some of it, on the time of its own track of `frames`, from a little before
/// frame `from` on. It is made up to frame `until`, waits there until that is further on, and ends once nobody has that.
pub fn again(
    made: &Arc<Made>,
    without: Without,
    (from, frames): (usize, usize),
    until: Weak<AtomicUsize>,
) -> (Arc<Track>, Fill) {
    let (track, writer) = Track::from(RATE, frames, from);
    let (made, begins) = (Arc::clone(made), track.begins() as u64);
    let hold = u64::from(made.timed.rate_divisor());
    // The stream's first frame, on the track's time.
    let first = begins.saturating_sub(BEFORE * u64::from(RATE) + made.late) / hold;
    let place = first.checked_sub(made.opening).filter(|place| *place > 0);
    let first = place.map_or(0, |_| first * hold);
    let place = place.map(|frames| Place {
        part: Part::First,
        frames,
        rate: made.timed.rate(),
    });
    let goes = move |writer: &Writer| loop {
        match until.upgrade() {
            None => return false,
            Some(until) if writer.at() < until.load(Relaxed) => return true,
            Some(_) => {}
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let fill = move || {
        // What is told of it is not of the piece's own track.
        let cast = made.cast.clone().told_sounds(|_, _| {});
        let [consonants, breath, limiter, mix] = without.stages;
        let cast = cast.without(Off {
            consonants,
            breath,
            limiter,
        });
        let timed = made.timed.clone().without(without.voices);
        let levels = if mix { UNDER } else { [1.0; 2] };
        let (stream, _workshop) = played(timed, cast, place).map_err(|e| e.to_string())?;
        let writer = (writer, (begins - first) as usize);
        let told = Told::default();
        let params = (&made.params, levels);
        render(stream, params, writer, (made.late, &told), goes)
    };
    (track, Box::new(fill))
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

/// All of `stream` but its first `skipped` frames through the game's mixer, at a level before its limiter and one after,
/// until the track is full or it `goes` on no more.
fn render(
    stream: Music,
    (params, [before, after]): (&MixParams, [f32; 2]),
    (mut writer, mut skipped): (Writer, usize),
    (late, told): (u64, &Told),
    goes: impl Fn(&Writer) -> bool,
) -> Result<(), String> {
    let given = Given::default();
    let mut mixer: Mixer<Arc<[f32]>> = Mixer::new(RATE, 2).ok_or("no mixer at that rate")?;
    mixer.command(Command::Levels {
        master: before,
        buses: [1.0; BUSES],
    });
    mixer.command(Command::Mix(*params));
    let start = Supply::Start {
        slot: 0,
        serial: 1,
        stream: Box::new(Playing(stream, Arc::clone(&given))) as Box<dyn Stream>,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.0,
    };
    (mixer.supply(start)).map_err(|_| "the mixer refused the stream")?;
    let mut block: [Frame; BLOCK] = [[0.0; 2]; BLOCK];
    let mut waits = late + 1;
    while !writer.full() && goes(&writer) {
        mixer.process(block.as_flattened_mut());
        block
            .as_flattened_mut()
            .iter_mut()
            .for_each(|x| *x *= after);
        let left = skipped.min(BLOCK);
        skipped -= left;
        writer.write(&block[left..]);
        let mut given = given.lock().unwrap_or_else(PoisonError::into_inner);
        let gains = block.iter().map(|out| {
            // Silence while the first is on its way.
            waits = waits.saturating_sub(1);
            let given = if waits > 0 { None } else { given.pop_front() };
            let peak = |frame: Frame| frame[0].abs().max(frame[1].abs());
            let given = given.map(peak).filter(|peak| *peak > 1e-3);
            given.map_or(1.0, |given| peak(*out) / given)
        });
        told.limited(gains);
    }
    writer.finish();
    Ok(())
}

#[cfg(test)]
#[path = "piece_tests.rs"]
mod tests;
