//! The game's sounds as the maker makes them (docs/design/audio.md §2.3, §2.4): the voice in
//! blocks and the finish (the loudness measured, the scale, the trim) in steps, the same bits
//! as `render`'s whole-buffer finish at every rate a device opens at, and each step bounded.

use crate::test_support::builtin;
use ascmearc_synth::finish::BLOCK;
use ascmearc_synth::{Finish, Loudness, Rendering, Sound, Voice, render};
use std::time::{Duration, Instant};

/// The slowest and the fastest rates, and the usual ones between.
const RATES: [u32; 5] = [8000, 44100, 48000, 96000, 768_000];

fn sounds() -> (Vec<Sound>, Loudness) {
    let content = builtin();
    let sounds = content.sounds();
    (
        sounds.all().iter().map(|s| s.sound.clone()).collect(),
        sounds.mix().loudness,
    )
}

/// `sound`'s slot `slot` at `rate`, the voice filled in blocks of [`BLOCK`] frames, then
/// finished step by step; with how long each step of the finish took.
fn stepped(sound: &Sound, rate: u32, slot: u32, mix: &Loudness) -> (Rendering, Vec<Duration>) {
    let mut voice = Voice::slot(sound, rate, slot)
        .and_then(|voice| voice.fed(mix.crossover))
        .expect("a voice");
    let (frames, channels, feed) = (voice.samples(), voice.channels(), voice.has_feed());
    let mut samples = vec![0.0; frames * (channels + usize::from(feed))];
    {
        let (ears, low) = samples.split_at_mut(frames * channels);
        let (left, right) = ears.split_at_mut(frames);
        let mut from = 0;
        while from < frames {
            let span = from..(from + BLOCK).min(frames);
            let right = (channels == 2).then(|| &mut right[span.clone()]);
            let low = feed.then(|| &mut low[span.clone()]);
            voice.render_planes(&mut left[span.clone()], right, low);
            from = span.end;
        }
    }
    let mut finish = Finish::new(&voice, samples, sound, rate, mix);
    let mut steps = Vec::new();
    loop {
        let start = Instant::now();
        let done = finish.step();
        steps.push(start.elapsed());
        if let Some(rendering) = done {
            return (rendering, steps);
        }
    }
}

/// Every bit of a rendering.
fn bits(rendering: &Rendering) -> (Vec<u32>, usize, bool, Option<u64>, u64) {
    (
        rendering
            .samples
            .iter()
            .map(|sample| sample.to_bits())
            .collect(),
        rendering.channels,
        rendering.feed,
        rendering.loudness.lufs().map(f64::to_bits),
        rendering.scale.to_bits(),
    )
}

#[test]
fn the_games_sounds_finished_in_steps_are_render_to_the_bit() {
    let (sounds, mix) = sounds();
    for sound in &sounds {
        for rate in RATES {
            for slot in 0..sound.variations.max(1) {
                let whole = render(sound, rate, slot, &mix).expect("the sound renders");
                let (steps, _) = stepped(sound, rate, slot, &mix);
                assert!(
                    bits(&whole) == bits(&steps),
                    "{} slot {slot} at {rate} Hz",
                    sound.id
                );
            }
        }
    }
}

/// The longest step of each sound's finish at each rate, against §2.3's millisecond: release
/// only (`cargo test --release -p ascmearc-core finish_step -- --ignored --nocapture`), on the
/// machine it is run on. Prints every sound's longest step and its whole finish.
#[test]
#[ignore = "a timing, for a release build"]
fn the_finish_steps_each_take_under_a_millisecond() {
    let (sounds, mix) = sounds();
    let mut longest = Duration::ZERO;
    for rate in RATES {
        for sound in &sounds {
            // The best of three, so another program's moment on the core is not the step's.
            let runs: Vec<Vec<Duration>> =
                (0..3).map(|_| stepped(sound, rate, 0, &mix).1).collect();
            let step = (0..runs[0].len())
                .map(|index| runs.iter().map(|run| run[index]).min().unwrap_or_default())
                .max()
                .unwrap_or_default();
            let whole: Duration = runs[0].iter().sum();
            println!(
                "{rate:>6} Hz {:<14} {:>4} steps, longest {:>7.1} µs, all {:>8.1} µs",
                sound.id,
                runs[0].len(),
                step.as_secs_f64() * 1e6,
                whole.as_secs_f64() * 1e6
            );
            longest = longest.max(step);
        }
    }
    assert!(
        longest < Duration::from_millis(1),
        "a step took {longest:?}"
    );
}
