//! `cargo xtask clip`: a short animated GIF of the game for visual review on a PR
//! (`docs/dev/cli.md`). The game records the frames with no window (`--clip`: a clock stepped
//! 1/fps a frame, so the same clip every run); this crops and scales them, makes one palette
//! for them all, and writes a GIF that loops forever, each frame only what changed.
//! `--before-ref` records the same clip at another commit too, in a worktree of its own.

use crate::{target_dir, workspace_root};
use image::RgbImage;
use std::path::{Path, PathBuf};
use std::process::Command;

const USAGE: &str = "usage: cargo xtask clip [--scenario NAME | --replay FILE] [--actions TEXT] \
[--from S] [--to S] [--fps N] [--size WxH] [--scale F] [--crop X,Y,W,H] [--width W] \
[-o OUT.gif] [--strip N] [--keep-frames DIR] [--before-ref REF [--side-by-side]] \
[-- GAME FLAGS...]";

/// The game flags that shape the run a replay starts (`ascmearc-cli replay --create` takes
/// them, and the game too): with `--actions` they go to the replay too, else it would start the
/// scenario's own. Not `--fallen`: the game refuses it, and every game flag reaches the game.
const REPLAY_FLAGS: [&str; 6] = [
    "--seed",
    "--character",
    "--name",
    "--talents",
    "--mod",
    "--content-dir",
];

/// The game flags whose value is a path: made absolute from the caller's directory before any
/// run, so both runs read the same files (`--before-ref` runs in another directory).
const PATH_FLAGS: [&str; 4] = ["--mod", "--content-dir", "--config-dir", "--save-dir"];

/// What `cargo xtask clip` was asked for.
#[derive(Debug, PartialEq)]
struct Options {
    scenario: Option<String>,
    replay: Option<PathBuf>,
    actions: Option<String>,
    from: f32,
    to: f32,
    fps: u32,
    size: String,
    scale: String,
    /// Pixels of the window, before any scaling: x, y, width, height.
    crop: Option<[u32; 4]>,
    /// The GIF's width; its height keeps the aspect.
    width: Option<u32>,
    out: PathBuf,
    /// Also a PNG of this many frames side by side, next to the GIF.
    strip: Option<u32>,
    /// Where the game's frames are kept (as it saved them: before the crop and the scaling).
    keep_frames: Option<PathBuf>,
    /// Also record the clip at this commit (a branch, tag, or hash), as `<OUT>.before.gif`.
    before_ref: Option<String>,
    /// With `before_ref`, also both clips side by side, as `<OUT>.compare.gif`.
    side_by_side: bool,
    /// Passed to the game as they are.
    game: Vec<String>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        scenario: None,
        replay: None,
        actions: None,
        from: 0.0,
        to: 1.5,
        fps: 30,
        size: "640x360".into(),
        scale: "1".into(),
        crop: None,
        width: None,
        out: crate::target_dir()?.join("xtask/clip.gif"),
        strip: None,
        keep_frames: None,
        before_ref: None,
        side_by_side: false,
        game: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if flag == "--" {
            o.game = it.by_ref().cloned().collect();
            break;
        }
        let mut value = || {
            it.next()
                .cloned()
                .ok_or(format!("{flag} needs a value\n{USAGE}"))
        };
        let number = |v: String| v.parse().map_err(|e| format!("{flag} {v}: {e}"));
        match flag.as_str() {
            "--scenario" => o.scenario = Some(value()?),
            "--replay" => o.replay = Some(value()?.into()),
            "--actions" => o.actions = Some(value()?),
            "--from" => o.from = number(value()?)?,
            "--to" => o.to = number(value()?)?,
            "--fps" => o.fps = value()?.parse().map_err(|e| format!("--fps: {e}"))?,
            "--size" => o.size = value()?,
            "--scale" => o.scale = value()?,
            "--crop" => o.crop = Some(parse_crop(&value()?)?),
            "--width" => o.width = Some(value()?.parse().map_err(|e| format!("--width: {e}"))?),
            "-o" | "--out" => o.out = value()?.into(),
            "--keep-frames" => o.keep_frames = Some(value()?.into()),
            "--before-ref" => o.before_ref = Some(value()?),
            "--side-by-side" => o.side_by_side = true,
            "--strip" => match value()?.parse() {
                Ok(n) if n > 0 => o.strip = Some(n),
                _ => return Err("--strip: a number of frames above 0".into()),
            },
            "-h" | "--help" => return Err(USAGE.into()),
            _ => return Err(format!("unknown flag {flag}\n{USAGE}")),
        }
    }
    if o.to <= o.from || o.from < 0.0 {
        return Err(format!(
            "--from {} --to {}: need 0 <= from < to",
            o.from, o.to
        ));
    }
    // Browsers show a GIF frame shorter than 2/100 s for 1/10 s.
    if !(1..=50).contains(&o.fps) {
        return Err(format!(
            "--fps {}: 1 to 50 (a GIF frame is at least 1/50 s)",
            o.fps
        ));
    }
    if o.replay.is_some() && (o.actions.is_some() || o.scenario.is_some()) {
        return Err("--replay has its own scenario and actions".into());
    }
    if o.side_by_side && o.before_ref.is_none() {
        return Err("--side-by-side needs --before-ref".into());
    }
    Ok(o)
}

fn parse_crop(s: &str) -> Result<[u32; 4], String> {
    let parts: Vec<u32> = (s.split(',').map(str::parse).collect::<Result<_, _>>())
        .map_err(|e| format!("--crop {s}: {e}"))?;
    match parts[..] {
        [x, y, w, h] if w > 0 && h > 0 => Ok([x, y, w, h]),
        _ => Err(format!("--crop {s}: expected X,Y,W,H with W and H above 0")),
    }
}

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let mut o = parse(args)?;
    let cwd = std::env::current_dir().map_err(|e| format!("the current directory: {e}"))?;
    o.game = absolute_paths(&o.game, &cwd);
    let work = target_dir()?.join(format!("xtask/clip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let result = record_and_encode(&o, &work);
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// A checkout the clip is recorded in: this workspace, or `--before-ref`'s worktree with a
/// target directory of its own (sharing one leaks the other commit's stale artifacts).
pub(crate) struct Tree {
    pub(crate) root: PathBuf,
    pub(crate) target: Option<PathBuf>,
}

impl Tree {
    /// The game's package in this checkout: `ascmearc-app`, or `ascmearc` in one from before
    /// the two were split.
    fn game(&self) -> &'static str {
        match self.root.join("crates/ascmearc-app").is_dir() {
            true => crate::GAME,
            false => "ascmearc",
        }
    }

    /// `cargo run` of `package` (with the test world) in this checkout.
    pub(crate) fn cargo_run(&self, package: &str) -> Command {
        let mut command = Command::new(env!("CARGO"));
        command.current_dir(&self.root);
        if let Some(target) = &self.target {
            command.env("CARGO_TARGET_DIR", target);
        }
        command
            .args(["run", "--quiet", "--package", package])
            .args(["--features", "showcase", "--"]);
        command
    }
}

fn record_and_encode(o: &Options, work: &Path) -> Result<(), String> {
    let here = Tree {
        root: workspace_root(),
        target: None,
    };
    let after = record(o, &here, &work.join("after"), o.keep_frames.clone())?;
    let out = workspace_root().join(&o.out);
    write_clip(o, &out, &after)?;
    let Some(reference) = &o.before_ref else {
        return Ok(());
    };
    let before_tree = BeforeTree::add(reference)?;
    let before = record(
        o,
        &before_tree.tree,
        &work.join("before"),
        o.keep_frames.as_ref().map(|k| k.join("before")),
    );
    drop(before_tree);
    let before = before?;
    write_clip(o, &tagged(&out, "before"), &before)?;
    if o.side_by_side {
        let pairs = side_by_side(&before, &after)?;
        write_clip(o, &tagged(&out, "compare"), &pairs)?;
    }
    Ok(())
}

/// `out` with `tag` before its extension: `clip.gif` → `clip.before.gif`.
fn tagged(out: &Path, tag: &str) -> PathBuf {
    let stem = out.file_stem().map(|s| s.to_string_lossy().into_owned());
    out.with_file_name(format!("{}.{tag}.gif", stem.unwrap_or_default()))
}

/// The worktree of `--before-ref`, at `<target>/xtask/clip-before/src` (always the same path,
/// so its target directory, `<target>/xtask/clip-before/target`, builds incrementally); removed
/// again when dropped.
struct BeforeTree {
    tree: Tree,
}

impl BeforeTree {
    fn add(reference: &str) -> Result<Self, String> {
        let dir = target_dir()?.join("xtask/clip-before");
        let root = dir.join("src");
        remove_worktree(&root);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let status = Command::new("git")
            .current_dir(workspace_root())
            .args(["worktree", "add", "--quiet", "--detach"])
            .arg(&root)
            .arg(reference)
            .status()
            .map_err(|e| format!("failed to run git: {e}"))?;
        if !status.success() {
            return Err(format!("git worktree add {reference} exited with {status}"));
        }
        println!("before: {reference} in {}", root.display());
        Ok(BeforeTree {
            tree: Tree {
                root,
                target: Some(dir.join("target")),
            },
        })
    }
}

impl Drop for BeforeTree {
    fn drop(&mut self) {
        remove_worktree(&self.tree.root);
    }
}

/// Removes the worktree at `root`, if there is one (left behind by an interrupted run).
fn remove_worktree(root: &Path) {
    if root.exists() {
        let _ = Command::new("git")
            .current_dir(workspace_root())
            .args(["worktree", "remove", "--force"])
            .arg(root)
            .status();
        let _ = std::fs::remove_dir_all(root);
    }
    let _ = Command::new("git")
        .current_dir(workspace_root())
        .args(["worktree", "prune"])
        .status();
}

/// Records the clip in `tree` into `work`, keeps its frames in `keep` (relative to this
/// workspace), and returns them cropped and scaled.
fn record(
    o: &Options,
    tree: &Tree,
    work: &Path,
    keep: Option<PathBuf>,
) -> Result<Vec<RgbImage>, String> {
    std::fs::create_dir_all(work).map_err(|e| format!("{}: {e}", work.display()))?;
    let start = Start {
        scenario: o.scenario.clone(),
        replay: o.replay.clone(),
        actions: o.actions.clone(),
    };
    let mut game = start.flags(&o.game, tree, work)?;
    let frames_dir = work.join("frames");
    game.extend(
        [
            "--window",
            &o.size,
            "--scale",
            &o.scale,
            "--clip",
            path_str(&frames_dir)?,
            "--clip-from",
            &o.from.to_string(),
            "--clip-to",
            &o.to.to_string(),
            "--clip-fps",
            &o.fps.to_string(),
        ]
        .map(String::from),
    );
    game.extend(o.game.iter().cloned());
    // Always with `--clip`: the game opens no window.
    let status = tree
        .cargo_run(tree.game())
        .args(&game)
        .status()
        .map_err(|e| format!("failed to run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("game exited with {status}"));
    }

    let mut paths: Vec<PathBuf> = std::fs::read_dir(&frames_dir)
        .map_err(|e| format!("{}: {e}", frames_dir.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Err("the game saved no frames".into());
    }
    if let Some(keep) = keep {
        let keep = workspace_root().join(keep);
        std::fs::create_dir_all(&keep).map_err(|e| format!("{}: {e}", keep.display()))?;
        for path in &paths {
            let to = keep.join(path.file_name().expect("a frame has a file name"));
            std::fs::copy(path, &to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
        println!("frames: {} ({} PNGs)", keep.display(), paths.len());
    }
    paths
        .iter()
        .map(|p| load_frame(p, o.crop, o.width))
        .collect()
}

/// Writes `frames` as the GIF `out`, and its strip next to it with `--strip`.
fn write_clip(o: &Options, out: &Path, frames: &[RgbImage]) -> Result<(), String> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let bytes = encode(frames, o.fps)?;
    std::fs::write(out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    let (w, h) = frames[0].dimensions();
    println!(
        "clip: {} ({} frames, {w}x{h}, {} fps, {:.1} KiB)",
        out.display(),
        frames.len(),
        o.fps,
        bytes.len() as f64 / 1024.0
    );
    if let Some(n) = o.strip {
        let path = out.with_extension("strip.png");
        let strip = strip(frames, n);
        strip
            .save(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!(
            "strip: {} ({} frames, {}x{})",
            path.display(),
            n.min(frames.len() as u32),
            strip.width(),
            strip.height()
        );
    }
    Ok(())
}

/// Each frame of `before` beside the same frame of `after`, [`STRIP_GAP`] apart on black.
fn side_by_side(before: &[RgbImage], after: &[RgbImage]) -> Result<Vec<RgbImage>, String> {
    if before.len() != after.len() {
        return Err(format!(
            "--side-by-side: the clips have {} and {} frames",
            before.len(),
            after.len()
        ));
    }
    let (bw, bh) = before[0].dimensions();
    let (aw, ah) = after[0].dimensions();
    Ok((before.iter().zip(after))
        .map(|(b, a)| {
            let mut out = RgbImage::new(bw + STRIP_GAP + aw, bh.max(ah));
            image::imageops::replace(&mut out, b, 0, 0);
            image::imageops::replace(&mut out, a, (bw + STRIP_GAP) as i64, 0);
            out
        })
        .collect())
}

/// The gap between the frames of a strip, in pixels.
const STRIP_GAP: u32 = 4;

/// `n` of `frames`, evenly spaced from the first to the last, side by side on black.
fn strip(frames: &[RgbImage], n: u32) -> RgbImage {
    let n = n.clamp(1, frames.len() as u32) as usize;
    let (w, h) = frames[0].dimensions();
    let mut out = RgbImage::new(w * n as u32 + STRIP_GAP * (n as u32 - 1), h);
    for i in 0..n {
        let at = match n {
            1 => 0,
            _ => i * (frames.len() - 1) / (n - 1),
        };
        let x = i as u32 * (w + STRIP_GAP);
        image::imageops::replace(&mut out, &frames[at], x as i64, 0);
    }
    out
}

fn path_str(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| format!("{}: not UTF-8", path.display()))
}

/// Where a recorded run starts: `--scenario`, `--replay`, and `--actions` (`tui_capture.rs`
/// starts its run the same way).
pub(crate) struct Start {
    pub(crate) scenario: Option<String>,
    pub(crate) replay: Option<PathBuf>,
    pub(crate) actions: Option<String>,
}

impl Start {
    /// The game flags that start the run: `--replay` (made from `--actions` in `work` first),
    /// else `--scenario`.
    pub(crate) fn flags(
        &self,
        game: &[String],
        tree: &Tree,
        work: &Path,
    ) -> Result<Vec<String>, String> {
        let replay = match (&self.replay, &self.actions) {
            (Some(replay), _) => Some(workspace_root().join(replay)),
            (None, Some(actions)) => Some(self.create_replay(game, tree, actions, work)?),
            (None, None) => None,
        };
        Ok(match (replay, &self.scenario) {
            (Some(replay), _) => vec!["--replay".into(), path_str(&replay)?.into()],
            (None, Some(scenario)) => vec!["--scenario".into(), scenario.clone()],
            (None, None) => Vec::new(),
        })
    }

    /// Records `actions` from the start of `--scenario` into a replay in `work` (`ascmearc-cli
    /// replay --create` in `tree`, with the test world), with the game flags that shape the
    /// run ([`REPLAY_FLAGS`]).
    fn create_replay(
        &self,
        game: &[String],
        tree: &Tree,
        actions: &str,
        work: &Path,
    ) -> Result<PathBuf, String> {
        let replay = work.join("actions.json");
        let mut command = tree.cargo_run("ascmearc-cli");
        command
            .args(["replay", "--create", "--actions", actions, "-o"])
            .arg(&replay)
            .args(replay_flags(game));
        if let Some(scenario) = &self.scenario {
            command.args(["--scenario", scenario]);
        }
        let status = command
            .status()
            .map_err(|e| format!("failed to run cargo: {e}"))?;
        if !status.success() {
            return Err(format!("replay --create exited with {status}"));
        }
        Ok(replay)
    }
}

/// The [`REPLAY_FLAGS`] among the game flags, with their values (`--flag V` or `--flag=V`).
fn replay_flags(game: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut it = game.iter();
    while let Some(arg) = it.next() {
        let name = arg.split('=').next().unwrap_or(arg);
        if !REPLAY_FLAGS.contains(&name) {
            continue;
        }
        out.push(arg.clone());
        if !arg.contains('=')
            && let Some(value) = it.next()
        {
            out.push(value.clone());
        }
    }
    out
}

/// `game` with the values of [`PATH_FLAGS`] (`--flag V` or `--flag=V`) taken from `cwd`.
pub(crate) fn absolute_paths(game: &[String], cwd: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut it = game.iter();
    while let Some(arg) = it.next() {
        match arg.split_once('=') {
            Some((name, value)) if PATH_FLAGS.contains(&name) => {
                out.push(format!("{name}={}", cwd.join(value).display()));
            }
            _ if PATH_FLAGS.contains(&arg.as_str()) => {
                out.push(arg.clone());
                if let Some(value) = it.next() {
                    out.push(cwd.join(value).display().to_string());
                }
            }
            _ => out.push(arg.clone()),
        }
    }
    out
}

/// A saved frame, cropped to `crop` and scaled to `width`.
fn load_frame(path: &Path, crop: Option<[u32; 4]>, width: Option<u32>) -> Result<RgbImage, String> {
    let mut image = image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgb8();
    if let Some([x, y, w, h]) = crop {
        if x + w > image.width() || y + h > image.height() {
            let (iw, ih) = image.dimensions();
            return Err(format!(
                "--crop {x},{y},{w},{h} is outside the {iw}x{ih} frame"
            ));
        }
        image = image::imageops::crop_imm(&image, x, y, w, h).to_image();
    }
    if let Some(width) = width.filter(|w| *w != image.width()) {
        let height = (image.height() as u64 * width as u64 / image.width() as u64).max(1) as u32;
        image =
            image::imageops::resize(&image, width, height, image::imageops::FilterType::Triangle);
    }
    Ok(image)
}

/// The palette index that stands for "as the frame before": the 256th.
const TRANSPARENT: u8 = 255;

/// Bits per channel the palette is chosen from: 6 keeps the steps of a dark gradient apart.
const BITS: u32 = 6;

/// A colour at [`BITS`] per channel, packed.
fn key([r, g, b]: [u8; 3]) -> usize {
    let s = 8 - BITS;
    ((r as usize >> s) << (2 * BITS)) | ((g as usize >> s) << BITS) | (b as usize >> s)
}

/// The GIF of `frames`, all the same size, at `fps`, looping forever.
fn encode(frames: &[RgbImage], fps: u32) -> Result<Vec<u8>, String> {
    let (w, h) = frames[0].dimensions();
    let (gw, gh) = (u16::try_from(w), u16::try_from(h));
    let (Ok(gw), Ok(gh)) = (gw, gh) else {
        return Err(format!("{w}x{h} is too large for a GIF"));
    };
    let palette = Palette::of(frames);
    let indexed: Vec<Vec<u8>> = frames.iter().map(|f| palette.index(f)).collect();

    let failed = |e: gif::EncodingError| format!("GIF: {e}");
    let mut bytes = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut bytes, gw, gh, &palette.rgb).map_err(failed)?;
        encoder.set_repeat(gif::Repeat::Infinite).map_err(failed)?;
        // Delays in hundredths of a second, rounded so that they add up to the clip's length.
        let at = |i: usize| (i as f64 * 100.0 / fps as f64).round() as u16;
        let mut pending: Option<gif::Frame> = None;
        for (i, frame) in indexed.iter().enumerate() {
            let delay = at(i + 1) - at(i);
            let changed = match i {
                0 => Some(full(frame, gw, gh)),
                _ => changed(&indexed[i - 1], frame, w, h),
            };
            match (changed, pending.as_mut()) {
                (Some(mut next), _) => {
                    next.delay = delay;
                    if let Some(done) = pending.replace(next) {
                        encoder.write_frame(&done).map_err(failed)?;
                    }
                }
                // Nothing changed: the frame before shows longer.
                (None, Some(before)) => before.delay += delay,
                (None, None) => unreachable!("the first frame is always written"),
            }
        }
        if let Some(done) = pending {
            encoder.write_frame(&done).map_err(failed)?;
        }
    }
    Ok(bytes)
}

fn full(frame: &[u8], w: u16, h: u16) -> gif::Frame<'static> {
    gif::Frame {
        width: w,
        height: h,
        dispose: gif::DisposalMethod::Keep,
        buffer: frame.to_vec().into(),
        ..gif::Frame::default()
    }
}

/// What changed from `before` to `now`: the rectangle around it, the pixels that stayed the
/// same in it transparent; `None` if nothing did.
fn changed(before: &[u8], now: &[u8], w: u32, h: u32) -> Option<gif::Frame<'static>> {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if before[i] != now[i] {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    if x0 > x1 {
        return None;
    }
    let mut buffer = Vec::with_capacity(((x1 - x0 + 1) * (y1 - y0 + 1)) as usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let i = (y * w + x) as usize;
            buffer.push(if before[i] == now[i] {
                TRANSPARENT
            } else {
                now[i]
            });
        }
    }
    Some(gif::Frame {
        left: x0 as u16,
        top: y0 as u16,
        width: (x1 - x0 + 1) as u16,
        height: (y1 - y0 + 1) as u16,
        dispose: gif::DisposalMethod::Keep,
        transparent: Some(TRANSPARENT),
        buffer: buffer.into(),
        ..gif::Frame::default()
    })
}

/// One palette for every frame: up to 255 colours (the 256th is [`TRANSPARENT`]) by median
/// cut over the colours of all of them, each weighted by the square root of how often it
/// shows, so that the few bright glyphs keep their colours beside the dark floor's many
/// shades.
struct Palette {
    /// 256 colours, RGB.
    rgb: Vec<u8>,
    /// The palette index of every colour the frames have, by [`key`].
    lookup: Vec<u8>,
}

/// A colour of the frames at [`BITS`] per channel, and its weight.
#[derive(Clone, Copy)]
struct Weighted {
    c: [u8; 3],
    w: f64,
}

impl Palette {
    fn of(frames: &[RgbImage]) -> Self {
        let mut counts = vec![0u32; 1 << (3 * BITS)];
        for frame in frames {
            for p in frame.pixels() {
                counts[key(p.0)] += 1;
            }
        }
        let mask = (1 << BITS) - 1;
        let colors: Vec<Weighted> = (counts.iter().enumerate())
            .filter(|(_, n)| **n > 0)
            .map(|(k, n)| Weighted {
                c: [(k >> (2 * BITS)) & mask, (k >> BITS) & mask, k & mask].map(|v| v as u8),
                w: (*n as f64).sqrt(),
            })
            .collect();
        let mut boxes = vec![colors];
        while boxes.len() < TRANSPARENT as usize {
            // The box with the most weighted spread along one axis is split at its median.
            let scored = boxes.iter().enumerate().map(|(i, b)| (i, spread(b)));
            let Some((i, (score, axis))) = scored.max_by(|a, b| a.1.0.total_cmp(&b.1.0)) else {
                break;
            };
            if score <= 0.0 {
                break;
            }
            let mut b = boxes.swap_remove(i);
            b.sort_by_key(|c| c.c[axis]);
            let half = b.iter().map(|c| c.w).sum::<f64>() / 2.0;
            let mut acc = 0.0;
            let cut = b
                .iter()
                .position(|c| {
                    acc += c.w;
                    acc >= half
                })
                .unwrap_or(0)
                .clamp(0, b.len() - 2)
                + 1;
            let rest = b.split_off(cut);
            boxes.push(b);
            boxes.push(rest);
        }
        let full = |v: f64| {
            let v = v.round() as u32;
            ((v << (8 - BITS)) | (v >> (2 * BITS - 8))) as u8
        };
        let mut rgb: Vec<u8> = boxes
            .iter()
            .flat_map(|b| {
                let w: f64 = b.iter().map(|c| c.w).sum();
                (0..3).map(move |a| full(b.iter().map(|c| c.c[a] as f64 * c.w).sum::<f64>() / w))
            })
            .collect();
        rgb.resize(3 * 256, 0);
        let mut lookup = vec![0u8; counts.len()];
        for (k, n) in counts.iter().enumerate() {
            if *n > 0 {
                let c = [(k >> (2 * BITS)) & mask, (k >> BITS) & mask, k & mask];
                let c = c.map(|v| full(v as f64) as i32);
                lookup[k] = nearest(&rgb[..3 * boxes.len()], c);
            }
        }
        Self { rgb, lookup }
    }

    fn index(&self, frame: &RgbImage) -> Vec<u8> {
        frame.pixels().map(|p| self.lookup[key(p.0)]).collect()
    }
}

/// A box's weighted spread along its widest axis, and that axis; 0 for a box of one colour.
fn spread(b: &[Weighted]) -> (f64, usize) {
    if b.len() < 2 {
        return (0.0, 0);
    }
    let w: f64 = b.iter().map(|c| c.w).sum();
    (0..3)
        .map(|a| {
            let mean = b.iter().map(|c| c.c[a] as f64 * c.w).sum::<f64>() / w;
            let var: f64 = b.iter().map(|c| (c.c[a] as f64 - mean).powi(2) * c.w).sum();
            (var, a)
        })
        .max_by(|x, y| x.0.total_cmp(&y.0))
        .unwrap_or((0.0, 0))
}

/// The index of the colour of `palette` (RGB triples) nearest `c`.
fn nearest(palette: &[u8], c: [i32; 3]) -> u8 {
    let distance = |p: &[u8]| -> i32 {
        let d = [0, 1, 2].map(|a| p[a] as i32 - c[a]);
        // Weighted as the eye weighs green over red over blue.
        3 * d[0] * d[0] + 4 * d[1] * d[1] + 2 * d[2] * d[2]
    };
    (palette.chunks(3).enumerate())
        .min_by_key(|(_, p)| distance(p))
        .map_or(0, |(i, _)| i as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn flags_are_read_and_the_rest_goes_to_the_game() {
        let o = parse(&strings(&[
            "--scenario",
            "arena",
            "--fps",
            "20",
            "--crop",
            "0,10,320,180",
            "-o",
            "a.gif",
            "--",
            "--character",
            "dwarf,warrior",
        ]))
        .unwrap();
        assert_eq!(o.scenario.as_deref(), Some("arena"));
        assert_eq!((o.fps, o.from, o.to), (20, 0.0, 1.5));
        assert_eq!(o.crop, Some([0, 10, 320, 180]));
        assert_eq!(o.out, PathBuf::from("a.gif"));
        assert_eq!(o.game, strings(&["--character", "dwarf,warrior"]));
        assert!(parse(&strings(&["--from", "2", "--to", "1"])).is_err());
        assert!(parse(&strings(&["--fps", "60"])).is_err());
        assert!(parse(&strings(&["--replay", "r.json", "--actions", "wait"])).is_err());
    }

    #[test]
    fn replay_shaping_flags_reach_the_replay() {
        let game = strings(&[
            "--keys",
            "Esc",
            "--character",
            "human,druid",
            "--seed=7",
            "--name",
            "Ana",
            "--keys-after-frames",
            "1",
            "--mod",
            "mods/x",
        ]);
        assert_eq!(
            replay_flags(&game),
            strings(&[
                "--character",
                "human,druid",
                "--seed=7",
                "--name",
                "Ana",
                "--mod",
                "mods/x"
            ])
        );
    }

    #[test]
    fn path_flags_are_taken_from_the_callers_directory() {
        // `--before-ref` runs the game in its worktree: a relative `--mod` would read there.
        let cwd = Path::new("/home/me/ascmearc");
        let game = strings(&[
            "--mod",
            "target/scratch-mod",
            "--mod=mods/x",
            "--content-dir",
            "/abs/assets",
            "--name",
            "target",
            "--save-dir=saves",
            "--config-dir",
        ]);
        assert_eq!(
            absolute_paths(&game, cwd),
            strings(&[
                "--mod",
                "/home/me/ascmearc/target/scratch-mod",
                "--mod=/home/me/ascmearc/mods/x",
                "--content-dir",
                "/abs/assets",
                "--name",
                "target",
                "--save-dir=/home/me/ascmearc/saves",
                "--config-dir",
            ])
        );
    }

    #[test]
    fn a_before_ref_writes_beside_the_clip() {
        let o = parse(&strings(&["--before-ref", "origin/main", "--side-by-side"])).unwrap();
        assert_eq!(o.before_ref.as_deref(), Some("origin/main"));
        assert!(o.side_by_side);
        assert!(parse(&strings(&["--side-by-side"])).is_err());
        let out = Path::new("target/x/fire.gif");
        assert_eq!(
            tagged(out, "before"),
            PathBuf::from("target/x/fire.before.gif")
        );
        let before = vec![RgbImage::from_pixel(2, 2, image::Rgb([1, 0, 0])); 3];
        let after = vec![RgbImage::from_pixel(3, 2, image::Rgb([2, 0, 0])); 3];
        let both = side_by_side(&before, &after).unwrap();
        assert_eq!(both.len(), 3);
        assert_eq!(both[0].dimensions(), (2 + STRIP_GAP + 3, 2));
        assert_eq!(both[0].get_pixel(0, 0)[0], 1);
        assert_eq!(both[0].get_pixel(2 + STRIP_GAP, 0)[0], 2);
        assert!(side_by_side(&before, &after[..2]).is_err());
    }

    #[test]
    fn a_strip_spaces_its_frames_from_first_to_last() {
        let frames: Vec<RgbImage> = (0..10u8)
            .map(|i| RgbImage::from_pixel(3, 2, image::Rgb([i, 0, 0])))
            .collect();
        let s = strip(&frames, 4);
        assert_eq!(s.dimensions(), (4 * 3 + 3 * STRIP_GAP, 2));
        let shown: Vec<u8> = (0..4)
            .map(|i| s.get_pixel(i * (3 + STRIP_GAP), 0)[0])
            .collect();
        assert_eq!(shown, [0, 3, 6, 9]);
        assert_eq!(strip(&frames, 50).width(), 10 * 3 + 9 * STRIP_GAP);
        assert_eq!(strip(&frames, 1).width(), 3);
        assert!(parse(&strings(&["--strip", "0"])).is_err());
        assert_eq!(parse(&strings(&["--strip", "6"])).unwrap().strip, Some(6));
        let kept = parse(&strings(&["--keep-frames", "target/f"])).unwrap();
        assert_eq!(kept.keep_frames, Some(PathBuf::from("target/f")));
    }

    #[test]
    fn a_gif_of_still_and_moving_frames_decodes_to_them() {
        // A dark frame with a bright cell that moves, then stays.
        let frame = |x: u32| {
            RgbImage::from_fn(16, 8, |px, py| match (px / 4 == x, py < 4) {
                (true, true) => image::Rgb([250, 240, 200]),
                _ => image::Rgb([10 + px as u8, 12, 20]),
            })
        };
        let frames = [frame(0), frame(1), frame(2), frame(2)];
        let bytes = encode(&frames, 25).unwrap();
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(bytes.as_slice()).unwrap();
        let mut delays = Vec::new();
        let mut screen = vec![0u8; 16 * 8 * 4];
        while let Some(f) = decoder.read_next_frame().unwrap() {
            delays.push(f.delay);
            for y in 0..f.height as usize {
                for x in 0..f.width as usize {
                    let s = (y * f.width as usize + x) * 4;
                    if f.buffer[s + 3] == 0 {
                        continue;
                    }
                    let d = ((y + f.top as usize) * 16 + x + f.left as usize) * 4;
                    screen[d..d + 4].copy_from_slice(&f.buffer[s..s + 4]);
                }
            }
        }
        // The last frame changed nothing: the one before shows for both.
        assert_eq!(delays, [4, 4, 8]);
        // Every pixel is within a step of the palette's precision of the last frame.
        for (p, q) in frames[3].pixels().zip(screen.chunks(4)) {
            for a in 0..3 {
                assert!((p.0[a] as i32 - q[a] as i32).abs() <= 4, "{p:?} {q:?}");
            }
        }
    }
}
