//! `cargo xtask music --surround` (docs/dev/music.md "The hall"): each built-in piece
//! with a hall, as the game loads it, through the engine's mixer on a 5.1 device and on a
//! stereo one, the device's frames written as they come out: `target/music/<stem>.5.1.wav` (six
//! float channels in the WAVE order, left, right, centre, LFE, the rears) and
//! `<stem>.stereo.wav` (the rears folded into the ears), and with `--sheet` the rears' sheet
//! (`<stem>.rears.png`), the front's, and the stereo fold's. It prints the levels of the front
//! and the rears, and how alike the two rears are and the rears and the front. Plays nothing.

use crate::write_file as write;
use std::fs;
use std::sync::Arc;

use ascmearc_assets::NETWORKS;
use ascmearc_audio::{Command, Mixer, Supply};
use ascmearc_engine::{BUS_MUSIC, BUSES, MixParams, RenderAhead, Stream};
use ascmearc_music::{MusicStream, Quality, TimedScore};
use ascmearc_sfx::files::Sounds;
use ascmearc_synth::loudness::integrated;

use crate::target_dir;
use crate::web_audio::Desk;

/// The seconds rendered without `--seconds`: the opening.
const SECONDS: u32 = 60;

/// Renders every built-in piece with a hall: see the module's documentation.
pub(crate) fn surround(
    seconds: Option<u32>,
    rate: u32,
    quality: Quality,
    sheets: bool,
) -> Result<(), String> {
    let music = crate::sfx::shipped_music()?;
    let sounds = crate::sfx::shipped()?;
    let params = params(&sounds);
    let out_dir = target_dir()?.join("music");
    fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let frames = seconds.unwrap_or(SECONDS) as usize * rate as usize;
    let mut any = false;
    for piece in music.all() {
        // A joined piece begins as its first part does, which is rendered by itself.
        if piece.id.contains('+') {
            continue;
        }
        let timed = TimedScore::build(&piece.packed, rate, quality)
            .map_err(|e| e.to_string())?
            .shared();
        if timed.hall().is_none() {
            continue;
        }
        any = true;
        let stem = &piece.id;
        let stream = || crate::sfx::stream(timed.clone(), &sounds, NETWORKS, quality);
        let five = mixed(stream()?, &params, 6, frames)?;
        let stereo = mixed(stream()?, &params, 2, frames)?;
        let plane = |out: &[f32], channels: usize, slot: usize| -> Vec<f32> {
            out.iter().skip(slot).step_by(channels).copied().collect()
        };
        let five_planes: Vec<Vec<f32>> = (0..6).map(|slot| plane(&five, 6, slot)).collect();
        let (left, right) = (plane(&stereo, 2, 0), plane(&stereo, 2, 1));
        let path = out_dir.join(format!("{stem}.5.1.wav"));
        let refs: Vec<&[f32]> = five_planes.iter().map(Vec::as_slice).collect();
        write(&path, crate::sfx::wav::encode_channels(&refs, rate))?;
        println!("wrote {}", path.display());
        let path = out_dir.join(format!("{stem}.stereo.wav"));
        write(
            &path,
            crate::sfx::wav::encode_channels(&[&left, &right], rate),
        )?;
        println!("wrote {}", path.display());
        let [fl, fr, _, _, rl, rr] = [0, 1, 2, 3, 4, 5].map(|slot| five_planes[slot].as_slice());
        let lufs = |l: &[f32], r: &[f32]| {
            integrated(&[l, r], rate)
                .map_or_else(|| "silent".to_string(), |v| format!("{v:.1} LUFS"))
        };
        let lines = [
            format!(
                "{:.0} s at {rate} Hz (timed at {} Hz, the {} tier)",
                frames as f64 / f64::from(rate),
                timed.rate(),
                Quality::Tier(timed.tier() as u8).id()
            ),
            format!(
                "front {}, rears {}, the stereo fold {}",
                lufs(fl, fr),
                lufs(rl, rr),
                lufs(&left, &right)
            ),
            format!(
                "rears {:+.1} dB rms, alike: rear to rear {:.2}, to front {:.2} {:.2}",
                db(rms(rl) + rms(rr)) - db(rms(fl) + rms(fr)),
                correlation(rl, rr),
                correlation(rl, fl),
                correlation(rr, fr)
            ),
        ];
        for line in &lines {
            println!("{stem}: {line}");
        }
        if sheets {
            for (name, a, b) in [
                ("rears", rl, rr),
                ("front", fl, fr),
                ("stereo", left.as_slice(), right.as_slice()),
            ] {
                let title = format!("{stem}: {name}");
                let sheet = out_dir.join(format!("{stem}.{name}.png"));
                crate::sfx::sheet::draw_channels(&title, a, Some(b), rate, &lines)
                    .save(&sheet)
                    .map_err(|e| format!("{}: {e}", sheet.display()))?;
                println!("wrote {}", sheet.display());
            }
        }
    }
    if !any {
        return Err("no built-in piece has a hall".into());
    }
    Ok(())
}

/// The mixer's numbers from the content's mix file, as the client gives them.
pub(crate) fn params(sounds: &Sounds) -> MixParams {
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

/// `frames` of `stream` on the music's bus of a mixer on a device of `channels`
/// channels in the count's own layout, every level at 1: the device's frames, interleaved.
pub(crate) fn mixed(
    stream: MusicStream<Arc<[u8]>>,
    params: &MixParams,
    channels: usize,
    frames: usize,
) -> Result<Vec<f32>, String> {
    let rate = stream.timed().rate() * stream.timed().rate_divisor();
    mixed_in(
        Box::new(Desk(stream)),
        (rate, params),
        channels,
        (512, frames),
    )
}

/// [`mixed`] of any stream made for a device at `rate`, asked for in blocks of `block` frames.
pub(crate) fn mixed_in(
    stream: Box<dyn Stream>,
    (rate, params): (u32, &MixParams),
    channels: usize,
    (block, frames): (usize, usize),
) -> Result<Vec<f32>, String> {
    let mut mixer: Mixer<Arc<[f32]>> = Mixer::new(rate, channels).ok_or("no mixer at that rate")?;
    mixer.command(Command::Levels {
        master: 1.0,
        buses: [1.0; BUSES],
    });
    mixer.command(Command::Mix(*params));
    let start = Supply::Start {
        slot: 0,
        serial: 1,
        stream,
        bus: BUS_MUSIC,
        gain: 1.0,
        fade: 0.0,
    };
    mixer
        .supply(start)
        .map_err(|_| "the mixer refused the stream")?;
    let mut out = vec![0.0; frames * channels];
    for block in out.chunks_mut(block * channels) {
        mixer.process(block);
    }
    Ok(out)
}

fn rms(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    (sum / samples.len().max(1) as f64).sqrt()
}

fn db(level: f64) -> f64 {
    20.0 * level.max(1e-12).log10()
}

/// The correlation of two signals: 1 the same shape, 0 nothing in common.
fn correlation(a: &[f32], b: &[f32]) -> f64 {
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.iter().zip(b) {
        let (x, y) = (f64::from(x), f64::from(y));
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    ab / (aa * bb).sqrt().max(1e-30)
}
