//! `cargo xtask music [PIECE.abc...] [--midi] [--dump] [--wav] [--rate HZ] [--quality Q]
//! [--seconds S] [--against READING]`:
//! compile the game's pieces (or the named `.abc` files) with the score crate, print each
//! one's event list (`--dump`), export it as a Standard MIDI File (`--midi`), and render it to
//! a WAV file (`--wav`) into `target/music/` (docs/design/music.md §10.6, §13;
//! docs/dev/music.md "The export", "The timed score").
//!
//! A piece's performance is the `.toml` of its stem beside it, read as the game reads it
//! (`ascmearc_sfx`'s `PerformanceFile`: its `[score]` compiled, its `[play]` joined to the
//! score). Without one, each voice is played on the patch `sine`, and a score with no `Q:` at
//! its start at a quarter to 120 a minute: enough to proofread a transcription in a sequencer.
//! `defaults.toml` is `assets/music/`'s. Nothing here is read by the game or committed.
//!
//! `--wav` writes what the game in its window plays in stereo: the piece packed as the game packs it,
//! what networks sing and play made by them, through the engine's mixer, so the hall of a piece that has
//! one is folded into the ears. With `--patches` it is what the web plays, and a machine too slow for the
//! networks: that, dry, is what every golden holds (`--check`). With `--dry` it is
//! `ascmearc_music::render`'s front alone. At `--rate` (48 000 Hz unless given) and `--quality` (`auto`,
//! `low`, `medium`, `high`, `max`, the Music quality setting's; High with none given, and with one the file is
//! `<stem>-<quality>.wav`) for `--seconds` (a piece with no loop to its end, a looped one for its
//! lead and two passes, unless given). Its line ends with `once through N frames`: the piece's
//! length to its loop's turn, or to its end. It writes the WAV only: it never plays a sound.
//!
//! To hear networks before they ship, `--networks DIR` plays with those of a folder that holds all of the
//! game's by their names, some of them others: the game's loader reads them. `--voices` writes the voices that
//! sing words, alone, as the player gives them before the mixer and the hall (so it is `--dry`), and `--orchestra`
//! all the others: over the same `--bars` the two add up to the piece's own `--dry`. `--bars A-B`
//! writes the bars from A to the end of B: the piece is played from its beginning, so they are what the whole has
//! there. `--told FILE` tells the networks' voices of one piece how to perform, and `--tell` writes what they
//! perform by themselves as such a file, beside the WAV ([`crate::music_told`]). The file's name goes on with each of these ([`crate::music_heard`]).
//!
//! `--against` proofreads one piece against a second reading of its print (`music_compare`), or,
//! given a folder of typed pages, as it is played against them (`music_pages`).

use std::fs;
use std::path::{Path, PathBuf};

use ascmearc_assets::NETWORKS;
use ascmearc_music::{MusicStream, Playback, PlaybackLimits, Quality, TimedScore};
use ascmearc_score::expand::{Limits, expand, tunes};
use ascmearc_score::perform::file::Defaults;
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_score::report::Compiled;
use ascmearc_score::score::Score;
use ascmearc_score::time::Time;
use ascmearc_score::{dump, midi};
use ascmearc_sfx::files::music::{MusicLimits, Orchestra, pack_for_game};
use ascmearc_sfx::files::{Folder, Sounds};
use ascmearc_synth::loudness::integrated;
use ascmearc_synth::sound::{Layer, Move, Part, Singer, Vowel, Wave};
use ascmearc_synth::{Hall, Sound};

use crate::music_check::Share;
use crate::music_heard;
use crate::music_told;
use crate::{target_dir, workspace_root};

const USAGE: &str = "usage: cargo xtask music [PIECE.abc...] [--midi] [--dump] [--wav] [--dry] [--patches] \
                     [--rate HZ] [--quality auto|low|medium|high|max] [--seconds S] [--sheet] \
                     [--zoom S]... [--networks DIR] [--told FILE] [--tell] [--voices | --orchestra] [--bars A-B] | PIECE.abc --against READING_OR_PAGES | --check [--bless | --threads N | --share K/N | --sung [--bless]] | [PIECE.abc] --bench-ahead [--seconds S] [--threads N] \
                     [--rate HZ] [--quality Q] [--lead MS] [--qos interactive|default|background] | --surround [--seconds S] [--rate HZ] [--quality Q] [--sheet]";

/// What `--wav` plays at with no `--quality`.
const HIGH: Quality = Quality::Tier(2);

/// Seconds a `--zoom` sheet shows.
const ZOOM: u32 = 20;

pub fn run(args: &[String]) -> Result<(), String> {
    let mut midi_out = false;
    let mut dump_out = false;
    let mut wav = None;
    let (mut dry, mut patches) = (false, false);
    let mut rate = 48_000;
    let mut asked = None;
    let mut seconds = None;
    let mut sheets = Sheets::default();
    let (mut networks, mut voices, mut stretch) = (None, None, None);
    let (mut told, mut tell) = (None, false);
    let (mut check, mut bless) = (false, false);
    let mut threads = None;
    let mut share = Share::ALL;
    let mut sung = false;
    let mut bench = false;
    let mut surround = false;
    let mut against = None;
    let mut ring = crate::music_bench::Ring::default();
    let mut pieces = Vec::new();
    let mut words = args.iter();
    while let Some(a) = words.next() {
        let mut number = |name: &str| {
            words
                .next()
                .and_then(|n| n.parse::<u32>().ok())
                .ok_or_else(|| format!("{USAGE}: {name} takes a whole number"))
        };
        match a.as_str() {
            "--midi" => midi_out = true,
            "--dump" => dump_out = true,
            "--wav" => wav = Some((crate::sfx::shipped()?, limits()?)),
            "--dry" => dry = true,
            "--patches" => patches = true,
            "--rate" => rate = number("--rate")?,
            "--quality" => {
                let quality = words.next().and_then(|q| Quality::from_id(q));
                asked = Some(quality.ok_or_else(|| {
                    format!("{USAGE}: --quality takes auto, low, medium, high, max")
                })?);
            }
            "--seconds" => seconds = Some(number("--seconds")?),
            "--sheet" => sheets.whole = true,
            "--zoom" => sheets.zoom.push(number("--zoom")?),
            "--networks" => {
                let dir = words.next();
                let dir = dir.ok_or_else(|| format!("{USAGE}: --networks takes a folder"))?;
                let game: Vec<_> = NETWORKS.iter().map(|(name, _)| *name).collect();
                let folder = Folder::read(Path::new(dir), &game)?;
                match &music_heard::others(&folder)[..] {
                    [] => println!("{dir}: every network is the game's own"),
                    others => println!("{dir}: not the game's own: {}", others.join(", ")),
                }
                if folder.artists.is_some() {
                    println!("{dir}: with artists of its own");
                }
                networks = Some(folder);
            }
            "--told" => {
                let file = words.next();
                let file = file.ok_or_else(|| format!("{USAGE}: --told takes a file"))?;
                told = Some(PathBuf::from(file));
            }
            "--tell" => tell = true,
            "--voices" => voices = Some(true),
            "--orchestra" => voices = Some(false),
            "--bars" => {
                let asked = words.next();
                stretch = Some(asked.ok_or_else(|| format!("{USAGE}: --bars takes A-B"))?);
            }
            "--check" => check = true,
            "--bless" => bless = true,
            "--threads" => threads = Some(number("--threads")?),
            "--sung" => sung = true,
            "--share" => {
                let asked = words.next().and_then(|share| Share::parse(share));
                share = asked.ok_or_else(|| format!("{USAGE}: --share takes K/N, K from 0"))?;
            }
            "--bench-ahead" => bench = true,
            "--surround" => surround = true,
            "--against" => {
                let path = words
                    .next()
                    .ok_or(format!("{USAGE}: --against takes a file"))?;
                against = Some(PathBuf::from(path));
            }
            "--lead" => ring.lead = Some(number("--lead")?),
            "--qos" => {
                ring.qos = Some(
                    words
                        .next()
                        .and_then(|q| crate::music_bench::qos(q))
                        .ok_or_else(|| {
                            format!("{USAGE}: --qos takes interactive, default, background")
                        })?,
                );
            }
            flag if flag.starts_with("--") => return Err(format!("{USAGE}: unknown {flag}")),
            path => pieces.push(PathBuf::from(path)),
        }
    }
    if (dry || patches) && (wav.is_none() || surround || bench || against.is_some()) {
        return Err(format!("{USAGE}: --dry and --patches go with --wav"));
    }
    if (networks.is_some() || voices.is_some() || stretch.is_some())
        && (wav.is_none() || surround || bench || against.is_some())
    {
        return Err(format!(
            "{USAGE}: --networks, --voices, --orchestra, and --bars go with --wav"
        ));
    }
    if patches && (networks.is_some() || voices.is_some()) {
        return Err(format!(
            "{USAGE}: --patches has no networks, and nobody who sings"
        ));
    }
    if (told.is_some() || tell)
        && (wav.is_none() || patches || surround || bench || against.is_some())
    {
        return Err(format!(
            "{USAGE}: --told and --tell go with --wav, and not with --patches"
        ));
    }
    if told.is_some() && pieces.len() != 1 {
        return Err(format!("{USAGE}: --told takes one piece"));
    }
    if stretch.is_some() && seconds.is_some() {
        return Err(format!("{USAGE}: --bars or --seconds, not both"));
    }
    if let (Some((sounds, _)), Some(folder)) = (&mut wav, &networks)
        && let Some(artists) = &folder.artists
    {
        *sounds = crate::sfx::shipped_with(Some(artists))?;
    }
    let quality = asked.unwrap_or(Quality::Auto);
    if let Some(reading) = against {
        let [piece] = &pieces[..] else {
            return Err(format!("{USAGE}: --against takes one piece"));
        };
        let (differ, summary) = if reading.is_dir() {
            crate::music_pages::compare(&performed(piece)?, &pages(&reading)?)?
        } else {
            crate::music_compare::compare(&read(piece)?, &read(&reading)?)?
        };
        for line in &differ {
            println!("{line}");
        }
        println!("{summary}");
        return if differ.is_empty() {
            Ok(())
        } else {
            Err("music: the reading and the score differ".into())
        };
    }
    if surround {
        return crate::music_surround::surround(seconds, rate, quality, sheets.whole);
    }
    if bench {
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let threads = threads.map_or(cores.saturating_sub(2).clamp(1, 8), |n| n.max(1) as usize);
        let piece = match &pieces[..] {
            [] => "rheingold_vorspiel",
            [path] => (path.file_stem().and_then(|s| s.to_str()))
                .ok_or_else(|| format!("{}: no file name", path.display()))?,
            _ => return Err(format!("{USAGE}: --bench-ahead takes one piece")),
        };
        let seconds = seconds.unwrap_or(20);
        return crate::music_bench::bench(piece, seconds, threads, rate, quality, ring);
    }
    if check || bless || threads.is_some() || share != Share::ALL || sung {
        if !pieces.is_empty() || wav.is_some() || midi_out || dump_out {
            return Err(format!(
                "{USAGE}: --check takes the built-in pieces and nothing else"
            ));
        }
        if bless && threads.is_some() {
            return Err(format!(
                "{USAGE}: --bless writes what one thread renders: no --threads"
            ));
        }
        if sung {
            if threads.is_some() || share != Share::ALL {
                return Err(format!(
                    "{USAGE}: --sung is all of them, on its own threads"
                ));
            }
            let (music, sounds) = (crate::sfx::shipped_music()?, crate::sfx::shipped()?);
            let differ = crate::music_voices::check(bless, &music, &sounds)?;
            return match differ.is_empty() {
                true => Ok(()),
                false => Err(differ.join("\n")),
            };
        }
        if bless && share != Share::ALL {
            return Err(format!("{USAGE}: --bless writes all of them: no --share"));
        }
        return crate::music_check::check(bless, threads.map(|n| n.max(1) as usize), share);
    }
    let music = workspace_root().join("assets/music");
    if pieces.is_empty() {
        pieces = fs::read_dir(&music)
            .map_err(|e| format!("{}: {e}", music.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "abc"))
            .collect();
        pieces.sort();
    }
    let defaults_text = read(&music.join("defaults.toml"))?;
    let defaults: Defaults =
        toml::from_str(&defaults_text).map_err(|e| format!("defaults.toml: {e}"))?;
    let orchestra = orchestra()?;
    let out_dir = target_dir()?.join("music");
    let mut failed = Vec::new();
    for piece in &pieces {
        let stem = piece
            .file_stem()
            .ok_or_else(|| format!("{}: no file name", piece.display()))?
            .to_string_lossy()
            .to_string();
        let abc = read(piece)?;
        let perf_path = piece.with_extension("toml");
        let perf_text = if perf_path.exists() {
            read(&perf_path)?
        } else {
            plain(&abc).map_err(|e| format!("{}: {e}", piece.display()))?
        };
        let mut file =
            (orchestra.perform(&perf_text)).map_err(|e| format!("{}: {e}", perf_path.display()))?;
        let sources = Sources::new(&abc, &perf_text, &defaults_text);
        let compiled =
            match compile_piece(&sources, file.score.get_ref(), &defaults, &Limits::DEFAULT) {
                Ok(c) => c,
                Err(errors) => {
                    for e in errors.errors() {
                        eprintln!("{}: {e}", piece.display());
                    }
                    failed.push(stem);
                    continue;
                }
            };
        if let Err(e) = file.join(&compiled.score, &sources) {
            eprintln!("{}: {e}", piece.display());
            failed.push(stem);
            continue;
        }
        let (score, bars) = (&compiled.score, &compiled.report.bars);
        if dump_out {
            print!("{}", dump::score(&compiled, &stem, &abc));
        } else {
            println!(
                "{stem}: {} notes, {} channels, {} bars",
                score.notes.len(),
                score.channels.len(),
                bars.len()
            );
        }
        if let Some((sounds, limits)) = &wav {
            let name = asked.map_or_else(String::new, |quality| format!("-{}", quality.id()));
            let folder = networks
                .as_ref()
                .map(|folder: &Folder| folder.name.as_str());
            let what = (told.as_deref()).map(|file| file.file_stem().unwrap_or_default());
            let what = what.map(|name| name.to_string_lossy());
            let mores = [
                what.as_deref(),
                voices.map(|sung| if sung { "voices" } else { "orchestra" }),
                folder,
                stretch.map(String::as_str),
            ];
            let more: String = mores
                .iter()
                .flatten()
                .map(|more| format!("-{more}"))
                .collect();
            let path = out_dir.join(format!("{stem}{name}{more}.wav"));
            let play = file.play.get_ref();
            let by_patches = play.by_patches().filter(|_| patches);
            let play = by_patches.as_ref().unwrap_or(play);
            let made = || {
                let part = voices.map(|sung| music_heard::part(score, sung));
                if voices == Some(true) && part.as_ref().is_some_and(|part| part.notes.is_empty()) {
                    return Err("nobody sings words in it".to_string());
                }
                let span = stretch.map(|bars| music_heard::seconds(&compiled, bars));
                let take = Take {
                    rate,
                    quality: asked.unwrap_or(HIGH),
                    seconds,
                    span: span.transpose()?,
                    dry: dry || voices.is_some(),
                };
                let networks = networks.as_ref();
                let score = part.as_ref().unwrap_or(score);
                render_wav(
                    (&compiled, score),
                    play,
                    (sounds, limits, networks),
                    (told.as_deref(), tell),
                    take,
                    &path,
                    &sheets,
                )
            };
            match made() {
                Ok(line) => println!("{stem}: {line}; wrote {}", path.display()),
                Err(e) => {
                    eprintln!("{stem}.wav: {e}");
                    failed.push(format!("{stem}.wav"));
                }
            }
        }
        if midi_out {
            fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
            let path = out_dir.join(format!("{stem}.mid"));
            match midi::smf(score, bars) {
                Ok(b) => {
                    fs::write(&path, b).map_err(|e| format!("{}: {e}", path.display()))?;
                    println!("wrote {}", path.display());
                }
                Err(e) => {
                    eprintln!("{stem}.mid: {e}");
                    failed.push(format!("{stem}.mid"));
                }
            }
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "music: {} failed: {}",
            failed.len(),
            failed.join(", ")
        ))
    }
}

/// The music's limits, `limits.toml` of `assets/music/`: the pieces themselves are not read, so an
/// unfinished one stops no other.
fn limits() -> Result<MusicLimits, String> {
    MusicLimits::from_toml(&read(&workspace_root().join("assets/music/limits.toml"))?)
        .map_err(|e| format!("limits.toml: {e}"))
}

/// The sheets `--wav` draws beside its WAV (the sound effects' sheet: the waveform, the
/// spectrogram, the numbers): the whole rendering's, and one of [`ZOOM`] seconds from each
/// `--zoom` second.
#[derive(Default)]
struct Sheets {
    whole: bool,
    zoom: Vec<u32>,
}

/// What `--wav` renders of a piece: at which rate and quality, how long (its natural length with no
/// `seconds`) or from where to where, in seconds from its first beat, and whether without the hall and the mixer.
#[derive(Clone, Copy)]
struct Take {
    rate: u32,
    quality: Quality,
    seconds: Option<u32>,
    span: Option<[f64; 2]>,
    dry: bool,
}

/// Writes a file, and its folder if there is none.
fn write(path: &Path, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// `score` played as `play` says, packed as the game packs it, sung and played by the networks given or the
/// game's, rendered as `take` says, and written
/// to `path` as a two-channel float WAV. Its voices are told what the first of `told` says, and what they perform
/// by themselves is written beside it if the second does. A line of what was made.
fn render_wav(
    (compiled, score): (&Compiled, &Score),
    play: &Playback,
    (sounds, limits, networks): (&Sounds, &MusicLimits, Option<&Folder>),
    (told, tell): (Option<&Path>, bool),
    take: Take,
    path: &Path,
    sheets: &Sheets,
) -> Result<String, String> {
    let Take {
        rate,
        quality,
        seconds,
        span,
        dry,
    } = take;
    let packed = pack_for_game(score, play, sounds, limits).map_err(|e| e.to_string())?;
    let timed = (TimedScore::build(&packed, rate, quality).map_err(|e| e.to_string())?).shared();
    if (networks.is_some() || told.is_some() || tell) && timed.breaths() == 0 {
        return Err("no network sings or plays in it".into());
    }
    let networks = networks.map_or_else(|| NETWORKS.to_vec(), Folder::files);
    let mut stream = MusicStream::new(timed.clone()).map_err(|e| e.to_string())?;
    if timed.breaths() > 0 {
        let mut cast = crate::sfx::cast(sounds, &networks, quality)?;
        if tell {
            let path = path.with_extension("told.toml");
            write(&path, music_told::tell(score, &timed, &cast)?)?;
        }
        if let Some(file) = told {
            cast = music_told::told(file, score, &timed, cast)?;
        }
        stream = crate::sfx::sung(stream, cast.watched(music_heard::held_down(compiled)))?;
    }
    let params = crate::music_surround::params(sounds);
    let hold = u64::from(timed.rate_divisor());
    let late = (f64::from(params.limiter_lookahead) * f64::from(rate)).ceil() as u64;
    // One time through: to the loop's turn, or till the last note, and the hall it is heard in,
    // is over. The mixer's limiter gives all of it its look-ahead late.
    let once = if timed.looped() {
        (timed.loop_start() + timed.loop_length()) * hold
    } else if dry {
        timed.end() * hold
    } else {
        let hall = (timed.hall()).map_or(0, |reverb| Hall::tail(&reverb, f64::from(timed.rate())));
        (timed.end() + hall) * hold + late
    };
    // Its frame at so many seconds after its first beat.
    let begins = stream.opening() * hold + if dry { 0 } else { late };
    let frame = |seconds: f64| begins + (seconds * f64::from(rate)).round() as u64;
    let span = span.map(|span| span.map(frame));
    let frames = match seconds {
        _ if let Some([_, to]) = span => to,
        Some(s) => u64::from(s) * u64::from(rate),
        None if timed.looped() => once + (timed.loop_length() + 1) * hold,
        None => once,
    };
    let mut out = if dry {
        ascmearc_music::render_stream(stream, &[512], frames).map_err(|e| e.to_string())?
    } else {
        crate::music_surround::mixed(stream, &params, 2, frames as usize)?
    };
    if let Some([from, to]) = span {
        // Voices alone may end before the bars do.
        out.resize(2 * to as usize, 0.0);
        out.drain(..2 * from as usize);
    }
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    let right: Vec<f32> = out.iter().skip(1).step_by(2).copied().collect();
    write(
        path,
        crate::sfx::wav::encode_channels(&[&left, &right], rate),
    )?;
    let peak = out.iter().fold(0.0_f32, |m, &x| m.max(x.abs()));
    let loudness = integrated(&[&left, &right], rate)
        .map_or_else(|| "silent".to_string(), |l| format!("{l:.1} LUFS"));
    let line = format!(
        "{:.1} s at {rate} Hz (timed at {} Hz, a hold of {}, the {} tier), {} voices at most, \
         {loudness}, peak {:.1} dBFS, once through {once} frames",
        left.len() as f64 / f64::from(rate),
        timed.rate(),
        timed.rate_divisor(),
        Quality::Tier(timed.tier() as u8).id(),
        timed.peak(),
        20.0 * f64::from(peak.max(1e-12)).log10()
    );
    let stem = path
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().to_string());
    let mut spans = Vec::new();
    if sheets.whole {
        spans.push((stem.clone(), 0, left.len()));
    }
    for &from in &sheets.zoom {
        let at = |s: u32| (u64::from(s) * u64::from(rate)).min(left.len() as u64) as usize;
        spans.push((
            format!("{stem}.{from}s"),
            at(from),
            at(from.saturating_add(ZOOM)),
        ));
    }
    for (name, from, to) in spans {
        let sheet = path.with_file_name(format!("{name}.png"));
        let lines = [
            format!("{} to {} s", from / rate as usize, to / rate as usize),
            line.clone(),
        ];
        crate::sfx::sheet::draw_channels(
            &name,
            &left[from..to],
            Some(&right[from..to]),
            rate,
            &lines,
        )
        .save(&sheet)
        .map_err(|e| format!("{}: {e}", sheet.display()))?;
    }
    Ok(line)
}

/// Small pieces packed, for `cargo xtask fuzz timed` to begin from: a lead and a loop, lanes
/// and a hairpin over a ritardando, two voices, words, and a network's beside
/// the synth's.
pub(crate) fn seed_pieces() -> Result<Vec<Vec<u8>>, String> {
    let defaults_text = read(&workspace_root().join("assets/music/defaults.toml"))?;
    let defaults: Defaults =
        toml::from_str(&defaults_text).map_err(|e| format!("defaults.toml: {e}"))?;
    let one = "[[score.voice]]\nid = \"1\"\n[[play.voice]]\nid = \"1\"\npatch = \"sine\"\n";
    let pieces = [
        (
            "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nG|C D|E F|\n".to_string(),
            format!("{one}[score.loop]\nfrom = \"1\"\nrest = \"1/2\"\n"),
        ),
        (
            "%abc-2.1\nX:1\nT:t\nM:6/8\nL:1/8\nQ:3/8=60\nK:C\n!p!C3 !<(!D3|E6!<)!|C6|\n"
                .to_string(),
            "[[score.voice]]\nid = \"1\"\npan = -0.25\n\
             [[play.voice]]\nid = \"1\"\npatch = \"sine\"\n\
             [[score.tempo.ramp]]\nfrom = \"2\"\nto = \"end\"\nbpm = 52\n\
             step = \"1/8\"\n[[score.lane]]\nvoices = \"all\"\nparam = \"gain\"\npoints = \
             [{ at = \"1\", value = 0.0 }, { at = \"end\", value = -30.0 }]\n"
                .to_string(),
        ),
        (
            "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/8\nQ:1/4=90\nK:C\nV:A\n(CDEF) !fermata!G2|\n\
             V:B\nC,4 E,2|\n"
                .to_string(),
            "[[score.voice]]\nid = \"A\"\n[[score.voice]]\nid = \"B\"\n\
             [[play.voice]]\nid = \"A\"\npatch = \"sine\"\n\
             [[play.voice]]\nid = \"B\"\npatch = \"sine\"\n\
             [score.loop]\nfrom = \"1\"\nrest = 0\n"
                .to_string(),
        ),
        (
            "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=90\nK:C\nz C (D/ E/) F|C4|\n\
             w: ʃtra lae̯ _ hɛmt bis\n"
                .to_string(),
            "[[score.voice]]\nid = \"1\"\nwords = true\n\
             [play]\nlanguage = \"german\"\n\
             [[play.voice]]\nid = \"1\"\npatch = \"singer\"\n"
                .to_string(),
        ),
        (
            "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=90\nK:C\nV:A\nz C (D/ E/) F|C4|\n\
             w: ʃtra lae̯ _ hɛmt bis\nV:B\nC,4|E,4|\n"
                .to_string(),
            "[[score.voice]]\nid = \"A\"\nwords = true\n[[score.voice]]\nid = \"B\"\n\
             [play]\nlanguage = \"german\"\n\
             [[play.voice]]\nid = \"A\"\nnetwork = \"x\"\n\
             [[play.voice]]\nid = \"B\"\npatch = \"sine\"\n\
             [score.loop]\nfrom = \"1\"\nrest = 0\n"
                .to_string(),
        ),
    ];
    let mut patches = crate::sfx::shipped()?.patches().to_vec();
    let sounds = workspace_root().join("assets/data/sounds");
    let vowels: ascmearc_synth::File =
        toml::from_str(&read(&sounds.join("vowels.toml"))?).map_err(|e| e.to_string())?;
    let mut ipa: ascmearc_music::Alphabet =
        toml::from_str(&read(&sounds.join("ipa.toml"))?).map_err(|e| e.to_string())?;
    ipa.vowels = vowels.vowels;
    let tones = ascmearc_music::Tones::default();
    let mut layer = Layer::new(Wave::Glottal);
    layer.freq = Some(Move::fixed(440.0));
    layer.singer = Some(Box::new(Singer::new(Part::Alto, Vowel::Ah)));
    let mut singer = Sound::new("singer", vec![layer]);
    singer.root = Some(69);
    singer.give_vowels(&ipa.vowels);
    patches.push(singer);
    let mut out = Vec::new();
    for (abc, perf_text) in pieces {
        let file = (Orchestra::default().perform(&perf_text)).map_err(|e| e.to_string())?;
        let sources = Sources::new(&abc, &perf_text, &defaults_text);
        let score = compile_piece(&sources, file.score.get_ref(), &defaults, &Limits::DEFAULT)
            .map_err(|e| e.first().to_string())?
            .score;
        let play = file.play.get_ref();
        out.push(
            ascmearc_music::pack_sung(
                &score,
                play,
                &patches,
                &PlaybackLimits::DEFAULT,
                &ipa,
                &tones,
            )
            .map_err(|e| e.to_string())?,
        );
    }
    Ok(out)
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Who plays and sings in the pieces.
pub(crate) fn orchestra() -> Result<Orchestra, String> {
    let text = read(&workspace_root().join("assets/music/orchestra.toml"))?;
    Orchestra::read(&text).map_err(|e| format!("orchestra.toml: {e}"))
}

/// `piece` as it is performed.
pub(crate) fn performed(piece: &Path) -> Result<Compiled, String> {
    let abc = read(piece)?;
    let path = piece.with_extension("toml");
    let perf = if path.exists() {
        read(&path)?
    } else {
        plain(&abc)?
    };
    let file = (orchestra()?.perform(&perf)).map_err(|e| format!("{}: {e}", path.display()))?;
    let defaults = read(&workspace_root().join("assets/music/defaults.toml"))?;
    let sources = Sources::new(&abc, &perf, &defaults);
    let defaults: Defaults =
        toml::from_str(&defaults).map_err(|e| format!("defaults.toml: {e}"))?;
    compile_piece(&sources, file.score.get_ref(), &defaults, &Limits::DEFAULT)
        .map_err(|e| format!("{}: {e}", piece.display()))
}

/// The typed pages of the folder `dir`, its `p*.txt`: their names and texts, in order.
fn pages(dir: &Path) -> Result<Vec<(String, String)>, String> {
    let mut pages = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('p') && name.ends_with(".txt") {
            pages.push((name.to_string(), read(&path)?));
        }
    }
    if pages.is_empty() {
        return Err(format!("{}: no page p*.txt", dir.display()));
    }
    pages.sort();
    Ok(pages)
}

/// A performance for a score that has none: each voice of its first tune on `sine`.
fn plain(abc: &str) -> Result<String, String> {
    let parsed = ascmearc_score::abc::parse(abc).map_err(|e| e.first().to_string())?;
    let first = tunes(&parsed.file).first().copied();
    let t = expand(abc, &parsed.file, first, &Limits::DEFAULT).map_err(|e| e.to_string())?;
    let mut out: String = (t.voices.iter())
        .map(|v| format!("[[score.voice]]\nid = {:?}\n", v.id))
        .collect();
    if let Some(n) = first {
        out.push_str(&format!("[score.piece]\ntune = {n}\n"));
    }
    if t.tempo.first().is_none_or(|m| m.at != Time::ZERO) {
        out.push_str("[score.tempo]\nbeat = \"1/4\"\nbpm = 120\n");
    }
    for v in &t.voices {
        out.push_str(&format!(
            "[[play.voice]]\nid = {:?}\npatch = \"sine\"\n",
            v.id
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music_surround::{mixed, mixed_in, params};
    use ascmearc::{MusicMaker, Stage};
    use ascmearc_engine::{Step, StreamMaker};
    use std::sync::Arc;

    /// Runs `cargo xtask music PIECE --wav` and `more`: the file whose name goes on with `ending`.
    fn made(piece: &Path, more: &[&str], ending: &str) -> Vec<u8> {
        let mut args = vec![piece.display().to_string(), "--wav".to_string()];
        args.extend(more.iter().map(ToString::to_string));
        run(&args).expect("it renders");
        let stem = piece.file_stem().expect("a name").to_string_lossy();
        let out = target_dir().expect("a folder").join("music");
        fs::read(out.join(format!("{stem}{ending}.wav"))).expect("the file")
    }

    /// The same at Low.
    fn wav(piece: &Path, more: &[&str]) -> Vec<u8> {
        made(piece, &[&["--quality", "low"], more].concat(), "-low")
    }

    /// Two channels interleaved, as the file of them.
    fn encoded(out: &[f32]) -> Vec<u8> {
        let ear = |k: usize| -> Vec<f32> { out.iter().skip(k).step_by(2).copied().collect() };
        crate::sfx::wav::encode_channels(&[&ear(0), &ear(1)], 48_000)
    }

    /// The samples of a float WAV file: its last bytes, after the word `data` and their length.
    fn samples(file: &[u8]) -> Vec<f32> {
        let data = file
            .windows(4)
            .position(|w| w == b"data")
            .expect("a data chunk");
        file[data + 8..]
            .as_chunks()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect()
    }

    #[test]
    fn the_wav_is_what_the_games_mixer_plays_in_stereo_and_the_dry_one_its_front() {
        let id = "goetterdaemmerung_hagen_call";
        let piece = workspace_root().join(format!("assets/music/{id}.abc"));
        let (sounds, music) = (crate::sfx::shipped(), crate::sfx::shipped_music());
        let (sounds, music) = (sounds.expect("sounds"), music.expect("pieces"));
        let of = music.get(id).expect("the piece");
        let sung = of.sung.as_ref().expect("a piece that networks play");
        let low = Quality::Tier(0);
        let frames = 3 * 48_000;
        let games = |packed: &[u8], quality| {
            let timed = TimedScore::build(packed, 48_000, quality).expect("it is timed");
            assert!(timed.hall().is_some(), "a piece with a hall");
            let stream = crate::sfx::stream(timed.shared(), &sounds, NETWORKS, quality);
            let out = mixed(stream.expect("a stream"), &params(&sounds), 2, frames);
            encoded(&out.expect("mixed"))
        };
        let three = ["--seconds", "3"];
        assert!(made(&piece, &three, "") == games(sung, HIGH), "at High");
        assert!(wav(&piece, &three) == games(sung, low), "the game's");
        let patches = wav(&piece, &["--seconds", "3", "--patches"]);
        assert!(patches == games(&of.packed, low), "on its patches");
        let front = ascmearc_music::render(&of.packed, (48_000, low), &[512], frames as u64);
        let dry = wav(&piece, &["--seconds", "3", "--patches", "--dry"]);
        assert!(dry == encoded(&front.expect("rendered")), "the front");
    }

    #[test]
    fn a_piece_that_ends_is_written_until_its_hall_has_died_away() {
        let dir = target_dir().expect("a folder").join("music-ends");
        fs::create_dir_all(&dir).expect("a folder");
        let piece = dir.join("ends.abc");
        let abc = "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=120\nK:C\nC E G c|\n";
        let perf = "[[score.voice]]\nid = \"1\"\n[play]\nhall = true\n\
                    [[play.voice]]\nid = \"1\"\npatch = \"sine\"\n";
        fs::write(&piece, abc).expect("written");
        fs::write(piece.with_extension("toml"), perf).expect("written");
        let (whole, dry) = (
            samples(&wav(&piece, &[])),
            samples(&wav(&piece, &["--dry"])),
        );
        let longer = samples(&wav(&piece, &["--seconds", "20"]));
        assert!(longer.len() > whole.len(), "the longer one hears it out");
        assert!(longer[..whole.len()] == whole[..], "one sound");
        let peak = |out: &[f32]| out.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
        assert!(
            peak(&whole[dry.len()..]) > 1e-3,
            "the hall rings on after the last note"
        );
        assert!(
            peak(&longer[whole.len()..]) < 1e-4,
            "nothing heard is left out"
        );
    }

    const SUNG: &str = "rheingold_rhinemaidens";

    /// The file is, sample by sample, what the game's own maker of streams plays through its mixer, whatever the
    /// rate and the size of the device's blocks.
    #[test]
    fn the_wav_is_what_the_player_plays_at_every_rate_and_block() {
        let piece = workspace_root().join(format!("assets/music/{SUNG}.abc"));
        let sounds = Arc::new(crate::sfx::shipped().expect("sounds"));
        let music = crate::sfx::shipped_music().expect("pieces");
        let of = music.get(SUNG).expect("the piece");
        assert!(of.sung.is_some(), "a piece that networks sing");
        let asked = ascmearc_music::request(Quality::Tier(0), &of.packed, of.sung.as_deref(), &[]);
        let stage = Stage::default();
        stage.set(&sounds);
        let mut maker = MusicMaker::new(stage, 0);
        maker.threads(4, || {});
        maker.load(0, &asked).expect("it loads");
        for rate in [48_000, 44_100] {
            let name = rate.to_string();
            let file = samples(&wav(&piece, &["--rate", &name, "--seconds", "12"]));
            maker.open(rate);
            for block in [1, 64, 577] {
                while let Step::More = maker.build(0) {}
                let stream = maker.play(0, None).expect("a stream");
                let made = (rate, &params(&sounds));
                let out = mixed_in(stream, made, 2, (block, file.len() / 2)).expect("mixed");
                assert!(out == file, "at {rate} Hz in blocks of {block}");
            }
        }
    }

    /// Some bars are what the whole has there, and the game's own networks from a folder change nothing.
    #[test]
    fn a_stretch_of_bars_is_as_it_is_in_the_whole() {
        let piece = workspace_root().join(format!("assets/music/{SUNG}.abc"));
        let whole = samples(&made(
            &piece,
            &["--quality", "low", "--bars", "1-4"],
            "-low-1-4",
        ));
        let folder = workspace_root()
            .join("assets/music/networks")
            .display()
            .to_string();
        let own = ["--quality", "low", "--networks", &folder, "--bars", "3-4"];
        let part = samples(&made(&piece, &own, "-low-networks-3-4"));
        assert!(part.iter().any(|x| x.abs() > 1e-3), "it sounds");
        assert!(part.len() < whole.len() && whole.ends_with(&part));
    }

    /// A folder's own artists sing in place of the game's, and the game's own there change nothing.
    #[test]
    fn a_folders_artists_sing() {
        let piece = workspace_root().join(format!("assets/music/{SUNG}.abc"));
        let folder = target_dir().expect("a folder").join("music-artists");
        fs::create_dir_all(&folder).expect("a folder");
        for (name, file) in NETWORKS {
            fs::write(folder.join(name), file).expect("a network");
        }
        let ours = workspace_root().join("assets/data/sounds/artists.toml");
        let ours = read(&ours).expect("the game's artists");
        let sung = |artists: &str| {
            fs::write(folder.join("artists.toml"), artists).expect("the artists");
            let folder = folder.display().to_string();
            let args = ["--quality", "low", "--networks", &folder, "--bars", "3-4"];
            samples(&made(&piece, &args, "-low-music-artists-3-4"))
        };
        let game = made(&piece, &["--quality", "low", "--bars", "3-4"], "-low-3-4");
        assert!(sung(&ours) == samples(&game));
        let others = ours.replace("usual = [[2", "usual = [[1");
        assert!(others != ours && sung(&others) != samples(&game));
    }

    /// The voices alone and the instruments alone, each made apart, add up to the piece: nobody sings otherwise for
    /// being alone.
    #[test]
    fn the_voices_alone_are_as_they_are_in_the_piece() {
        let piece = workspace_root().join(format!("assets/music/{SUNG}.abc"));
        let sounds = crate::sfx::shipped().expect("sounds");
        let limits = *crate::sfx::shipped_music().expect("pieces").limits();
        let compiled = performed(&piece).expect("it compiles");
        let perf = read(&piece.with_extension("toml")).expect("its performance");
        let mut file = (orchestra().expect("the orchestra").perform(&perf)).expect("it reads");
        let sources = Sources::new("", &perf, "");
        file.join(&compiled.score, &sources)
            .expect("each voice is played");
        let [from, to] = music_heard::seconds(&compiled, "1-8").expect("bars");
        let alone = |score: &Score| {
            let packed =
                pack_for_game(score, file.play.get_ref(), &sounds, &limits).expect("packed");
            let timed = TimedScore::build(&packed, 48_000, Quality::Tier(0))
                .expect("timed")
                .shared();
            let stream =
                crate::sfx::stream(timed, &sounds, NETWORKS, Quality::Tier(0)).expect("a stream");
            let frame = |s: f64| (stream.opening() + (s * 48_000.0).round() as u64) as usize;
            let (from, to) = (frame(from), frame(to));
            let out = ascmearc_music::render_stream(stream, &[512], to as u64).expect("rendered");
            out[2 * from..].to_vec()
        };
        let part = |sung| alone(&music_heard::part(&compiled.score, sung));
        let (all, voices, others) = (alone(&compiled.score), part(true), part(false));
        for (what, part) in [("voices", &voices), ("orchestra", &others)] {
            let flags = ["--quality", "low", &format!("--{what}"), "--bars", "1-8"];
            let written = made(&piece, &flags, &format!("-low-{what}-1-8"));
            assert!(samples(&written) == *part, "`--{what}` writes them");
        }
        let power = |x: &[f32]| x.iter().map(|x| f64::from(x * x)).sum::<f64>();
        assert!(
            power(&voices) > 0.01 * power(&all) && power(&others) > 0.0,
            "both sound"
        );
        let apart: Vec<f32> = all
            .iter()
            .zip(&voices)
            .zip(&others)
            .map(|((all, a), b)| all - a - b)
            .collect();
        assert!(
            power(&apart) < 1e-9 * power(&all),
            "{} of {}",
            power(&apart),
            power(&all)
        );
    }

    /// What the voices perform by themselves, told them from a file, is the same WAV at two rates, and so is a breath
    /// alone; told something else they sing something else. What is not in the piece is refused.
    #[test]
    fn what_the_voices_perform_told_again_is_the_same() {
        fn with<'a>(own: &[&'a str], more: &[&'a str]) -> Vec<&'a str> {
            [own, more].concat()
        }
        let piece = workspace_root().join(format!("assets/music/{SUNG}.abc"));
        let out = target_dir().expect("a folder").join("music");
        let own = ["--quality", "low", "--voices", "--bars", "1-8"];
        for rate in ["48000", "44100"] {
            let whole = made(
                &piece,
                &with(&own, &["--tell", "--rate", rate]),
                "-low-voices-1-8",
            );
            let text =
                read(&out.join(format!("{SUNG}-low-voices-1-8.told.toml"))).expect("it is told");
            assert!(text.contains("[[breath]]"));
            let told = |name: &str, text: &str| {
                let file = out.join(format!("{name}.toml"));
                fs::write(&file, text).expect("written");
                file.display().to_string()
            };
            let again = told("told-again", &text);
            let again = with(&own, &["--told", &again, "--rate", rate]);
            assert!(
                made(&piece, &again, "-low-told-again-voices-1-8") == whole,
                "{rate}"
            );
            let flat =
                "[[breath]]\nvoice = \"VOICE\"\nnumber = 1\nfirst = 0.0\nmoments = [MOMENTS]\n";
            let voice = text.split('"').nth(1).expect("a voice");
            let flat = flat.replace("VOICE", voice);
            let other = told(
                "told-other",
                &flat.replace("MOMENTS", &"[60.0, 0.0, 0.0],".repeat(200)),
            );
            let other = with(&own, &["--told", &other, "--rate", rate]);
            assert!(
                made(&piece, &other, "-low-told-other-voices-1-8") != whole,
                "{rate}"
            );
            for wrong in [
                flat.replace("MOMENTS", ""),
                flat.replace("= 1", "= 999"),
                "x = 1".into(),
            ] {
                let wrong = told("told-wrong", &wrong);
                let args = [
                    &[piece.to_str().expect("a path"), "--wav", "--told", &wrong],
                    &own[..],
                ];
                run(&args
                    .concat()
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>())
                .expect_err("it is refused");
            }
        }
    }

    #[test]
    fn a_folder_with_a_network_missing_unknown_or_unfit_is_refused() {
        let dir = target_dir().expect("a folder").join("music-networks");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a folder");
        let piece = workspace_root().join(format!("assets/music/{SUNG}.abc"));
        let (piece, folder) = (piece.display().to_string(), dir.display().to_string());
        let args = [&piece, "--wav", "--seconds", "1", "--networks", &folder].map(str::to_string);
        for (name, file) in NETWORKS.iter().skip(1) {
            fs::write(dir.join(name), file).expect("written");
        }
        let missing = run(&args).expect_err("one is missing");
        assert!(
            missing.contains("there is no singers_voice.net"),
            "{missing}"
        );
        fs::write(dir.join("other.net"), "").expect("written");
        let unknown = run(&args).expect_err("the game has none of that name");
        assert!(unknown.contains("other.net"), "{unknown}");
        fs::remove_file(dir.join("other.net")).expect("removed");
        fs::write(dir.join("singers_voice.net"), "no network").expect("written");
        assert!(run(&args).is_err(), "one that is none");
    }

    #[test]
    fn bars_that_are_not_there_or_go_backwards_are_refused() {
        let piece = workspace_root().join(format!("assets/music/{SUNG}.abc"));
        let piece = performed(&piece).expect("it compiles");
        for bars in ["3", "4-3", "1-999", "1:2-3", "a-b"] {
            assert!(music_heard::seconds(&piece, bars).is_err(), "{bars}");
        }
        let [_, end] = music_heard::seconds(&piece, "1-end").expect("all of it");
        let [from, to] = music_heard::seconds(&piece, "2-2").expect("one bar");
        assert!(0.0 < from && from < to && to < end);
    }

    #[test]
    fn dry_or_patches_without_a_wav_is_refused() {
        for flag in ["--dry", "--patches"] {
            let refused = run(&[flag.to_string()]).expect_err("refused");
            assert!(refused.contains("go with --wav"), "{refused}");
        }
    }
}
