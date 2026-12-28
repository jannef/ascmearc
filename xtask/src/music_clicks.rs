//! Clicks in what is sung (#4580): a sound that is switched on or off within a sample, as the bursts of
//! the stops once were.
//!
//! Where a sound goes on as it did, each sample follows from those before it: a predictor of the last 48
//! errs little. A switch it cannot foresee, so there its error stands far over that of the 40 ms about it.
//! A real t or k does so too, now and then, and a low voice at each of its pulses by up to 20 dB; past that real
//! singers have few ([`REAL`]).
//!
//! It finds sudden sounds alone: a burst smeared into a hiss passes, and still may sound wrong.

use ascmearc_music::{Playback, Quality, TimedScore};
use ascmearc_score::fixed::Fixed;
use ascmearc_sfx::files::music::pack_for_game;

const RATE: u32 = 48_000;
/// Samples that foretell the next.
const ORDER: usize = 48;
/// Samples in one prediction, and in one look at its error.
const BLOCK: usize = 2400;
const LOOK: usize = 24;
/// dB over its surroundings from which an error is a break, and the least one that is heard, in a sound brought
/// to -20 dBFS.
const OVER: f64 = 20.0;
const LEAST: f64 = 2e-4;
/// Breaks in 100 s of sound that eight women have who sing words, in 19 minutes; eleven men have 3.3 in 25.
const REAL: f64 = 7.0;

/// The seconds that sound, and the times of the breaks in them.
fn breaks(sound: &[f64]) -> (f64, Vec<f64>) {
    let power = |x: &[f64]| x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64;
    let powers: Vec<f64> = sound.chunks_exact(BLOCK).map(power).collect();
    let most = powers.iter().fold(0.0, |a: f64, b| a.max(*b));
    let loud: Vec<f64> = powers.into_iter().filter(|p| *p > 1e-4 * most).collect();
    if loud.is_empty() {
        return (0.0, Vec::new());
    }
    let gain = 0.1 / (loud.iter().sum::<f64>() / loud.len() as f64).sqrt();
    let sound: Vec<f64> = sound.iter().map(|x| gain * x).collect();
    let mut errors = vec![0.0; sound.len()];
    for from in (BLOCK..sound.len().saturating_sub(2 * BLOCK)).step_by(BLOCK) {
        let ahead = predictor(&sound[from - BLOCK / 2..from + 3 * BLOCK / 2]);
        for at in from..from + BLOCK {
            let told: f64 = (ahead.iter().enumerate())
                .map(|(k, a)| a * sound[at - 1 - k])
                .sum();
            errors[at] = (sound[at] - told).abs();
        }
    }
    let looks: Vec<f64> = (errors.chunks_exact(LOOK))
        .map(|look| look.iter().fold(0.0, |a: f64, b| a.max(*b)))
        .collect();
    let mut found: Vec<f64> = Vec::new();
    for (k, error) in looks.iter().enumerate() {
        let mut about = looks[k.saturating_sub(40)..(k + 41).min(looks.len())].to_vec();
        about.sort_by(f64::total_cmp);
        let usual = about[about.len() / 2] + 3e-5;
        let at = (k * LOOK) as f64 / f64::from(RATE);
        let far = 20.0 * (error / usual).log10() >= OVER && *error > LEAST;
        if far && found.last().is_none_or(|last| at - last > 0.04) {
            found.push(at);
        }
    }
    (loud.len() as f64 * BLOCK as f64 / f64::from(RATE), found)
}

/// What foretells each sample of `sound` from those before it, the last first (Levinson and Durbin).
fn predictor(sound: &[f64]) -> Vec<f64> {
    let long = sound.len() as f64;
    let window = |(k, x): (usize, &f64)| {
        x * (0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / (long - 1.0)).cos())
    };
    let sound: Vec<f64> = sound.iter().enumerate().map(window).collect();
    let alike = |by: usize| -> f64 { sound.iter().zip(&sound[by..]).map(|(a, b)| a * b).sum() };
    let alike: Vec<f64> = (0..=ORDER).map(alike).collect();
    let mut left = alike[0] * 1.000_001 + 1e-9;
    let mut out: Vec<f64> = Vec::with_capacity(ORDER);
    for k in 1..=ORDER {
        let told: f64 = (out.iter().enumerate())
            .map(|(j, a)| a * alike[k - 1 - j])
            .sum();
        let last = (alike[k] - told) / left;
        let old = out.clone();
        for (a, b) in out.iter_mut().zip(old.iter().rev()) {
            *a -= last * b;
        }
        out.push(last);
        left *= 1.0 - last * last;
    }
    out
}

/// A hum of 40 partials, their phases spread so that it has no pulse of its own, and over it from `at` on
/// 20 ms of hiss that rises over so many samples.
fn hum(at: usize, rises: usize) -> Vec<f64> {
    let mut seed = 1_u32;
    let one = |k: usize| {
        let t = k as f64 / f64::from(RATE);
        let partial = |n: usize| {
            let turns = 220.0 * n as f64 * t + (n * n) as f64 / 80.0;
            (std::f64::consts::TAU * turns).sin() / (n * n) as f64
        };
        let hum: f64 = (1..=40).map(partial).sum();
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = f64::from(seed) / f64::from(u32::MAX) - 0.5;
        let share = match k.checked_sub(at) {
            Some(gone) if gone < 960 => ((gone + 1) as f64 / rises as f64).min(1.0),
            _ => 0.0,
        };
        // It dies away, so that its beginning alone is sudden.
        let falls = 1.0 - (k.saturating_sub(at) as f64 / 960.0).min(1.0);
        0.1 * hum + 1e-5 * noise + 0.05 * noise * share * falls * falls
    };
    (0..2 * RATE as usize).map(one).collect()
}

#[test]
fn a_switched_sound_is_found_and_a_soft_one_is_not() {
    let at = RATE as usize + 517;
    let (_, found) = breaks(&hum(at, 1));
    let near = |t: &f64| (t - at as f64 / f64::from(RATE)).abs() < 0.002;
    assert!(found.len() == 1 && found.iter().all(near), "{found:?}");
    let (_, found) = breaks(&hum(at, 960));
    assert_eq!(found, [0.0; 0]);
    // Nor is there one in a hum alone.
    let (seconds, found) = breaks(&hum(usize::MAX, 1));
    assert!(found.is_empty() && seconds > 1.9, "{found:?}");
}

#[test]
#[ignore = "renders the first minute of every sung piece: run by hand with --release"]
fn the_singers_click_no_more_than_real_ones() {
    let sounds = crate::sfx::shipped().expect("the sounds");
    let limits = crate::music::limits().expect("the limits");
    let singers: Vec<String> = {
        let cast = sounds.cast(ascmearc_assets::NETWORKS, 0).expect("a cast");
        let sings = cast
            .artists()
            .iter()
            .filter(|(_, all)| all[0].mouth.is_some());
        sings.map(|(name, _)| name.clone()).collect()
    };
    let (mut all, mut long) = (0, 0.0);
    let folder = crate::workspace_root().join("assets/music");
    let mut pieces: Vec<_> = std::fs::read_dir(&folder)
        .expect("the pieces")
        .map(|file| file.expect("a file").path())
        .filter(|path| path.extension().is_some_and(|e| e == "abc"))
        .collect();
    pieces.sort();
    for path in pieces {
        let name = path.file_stem().expect("a name").to_string_lossy();
        let (compiled, play) = crate::music::played(&path).expect("it is played");
        let mut score = compiled.score;
        let sung = |id: &str| sings(&play, id, &singers);
        let sung: Vec<bool> = score.channels.iter().map(|c| sung(&c.id)).collect();
        if !sung.contains(&true) {
            continue;
        }
        let down = Fixed::int(-60).expect("a gain");
        for note in &mut score.notes {
            if !sung[usize::from(note.channel)] {
                note.gain = note.gain.checked_add(down).expect("a gain");
                note.mix = note.mix.checked_add(down).expect("a gain");
            }
        }
        let packed = pack_for_game(&score, &play, &sounds, &limits).expect("it packs");
        let quality = Quality::Tier(2);
        let timed = TimedScore::build(&packed, RATE, quality).expect("it is timed");
        let stream = crate::sfx::stream(timed, &sounds, quality).expect("it is sung");
        let sound = ascmearc_music::render_stream(stream, &[512], 60 * u64::from(RATE));
        let sound = sound.expect("it renders");
        let ears: Vec<f64> = (sound.as_chunks::<2>().0.iter())
            .map(|[l, r]| f64::from(l + r) / 2.0)
            .collect();
        let (seconds, found) = breaks(&ears);
        println!("{name}: {} in {seconds:.1} s, at {found:.2?}", found.len());
        all += found.len();
        long += seconds;
    }
    let share = 100.0 * all as f64 / long;
    println!("{all} in {long:.0} s: {share:.1} in 100 s, real singers {REAL}");
    assert!(share <= REAL, "{share:.1} breaks in 100 s");
}

/// Whether one of the `singers` has the voice `id`.
fn sings(play: &Playback, id: &str, singers: &[String]) -> bool {
    let voice = play.voice.iter().find(|v| v.get_ref().id.get_ref() == id);
    let network = voice.and_then(|v| v.get_ref().network.as_ref());
    network.is_some_and(|name| singers.contains(name.get_ref()))
}
