//! What the tests share: short ways to write a sound, and the measures they read.

use core::f64::consts::TAU;

use crate::check::Error;
use crate::finish::{BLOCK, Finish};
use crate::loudness::Loudness;
use crate::sound::{
    Apart, Breath, Curve, Echo, FORMANT_PLACES, Formant, Jitter, Jump, Layer, Limits, Move, Onset,
    PatchLimits, Pluck, Reverb, Scoop, Sound, Tremolo, Unison, Vibrato, Wave,
};
use crate::voice::{Rendering, Voice};

/// What a sound may ask for in the tests: the design's numbers (docs/design/audio.md §3.5),
/// which the game's data holds too.
pub(crate) const LIMITS: Limits = Limits {
    layers: 5,
    length: 8.0,
    variations: 8,
};

/// What a patch may ask for in the tests: the design's number (docs/design/music.md §9.4).
pub(crate) const PATCH_LIMITS: PatchLimits = PatchLimits { layers: 2 };

/// A sound of these layers, every other field at its default.
pub(crate) fn sound(layers: impl IntoIterator<Item = Layer>) -> Sound {
    Sound::new("test", layers.into_iter().collect())
}

/// The layers of `sound` alone, added: before the band's top, the DC blocker, the tail's fade, and
/// the loudness stage. What an oscillator's definition is held to.
pub(crate) fn dry(sound: &Sound, rate: u32, seed: u64) -> Result<Vec<f32>, Error> {
    let mut voice = Voice::new(sound, rate, seed)?;
    let mut out = vec![0.0; voice.samples()];
    voice.render_layers(&mut out);
    Ok(out)
}

/// [`render`](crate::render) as the maker makes it: the voice in blocks of
/// [`BLOCK`](crate::finish::BLOCK) frames, then the [`Finish`] step by step. The rendering, and
/// how many steps the finish took.
pub(crate) fn stepped(sound: &Sound, rate: u32, slot: u32, mix: &Loudness) -> (Rendering, usize) {
    let mut voice = Voice::slot(sound, rate, slot)
        .and_then(|voice| voice.fed(mix.crossover))
        .expect("the sound is accepted");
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
    let mut steps = 1;
    loop {
        if let Some(rendering) = finish.step() {
            return (rendering, steps);
        }
        steps += 1;
    }
}

/// The bits of a rendering's samples, loudness, and scale: what "the same rendering" means.
pub(crate) fn bits(rendering: &Rendering) -> (Vec<u32>, usize, bool, Option<u64>, u64) {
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

/// What a voice makes of `sound`: everything but the loudness stage.
pub(crate) fn voiced(sound: &Sound, rate: u32, seed: u64) -> Vec<f32> {
    let mut voice = Voice::new(sound, rate, seed).expect("the sound is accepted");
    let mut out = vec![0.0; voice.samples()];
    voice.render(&mut out);
    out
}

/// A layer that is at full for `hold` seconds between two short straight ramps: a wave to be
/// measured.
pub(crate) fn steady(wave: Wave, freq: Option<f64>, hold: f64) -> Layer {
    Layer {
        freq: freq.map(Move::fixed),
        attack: 0.001,
        hold,
        decay: 0.002,
        curve: Curve::Linear,
        ..Layer::new(wave)
    }
}

/// The samples of a [`steady`] layer's hold at `rate`: the part at full.
pub(crate) fn held(samples: &[f32], rate: u32, hold: f64) -> &[f32] {
    let from = (0.001 * f64::from(rate)) as usize + 1;
    let to = ((0.001 + hold) * f64::from(rate)) as usize;
    &samples[from..to]
}

pub(crate) fn rms(samples: &[f32]) -> f64 {
    let squares: f64 = samples
        .iter()
        .map(|&sample| f64::from(sample) * f64::from(sample))
        .sum();
    (squares / samples.len() as f64).sqrt()
}

pub(crate) fn decibels(power_ratio: f64) -> f64 {
    10.0 * power_ratio.log10()
}

/// The power of `samples` at `freq` Hz, as the amplitude squared of a sine there (Goertzel's
/// single-bin transform, under a Hann window so a strong neighbour does not leak in).
pub(crate) fn power_at(samples: &[f64], rate: f64, freq: f64) -> f64 {
    let count = samples.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (index, sample) in samples.iter().enumerate() {
        let window = 0.5 - 0.5 * (TAU * index as f64 / count).cos();
        let angle = TAU * freq * index as f64 / rate;
        re += window * sample * angle.cos();
        im -= window * sample * angle.sin();
    }
    // The window's mean is one half; a sine of amplitude A gives a bin of A / 2 times that.
    let amplitude = (re * re + im * im).sqrt() * 4.0 / count;
    amplitude * amplitude
}

/// The design's `hit` (docs/design/audio.md §9.2, sound 5), as written: a crack of crushed
/// noise and a falling, driven thock. The crack is a full-band noise on its way into a rough
/// stage: the one layer here that is band-limited on its own first (`voice.rs`).
pub(crate) fn hit() -> [Layer; 2] {
    let crack = Layer {
        attack: 0.0005,
        decay: 0.045,
        highpass: Some(Move::fixed(400.0)),
        crush_rate: Some(Move::fixed(9000.0)),
        ..Layer::new(Wave::White)
    };
    let thock = Layer {
        freq: Some(Move::over(190.0, 80.0, 0.03)),
        pit: true,
        decay: 0.05,
        level: -4.0,
        lowpass: Some(Move::fixed(1200.0)),
        drive: Some(6.0),
        ..Layer::new(Wave::Pulse)
    };
    [crack, thock]
}

/// The plain waves the golden hashes and the rate tests hold: each part of the oscillator and
/// the envelope on its own, then a few together, and the `hit` for the `crush_rate`, the
/// `drive`, and the band limit before them. The numbers are the first sound set's
/// (docs/design/audio.md §9).
pub(crate) fn patches() -> Vec<(&'static str, Sound)> {
    use crate::sound::{Jump, Tremolo, Vibrato};
    let tone = |wave, freq| Layer {
        freq: Some(Move::fixed(freq)),
        ..Layer::new(wave)
    };
    let beep = Layer {
        pit: true,
        hold: 0.07,
        decay: 0.03,
        curve: Curve::Linear,
        ..tone(Wave::Pulse, 880.0)
    };
    let thin = Layer {
        duty: Some(Move::fixed(0.12)),
        ..tone(Wave::Pulse, 2637.0)
    };
    let creak = Layer {
        freq: Some(Move::new(180.0, 240.0)),
        duty: Some(Move::new(0.2, 0.4)),
        vibrato: Some(Vibrato {
            depth: 0.6,
            rate: 18.0,
            after: 0.0,
        }),
        attack: 0.02,
        decay: 0.09,
        ..Layer::new(Wave::Pulse)
    };
    let arc = Layer {
        freq: Some(Move::new(2400.0, 300.0)),
        pit: true,
        repeat: Some(25.0),
        attack: 0.001,
        hold: 0.05,
        decay: 0.16,
        ..Layer::new(Wave::Pulse)
    };
    let pickup = Layer {
        duty: Some(Move::fixed(0.25)),
        pit: true,
        jumps: vec![Jump {
            at: 0.045,
            semitones: 5.0,
        }],
        attack: 0.001,
        hold: 0.05,
        ..tone(Wave::Pulse, 988.0)
    };
    let glass = Layer {
        freq: Some(Move::new(3200.0, 4800.0)),
        vibrato: Some(Vibrato {
            depth: 0.3,
            rate: 9.0,
            after: 0.05,
        }),
        tremolo: Some(Tremolo {
            depth: 0.8,
            rate: 31.0,
        }),
        decay: 0.25,
        ..Layer::new(Wave::Sine)
    };
    let crackle = Layer {
        freq: Some(Move::new(6000.0, 1500.0)),
        at: 0.02,
        decay: 0.22,
        tremolo: Some(Tremolo {
            depth: 0.8,
            rate: 31.0,
        }),
        level: -9.0,
        ..Layer::new(Wave::LfsrShort)
    };
    let crack = Layer {
        attack: 0.0005,
        decay: 0.06,
        ..Layer::new(Wave::White)
    };
    let rumble = Layer {
        freq: Some(Move::new(62.0, 41.0)),
        attack: 0.08,
        decay: 0.3,
        level: -8.0,
        ..Layer::new(Wave::Triangle)
    };
    let named = |(name, sound): (&'static str, Sound)| {
        let sound = Sound {
            id: name.to_owned(),
            ..sound
        };
        (name, sound)
    };
    let patches = vec![
        ("sine", sound([tone(Wave::Sine, 440.0)])),
        ("triangle", sound([tone(Wave::Triangle, 220.0)])),
        ("saw", sound([tone(Wave::Saw, 440.0)])),
        ("beep", sound([beep])),
        ("pulse_thin", sound([thin])),
        ("pulse_creak", sound([creak])),
        ("slide_repeat", sound([arc.clone()])),
        ("jump", sound([pickup])),
        ("vibrato_tremolo", sound([glass])),
        ("white", sound([Layer::new(Wave::White)])),
        ("pink", sound([Layer::new(Wave::Pink)])),
        ("brown", sound([Layer::new(Wave::Brown)])),
        ("white_clocked", sound([tone(Wave::White, 2000.0)])),
        ("pink_clocked", sound([tone(Wave::Pink, 900.0)])),
        ("lfsr", sound([tone(Wave::Lfsr, 3000.0)])),
        ("lfsr_short", sound([tone(Wave::LfsrShort, 700.0)])),
        ("layers", sound([crack, arc, crackle, rumble])),
        ("hit", sound(hit())),
    ];
    patches.into_iter().map(named).collect()
}

/// A stereo sound with every optional field of a sound and of a layer given, an echo, a room,
/// and a feed: what the codec must carry whole.
pub(crate) fn everything() -> Sound {
    let mut tone = Layer::new(Wave::Pulse);
    tone.freq = Some(Move::over(440.0, 220.0, 0.05));
    tone.duty = Some(Move::new(0.25, 0.5));
    tone.pit = true;
    tone.jumps = vec![Jump {
        at: 0.05,
        semitones: 7.0,
    }];
    tone.vibrato = Some(Vibrato {
        depth: 0.3,
        rate: 6.0,
        after: 0.02,
    });
    tone.repeat = Some(12.0);
    tone.attack = 0.004;
    tone.hold = 0.05;
    tone.decay = 0.2;
    tone.curve = Curve::Linear;
    tone.tremolo = Some(Tremolo {
        depth: 0.2,
        rate: 9.0,
    });
    tone.level = -3.0;
    tone.lowpass = Some(Move::fixed(4000.0));
    tone.resonance = Some(1.2);
    tone.highpass = Some(Move::fixed(80.0));
    tone.pan = -0.4;
    tone.bright = Some(0.05);
    tone.scoop = Some(Scoop {
        semitones: -1.0,
        over: 0.03,
    });
    tone.breath = Some(Breath {
        level: -30.0,
        centre: 2500.0,
        q: Some(0.8),
        onset: Some(Onset {
            level: -6.0,
            fall: 0.02,
        }),
    });
    tone.formants[..3].copy_from_slice(&[
        Some(Formant {
            freq: 1100.0,
            gain: 9.0,
            q: 4.0,
        }),
        Some(Formant {
            freq: 2800.0,
            gain: -4.0,
            q: 2.0,
        }),
        None,
    ]);
    tone.unison = Some(Unison {
        voices: 3,
        detune: 12.0,
        spread: 0.7,
        phase: 0.5,
    });
    let mut grit = Layer::new(Wave::LfsrShort);
    grit.freq = Some(Move::fixed(2000.0));
    grit.at = 0.01;
    grit.struck = true;
    grit.crush_rate = Some(Move::new(8000.0, 3000.0));
    grit.crush_bits = Some(6);
    grit.drive = Some(4.0);
    grit.pan = 0.5;
    let mut string = Layer::new(Wave::Pluck);
    string.freq = Some(Move::fixed(330.0));
    string.pluck = Some(Pluck {
        ring: 0.8,
        damp: 2500.0,
        bright: 0.3,
        lowest: 110.0,
    });
    let mut sound = Sound::new("everything", vec![tone, grit, string]);
    sound.gain = -2.0;
    sound.variations = 3;
    sound.jitter = Some(Jitter {
        pitch: 0.5,
        time: 0.05,
        filter: 0.1,
    });
    sound.seed = Some("named".into());
    sound.echo = Some(Echo {
        delay: 0.12,
        feedback: 0.3,
        mix: 0.4,
        lowpass: 3000.0,
        spread: 0.5,
    });
    sound.reverb = Some(Reverb {
        size: 1.0,
        decay: 0.4,
        damp: 2000.0,
        mix: 0.3,
        width: 0.6,
    });
    sound.lfe = Some(-6.0);
    sound.apart = Some(Apart {
        tuning: 20.0,
        onset: 0.03,
        level: 1.5,
        width: 0.6,
    });
    sound
}

/// `own` in a layer's first places for formants.
pub(crate) fn places<const N: usize>(
    own: [Option<Formant>; N],
) -> [Option<Formant>; FORMANT_PLACES] {
    core::array::from_fn(|k| own.get(k).copied().flatten())
}
