//! The game's sounds as the maker makes them (docs/design/audio.md §2.3, §2.4): the voice in
//! blocks and the finish (the loudness measured, the scale, the trim) in steps, the same bits
//! as `render`'s whole-buffer finish.

use super::tests::shipped;
use ascmearc_synth::finish::BLOCK;
use ascmearc_synth::{Finish, Loudness, Rendering, Sound, Voice, render};

/// A slow device's rate and the usual one: a step ends elsewhere in the sound at each.
const RATES: [u32; 2] = [8000, 48000];

fn sounds() -> (Vec<Sound>, Loudness) {
    let sounds = shipped();
    (
        sounds.all().iter().map(|s| s.sound.clone()).collect(),
        sounds.mix().loudness,
    )
}

/// `sound`'s slot `slot` at `rate`, the voice filled in blocks of [`BLOCK`] frames, then
/// finished step by step.
fn stepped(sound: &Sound, rate: u32, slot: u32, mix: &Loudness) -> Rendering {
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
    loop {
        if let Some(rendering) = finish.step() {
            return rendering;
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
                let steps = stepped(sound, rate, slot, &mix);
                assert!(
                    bits(&whole) == bits(&steps),
                    "{} slot {slot} at {rate} Hz",
                    sound.id
                );
            }
        }
    }
}
