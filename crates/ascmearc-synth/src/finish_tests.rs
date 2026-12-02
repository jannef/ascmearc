//! The finish in steps against [`render`], which does it over the whole buffer at once: the
//! same bits, for every kind of rendering, at every rate (docs/design/audio.md §2.4). The
//! game's own sounds are held the same way in core (`content/sound/render_tests.rs`).

use crate::finish::{BLOCK, Finish};
use crate::loudness::{Loudness, Momentary, momentary, momentary_stereo};
use crate::sound::{Category, Echo, Layer, Reverb, Sound, Wave};
use crate::test_support::{bits, patches, stepped};
use crate::voice::{Voice, render};

/// The slowest and the fastest rates a device opens at, and the usual ones between.
const RATES: [u32; 7] = [8000, 11025, 44100, 48000, 96000, 192_000, 768_000];

/// A crack and a boom through an echo and a room: a sound whose silent end is cut.
fn spaced() -> Sound {
    let mut crack = Layer::new(Wave::White);
    crack.decay = 0.09;
    crack.drive = Some(9.0);
    let mut boom = Layer::new(Wave::Brown);
    boom.at = 0.03;
    boom.hold = 0.15;
    boom.decay = 0.4;
    let mut sound = Sound::new("spaced", Category::Magic, vec![crack, boom]);
    sound.echo = Some(Echo {
        delay: 0.29,
        feedback: 0.33,
        mix: 0.55,
        lowpass: 400.0,
        spread: 0.0,
    });
    sound.reverb = Some(Reverb {
        size: 2.0,
        decay: 0.8,
        damp: 1800.0,
        mix: 0.8,
        width: 0.0,
    });
    sound
}

/// Every kind of rendering: the plain patches (one channel), one with a feed, a spaced one in
/// one channel, and a spaced one in two with a feed.
fn sounds() -> Vec<(String, Sound)> {
    let mut sounds: Vec<(String, Sound)> = patches()
        .into_iter()
        .map(|(name, sound)| (name.to_owned(), sound))
        .collect();
    let (_, plain) = sounds[0].clone();
    sounds.push((
        "fed".into(),
        Sound {
            lfe: Some(-6.0),
            ..plain
        },
    ));
    sounds.push(("spaced".into(), spaced()));
    let mut wide = spaced();
    wide.layers[1].pan = -0.3;
    wide.reverb.as_mut().expect("a room").width = 1.0;
    wide.lfe = Some(-6.0);
    sounds.push(("wide".into(), wide));
    sounds
}

#[test]
fn the_finish_in_steps_is_render_to_the_bit_at_every_rate() {
    let mix = Loudness::DEFAULT;
    for (name, sound) in sounds() {
        for rate in RATES {
            let whole = render(&sound, rate, 0, &mix).expect("the sound renders");
            let (steps, count) = stepped(&sound, rate, 0, &mix);
            assert!(bits(&whole) == bits(&steps), "{name} at {rate} Hz");
            // A step a block at least, in each of the measure and the scale: really in steps.
            let frames = Voice::slot(&sound, rate, 0).expect("a voice").samples();
            assert!(
                count >= 2 * (frames / BLOCK),
                "{name} at {rate} Hz: {count} steps"
            );
        }
    }
}

#[test]
fn the_trimmed_renderings_are_cut_in_the_steps() {
    // The two spaced sounds lose their end, so the cut in place is what the test above holds.
    let mix = Loudness::DEFAULT;
    for (name, sound) in sounds().into_iter().filter(|(_, sound)| sound.spaced()) {
        for rate in RATES {
            let voice = Voice::slot(&sound, rate, 0).expect("a voice");
            let (rendering, _) = stepped(&sound, rate, 0, &mix);
            assert!(rendering.frames() < voice.samples(), "{name} at {rate} Hz");
        }
    }
}

#[test]
fn a_silent_buffer_finishes_silent() {
    let mix = Loudness::DEFAULT;
    for (_, sound) in sounds() {
        let voice = Voice::slot(&sound, 48000, 0)
            .and_then(|voice| voice.fed(mix.crossover))
            .expect("a voice");
        let planes = voice.channels() + usize::from(voice.has_feed());
        let mut finish = Finish::new(
            &voice,
            vec![0.0; voice.samples() * planes],
            &sound,
            48000,
            &mix,
        );
        let rendering = loop {
            if let Some(rendering) = finish.step() {
                break rendering;
            }
        };
        assert_eq!((rendering.loudness, rendering.scale), (None, 0.0));
        assert_eq!(rendering.samples.len(), voice.samples() * planes);
        assert!(
            rendering
                .samples
                .iter()
                .all(|&sample| sample.to_bits() == 0)
        );
    }
}

#[test]
#[should_panic(expected = "the finish has given its rendering")]
fn a_finish_gives_its_rendering_once() {
    let mix = Loudness::DEFAULT;
    let (_, sound) = patches().remove(0);
    let voice = Voice::slot(&sound, 8000, 0).expect("a voice");
    let mut finish = Finish::new(&voice, vec![0.25; voice.samples()], &sound, 8000, &mix);
    while finish.step().is_none() {}
    finish.step();
}

/// A signal with a loud stretch in its middle, to be measured in any cut.
fn signal(frames: usize, phase: f64) -> Vec<f32> {
    (0..frames)
        .map(|n| {
            let loud = if (frames / 3..frames / 2).contains(&n) {
                0.9
            } else {
                0.1
            };
            (loud * libm::sin(0.07 * n as f64 + phase)) as f32
        })
        .collect()
}

#[test]
fn the_measure_in_steps_is_the_whole_measure_in_any_cut() {
    for rate in [8000, 48000, 96000] {
        // Shorter than the window, as long, and longer.
        for frames in [0, 1, 4800, 19200, 19201, 50000] {
            let (left, right) = (signal(frames, 0.0), signal(frames, 1.3));
            let mono = momentary(&left, rate, 0.4);
            let stereo = momentary_stereo(&left, &right, rate, 0.4);
            for cut in [1, 7, BLOCK, frames.max(1)] {
                let mut one = Momentary::new(1, frames, rate, 0.4);
                let mut two = Momentary::new(2, frames, rate, 0.4);
                while one.measured() < frames {
                    one.measure(cut, |_, frame| left[frame]);
                    two.measure(cut, |channel, frame| [&left, &right][channel][frame]);
                }
                let read = |loudness: Option<f64>| loudness.map(f64::to_bits);
                assert_eq!(
                    read(one.loudness()),
                    read(mono),
                    "{frames} at {rate}, by {cut}"
                );
                assert_eq!(
                    read(two.loudness()),
                    read(stereo),
                    "{frames} at {rate}, by {cut}"
                );
            }
        }
    }
}
