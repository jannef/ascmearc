//! `cargo xtask stream [--from DIR] [--out DIR] [LEFT_PIECE...]`: a prototype's proof. Each seam of
//! `music_seams.toml` rendered twice, fifteen seconds before it and after, equally loud: as the
//! client joins two pieces today (the left one's own ending faded out, then the other from its
//! start), and as one stream (`ascmearc_music::Program`); a sheet of the seconds round the bar line,
//! and what is held, cut, and how loud it is there. `--from`: a folder with pieces not in
//! `assets/music`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ascmearc_music::{
    Kind, Mark, MusicStream, PackedPiece, Part, PlaybackLimits, Program, Quality,
};
use ascmearc_music::{Seam, TimedScore};
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::Defaults;
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_sfx::files::music::PerformanceFile;
use ascmearc_synth::loudness::{integrated, momentary_stereo};
use ascmearc_synth::{InTurn, Sound};
use serde::Deserialize;

use crate::{target_dir, workspace_root};

const RATE: u32 = 48_000;
/// Seconds before the seam and after it.
const ROUND: u32 = 15;
/// Seconds read ahead.
const HORIZON: f64 = 1.5;
/// The client's (`mix.toml` `[music.levels].ending`), and its frame.
const ENDING: f64 = 5.0;
const FRAME: u64 = RATE as u64 / 60;
/// LUFS both renderings are brought to.
const LOUDNESS: f64 = -20.0;

#[derive(Deserialize)]
struct Seams {
    seam: Vec<Written>,
}

#[derive(Deserialize)]
struct Written {
    from: String,
    leave: u32,
    into: String,
    enter: u32,
    own: u32,
    ease: f64,
    tied: Vec<String>,
    #[serde(default)]
    voices: Vec<(String, String)>,
}

/// A piece packed, its voices, and where its bars are in its tempo map's grid.
struct Piece {
    packed: Vec<u8>,
    voices: Vec<String>,
    bars: Vec<(u32, u64)>,
    end: u64,
}

impl Piece {
    fn bar(&self, n: u32) -> u64 {
        (self.bars.iter().find(|b| b.0 == n)).map_or(self.end, |b| b.1)
    }

    fn voice(&self, id: &str) -> Option<u16> {
        self.voices.iter().position(|v| v == id).map(|c| c as u16)
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    let mut from = None;
    let mut out = target_dir()?.join("stream");
    let mut only = Vec::new();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let mut dir = || words.next().map(PathBuf::from).ok_or("a folder is missing");
        match word.as_str() {
            "--from" => from = Some(dir()?),
            "--out" => out = dir()?,
            id => only.push(id.to_owned()),
        }
    }
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let seams: Seams =
        toml::from_str(include_str!("music_seams.toml")).map_err(|e| e.to_string())?;
    let patches = crate::music::patches()?;
    let shipped = crate::sfx::shipped_music()?;
    let hall = shipped.get("rheingold_valhalla").ok_or("no Valhalla")?;
    let limits = PackedPiece::read(&hall.packed)
        .map_err(|e| e.to_string())?
        .limits;
    for seam in &seams.seam {
        if only.is_empty() || only.contains(&seam.from) {
            let make = |id: &str, own| piece(id, own, from.as_deref(), &patches, &limits);
            both(seam, &make, &out)?;
        }
    }
    Ok(())
}

/// `id` as its file has it, or without what its performance does from bar `own` on.
fn piece(
    id: &str,
    own: Option<u32>,
    from: Option<&Path>,
    patches: &[Sound],
    limits: &PlaybackLimits,
) -> Result<Piece, String> {
    let music = workspace_root().join("assets/music");
    let read = |name: &str| {
        let own = from.map(|dir| dir.join(name)).filter(|path| path.exists());
        let path = own.unwrap_or_else(|| music.join(name));
        fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    let abc = read(&format!("{id}.abc"))?;
    let mut perf = read(&format!("{id}.toml"))?;
    if let Some(bar) = own {
        let mut table: toml::Table = perf.parse().map_err(|e| format!("{id}: {e}"))?;
        without(&mut table, bar);
        perf = table.to_string();
    }
    let defaults_text = read("defaults.toml")?;
    let defaults: Defaults = toml::from_str(&defaults_text).map_err(|e| e.to_string())?;
    let file: PerformanceFile = toml::from_str(&perf).map_err(|e| format!("{id}: {e}"))?;
    let sources = Sources::new(&abc, &perf, &defaults_text);
    let made = compile_piece(&sources, file.score.get_ref(), &defaults, &Limits::DEFAULT)
        .map_err(|e| format!("{id}: {}", e.first()))?;
    let score = &made.score;
    let packed = ascmearc_music::pack(score, file.play.get_ref(), patches, limits)
        .map_err(|e| format!("{id}: {e}"))?;
    let bars = &made.report.bars;
    Ok(Piece {
        packed,
        voices: score.channels.iter().map(|c| c.id.clone()).collect(),
        bars: (bars.iter())
            .filter_map(|b| Some((b.number, score.tempo.ticks(b.start)?)))
            .collect(),
        end: score.tempo.end(),
    })
}

/// The performance's lane points and tempo ramps from bar `bar` on taken out.
fn without(table: &mut toml::Table, bar: u32) {
    let before = |entry: &toml::Value, key: &str| {
        let at = entry.get(key).and_then(toml::Value::as_str).unwrap_or("");
        let digits: String = at.chars().take_while(char::is_ascii_digit).collect();
        digits.parse::<u32>().is_ok_and(|n| n < bar)
    };
    let Some(score) = table.get_mut("score").and_then(toml::Value::as_table_mut) else {
        return;
    };
    let ramps = (score.get_mut("tempo").and_then(toml::Value::as_table_mut))
        .and_then(|t| t.get_mut("ramp"))
        .and_then(toml::Value::as_array_mut);
    if let Some(ramps) = ramps {
        ramps.retain(|r| before(r, "from"));
    }
    if let Some(lanes) = score.get_mut("lane").and_then(toml::Value::as_array_mut) {
        for lane in lanes.iter_mut() {
            if let Some(points) = lane.get_mut("points").and_then(toml::Value::as_array_mut) {
                points.retain(|p| before(p, "at"));
            }
        }
        lanes.retain(|l| l["points"].as_array().is_some_and(|p| !p.is_empty()));
    }
}

fn both(
    seam: &Written,
    make: &impl Fn(&str, Option<u32>) -> Result<Piece, String>,
    out: &Path,
) -> Result<(), String> {
    let text = |e: ascmearc_music::Error| e.to_string();
    let left = make(&seam.from, Some(seam.own))?;
    let whole = make(&seam.from, None)?;
    let into = make(&seam.into, None)?;
    println!(
        "{} {} -> {} {}",
        seam.from, seam.leave, seam.into, seam.enter
    );

    // As one stream.
    let mut voices: Vec<(u16, u16)> = (seam.voices.iter())
        .map(|(a, b)| Some((left.voice(a)?, into.voice(b)?)))
        .collect::<Option<_>>()
        .ok_or("a seam names a voice its piece has not")?;
    for (c, id) in left.voices.iter().enumerate() {
        if !voices.iter().any(|v| usize::from(v.0) == c)
            && let Some(b) = into.voice(id)
        {
            voices.push((c as u16, b));
        }
    }
    let data = Seam {
        from: 0,
        leave: left.bar(seam.leave),
        into: 1,
        enter: into.bar(seam.enter),
        tied: seam.tied.iter().filter_map(|id| left.voice(id)).collect(),
        voices,
        ease: seam.ease,
        always: true,
    };
    let clock = Instant::now();
    let pieces: [&[u8]; 2] = [&left.packed, &into.packed];
    let program = Program::join(&pieces, &[data], RATE, Quality::Tier(0)).map_err(text)?;
    let joined = clock.elapsed();
    let bar_line = program.leave(0, 1).ok_or("no seam")? as u64;
    println!(
        "  joined in {:.0} ms; the bar line at {:.3} s of the piece; decided {:.0} ms before it, and the \
         horizon's {:.0} ms before that",
        joined.as_secs_f64() * 1e3,
        seconds(bar_line),
        1e3 * seconds(bar_line - program.commit(0, 1).unwrap_or(0) as u64),
        1e3 * HORIZON,
    );
    let mark = |frames| Mark {
        part: Part::First,
        frames,
        rate: RATE,
    };
    let round = u64::from(ROUND * RATE);
    let horizon = (HORIZON * f64::from(RATE)) as u64;
    // A second before, for the hall and the notes that sound there.
    let begin = bar_line - round - u64::from(RATE);
    let mut stream = MusicStream::of(program.clone(), Some((0, mark(begin))), horizon, InTurn(1))
        .map_err(text)?;
    let mut one = Vec::new();
    let mut most = (0, 0, 0);
    let mut told = Vec::new();
    let clock = Instant::now();
    let total = 2 * round + u64::from(RATE);
    while (one.len() as u64) < 2 * total {
        let mut block = [0.0; 4 * 512];
        stream.render(&mut block[..if stream.rears() { 2048 } else { 1024 }]);
        fold(&block, stream.rears(), &mut one);
        let mut ahead = 0;
        for event in stream.ahead() {
            ahead += 1;
            let first = match event.kind {
                Kind::Tie { first, .. } | Kind::Cut { first, .. } => first,
                _ => continue,
            };
            if !told.contains(&(event.kind, first)) {
                told.push((event.kind, first));
            }
        }
        most.0 = most.0.max(ahead);
        most.1 = most.1.max(stream.sounding());
        let near = stream.now().1.abs_diff(bar_line) < u64::from(RATE);
        most.2 = most.2.max(if near { stream.sounding() } else { 0 });
    }
    let spent = clock.elapsed();
    one.drain(..2 * RATE as usize);
    one.truncate(2 * 2 * round as usize);
    println!(
        "  rendered {:.0} s in {:.2} s; at most {} events ahead, {} voices ({} within a second of the \
         seam; the pieces alone at most {} and {})",
        seconds(total),
        spent.as_secs_f64(),
        most.0,
        most.1,
        most.2,
        program.first().peak(),
        TimedScore::build(&into.packed, RATE, Quality::Tier(0))
            .map_err(text)?
            .peak(),
    );
    for (kind, (at, _)) in &told {
        let began = seconds(bar_line) - seconds(*at as u64);
        match *kind {
            Kind::Tie {
                piece,
                note,
                origin,
                ..
            } => {
                let (begin, length, section, pitch) = program.note(piece, note);
                let end = (origin + begin + length as i64) as f64 / f64::from(RATE);
                println!(
                    "  held: {} at key {pitch}, from {began:.2} s before the bar line to {:.2} s after it",
                    left.voices[section as usize],
                    end - seconds(bar_line)
                );
            }
            _ => println!("  cut at the bar line: a note from {began:.2} s before it"),
        }
    }

    // As the client does it: the last time round fades to the pass's end, then the other begins at the
    // next frame (its list's `pause` left out).
    let timed = TimedScore::build(&whole.packed, RATE, Quality::Tier(0)).map_err(text)?;
    let end = timed.loop_start() + timed.loop_length();
    let mut stream = MusicStream::at(timed, mark(begin)).map_err(text)?;
    let mut today = Vec::new();
    let first = (end - begin).next_multiple_of(FRAME);
    render(&mut stream, first, &mut today);
    let ending = (ENDING * f64::from(RATE)) as u64;
    for (k, frame) in today.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let left = first.saturating_sub(k as u64) as f64 / ending as f64;
        *frame = frame.map(|x| x * left.min(1.0) as f32);
    }
    let timed = TimedScore::build(&into.packed, RATE, Quality::Tier(0)).map_err(text)?;
    render(
        &mut MusicStream::new(timed).map_err(text)?,
        round,
        &mut today,
    );
    today.drain(..2 * RATE as usize);
    let join = (first - u64::from(RATE)) as usize;
    println!(
        "  as today the next piece begins {:.2} s after the bar line it belongs on",
        seconds(first) - f64::from(ROUND) - 1.0
    );

    let stem = seam.from.trim_start_matches("rheingold_");
    write(
        &out.join(format!("{stem}_OURS_seam_1_as_today")),
        today,
        join,
    )?;
    write(
        &out.join(format!("{stem}_OURS_seam_2_one_stream")),
        one,
        round as usize,
    )
}

fn seconds(samples: u64) -> f64 {
    samples as f64 / f64::from(RATE)
}

/// A stream's block as two channels, the hall's rears folded in at -3 dB as the mixer does.
fn fold(block: &[f32], rears: bool, out: &mut Vec<f32>) {
    if rears {
        for f in block.as_chunks::<4>().0 {
            let half = std::f32::consts::FRAC_1_SQRT_2;
            out.extend([f[0] + half * f[2], f[1] + half * f[3]]);
        }
    } else {
        out.extend(&block[..1024]);
    }
}

fn render(stream: &mut MusicStream<Vec<u8>>, frames: u64, out: &mut Vec<f32>) {
    let end = out.len() + 2 * frames as usize;
    while out.len() < end {
        let mut block = [0.0; 4 * 512];
        stream.render(&mut block[..if stream.rears() { 2048 } else { 1024 }]);
        fold(&block, stream.rears(), out);
    }
    out.truncate(end);
}

/// The WAV at [`LOUDNESS`], a sheet of three seconds round `join`, and the level through them.
fn write(path: &Path, samples: Vec<f32>, join: usize) -> Result<(), String> {
    let split = |s: &[f32]| -> (Vec<f32>, Vec<f32>) {
        s.as_chunks::<2>().0.iter().map(|f| (f[0], f[1])).unzip()
    };
    let (left, right) = split(&samples);
    let loud = integrated(&[&left, &right], RATE).ok_or("silent")?;
    let gain = 10f64.powf((LOUDNESS - loud) / 20.0) as f32;
    let scale = |s: Vec<f32>| -> Vec<f32> { s.into_iter().map(|x| x * gain).collect() };
    let (left, right) = (scale(left), scale(right));
    let peak = left
        .iter()
        .chain(&right)
        .fold(0.0_f32, |m, x| m.max(x.abs()));
    let wav = path.with_extension("wav");
    fs::write(
        &wav,
        crate::sfx::wav::encode_channels(&[&left, &right], RATE),
    )
    .map_err(|e| e.to_string())?;
    let second = RATE as usize;
    let quarter = second / 4;
    let levels: Vec<String> = (0..16)
        .map(|k| {
            let at = (join + k * quarter).saturating_sub(8 * quarter);
            let to = (at + quarter).min(left.len());
            let level = momentary_stereo(&left[at..to], &right[at..to], RATE, 0.25);
            level.map_or("-inf".into(), |l| format!("{l:.0}"))
        })
        .collect();
    println!(
        "  {}: brought from {loud:.1} to {LOUDNESS} LUFS, peak {:.1} dBFS\n    LUFS each quarter second \
         from 2 s before the join to 2 s after: {} | {}",
        wav.display(),
        20.0 * peak.log10(),
        levels[..8].join(" "),
        levels[8..].join(" ")
    );
    let (from, to) = (
        join.saturating_sub(3 * second),
        (join + 3 * second).min(left.len()),
    );
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    crate::sfx::sheet::draw_channels(
        &name,
        &left[from..to],
        Some(&right[from..to]),
        RATE,
        &["the join is at 3 s".to_owned()],
    )
    .save(path.with_extension("png"))
    .map_err(|e| e.to_string())
}
