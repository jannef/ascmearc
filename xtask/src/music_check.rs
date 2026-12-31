//! `cargo xtask music --check [--bless]` (docs/design/music.md §3.4, §9.4, §15.6; M4b): the
//! built-in pieces as the game loads them (`ascmearc_sfx`'s loader over the embedded assets),
//! held to what a built-in piece promises. It fails on:
//!
//! - a construct a built-in score may not hold (§3.4): annotations and chord symbols, words that
//!   nobody sings, free text, the formatting and application directives (all but how accidentals carry),
//!   the information fields that are not played (`A B D F G H
//!   N O R W`), symbol lines, and the decorations only for the hand or unknown to the standard;
//! - a voice that sings and names no `patch`: its tune would be missing where there are no networks;
//! - a voice that rests from beginning to end: its notes are in another voice, or it is not needed;
//! - any warning of a score (§4.1: a mod's warning is logged; ours fails here);
//! - `limits.toml`'s `voices` under the rule of §9.4: the largest peak, plus a quarter,
//!   rounded up to a multiple of 4;
//! - a sung file (`music/sung/`, [`crate::music_sung`]) whose bars or clock are not its piece's;
//! - a piece with no rate within `[music].budget` at a rate a device offers (§11.5), at the
//!   Music quality's Auto (its lowest tier, held, when no other fits);
//! - the golden hashes (§15.6): each looped piece rendered (`ascmearc_music::render`, the
//!   stream's samples) at its lowest quality tier (the unison form) for its lead, one pass, and
//!   five seconds into the next, at 44.1, 48, and 96 kHz; and at each tier above it (its
//!   sections' players) for [`TIER_SECONDS`] from the middle of its first pass (a stream
//!   resumed there, as after a device change), at 48 kHz; against
//!   `tests/music/hashes.txt`, with its loudness and peak beside each hash so a changed hash
//!   comes with a readable reason; a piece with a hall adds a `hall` line of its rears
//!   beside each lowest-tier one (its front's lines are what they are without a hall).
//!   `--bless` writes the file instead: a change to it is made deliberately, and its PR says
//!   why and posts the WAV. `--threads N` renders every golden
//!   with a band of `N` threads (`ascmearc_music::Band`, the desktop's render-ahead crew) in
//!   place of one: the file must hold, to the bit;
//! - a few bars as the networks sing and play them ([`crate::music_voices`]): the goldens above are of the patches;
//! - the album's targets ([`music_album`]), held on the renderings at 48 kHz.
//!
//! `--share K/N` renders the goldens of the `K`th of `N` shares of the pieces alone (from 0), and holds the
//! file's lines of these: CI's machines take a share each. All else it checks is quick, and every share does.
//!
//! It prints each piece's voice peak and its cost at each tier, and the tier, rate, and hold
//! Auto times it at on each device rate. The synthesiser and the music crate are built at full speed
//! in a dev build too (Cargo.toml), so CI needs no release build for it.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::available_parallelism;

use ascmearc_music::packed::TIERS;
use ascmearc_music::{Band, MusicStream, PackedPiece, Part, Quality, TimedScore};
use ascmearc_score::abc::ast::{
    BodyLine, Decoration, DirectiveArgs, DirectiveValue, Element, Field, FieldValue, HeaderLine,
    Mark, Section,
};
use ascmearc_score::abc::{is_standard_decoration, parse};
use ascmearc_score::expand::{Limits, expand, tunes};
use ascmearc_sfx::files::music::{Orchestra, Performer};
use ascmearc_simulation::content::{Content, ContentFiles};
use ascmearc_synth::cost::UNIT;
use ascmearc_synth::loudness::integrated;
use ascmearc_synth::stats::hash;

use crate::{music_album, workspace_root};

/// The rates the golden hashes are held at (§11.5).
const GOLDEN_RATES: [u32; 3] = [44_100, 48_000, 96_000];

/// The device rates the budget is shown at.
const DEVICE_RATES: [u32; 8] = [
    8_000, 44_100, 48_000, 96_000, 192_000, 384_000, 705_600, 768_000,
];

/// Seconds of the second pass the golden renders.
const INTO_NEXT: u64 = 5;

/// Seconds the golden renders of the tiers above the lowest hold, from the middle of the first
/// pass, where the sections play (Max plays every section's players: a whole pass would take
/// minutes).
const TIER_SECONDS: u64 = 30;

/// The information fields a built-in score may not hold (§3.4): not played.
const REFUSED_FIELDS: &str = "ABDFGHNORW";

/// The decorations only for the hand (§3.4): fingering, bowing, and the rest.
const HAND: &[&str] = &[
    "0", "1", "2", "3", "4", "5", "+", "open", "thumb", "snap", "upbow", "downbow",
];

/// Which of the goldens are rendered: those of the first number's share of the pieces, of so many shares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Share(usize, usize);

impl Share {
    pub const ALL: Share = Share(0, 1);

    /// `K/N`, `K` from 0.
    pub fn parse(text: &str) -> Option<Share> {
        let (k, n) = text.split_once('/')?;
        let share = Share(k.parse().ok()?, n.parse().ok()?);
        (share.0 < share.1).then_some(share)
    }

    /// Whether each piece is in the share, by what each costs: the dearest first, each goes to the share that has
    /// least yet.
    fn deal(self, costs: &[u64]) -> Vec<bool> {
        let mut order: Vec<usize> = (0..costs.len()).collect();
        order.sort_by_key(|&k| std::cmp::Reverse(costs[k]));
        let (mut loads, mut dealt) = (vec![0; self.1], vec![false; costs.len()]);
        for k in order {
            let least = (0..self.1).min_by_key(|&s| loads[s]).unwrap_or(0);
            loads[least] += costs[k];
            dealt[k] = least == self.0;
        }
        dealt
    }
}

/// The hashes' file without the pieces `others`: their names, their lines, and the empty line before them.
fn without(kept: &str, others: &[&str]) -> String {
    let theirs = |line: &str| {
        let name = line.strip_prefix("# ").unwrap_or(line);
        others.contains(&name.split(' ').next().unwrap_or_default())
    };
    let mut out = String::new();
    let mut lines = kept.lines().peekable();
    while let Some(line) = lines.next() {
        let before = line.is_empty() && lines.peek().is_some_and(|next| theirs(next));
        if !before && !theirs(line) {
            writeln!(out, "{line}").expect("a string takes it");
        }
    }
    out
}

pub(crate) fn check(bless: bool, threads: Option<usize>, share: Share) -> Result<(), String> {
    let files = ascmearc_assets::files();
    let assets = workspace_root().join("assets");
    let disk =
        ascmearc_assets::from_dir(&assets).map_err(|e| format!("{}: {e}", assets.display()))?;
    up_to_date(&files, &disk)?;
    let content = Content::load(&files).map_err(|e| format!("the content does not load: {e}"))?;
    let mut music = crate::sfx::shipped_music()?;
    music.check_performers(|id| {
        (content.creature_id(id)).is_some_and(|c| content.creature(c).performs.is_some())
    });
    let mut failures = Vec::new();
    for warning in music.warnings() {
        failures.push(format!("a built-in score warns: {warning}"));
    }
    if let Err(e) = crate::music_sung::all() {
        failures.push(e);
    }
    let root = workspace_root().join("assets/music");
    let mut most = 0;
    let mut hashes = String::new();
    let mut looped = Vec::new();
    let orchestra = crate::music::orchestra()?;
    for piece in music.all() {
        // A programme's scenes are its pieces, each here by itself too.
        if piece.id.contains('+') {
            continue;
        }
        let path = root.join(format!("{}.abc", piece.id));
        let abc = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let performance = path.with_extension("toml");
        let (sung, silent) = (fs::read_to_string(&performance).map_err(|e| e.to_string()))
            .and_then(|text| singers(&orchestra, &text, &abc))
            .map_err(|e| format!("{}: {e}", performance.display()))?;
        for id in silent {
            failures.push(format!(
                "music/{}.toml: voice {id} sings, and has no `patch` to play its tune where there are no networks",
                piece.id
            ));
        }
        for refusal in refusals(&abc, sung) {
            failures.push(format!("music/{}.abc:{refusal}", piece.id));
        }
        let read = PackedPiece::read(&piece.packed).map_err(|e| format!("{}: {}", piece.id, e))?;
        most = most.max(read.peak);
        let costs: Vec<String> = (read.costs.iter().enumerate())
            .map(|(t, &cost)| {
                let name = Quality::Tier(t as u8).id();
                format!("{name} {:.3}", cost as f64 / f64::from(UNIT))
            })
            .collect();
        println!(
            "{}: {} notes at most, costing {} planning voices",
            piece.id,
            read.peak,
            costs.join(", ")
        );
        let mut rates = Vec::new();
        for device in DEVICE_RATES {
            match ascmearc_music::timed::tier(&read, device, Quality::Auto) {
                Some((t, rate, 1)) => {
                    let name = Quality::Tier(t as u8).id();
                    rates.push(format!("{device}: {name} as it is ({rate})"));
                }
                Some((t, rate, hold)) => {
                    let name = Quality::Tier(t as u8).id();
                    rates.push(format!("{device}: {name} {rate} × {hold}"));
                }
                None if device < read.limits.least_rate => {
                    rates.push(format!("{device}: none (under the least rate)"));
                    failures.push(format!(
                        "{}: no rate within the budget at {device} Hz",
                        piece.id
                    ));
                }
                None => failures.push(format!(
                    "{}: no rate within the budget at {device} Hz",
                    piece.id
                )),
            }
        }
        println!("  Auto times it at {}", rates.join(", "));
        if read.looped.is_some() {
            // What its goldens cost, near enough: seconds of sound by the voices at its peak.
            let timed = TimedScore::build(&piece.packed, 48_000, Quality::Tier(0))
                .map_err(|e| format!("{}: {e}", piece.id))?;
            let pass = (timed.loop_start() + timed.loop_length()) / u64::from(timed.rate());
            let above: u64 = read.costs.iter().skip(1).sum();
            looped.push((piece, 4 * pass * read.costs[0] + TIER_SECONDS * above));
        }
    }
    let costs: Vec<u64> = looped.iter().map(|&(_, cost)| cost).collect();
    let (mut goldens, mut others) = (Vec::new(), Vec::new());
    for ((piece, _), mine) in looped.into_iter().zip(share.deal(&costs)) {
        if !mine {
            others.push(piece.id.as_str());
            continue;
        }
        let low = GOLDEN_RATES.map(|rate| (rate, 0));
        let above = (1..TIERS as u8).map(|t| (48_000, t));
        goldens.extend(low.into_iter().chain(above).map(|at| (piece, at)));
    }
    let lines = side_by_side(&goldens, |&(piece, (rate, tier))| {
        let line = match tier {
            0 => {
                // The album's targets are held on one of the whole renderings.
                let theirs = |p: &Performer| p.piece.split('+').any(|scene| scene == piece.id);
                let performed = music.performers().iter().any(theirs);
                golden(
                    &piece.packed,
                    rate,
                    threads,
                    (rate == 48_000).then_some(performed),
                )
            }
            _ => golden_middle(&piece.packed, (rate, tier), threads).map(|line| (line, None, None)),
        };
        line.map_err(|e| format!("{} at {rate} Hz, tier {tier}: {e}", piece.id))
    });
    let mut halls = String::new();
    let mut last = "";
    for (&(piece, (_, tier)), line) in goldens.iter().zip(lines) {
        let (line, hall, album) = line?;
        if last != piece.id {
            // An empty line and one with its name before each piece: then one that is new and its
            // changed neighbour, on either side, merge without a conflict.
            writeln!(hashes, "\n# {}", piece.id).expect("a string takes it");
            last = &piece.id;
        }
        if let Some((numbers, misses)) = album {
            println!("{}: {numbers}", piece.id);
            failures.extend(
                misses
                    .iter()
                    .map(|miss| format!("{}: {miss} (docs/dev/music.md \"The album\")", piece.id)),
            );
        }
        if tier > 0 {
            // A piece's halls stand between its lowest tier and those above it.
            hashes.push_str(&std::mem::take(&mut halls));
        }
        let name = if tier == 0 {
            "low"
        } else {
            Quality::Tier(tier).id()
        };
        writeln!(hashes, "{} {name} {line}", piece.id).expect("a string takes it");
        if let Some(hall) = hall {
            writeln!(halls, "{} hall {hall}", piece.id).expect("a string takes it");
        }
    }
    if share.0 == 0 {
        failures.extend(crate::music_voices::check(
            bless,
            &music,
            &crate::sfx::shipped()?,
        )?);
    }
    let rule = (most * 5).div_ceil(4).next_multiple_of(4);
    let voices = music.limits().voices;
    println!(
        "the largest peak is {most}: the rule gives voices = {rule}; limits.toml has {voices}"
    );
    if voices < rule {
        failures.push(format!(
            "music/limits.toml: voices = {voices} leaves less than a quarter's headroom over the \
             largest peak, {most}: set it to {rule} (docs/design/music.md §9.4)"
        ));
    }
    let golden_path = workspace_root().join("tests/music/hashes.txt");
    let header = "# cargo xtask music --check: each looped piece's stream at its lowest quality \
                  tier (its lead, a pass, and 5 s\n# of the next) hashed at three rates, and at \
                  each tier above it, 30 s from the middle of its pass at 48 kHz; a piece with a hall, its\n# rears at the lowest tier (`hall`, the front's lines unchanged by it). Written by --bless, \
                  deliberately (docs/dev/music.md \"The check\").\n# piece tier rate frames hash \
                  loudness peak (the loudest sample, of full scale 1)\n";
    let hashes = format!("{header}{hashes}");
    if bless {
        if let Some(dir) = golden_path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        fs::write(&golden_path, &hashes).map_err(|e| format!("{}: {e}", golden_path.display()))?;
        println!("wrote {}", golden_path.display());
    } else {
        let kept = without(
            &fs::read_to_string(&golden_path).unwrap_or_default(),
            &others,
        );
        if kept != hashes {
            failures.push(format!(
                "{} differs from the renderings (--bless writes them, deliberately):\n{}",
                golden_path.display(),
                difference(&kept, &hashes)
            ));
        }
    }
    if failures.is_empty() {
        println!("music check: ok");
        Ok(())
    } else {
        Err(format!("music check failed:\n  {}", failures.join("\n  ")))
    }
}

/// Refuses files this binary holds that are not those of `assets/`: run without cargo, it may
/// be older than they are.
fn up_to_date(embedded: &ContentFiles, disk: &ContentFiles) -> Result<(), String> {
    if embedded.under("") == disk.under("") {
        Ok(())
    } else {
        Err(
            "music check: this binary was built from other files than assets/ now holds: build \
             again (cargo xtask does)"
                .into(),
        )
    }
}

/// `work` over each of `items` on up to four threads (a render holds a piece's whole sound), the
/// results in the order of the items.
fn side_by_side<T: Sync, R: Send + Sync>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let done: Vec<OnceLock<R>> = items.iter().map(|_| OnceLock::new()).collect();
    let next = AtomicUsize::new(0);
    let threads = available_parallelism().map_or(1, |n| n.get().min(4));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(i) else { break };
                    let _ = done[i].set(work(item));
                }
            });
        }
    });
    let done = done.into_iter().map(OnceLock::into_inner);
    done.map(|r| r.expect("every item is done")).collect()
}

/// The lines of `now` that `kept` does not have, and the other way.
fn difference(kept: &str, now: &str) -> String {
    let mut out = String::new();
    for line in kept.lines().filter(|l| !now.lines().any(|n| n == *l)) {
        writeln!(out, "    kept: {line}").expect("a string takes it");
    }
    for line in now.lines().filter(|l| !kept.lines().any(|k| k == *l)) {
        writeln!(out, "    now:  {line}").expect("a string takes it");
    }
    out
}

/// A piece's golden line; its hall's, if it has one; and how the album's targets find it
/// ([`music_album::hold`]), if they were asked for.
type Golden = (String, Option<String>, Option<(String, Vec<String>)>);

/// The golden of a piece at `rate` and its lowest tier: its lead, a pass, and [`INTO_NEXT`]
/// seconds; with `threads`, rendered by a band of them. With `album`, held to the album's targets,
/// as a performer's piece or not.
fn golden(
    packed: &[u8],
    rate: u32,
    threads: Option<usize>,
    album: Option<bool>,
) -> Result<Golden, String> {
    let quality = Quality::Tier(0);
    let timed = TimedScore::build(packed, rate, quality).map_err(|e| e.to_string())?;
    let frames = (timed.loop_start() + timed.loop_length() + INTO_NEXT * u64::from(timed.rate()))
        * u64::from(timed.rate_divisor());
    let (out, rears) = match threads {
        None => ascmearc_music::render_rears(packed, (rate, quality), &[512], frames)
            .map_err(|e| e.to_string())?,
        Some(n) => banded(timed.shared(), None, n, frames)?,
    };
    let (front, rears) = apart(&out, rears);
    let hall = rears.map(|rears| line(&rears, rate, frames));
    let album = album.map(|performed| {
        let [left, right] = ears(&front);
        music_album::hold([&left, &right], rate, performed)
    });
    Ok((line(&front, rate, frames), hall, album))
}

/// A stream's frames as its front and, with `rears`, its rears: each stereo, interleaved.
fn apart(out: &[f32], rears: bool) -> (Vec<f32>, Option<Vec<f32>>) {
    if !rears {
        return (out.to_vec(), None);
    }
    let fours = out.as_chunks::<4>().0;
    let front = fours.iter().flat_map(|f| [f[0], f[1]]).collect();
    let back = fours.iter().flat_map(|f| [f[2], f[3]]).collect();
    (front, Some(back))
}

/// `frames` of a stream of `timed` (from `mark`) whose voices a band of `threads` renders, in
/// blocks of 512 as the goldens are; and whether it has rears (four samples a frame).
fn banded(
    timed: TimedScore<std::sync::Arc<[u8]>>,
    mark: Option<ascmearc_music::Mark>,
    threads: usize,
    frames: u64,
) -> Result<(Vec<f32>, bool), String> {
    let stream =
        MusicStream::with_crew(timed, mark, Band::new(threads)).map_err(|e| e.to_string())?;
    Ok(blocks(stream, frames))
}

/// `frames` of `stream` in blocks of 512, and whether it has rears.
fn blocks<B: AsRef<[u8]>, C: ascmearc_synth::Crew<TimedScore<B>>>(
    mut stream: MusicStream<B, C>,
    frames: u64,
) -> (Vec<f32>, bool) {
    let width = if stream.rears() { 4 } else { 2 };
    let mut out = vec![0.0_f32; width * frames as usize];
    for block in out.chunks_mut(width * 512) {
        stream.render(block);
    }
    (out, width == 4)
}

/// One golden line of a piece at `rate` and tier `tier`: [`TIER_SECONDS`] of a stream resumed
/// in the middle of its first pass.
fn golden_middle(
    packed: &[u8],
    (rate, tier): (u32, u8),
    threads: Option<usize>,
) -> Result<String, String> {
    let timed = TimedScore::build(packed, rate, Quality::Tier(tier)).map_err(|e| e.to_string())?;
    let mark = ascmearc_music::Mark {
        part: Part::First,
        frames: timed.loop_start() + timed.loop_length() / 2,
        rate: timed.rate(),
    };
    let frames = TIER_SECONDS * u64::from(rate);
    let (out, rears) = match threads {
        Some(n) => banded(timed.shared(), Some(mark), n, frames)?,
        None => blocks(
            MusicStream::at(timed, mark).map_err(|e| e.to_string())?,
            frames,
        ),
    };
    Ok(line(&apart(&out, rears).0, rate, frames))
}

/// The left and the right of a stereo rendering.
fn ears(out: &[f32]) -> [Vec<f32>; 2] {
    [0, 1].map(|ear| out.iter().skip(ear).step_by(2).copied().collect())
}

/// A golden line's numbers of `out`: frames, hash, loudness, peak.
fn line(out: &[f32], rate: u32, frames: u64) -> String {
    let [left, right] = ears(out);
    let loudness = integrated(&[&left, &right], rate)
        .map_or_else(|| "silent".to_string(), |l| format!("{l:.2}LUFS"));
    // The peak as the sample it is, written exactly (the shortest decimal that reads back as
    // that `f32`): no platform's logarithm in a file that must read the same everywhere.
    let peak = out.iter().fold(0.0_f32, |m, &x| m.max(x.abs()));
    format!("{rate} {frames} {:016x} {loudness} {peak}", hash(out))
}

/// Whether any voice of the score `abc` sings its words, performed as `text` says by the `orchestra`, and the ids of
/// those that do and have no `patch`: nothing would play their tunes where there are no networks.
fn singers(orchestra: &Orchestra, text: &str, abc: &str) -> Result<(bool, Vec<String>), String> {
    let file = orchestra.perform(text).map_err(|e| e.to_string())?;
    let score = file.score.get_ref();
    let voices = score.voice.iter().map(|v| v.get_ref()).chain(&score.known);
    let words: BTreeSet<&String> = voices.filter(|v| v.words).map(|v| v.id.get_ref()).collect();
    let ids: BTreeSet<String> = (abc.lines().filter_map(|line| line.strip_prefix("V:")))
        .filter_map(|field| field.split_whitespace().next())
        .map(String::from)
        .filter(|id| words.contains(id))
        .collect();
    let lost = |id: &String| file.plays(id).is_some_and(|voice| voice.patch.is_none());
    let silent = ids.iter().filter(|id| lost(id)).cloned().collect();
    Ok((!ids.is_empty(), silent))
}

/// What `abc` holds that a built-in score may not (§3.4), each `line: what, and where it
/// belongs`; its words may stand if one of its voices `sings`.
fn refusals(abc: &str, sings: bool) -> Vec<String> {
    let parsed = match parse(abc) {
        Ok(p) => p,
        Err(e) => return vec![format!("1: does not parse: {e:?}")],
    };
    let line = |at: u32| abc[..(at as usize).min(abc.len())].matches('\n').count() + 1;
    let mut out = Vec::new();
    let header = |lines: &[HeaderLine], out: &mut Vec<String>| {
        for l in lines {
            match l {
                HeaderLine::Field(f) => field(f, &line, out),
                HeaderLine::Directive(d) => directive(&d.value, line(d.span.start), out),
                other => {
                    unreachable!("the check does not know this kind of header line: {other:?}")
                }
            }
        }
    };
    header(&parsed.file.header, &mut out);
    for section in &parsed.file.sections {
        match section {
            Section::Tune(tune) => {
                header(&tune.header, &mut out);
                for body in &tune.body {
                    match body {
                        // The words of those who sing.
                        BodyLine::Field(f) if sings && f.letter == 'w' => {}
                        BodyLine::Field(f) => field(f, &line, &mut out),
                        BodyLine::Directive(d) => {
                            directive(&d.value, line(d.span.start), &mut out);
                        }
                        BodyLine::Music(m) => {
                            for e in &m.elements {
                                element(e, &line, &mut out);
                            }
                        }
                        other => {
                            unreachable!(
                                "the check does not know this kind of body line: {other:?}"
                            )
                        }
                    }
                }
            }
            Section::FreeText { span, .. } => out.push(format!(
                "{}: free text: a remark is a % comment; a performance word is the performance \
                 file's [[expression]]",
                line(span.start)
            )),
            Section::Defaults { span, .. } => out.push(format!(
                "{}: fields between tunes: write them in the tune's header",
                line(span.start)
            )),
            other => unreachable!("the check does not know this kind of section: {other:?}"),
        }
    }
    for tune in tunes(&parsed.file) {
        // What does not expand is refused where the piece is loaded.
        let Ok(played) = expand(abc, &parsed.file, Some(tune), &Limits::DEFAULT) else {
            continue;
        };
        for voice in &played.voices {
            if voice.items.iter().all(|item| item.notes.is_empty()) {
                out.push(format!(
                    "{}: the voice {} never sounds: its notes are in another voice, or it is \
                     not needed",
                    line(voice.span.start),
                    voice.id
                ));
            }
        }
    }
    out
}

fn field(f: &Field, line: &dyn Fn(u32) -> usize, out: &mut Vec<String>) {
    let at = line(f.span.start);
    if REFUSED_FIELDS.contains(f.letter) {
        out.push(format!(
            "{at}: an {}: field is not played: a remark is a % comment, the source is S:",
            f.letter
        ));
    }
    match &f.value {
        FieldValue::Instruction(d) => directive(d, at, out),
        FieldValue::Lyrics(_) => out.push(format!(
            "{at}: lyrics: no voice sings them (`words = true`, music/README.toml)"
        )),
        FieldValue::Symbols(_) => out.push(format!(
            "{at}: a symbol line: write each decoration on its note"
        )),
        _ => {}
    }
}

/// A directive (`%%name` or `I:name`): only those that change what is played may stand (the
/// standard's §11.3, how accidentals carry); the formatting and application ones are refused.
fn directive(d: &DirectiveValue, at: usize, out: &mut Vec<String>) {
    let played = matches!(
        d.args,
        DirectiveArgs::PropagateAccidentals(_) | DirectiveArgs::WriteoutAccidentals(_)
    );
    if !played {
        out.push(format!(
            "{at}: the directive {}: it formats or names an application; a built-in score \
             holds only what is played",
            d.name
        ));
    }
}

fn element(e: &Element, line: &dyn Fn(u32) -> usize, out: &mut Vec<String>) {
    match e {
        Element::Text(t) => out.push(format!(
            "{}: {} \"{}\": a performance word is the performance file's [[expression]] \
             (§3.4), a remark a % comment",
            line(t.span.start),
            if t.placement.is_some() {
                "an annotation"
            } else {
                "a chord symbol"
            },
            t.text
        )),
        Element::Decoration(d) => decorated(d, line, out),
        Element::Chord(c) => {
            for n in &c.notes {
                for d in &n.decorations {
                    decorated(d, line, out);
                }
            }
        }
        Element::InlineField(f) => field(f, line, out),
        _ => {}
    }
}

fn decorated(d: &Decoration, line: &dyn Fn(u32) -> usize, out: &mut Vec<String>) {
    let Mark::Named(name) = &d.mark else {
        return;
    };
    if HAND.contains(&name.as_str()) {
        out.push(format!(
            "{}: !{name}! is for the hand, not the ear: leave it out",
            line(d.span.start)
        ));
    } else if !is_standard_decoration(name) {
        out.push(format!(
            "{}: !{name}! is not a decoration of the standard: our synth would ignore it",
            line(d.span.start)
        ));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{ContentFiles, Share, refusals, singers, up_to_date, without};
    use crate::workspace_root;

    /// Every piece is in one share alone, no share has much more than its part, and together the shares hold every
    /// line of the file.
    #[test]
    fn the_shares_are_all_of_the_goldens_once() {
        let kept = std::fs::read_to_string(workspace_root().join("tests/music/hashes.txt"));
        let kept = kept.expect("the file");
        let ids: Vec<&str> = (kept.split("\n\n# ").skip(1))
            .map(|piece| piece.lines().next().expect("its name"))
            .collect();
        // Stand for what each costs: the dearest twenty times the cheapest.
        let costs: Vec<u64> = (0..ids.len() as u64).map(|k| 5 + k * 37 % 101).collect();
        let header = without(&kept, &ids);
        assert!(
            header.lines().all(|line| line.starts_with("# ")),
            "{header}"
        );
        let (mut times, mut lines) = (vec![0; ids.len()], header.lines().count());
        for k in 0..4 {
            let share = Share::parse(&format!("{k}/4")).expect("a share");
            let (mut load, mut others) = (0, Vec::new());
            for (p, mine) in share.deal(&costs).into_iter().enumerate() {
                if mine {
                    (load, times[p]) = (load + costs[p], times[p] + 1);
                } else {
                    others.push(ids[p]);
                }
            }
            assert!(
                load * 4 < costs.iter().sum::<u64>() * 11 / 10,
                "{k}: {load}"
            );
            lines += without(&kept, &others).lines().count() - header.lines().count();
        }
        assert!(times.iter().all(|&n| n == 1), "{times:?}");
        assert_eq!(lines, kept.lines().count());
        assert_eq!(without(&kept, &[]), kept);
        for wrong in ["4/4", "0/0", "1", "a/4"] {
            assert_eq!(Share::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn what_a_built_in_score_may_not_hold_is_refused_at_its_line() {
        let abc = "%abc-2.1\nX:1\nT:t\nN:a note\nL:1/4\nK:C\n\"^dolce\"C \"Am\"D !upbow!E !wobble!F|\nw:la la\n";
        let found = refusals(abc, false);
        assert_eq!(found.len(), 6, "{found:#?}");
        assert_eq!(refusals(abc, true), found[..5], "the words are sung");
        assert!(found[0].starts_with("4: an N: field"));
        assert!(found[1].starts_with("7: an annotation \"dolce\""));
        assert!(found[2].starts_with("7: a chord symbol \"Am\""));
        assert!(found[3].starts_with("7: !upbow! is for the hand"));
        assert!(found[4].starts_with("7: !wobble! is not a decoration"));
        assert!(found[5].starts_with("8: lyrics") || found[5].starts_with("8: an W"));
    }

    #[test]
    fn a_voice_that_never_sounds_is_refused() {
        let abc = "%abc-2.1\nX:1\nT:t\nL:1/4\nM:4/4\nV:Pk\nV:PkR\nK:C\n[V:Pk] CCCC | C4 |\n[V:PkR] z4 | z4 |\n";
        let found = refusals(abc, false);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].starts_with("7: the voice PkR never sounds"));
        assert_eq!(
            refusals(&abc.replace("| z4", "| C4"), false),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_shipped_scores_hold_nothing_refused() {
        let music = crate::workspace_root().join("assets/music");
        let pieces = crate::abc_oracle::abc_files(&music).unwrap();
        assert!(!pieces.is_empty());
        let orchestra = crate::music::orchestra().unwrap();
        for piece in pieces {
            let abc = std::fs::read_to_string(&piece).unwrap();
            let performance = std::fs::read_to_string(piece.with_extension("toml")).unwrap();
            let (sung, silent) = singers(&orchestra, &performance, &abc).unwrap();
            assert_eq!(silent, Vec::<String>::new(), "{}", piece.display());
            let found = refusals(&abc, sung);
            assert_eq!(found, Vec::<String>::new(), "{}", piece.display());
        }
    }

    /// Each voice's syllables, printed and in signs. The hyphens are the printed line's.
    fn syllables(abc: &str) -> BTreeMap<&str, Vec<(&str, &str)>> {
        let of = |line| -> Vec<&str> {
            let tokens = str::split_whitespace(line);
            tokens.filter(|t| !matches!(*t, "|" | "_" | "*")).collect()
        };
        let mut voices = BTreeMap::<&str, Vec<(&str, &str)>>::new();
        let (mut voice, mut lines) = ("", abc.lines());
        while let Some(line) = lines.next() {
            if let Some(printed) = line.strip_prefix("w:") {
                let signs = lines.next().and_then(|l| l.strip_prefix("w:"));
                let (printed, signs) = (of(printed), of(signs.expect("signs")));
                assert_eq!(printed.len(), signs.len(), "{printed:?} {signs:?}");
                let both = printed.into_iter().zip(signs);
                voices.entry(voice).or_default().extend(both);
            } else if let Some((_, after)) = line.split_once("V:") {
                voice = after.split([']', ' ']).next().unwrap_or("");
            }
        }
        voices
    }

    /// Each voice's words, their syllables joined.
    fn sung_words(abc: &str) -> Vec<(String, String)> {
        let voices = syllables(abc).into_values();
        let words = voices.flat_map(|syllables| {
            let words = syllables.split_inclusive(|(printed, _)| !printed.ends_with('-'));
            // One may go on in the next piece.
            let words =
                words.filter(|w| w.last().is_some_and(|(printed, _)| !printed.ends_with('-')));
            words.map(|w| w.iter().copied().unzip()).collect::<Vec<_>>()
        });
        words.collect()
    }

    /// The networks are told each syllable's stress. A word of two syllables or more has one `ˈ`, and a lesser stress
    /// in it is `ˌ`; a word of one syllable has it by its place in the line. Old English w is a short u with a note of
    /// its own, `w-`, and no syllable.
    #[test]
    fn a_longer_word_has_one_main_stress() {
        let wrong = |abc: &str| -> Vec<String> {
            let words = sung_words(abc).into_iter();
            let words = words.filter(|(w, s)| {
                w.trim_start_matches("w-").contains('-') && s.matches('ˈ').count() != 1
            });
            words.map(|(w, s)| format!("{w} {s}")).collect()
        };
        // A word goes on in its voice's next line.
        let abc = "[V:A] cd|\nw: Wa- ga|\nw: ˈva- ɡa|\n[V:B] c|\nw: Wo-|\nw: vo-|\n\
                   [V:A] c|\nw: du|\nw: du|\n[V:B] c|\nw: ge|\nw: ɡə|\n";
        assert_eq!(wrong(&abc.replace('|', " |")), ["Wo-ge vo-ɡə"]);
        let mut words = 0;
        for piece in crate::abc_oracle::abc_files(&workspace_root().join("assets/music")).unwrap() {
            let abc = std::fs::read_to_string(&piece).unwrap();
            words += sung_words(&abc).len();
            assert_eq!(wrong(&abc), Vec::<String>::new(), "{}", piece.display());
        }
        assert!(words > 5000, "{words}");
    }

    /// Whether `signs` is right about the stop that a vowel is begun with, in a syllable that `begins` a word, or a
    /// breath too. The u that is Old English w is no vowel.
    fn stop_is_right(printed: &str, signs: &str, begins_word: bool, begins_breath: bool) -> bool {
        let bare = signs.trim_start_matches(['ˈ', 'ˌ']);
        let sound = bare.trim_start_matches('ʔ');
        let vowel = sound.starts_with(|c| "aeiouyæøœɐɑəɛɪɔʊʏ".contains(c)) && printed != "w-";
        let stressed = bare.len() < signs.len();
        (sound.len() < bare.len()) == (vowel && (stressed || begins_word && begins_breath))
    }

    /// A stressed syllable that begins with a vowel is begun with a stop, `ʔ`, and so is a word that begins a breath
    /// with one. A small word runs on from the word before it.
    #[test]
    fn a_vowel_is_begun_with_a_stop_where_it_is_stressed_or_begins_a_breath() {
        for (signs, word, breath, right) in [
            ("ˈʔalt", true, false, true),
            ("ˌal", false, false, false),
            ("ʔʊnt", true, true, true),
            ("ʊnt", true, true, false),
            ("ʔʊnt", true, false, false),
            ("ən", false, true, true),
            ("ˈʔvi", true, true, false),
        ] {
            assert_eq!(stop_is_right("", signs, word, breath), right, "{signs}");
        }
        let (mut wrong, mut stops) = (Vec::new(), 0);
        for piece in crate::abc_oracle::abc_files(&workspace_root().join("assets/music")).unwrap() {
            let abc = std::fs::read_to_string(&piece).unwrap();
            let score = crate::music::performed(&piece).unwrap().score;
            for (voice, written) in syllables(&abc) {
                let channel = score.channels.iter().position(|c| c.id == voice);
                let channel = channel.expect("its voice") as u16;
                // A breath is one note of the score.
                let breaths = score.notes.iter().filter(|note| note.channel == channel);
                let sung = breaths.flat_map(|note| {
                    let words = score.words_of(note.id).iter().enumerate();
                    words.map(|(k, word)| (k == 0, word.text.as_str()))
                });
                let sung: Vec<_> = sung.collect();
                assert_eq!(sung.len(), written.len(), "{voice} of {}", piece.display());
                let mut begins_word = true;
                for (k, ((begins_breath, text), (printed, signs))) in
                    sung.into_iter().zip(written).enumerate()
                {
                    assert_eq!(text, signs.trim_end_matches('-'));
                    stops += usize::from(signs.contains('ʔ'));
                    if !stop_is_right(printed, signs, begins_word, begins_breath) {
                        let piece = piece.file_stem().unwrap().to_string_lossy();
                        wrong.push(format!("{piece} {voice} {k} {printed} {signs}"));
                    }
                    begins_word = !printed.ends_with('-');
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(stops > 400, "{stops}");
    }

    #[test]
    fn a_singer_wants_an_instrument_for_where_no_network_sings() {
        let voice = |id: &str, by: &str| {
            format!(
                "[[score.voice]]\nid = \"{id}\"\nwords = {}\n[[play.voice]]\nid = \"{id}\"\n{by}\n",
                id != "C"
            )
        };
        let (network, patch) = ("network = \"x\"", "patch = \"clarinet\"");
        let one = voice("C", network);
        let abc = "V:A\nC|\nV:B\nC|\nV:C\nC|\n";
        let singers = |text: &str, abc: &str| singers(&super::Orchestra::default(), text, abc);
        assert_eq!(singers(&one, abc), Ok((false, vec![])), "it does not sing");
        let both = voice("B", &format!("{network}\n{patch}"));
        assert_eq!(singers(&format!("{one}{both}"), abc), Ok((true, vec![])));
        let all = format!("{one}{both}{}", voice("A", network));
        assert_eq!(singers(&all, abc), Ok((true, vec!["A".into()])));
        assert_eq!(
            singers(&all, "V:C\nC|\n"),
            Ok((false, vec![])),
            "none of them is in it"
        );
    }

    #[test]
    fn a_binary_older_than_a_piece_is_refused() {
        let with = |abc| {
            let mut files = ContentFiles::default();
            files.insert("music/a.abc", abc);
            files
        };
        assert_eq!(up_to_date(&with("C"), &with("C")), Ok(()));
        let refusal = up_to_date(&with("C"), &with("D")).expect_err("a stale binary");
        assert!(refusal.contains("build again"), "{refusal}");
    }
}
