//! The streaming voice: a sound rendered block by block (docs/design/audio.md §2.5, §4).
//!
//! Sample `n` is the moment `t = n / rate`. A voice is made once and then fills blocks; neither
//! making it nor filling a block allocates (`tests/no_alloc.rs`), so the same voice can later
//! run where the audio is made. [`crate::render`] is a loop over it.
//!
//! The one thing that is stepped is an oscillator's phase: a 32-bit fixed-point accumulator,
//! advanced each sample by `freq / rate`. Its pitch is exact to a 2⁻³² share of the rate, and
//! it wraps by overflow. Everything else is a formula of the time (`control.rs`), in `f64`; the
//! samples are `f32`.

use crate::check::{self, Error};
use crate::control::{Duty, Envelope, Pitch};
use crate::noise::{Held, Noise, Rng, TURN};
use crate::osc;
use crate::sound::{Layer, Limits, Sound, Wave};

/// Seconds a rendering runs past the sound's length. Nothing sounds in it yet: it is the room
/// the filters' ringing is faded out in, when they land.
pub const TAIL: f64 = 0.005;

/// How many samples a rendering of `sound` is at `rate`: the sound's length and [`TAIL`], to
/// the sample.
pub fn samples(sound: &Sound, rate: u32) -> usize {
    libm::ceil((sound.length() + TAIL) * f64::from(rate)) as usize
}

/// One layer, sounding.
#[derive(Clone, Copy, Debug)]
struct LayerVoice {
    /// When the layer starts, in seconds.
    at: f64,
    envelope: Envelope,
    wave: Wave,
    /// The pitch, or the noise's clock; `None` for a full-band noise.
    pitch: Option<Pitch>,
    duty: Duty,
    /// A pitched wave's phase, as a share of 2³².
    phase: u32,
    noise: Noise,
    held: Held,
    started: bool,
}

impl LayerVoice {
    fn new(layer: &Layer, rate: f64, rng: Rng) -> LayerVoice {
        LayerVoice {
            at: layer.at,
            envelope: Envelope::new(layer),
            wave: layer.wave,
            pitch: layer.freq.as_ref().map(|freq| Pitch::new(layer, freq)),
            duty: Duty::new(layer),
            phase: 0,
            noise: Noise::new(layer.wave, rate, layer.freq.is_some(), rng),
            held: Held::new(0.0, 0),
            started: false,
        }
    }

    /// The layer's first sample falls a little after its start, unless the start is on a
    /// sample. The phase begins where it would be by then, so the wave is the same wave at
    /// every rate.
    fn start(&mut self, time: f64) {
        self.started = true;
        let Some(pitch) = &self.pitch else { return };
        let turns = pitch.at(0.0) * time;
        let phase = ((turns - libm::floor(turns)) * TURN) as u32;
        if self.wave.pitched() {
            self.phase = phase;
        } else {
            self.held = Held::new(self.noise.next(), phase);
        }
    }

    /// The layer's sample `time` seconds after it started, with the device at `rate`.
    fn sample(&mut self, time: f64, rate: f64) -> f64 {
        if !self.started {
            self.start(time);
        }
        let gain = self.envelope.gain(time);
        let Some(pitch) = &self.pitch else {
            return gain * self.noise.next();
        };
        let step = pitch.at(time) / rate;
        if !self.wave.pitched() {
            let noise = &mut self.noise;
            // A shaped noise runs every sample, and the clock takes its value at each tick.
            let value = if noise.runs() {
                let latest = noise.next();
                self.held.sample(step, || latest)
            } else {
                self.held.sample(step, || noise.next())
            };
            return gain * value;
        }
        let fade = osc::fade(step);
        let phase = f64::from(self.phase) / TURN;
        self.phase = self.phase.wrapping_add((step * TURN) as u32);
        if fade == 0.0 {
            return 0.0;
        }
        let value = match self.wave {
            Wave::Sine => osc::sine(phase),
            Wave::Triangle => osc::triangle(phase, step),
            Wave::Saw => osc::saw(phase, step),
            _ => osc::pulse(phase, step, self.duty.at(time)),
        };
        gain * fade * value
    }
}

/// A sound being rendered. Made by [`Voice::new`], then asked for blocks with
/// [`Voice::render`] until [`Voice::finished`].
#[derive(Clone, Debug)]
pub struct Voice {
    rate: f64,
    /// The next sample's number.
    position: u64,
    /// The rendering's length in samples.
    length: u64,
    layers: [Option<LayerVoice>; Limits::CEILING.layers],
}

impl Voice {
    /// A voice for `sound` on a device at `rate` Hz. The `seed` gives the noise; the same
    /// sound, rate, and seed give the same samples, to the bit, on every platform.
    ///
    /// The sound is checked first (against the vocabulary's ranges and [`Limits::CEILING`]) and
    /// so is the rate: a voice exists only for what the renderer is defined for.
    pub fn new(sound: &Sound, rate: u32, seed: u64) -> Result<Voice, Error> {
        check::validate_rate(rate)?;
        check::validate(sound, &Limits::CEILING)?;
        let mut layers = [None; Limits::CEILING.layers];
        for (index, (slot, layer)) in layers.iter_mut().zip(&sound.layers).enumerate() {
            *slot = Some(LayerVoice::new(
                layer,
                f64::from(rate),
                Rng::new(seed, index),
            ));
        }
        Ok(Voice {
            rate: f64::from(rate),
            position: 0,
            length: samples(sound, rate) as u64,
            layers,
        })
    }

    /// The whole rendering's length in samples.
    pub fn samples(&self) -> usize {
        self.length as usize
    }

    /// Whether every sample of the rendering has been made.
    pub fn finished(&self) -> bool {
        self.position >= self.length
    }

    /// Fills `out` with the next samples. Past the rendering's end it fills with zeros.
    ///
    /// The blocks' sizes do not matter: any cut of the rendering into blocks gives the same
    /// samples.
    pub fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        let left = self.length.saturating_sub(self.position);
        let count = out.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        for layer in self.layers.iter_mut().flatten() {
            let length = layer.envelope.length();
            for (offset, sample) in out[..count].iter_mut().enumerate() {
                let time = (self.position + offset as u64) as f64 / self.rate - layer.at;
                if time < 0.0 {
                    continue;
                }
                if time >= length {
                    break;
                }
                *sample += layer.sample(time, self.rate) as f32;
            }
        }
        self.position = self.position.saturating_add(out.len() as u64);
    }
}

/// Renders the whole of `sound` at `rate` Hz: a pure function of the sound, the rate, and the
/// seed. The first and the last sample are zero.
pub fn render(sound: &Sound, rate: u32, seed: u64) -> Result<Vec<f32>, Error> {
    let mut voice = Voice::new(sound, rate, seed)?;
    let mut out = vec![0.0; voice.samples()];
    voice.render(&mut out);
    Ok(out)
}
