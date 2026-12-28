//! `cargo xtask sfx [ID...] [--from PATH] [--out DIR] [--rate HZ] [--layout 2.0|2.1] [--muffle HZ]
//! [--sheet] [--board] [--check] [--play] [--map]`: renders sounds with the synthesiser, for the ear and for review
//! (docs/design/audio.md §8.4; docs/dev/cli.md).
//!
//! - no flag: every slot of the named sounds (or of all) to `<out>/<id>.<slot>.wav`, a line of
//!   numbers for each. A stereo sound is a two-channel file, a feed for a subwoofer folded in
//!   as a device without one plays it; with `--layout 2.1` a sound with a feed is written as
//!   left, right, and the feed, three channels;
//! - `--muffle HZ`: each rendering muffled at HZ, as a sound heard out of sight plays (the mix
//!   file's `[heard.*].lowpass`; docs/design/audio.md §5.4), under the same names: give it an
//!   `--out` of its own to keep both;
//! - `--sheet`: also `<out>/<id>.<slot>.png` for slot 0: the waveform, the spectrogram, the
//!   numbers (`sheet.rs`);
//! - `--board`: also `<out>/sounds.html`, one page that plays them all (`board.rs`);
//! - `--check`: writes nothing; every sound is accepted and renders in every slot at 44.1 and
//!   48 kHz, none is silent, and every rendering keeps the renderer's promises;
//! - `--play`: writes nothing; **plays** each slot of the named sounds through the engine's
//!   output on the default device, as the game would (`play.rs`). Desktop only, and it needs
//!   at least one id;
//! - `--map`: writes nothing and renders nothing; lists the event map as the game loads it,
//!   each trigger's rules and what no rule answers (`map.rs`). It takes no other flag.
//!
//! The sounds are the `[[sound]]` entries of the toml files under `--from` (a folder, or one
//! file): `assets/data/sounds` unless said. A file with no `[[sound]]` in it is another kind
//! of file and is passed over. A file whose sounds say a `category` is in the game's form
//! (`ascmearc_sfx::File`: the mix's fields beside the synthesiser's); one whose sounds say none
//! is in the synthesiser's own (`ascmearc_synth::File`, its test sounds), and its sounds play on
//! the world's bus. The sounds are checked against `limits.toml` and rendered with
//! `mix.toml`'s loudness numbers: the folder's own when `--from` names a folder that has them,
//! and the game's (`assets/data/sounds/`) otherwise, read as the game reads them
//! (`ascmearc_sfx::files::SoundLimits::from_toml`, `SoundMix::from_toml`).

mod board;
mod font;
mod map;
mod play;
pub(crate) mod sheet;
pub(crate) mod wav;

use crate::write_file as write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ascmearc_music::{Cast, MusicStream, Quality, TimedScore, Workshop};
use ascmearc_sfx::files::music::Pieces;
use ascmearc_sfx::files::{SoundLimits, SoundMix, Sounds};
use ascmearc_sfx::{Category, GameSound, Mix, validate, validate_mix};
use ascmearc_synth::sound::PatchLimits;
use ascmearc_synth::stats::{Stats, hash};
use ascmearc_synth::voice::TAIL;
use ascmearc_synth::{
    Limits, Loudness, Rendering, Sound, Voice, VowelRow, render, render_muffled, validate_patch,
};

/// The rate a rendering is made at unless `--rate` says: the golden renders' (§8.1).
const RATE: u32 = 48000;
/// The rates `--check` renders at: the two a device is opened at (§6.5).
const CHECK_RATES: [u32; 2] = [44100, 48000];

/// The speakers a WAV file is written for (`--layout`, §6.7).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Layout {
    /// One channel or two, a feed folded in: what every player plays.
    Stereo,
    /// Left, right, and the feed as a channel of its own, for a sound with a feed.
    TwoOne,
}

#[derive(Debug, PartialEq)]
struct Options {
    ids: Vec<String>,
    from: Option<PathBuf>,
    out: Option<PathBuf>,
    rate: u32,
    layout: Layout,
    /// Hz: each rendering muffled there.
    muffle: Option<f64>,
    sheet: bool,
    board: bool,
    check: bool,
    play: bool,
    map: bool,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        ids: Vec::new(),
        from: None,
        out: None,
        rate: RATE,
        layout: Layout::Stereo,
        muffle: None,
        sheet: false,
        board: false,
        check: false,
        play: false,
        map: false,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = |flag: &str| {
            args.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match arg.as_str() {
            "--from" => options.from = Some(PathBuf::from(value("--from")?)),
            "--out" => options.out = Some(PathBuf::from(value("--out")?)),
            "--rate" => {
                let text = value("--rate")?;
                options.rate = text
                    .parse()
                    .map_err(|_| format!("--rate takes a rate in Hz, not {text:?}"))?;
            }
            "--layout" => {
                options.layout = match value("--layout")?.as_str() {
                    "2.0" | "stereo" => Layout::Stereo,
                    "2.1" => Layout::TwoOne,
                    other => {
                        return Err(format!("--layout takes 2.0 or 2.1, not {other:?}"));
                    }
                };
            }
            "--muffle" => {
                let text = value("--muffle")?;
                options.muffle = Some(
                    text.parse()
                        .map_err(|_| format!("--muffle takes a corner in Hz, not {text:?}"))?,
                );
            }
            "--sheet" => options.sheet = true,
            "--board" => options.board = true,
            "--check" => options.check = true,
            "--play" => options.play = true,
            "--map" => options.map = true,
            flag if flag.starts_with('-') => return Err(format!("sfx: unknown flag {flag}")),
            id => options.ids.push(id.to_owned()),
        }
    }
    let writes = options.sheet || options.board || options.out.is_some();
    if options.check && (writes || options.muffle.is_some()) {
        return Err(
            "sfx: --check writes nothing; it takes no --sheet, --board, --out, or --muffle".into(),
        );
    }
    if options.play && (options.check || writes || options.muffle.is_some()) {
        return Err(
            "sfx: --play writes nothing; it takes no --check, --sheet, --board, --out, or --muffle"
                .into(),
        );
    }
    if options.map {
        let alone = Options {
            map: true,
            ..parse(&[])?
        };
        if options != alone {
            return Err("sfx: --map lists the event map; it takes no id and no other flag".into());
        }
    }
    if options.play && options.ids.is_empty() {
        return Err("sfx: --play needs the id of a sound or more".into());
    }
    Ok(options)
}

/// The sounds of the toml files at `from` (a folder's files in name order, or one file), each
/// accepted by the loader's checks: a patch (category `music`) by a patch's. An error names the file and the sound.
pub(crate) fn load(from: &Path, limits: &Limits) -> Result<Vec<GameSound>, String> {
    let mut files = Vec::new();
    if from.is_dir() {
        let entries =
            std::fs::read_dir(from).map_err(|e| format!("cannot read {}: {e}", from.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "toml")
            {
                files.push(path);
            }
        }
        files.sort();
    } else if from.is_file() {
        files.push(from.to_path_buf());
    } else {
        return Err(format!(
            "no sounds at {}: name a folder of sound files, or one file, with --from",
            from.display()
        ));
    }
    let mut read = Vec::new();
    // The vowels every file's singers name, in whichever file.
    let mut vowels: Vec<VowelRow> = Vec::new();
    for path in files {
        let name = path.display();
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("cannot read {name}: {e}"))?;
        let table: toml::Table = toml::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
        if let Some(rows) = table.get("vowel") {
            let rows: Vec<VowelRow> =
                (rows.clone().try_into()).map_err(|e| format!("{name}: {e}"))?;
            vowels.extend(rows);
        }
        read.push((path, text, table));
    }
    let mut sounds: Vec<GameSound> = Vec::new();
    for (path, text, table) in read {
        let name = path.display();
        if !table.contains_key("sound") {
            continue;
        }
        let read = |e: toml::de::Error| format!("{name}: {e}");
        let file = if game_form(&table) {
            ascmearc_sfx::File::parse(&text).map_err(read)?.sounds
        } else {
            let file: ascmearc_synth::File = toml::from_str(&text).map_err(read)?;
            let world = Mix::new(Category::World);
            (file.sounds.into_iter())
                .map(|sound| GameSound { sound, mix: world })
                .collect()
        };
        for mut sound in file {
            sound.sound.give_vowels(&vowels);
            let id = &sound.sound.id;
            // A patch (category `music`) is checked as one, and is `cargo xtask music`'s.
            if sound.mix.category == Category::Music {
                validate_mix(&sound.mix)
                    .and_then(|()| validate_patch(&sound.sound, &PatchLimits::CEILING))
            } else {
                validate(&sound, limits)
            }
            .map_err(|e| format!("{name}: sound `{id}`: {e}"))?;
            if sounds.iter().any(|other| other.sound.id == *id) {
                return Err(format!("{name}: a second sound `{id}`"));
            }
            sounds.push(sound);
        }
    }
    if sounds.is_empty() {
        return Err(format!("no `[[sound]]` in {}", from.display()));
    }
    Ok(sounds)
}

/// Whether a file's sounds are in the game's form: one of them says its `category`.
fn game_form(table: &toml::Table) -> bool {
    let sounds = table.get("sound").and_then(toml::Value::as_array);
    (sounds.into_iter().flatten()).any(|sound| sound.get("category").is_some())
}

/// The game's own sounds, as they ship.
pub(crate) fn shipped() -> Result<Sounds, String> {
    shipped_with(None)
}

/// The same with other `artists` than its own `artists.toml`, if any are given.
pub(crate) fn shipped_with(artists: Option<&str>) -> Result<Sounds, String> {
    let files = ascmearc_assets::files();
    let files = files.table("sounds").map(|(path, text)| match artists {
        Some(artists) if path.ends_with("/artists.toml") => (path, artists),
        _ => (path, text),
    });
    Sounds::load(files).map_err(|e| e.to_string())
}

/// The stream of a piece timed at `quality`, sung and played by the artists of `sounds` where it names networks,
/// their files `networks`, as many of them as in the game's window.
pub(crate) fn stream<B: AsRef<[u8]>>(
    timed: TimedScore<B>,
    sounds: &Sounds,
    networks: &[(&str, &[u8])],
    quality: Quality,
) -> Result<MusicStream<B>, String> {
    match timed.breaths() {
        0 => MusicStream::new(timed).map_err(|e| e.to_string()),
        _ => sung(timed, cast(sounds, networks, quality)?),
    }
}

/// The artists of `sounds`, their files `networks`, as many of them as in the game's window.
pub(crate) fn cast(
    sounds: &Sounds,
    networks: &[(&str, &[u8])],
    quality: Quality,
) -> Result<Cast, String> {
    let tier = match quality {
        // As the window's host has it (`ascmearc-app`'s `desktop.rs`).
        Quality::Auto => 1,
        Quality::Tier(tier) => tier.into(),
    };
    sounds.cast(networks, tier).map_err(|e| e.to_string())
}

/// The stream of a piece sung and played by `cast`.
pub(crate) fn sung<B: AsRef<[u8]>>(
    timed: TimedScore<B>,
    cast: Cast,
) -> Result<MusicStream<B>, String> {
    let stream = MusicStream::new(timed).map_err(|e| e.to_string())?;
    let threads = std::thread::available_parallelism().map_or(0, |n| n.get().min(4));
    let workshop = Workshop::new(threads, || {});
    stream.sung_with(cast, &workshop).map_err(|e| e.to_string())
}

/// The game's own pieces, as they ship, compiled here.
pub(crate) fn shipped_music() -> Result<Pieces, String> {
    let files = ascmearc_assets::files();
    Pieces::load(files.under("music/"), &shipped()?, &[]).map_err(|e| e.to_string())
}

/// The limits the sounds at `from` are checked against and the loudness they are rendered at:
/// `limits.toml` and `mix.toml` of the folder `from`, when it has them, or of the game's.
pub(crate) fn numbers(from: &Path) -> Result<(Limits, Loudness), String> {
    files(from).map(|(limits, mix)| (limits.sound, mix.loudness))
}

/// `limits.toml` and `mix.toml`, read as the game reads them: the folder `from`'s when it has
/// both, the game's otherwise.
fn files(from: &Path) -> Result<(SoundLimits, SoundMix), String> {
    let folder = if from.join("limits.toml").is_file() && from.join("mix.toml").is_file() {
        from.to_path_buf()
    } else {
        crate::workspace_root().join("assets/data/sounds")
    };
    let read = |name: &str| {
        let path = folder.join(name);
        std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))
            .map(|text| (path, text))
    };
    let (path, text) = read("limits.toml")?;
    let limits = SoundLimits::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let (path, text) = read("mix.toml")?;
    let mix = SoundMix::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((limits, mix))
}

/// One slot of a sound, rendered.
struct Rendered {
    rendering: Rendering,
    stats: Stats,
    hash: u64,
    /// How long the rendering took, in milliseconds.
    millis: f64,
}

fn render_slot(sound: &Sound, slot: u32, rate: u32, mix: &Loudness) -> Result<Rendered, String> {
    render_slot_muffled(sound, slot, rate, mix, None)
}

/// [`render_slot`], muffled at `muffle` Hz when given.
fn render_slot_muffled(
    sound: &Sound,
    slot: u32,
    rate: u32,
    mix: &Loudness,
    muffle: Option<f64>,
) -> Result<Rendered, String> {
    let started = Instant::now();
    let rendering = match muffle {
        None => render(sound, rate, slot, mix),
        Some(corner) => render_muffled(sound, rate, slot, mix, corner),
    }
    .map_err(|e| format!("sound `{}`: {e}", sound.id))?;
    let millis = started.elapsed().as_secs_f64() * 1000.0;
    // The window the rendering was made equal over: its own length's (a slot's draw of
    // `jitter.time` stretches it). That is the buffer less its tail, or, for a sound whose
    // silent end was cut, the sound's own length.
    let seconds = if sound.spaced() {
        Voice::slot(sound, rate, slot)
            .map_err(|e| format!("sound `{}`: {e}", sound.id))?
            .seconds()
    } else {
        rendering.frames() as f64 / f64::from(rate) - TAIL
    };
    let window = mix.window_for(seconds);
    // A rendering's numbers are those of what a listener with no subwoofer hears: for a
    // stereo one, the two ears' mean, but for the peak (the higher ear's) and the loudness
    // (the pair's). Its hash is of every plane, one after the other.
    let heard = rendering.heard();
    let stats = match heard.as_slice() {
        [left, right] => {
            let mid: Vec<f32> = left
                .iter()
                .zip(right)
                .map(|(&left, &right)| 0.5 * (left + right))
                .collect();
            let mut stats = Stats::of(&mid, rate, window);
            stats.peak = left
                .iter()
                .chain(right)
                .fold(0.0_f64, |peak, &sample| peak.max(f64::from(sample).abs()));
            stats.loudness = ascmearc_synth::loudness::momentary_stereo(left, right, rate, window);
            stats
        }
        [one, ..] => Stats::of(one, rate, window),
        [] => return Err(format!("sound `{}` rendered no channel", sound.id)),
    };
    let hash = hash(&rendering.samples);
    Ok(Rendered {
        rendering,
        stats,
        hash,
        millis,
    })
}

/// The lines of numbers a stereo rendering or one with a feed has more than a mono one: how
/// alike the two ears are, how much is to the sides, and which is louder (what is heard, the
/// feed folded in); and the feed's levels.
fn space_lines(rendering: &Rendering) -> Vec<String> {
    stereo_line(rendering)
        .into_iter()
        .chain(rendering.feed_plane().map(feed_numbers))
        .collect()
}

/// The two ears' line: `None` for one channel.
fn stereo_line(rendering: &Rendering) -> Option<String> {
    let heard = rendering.heard();
    let [left, right] = heard.as_slice() else {
        return None;
    };
    let (mut ll, mut rr, mut lr) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (&l, &r) in left.iter().zip(right) {
        let (l, r) = (f64::from(l), f64::from(r));
        ll += l * l;
        rr += r * r;
        lr += l * r;
    }
    let correlation = lr / (ll * rr).sqrt().max(1.0e-30);
    let side = (ll + rr - 2.0 * lr).max(1.0e-30);
    let mid = (ll + rr + 2.0 * lr).max(1.0e-30);
    Some(format!(
        "STEREO  L/R CORR {correlation:+.2}  SIDE {:+.1} DB  L-R {:+.2} DB",
        10.0 * (side / mid).log10(),
        10.0 * (ll / rr.max(1.0e-30)).log10()
    ))
}

/// The LFE feed's peak and RMS, in dBFS.
fn feed_numbers(feed: &[f32]) -> String {
    let peak = feed.iter().fold(0.0_f32, |peak, &s| peak.max(s.abs()));
    let rms = (feed
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / feed.len().max(1) as f64)
        .sqrt();
    format!(
        "LFE PEAK {:+.1} RMS {:+.1}",
        decibels(f64::from(peak)),
        decibels(rms)
    )
}

/// A rendering's WAV file (§8.4): what a device with no subwoofer plays, one channel or two
/// with the feed folded in; or, with `--layout 2.1` and a feed, left, right, and the feed as
/// three channels (a one-channel sound in both ears).
fn wav_file(rendering: &Rendering, rate: u32, layout: Layout) -> Vec<u8> {
    match (layout, rendering.feed_plane()) {
        (Layout::TwoOne, Some(feed)) => {
            let left = rendering.plane(0);
            let right = rendering.plane(rendering.channels - 1);
            wav::encode_channels(&[left, right, feed], rate)
        }
        _ => {
            let heard = rendering.heard();
            let channels: Vec<&[f32]> = heard.iter().map(Vec::as_slice).collect();
            wav::encode_channels(&channels, rate)
        }
    }
}

fn decibels(gain: f64) -> f64 {
    20.0 * gain.max(1.0e-12).log10()
}

/// How the layers made it, and what it took to bring it to the mix's loudness.
fn made(rendering: &Rendering) -> String {
    match rendering.loudness.lufs() {
        Some(loudness) => format!(
            "made at {loudness:.1} LUFS, brought by {:+.1} dB",
            decibels(rendering.scale)
        ),
        None => "silent".to_owned(),
    }
}

/// The sheet's lines of numbers.
fn sheet_lines(rendered: &Rendered, rate: u32) -> Vec<String> {
    let stats = &rendered.stats;
    let loudness = match stats.loudness {
        Some(loudness) => format!("{loudness:.2} LUFS"),
        None => "SILENT".to_owned(),
    };
    vec![
        format!(
            "{} SAMPLES   {:.4} S   {rate} HZ   HASH {:016X}",
            stats.samples, stats.seconds, rendered.hash
        ),
        format!(
            "LOUDNESS {loudness}   PEAK {:+.2} DBFS   RMS {:+.2} DBFS",
            decibels(stats.peak),
            decibels(stats.rms)
        ),
        format!(
            "CENTROID {:.0} HZ   {} CROSSINGS   DC {:+.5}",
            stats.centroid, stats.crossings, stats.dc
        ),
        made(&rendered.rendering),
    ]
    .into_iter()
    .chain(space_lines(&rendered.rendering))
    .collect()
}

fn png(image: &image::RgbImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .map_err(|e| format!("cannot encode a sheet: {e}"))?;
    Ok(bytes)
}

/// What a rendering promises (§4.8), checked on one: an error says which it broke.
fn promises(sound: &Sound, rendered: &Rendered, mix: &Loudness) -> Result<(), String> {
    if rendered.rendering.loudness.lufs().is_none() {
        return Err("is silent".into());
    }
    let rendering = &rendered.rendering;
    for plane in 0..rendering.planes() {
        let samples = rendering.plane(plane);
        if samples.iter().any(|sample| !sample.is_finite()) {
            return Err("has a sample that is not a number".into());
        }
        if samples.first() != Some(&0.0) || samples.last() != Some(&0.0) {
            return Err("does not start and end at zero".into());
        }
    }
    let ceiling = 10.0_f64.powf((mix.ceiling + sound.gain) / 20.0);
    if rendered.stats.peak > ceiling * (1.0 + 1.0e-6) {
        return Err(format!(
            "peaks at {}, over its ceiling {ceiling}",
            rendered.stats.peak
        ));
    }
    Ok(())
}

/// `--check`: every sound renders in every slot at both rates and keeps its promises.
fn check(sounds: &[GameSound], mix: &Loudness) -> Result<(), String> {
    let mut renderings = 0;
    let mut failures = Vec::new();
    for GameSound { sound, .. } in sounds {
        for rate in CHECK_RATES {
            for slot in 0..sound.variations {
                let rendered = render_slot(sound, slot, rate, mix)?;
                renderings += 1;
                if let Err(what) = promises(sound, &rendered, mix) {
                    failures.push(format!("`{}` slot {slot} at {rate} Hz {what}", sound.id));
                }
            }
        }
    }
    if !failures.is_empty() {
        return Err(format!("sfx check failed:\n  {}", failures.join("\n  ")));
    }
    println!(
        "sfx ok: {} sounds, {renderings} renderings at {CHECK_RATES:?} Hz",
        sounds.len()
    );
    Ok(())
}

pub fn run(args: &[String]) -> Result<(), String> {
    let options = parse(args)?;
    if options.map {
        return map::run();
    }
    let from = match &options.from {
        Some(from) => from.clone(),
        None => crate::workspace_root().join("assets/data/sounds"),
    };
    let (limits, mix) = numbers(&from)?;
    let mut sounds = load(&from, &limits)?;
    // The patches are the music's: no sound of their own (`cargo xtask music` plays them).
    sounds.retain(|sound| sound.mix.category != Category::Music);
    for id in &options.ids {
        if !sounds.iter().any(|sound| &sound.sound.id == id) {
            return Err(format!("no sound `{id}` in {}", from.display()));
        }
    }
    if !options.ids.is_empty() {
        sounds.retain(|sound| options.ids.contains(&sound.sound.id));
    }
    if options.check {
        return check(&sounds, &mix);
    }
    if options.play {
        let (limits, mix) = files(&from)?;
        return play::play(&sounds, &mix, &limits);
    }

    let out = match &options.out {
        Some(out) => out.clone(),
        None => crate::target_dir()?.join("sfx"),
    };
    std::fs::create_dir_all(&out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    let rate = options.rate;
    let mut entries = Vec::new();
    let (mut count, mut seconds, mut millis) = (0, 0.0, 0.0);
    for GameSound { sound, mix: placed } in &sounds {
        let mut entry = board::Entry {
            id: sound.id.clone(),
            about: format!(
                "{:?}, priority {}, {} at once, {} slot(s), gain {:+} dB",
                placed.category, placed.priority, placed.instances, sound.variations, sound.gain
            )
            .to_lowercase(),
            sheet: Vec::new(),
            slots: Vec::new(),
        };
        for slot in 0..sound.variations {
            let rendered = render_slot_muffled(sound, slot, rate, &mix, options.muffle)?;
            let name = format!("{}.{slot}", sound.id);
            let numbers = format!("{} ({})", rendered.stats, made(&rendered.rendering));
            println!("{name}: {:016x}  {numbers}", rendered.hash);
            let file = wav_file(&rendered.rendering, rate, options.layout);
            write(&out.join(format!("{name}.wav")), &file)?;
            for line in space_lines(&rendered.rendering) {
                println!("    {}", line.to_lowercase());
            }
            if slot == 0 && (options.sheet || options.board) {
                let lines = sheet_lines(&rendered, rate);
                let heard = rendered.rendering.heard();
                let image = match heard.as_slice() {
                    [left, right] => sheet::draw_channels(&name, left, Some(right), rate, &lines),
                    [one, ..] => sheet::draw(&name, one, rate, &lines),
                    [] => return Err(format!("sound `{}` rendered no channel", sound.id)),
                };
                entry.sheet = png(&image)?;
                if options.sheet {
                    write(&out.join(format!("{name}.png")), &entry.sheet)?;
                }
            }
            count += 1;
            seconds += rendered.stats.seconds;
            millis += rendered.millis;
            entry.slots.push(board::Slot {
                number: slot,
                wav: file,
                numbers,
            });
        }
        entries.push(entry);
    }
    if options.board {
        let heading = format!("{} at {rate} Hz", from.display());
        write(
            &out.join("sounds.html"),
            board::page(&heading, &entries).as_bytes(),
        )?;
    }
    println!(
        "sfx ok: {count} renderings ({seconds:.2} s of sound, rendered in {millis:.1} ms) in {}",
        out.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }

    fn first_sounds() -> PathBuf {
        crate::workspace_root().join("crates/ascmearc-synth/tests/sounds")
    }

    /// The game's sounds, checked against its limits, and the loudness they are made at.
    fn builtin() -> (Vec<GameSound>, Loudness) {
        let from = crate::workspace_root().join("assets/data/sounds");
        let (limits, mix) = numbers(&from).expect("the game's numbers read");
        let mut sounds = load(&from, &limits).expect("the game's sounds load");
        sounds.retain(|sound| sound.mix.category != Category::Music);
        (sounds, mix)
    }

    fn named<'a>(sounds: &'a [GameSound], id: &str) -> &'a Sound {
        let sound = sounds.iter().find(|sound| sound.sound.id == id);
        &sound.expect(id).sound
    }

    /// The limits of the shipped files.
    fn limits() -> Limits {
        SoundLimits::default().sound
    }

    #[test]
    fn the_flags_are_read() {
        let options = parse(&args("beep fire --rate 44100 --sheet --from a/b --out c")).unwrap();
        assert_eq!(options.ids, ["beep", "fire"]);
        assert_eq!(options.rate, 44100);
        assert!(options.sheet && !options.board && !options.check);
        assert_eq!(options.from, Some(PathBuf::from("a/b")));
        assert_eq!(options.out, Some(PathBuf::from("c")));
        assert_eq!(parse(&[]).unwrap().rate, RATE);
        assert!(parse(&args("--rate")).is_err());
        assert!(parse(&args("--rate fast")).is_err());
        assert!(parse(&args("--wav")).is_err());
        assert!(parse(&args("--check --board")).is_err());
        assert!(parse(&args("--check beep")).unwrap().check);
        assert_eq!(
            parse(&args("step --muffle 1200")).unwrap().muffle,
            Some(1200.0)
        );
        assert!(parse(&args("--muffle dull")).is_err());
        assert!(parse(&args("--check --muffle 1200")).is_err());
        assert!(parse(&args("step --play --muffle 1200")).is_err());
        assert_eq!(parse(&[]).unwrap().layout, Layout::Stereo);
        assert_eq!(parse(&args("--layout 2.1")).unwrap().layout, Layout::TwoOne);
        assert!(parse(&args("--layout 5.1")).is_err());
        assert!(parse(&args("beep --play")).unwrap().play);
        assert!(parse(&args("--play")).is_err());
        assert!(parse(&args("beep --play --sheet")).is_err());
        assert!(parse(&args("--map")).unwrap().map);
        assert!(parse(&args("--map beep")).is_err());
        assert!(parse(&args("--map --check")).is_err());
    }

    /// A stereo sound with a feed is a two-channel file with the feed folded into both ears,
    /// or with `--layout 2.1` its two ears and the feed; a mono sound is one channel either way.
    #[test]
    fn a_files_channels_are_the_layouts() {
        let (sounds, mix) = builtin();
        let channels = |file: &[u8]| u16::from_le_bytes([file[22], file[23]]);
        let sound = named(&sounds, "lightning");
        let lightning = render_slot(sound, 0, RATE, &mix).unwrap();
        assert_eq!(promises(sound, &lightning, &mix), Ok(()));
        let frames = lightning.rendering.frames();
        let stereo = wav_file(&lightning.rendering, RATE, Layout::Stereo);
        assert_eq!(channels(&stereo), 2);
        let two_one = wav_file(&lightning.rendering, RATE, Layout::TwoOne);
        assert_eq!(channels(&two_one), 3);
        assert!(two_one.len() > stereo.len() && stereo.len() > 8 * frames);
        // A frame inside the sound: each ear with the feed added; in 2.1 the planes as made.
        let sample = |file: &[u8], channels: usize, frame: usize, channel: usize| {
            let data = file.windows(4).position(|w| w == b"data").unwrap() + 8;
            let at = data + 4 * (frame * channels + channel);
            f32::from_le_bytes(file[at..at + 4].try_into().unwrap())
        };
        let heard = lightning.rendering.heard();
        let frame = 20_000;
        assert_eq!(sample(&stereo, 2, frame, 0), heard[0][frame]);
        assert_eq!(sample(&stereo, 2, frame, 1), heard[1][frame]);
        for plane in 0..3 {
            assert_eq!(
                sample(&two_one, 3, frame, plane),
                lightning.rendering.plane(plane)[frame]
            );
        }
        let beep = render_slot(named(&sounds, "beep"), 0, RATE, &mix).unwrap();
        assert_eq!(
            channels(&wav_file(&beep.rendering, RATE, Layout::TwoOne)),
            1
        );
        let lines = space_lines(&lightning.rendering);
        assert!(lines[0].starts_with("STEREO") && lines[1].starts_with("LFE"));
        assert!(space_lines(&beep.rendering).is_empty());
    }

    #[test]
    fn the_designs_first_sounds_load_and_pass_the_check() {
        let sounds = load(&first_sounds(), &limits()).expect("the folder loads");
        let ids: Vec<&str> = sounds.iter().map(|sound| sound.sound.id.as_str()).collect();
        assert_eq!(ids, ["beep", "lightning_crack"]);
        // The synthesiser's own form: the world's bus.
        assert!(sounds.iter().all(|s| s.mix == Mix::new(Category::World)));
        assert_eq!(check(&sounds, &Loudness::DEFAULT), Ok(()));
        // One file is as good as its folder.
        let one = load(&first_sounds().join("first.toml"), &limits());
        assert_eq!(one.expect("the file loads").len(), 2);
    }

    #[test]
    fn the_games_sounds_pass_the_check_with_the_games_numbers() {
        let (sounds, mix) = builtin();
        assert!(!sounds.is_empty());
        assert_eq!(check(&sounds, &mix), Ok(()));
    }

    #[test]
    fn the_numbers_are_the_folders_own_or_the_games() {
        let game = crate::workspace_root().join("assets/data/sounds");
        let (limits, mix) = numbers(&game).unwrap();
        // A folder with neither file, or one file of sounds, takes the game's.
        assert_eq!(numbers(&first_sounds()).unwrap(), (limits, mix));
        assert_eq!(
            numbers(&first_sounds().join("first.toml")).unwrap(),
            (limits, mix)
        );
        let dir = std::env::temp_dir().join(format!("xtask-sfx-numbers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let shipped = |name: &str| std::fs::read_to_string(game.join(name)).unwrap();
        std::fs::write(
            dir.join("limits.toml"),
            shipped("limits.toml").replace("layers = 5", "layers = 3"),
        )
        .unwrap();
        // Only one of the two: still the game's.
        assert_eq!(numbers(&dir).unwrap(), (limits, mix));
        let quieter = shipped("mix.toml").replace("reference = -18.0", "reference = -20.0");
        std::fs::write(dir.join("mix.toml"), &quieter).unwrap();
        let (own_limits, own_mix) = numbers(&dir).unwrap();
        assert_eq!((own_limits.layers, own_mix.reference), (3, -20.0));
        // A file of its own that is wrong is named.
        std::fs::write(
            dir.join("mix.toml"),
            quieter.replace("count = 24", "count = 0"),
        )
        .unwrap();
        let error = numbers(&dir).unwrap_err();
        assert!(error.contains("mix.toml: `voices.count` is 0"), "{error}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_cannot_be_loaded_says_where() {
        let dir = std::env::temp_dir().join(format!("xtask-sfx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sound = |id: &str, decay: &str| {
            format!(
                "[[sound]]\nid = \"{id}\"\ncategory = \"world\"\n[[sound.layer]]\nwave = \
                 \"sine\"\nfreq = 440\ndecay = {decay}\n"
            )
        };
        // A file that is not sounds is passed over; a folder with no sound at all is an error.
        std::fs::write(dir.join("limits.toml"), "[limits]\nlayers = 4\n").unwrap();
        assert!(
            load(&dir, &limits())
                .unwrap_err()
                .contains("no `[[sound]]`")
        );
        std::fs::write(dir.join("a.toml"), sound("a", "0.1")).unwrap();
        assert_eq!(load(&dir, &limits()).unwrap().len(), 1);
        // A number out of its range: the file, the sound, the layer, the field.
        std::fs::write(dir.join("b.toml"), sound("b", "0.001")).unwrap();
        let error = load(&dir, &limits()).unwrap_err();
        assert!(
            error.contains("b.toml: sound `b`: layer 1: `decay` is 0.001"),
            "{error}"
        );
        // The same id twice.
        std::fs::write(dir.join("b.toml"), sound("a", "0.1")).unwrap();
        assert!(
            load(&dir, &limits())
                .unwrap_err()
                .contains("a second sound `a`")
        );
        // Not the vocabulary.
        std::fs::write(dir.join("b.toml"), sound("b", "0.1") + "wobble = 1\n").unwrap();
        let error = load(&dir, &limits()).unwrap_err();
        assert!(
            error.contains("b.toml") && error.contains("wobble"),
            "{error}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(load(&dir, &limits()).unwrap_err().contains("--from"));
    }

    #[test]
    fn the_check_refuses_a_silent_sound() {
        // A full-scale tone under a high-pass far above it, rounded to one bit: nothing left.
        let text = "[[sound]]\nid = \"hush\"\ncategory = \"world\"\n[[sound.layer]]\nwave = \
                    \"sine\"\nfreq = 20\nhighpass = 20000\ncrush_bits = 1\n";
        let sounds = ascmearc_sfx::File::parse(text).unwrap().sounds;
        assert_eq!(validate(&sounds[0], &limits()), Ok(()));
        let error = check(&sounds, &Loudness::DEFAULT).unwrap_err();
        assert!(
            error.contains("`hush` slot 0 at 44100 Hz is silent"),
            "{error}"
        );
    }

    #[test]
    fn a_sheets_numbers_are_the_renderings() {
        let sounds = load(&first_sounds(), &limits()).unwrap();
        let mix = Loudness::DEFAULT;
        let rendered = render_slot(&sounds[0].sound, 0, RATE, &mix).unwrap();
        assert_eq!(promises(&sounds[0].sound, &rendered, &mix), Ok(()));
        let lines = sheet_lines(&rendered, RATE);
        assert!(lines[0].starts_with("5137 SAMPLES   0.1070 S   48000 HZ   HASH "));
        assert!(
            lines[1].starts_with("LOUDNESS -18.00 LUFS   PEAK "),
            "{}",
            lines[1]
        );
        assert!(
            lines[3].starts_with("made at -4.0 LUFS, brought by -14.0 dB"),
            "{}",
            lines[3]
        );
        let image = sheet::draw("beep.0", &rendered.rendering.samples, RATE, &lines);
        assert!(png(&image).unwrap().starts_with(b"\x89PNG"));
    }
}
