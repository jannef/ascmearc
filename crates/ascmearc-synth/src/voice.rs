//! The streaming voice: a sound rendered block by block (docs/design/audio.md §2.5, §4), and
//! [`render`], which makes a whole rendering and brings it to the mix's loudness.
//!
//! Sample `n` is the moment `t = n / rate`. A voice is made once and then fills blocks; neither
//! making it nor filling a block allocates (`tests/no_alloc.rs`), so the same voice can later
//! run where the audio is made. [`render`] is a loop over it.
//!
//! **A layer** is its oscillator, shaped by its envelope, through its low-pass and its
//! high-pass, then made rough if asked (`crush_rate`, `crush_bits`, `drive`, in that order),
//! and only then multiplied by its `level`: the rough stages see every layer at full scale,
//! whatever its weight in the sound. **The sound** is its layers added, through the band's
//! top (nothing above 20 kHz is kept, at any rate: `filter.rs`) and the DC blocker. A filter
//! rings past its layer's end, so a layer runs on with silence going in until its stages have
//! nothing left in them.
//!
//! **A full-band noise on its way into `crush_rate` or `drive`** goes through the band's top
//! on its own first. It is the one wave whose size follows the device's rate: the same power
//! in every hertz is twice the power at 96 kHz, all of the surplus above what is heard. The
//! sum's low-pass takes that off a layer that is only filtered. A hold or a curve would be
//! given it first and make something heard of it: the same crushed noise was 2.9 dB louder at
//! 96 kHz than at 48 kHz, and 5.9 dB at 192 kHz. Taken off before them, they are given the
//! same noise at every rate that carries the band (`rate_tests.rs`). What of it passes them
//! unchanged then meets the sum's low-pass as well: 6 dB down at 20 kHz, at most 0.2 dB at
//! 16 kHz. `crush_bits` needs no band limit first: its error is the same size whatever it
//! rounds.
//!
//! **The end.** A rendering is the sound's length and [`TAIL`] more, and that tail is faded by
//! a raised cosine: the first and the last sample of every rendering are exactly zero.
//!
//! The one thing that is stepped is a phase (an oscillator's, a clock's): a 32-bit fixed-point
//! accumulator, advanced each sample by `freq / rate`. Its pitch is exact to a 2⁻³² share of
//! the rate, and it wraps by overflow. The filters keep their states. Everything else is a
//! formula of the time (`control.rs`), in `f64`; the samples are `f32`.
//!
//! What a voice makes is the sound before its loudness is made equal: that takes the whole
//! buffer (§4.6), and is [`render`]'s.

use std::f64::consts::PI;

use crate::check::{self, Error};
use crate::control::{Duty, Envelope, Pitch, Sweep};
use crate::filter::{BandTop, DcBlocker, Filter};
use crate::loudness::{self, Loudness};
use crate::noise::{Held, Noise, Rng, TURN};
use crate::osc;
use crate::rough::{self, Crush, Drive};
use crate::slot::{self, Shift};
use crate::sound::{Layer, Limits, Sound, Wave};

/// Seconds a rendering runs past the sound's length: the room the filters' and the DC
/// blocker's ringing is faded out in.
pub const TAIL: f64 = 0.005;

/// How many samples a rendering of a sound `length` seconds long is at `rate`.
fn count(length: f64, rate: u32) -> usize {
    libm::ceil((length + TAIL) * f64::from(rate)) as usize
}

/// How many samples a rendering of `sound` as written (its slot 0) is at `rate`: the sound's
/// length and [`TAIL`], to the sample.
pub fn samples(sound: &Sound, rate: u32) -> usize {
    count(sound.length(), rate)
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
    /// The band's top for a full-band noise that `crush_rate` or `drive` will take, on a
    /// device that carries more than the band.
    top: Option<BandTop>,
    lowpass: Option<Filter>,
    highpass: Option<Filter>,
    crush: Option<Crush>,
    /// `crush_bits`, as the number of steps on each side of zero.
    levels: Option<f64>,
    drive: Option<Drive>,
}

impl LayerVoice {
    fn new(written: &Layer, rate: f64, rng: Rng, shift: &Shift) -> LayerVoice {
        let layer = &slot::scaled(written, shift);
        let pitch = layer
            .freq
            .as_ref()
            .map(|freq| Pitch::stretched(layer, freq, &written.jumps, shift.time));
        let rough = layer.crush_rate.is_some() || layer.drive.is_some();
        LayerVoice {
            at: layer.at,
            envelope: Envelope::new(layer),
            wave: layer.wave,
            pitch,
            duty: Duty::new(layer),
            phase: 0,
            noise: Noise::new(layer.wave, rate, layer.freq.is_some(), rng),
            held: Held::new(0.0, 0),
            started: false,
            top: if pitch.is_none() && rough {
                BandTop::new(rate)
            } else {
                None
            },
            lowpass: layer
                .lowpass
                .as_ref()
                .map(|corner| Filter::low(layer, corner, rate)),
            highpass: layer
                .highpass
                .as_ref()
                .map(|corner| Filter::high(layer, corner, rate)),
            crush: layer
                .crush_rate
                .as_ref()
                .map(|clock| Crush::new(Sweep::new(layer, clock))),
            levels: layer.crush_bits.map(rough::levels),
            drive: layer.drive.map(Drive::new),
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

    /// The oscillator shaped by the envelope, `time` seconds after the layer started and before
    /// it ends, with the device at `rate`.
    fn source(&mut self, time: f64, rate: f64) -> f64 {
        if !self.started {
            self.start(time);
        }
        let gain = self.envelope.gain(time);
        let Some(pitch) = &self.pitch else {
            let mut noise = self.noise.next();
            if let Some(top) = &mut self.top {
                // From rest: its first tenth of a millisecond is short of its level, under
                // an envelope that has only begun to rise from zero.
                noise = top.tick(noise);
            }
            return gain * noise;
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

    /// `x` through the layer's filters and its rough stages, in the vocabulary's order.
    fn stages(&mut self, mut x: f64, time: f64, rate: f64) -> f64 {
        if let Some(lowpass) = &mut self.lowpass {
            x = lowpass.tick(x, time, rate);
        }
        if let Some(highpass) = &mut self.highpass {
            x = highpass.tick(x, time, rate);
        }
        if let Some(crush) = &mut self.crush {
            x = crush.tick(x, time, rate);
        }
        if let Some(levels) = self.levels {
            x = rough::bits(x, levels);
        }
        if let Some(drive) = &mut self.drive {
            x = drive.tick(x);
        }
        x
    }

    /// Whether nothing is left in the layer's stages: once it has ended, it stays silent.
    fn settled(&self) -> bool {
        self.lowpass.is_none_or(|filter| filter.quiet())
            && self.highpass.is_none_or(|filter| filter.quiet())
            && self.crush.is_none_or(|crush| crush.quiet())
            && self.drive.is_none_or(|drive| drive.quiet())
    }

    /// The layer's sample `time` seconds after it started; past its end, what still rings.
    fn sample(&mut self, time: f64, rate: f64) -> f64 {
        let source = if time < self.envelope.length() {
            self.source(time, rate)
        } else {
            0.0
        };
        self.envelope.level() * self.stages(source, time, rate)
    }
}

/// A sound being rendered. Made by [`Voice::new`] or [`Voice::slot`], then asked for blocks
/// with [`Voice::render`] until [`Voice::finished`].
#[derive(Clone, Debug)]
pub struct Voice {
    rate: f64,
    /// The next sample's number.
    position: u64,
    /// The rendering's length in samples.
    length: u64,
    /// The sound's length in seconds: where the tail's fade begins.
    end: f64,
    layers: [Option<LayerVoice>; Limits::CEILING.layers],
    top: Option<BandTop>,
    dc: DcBlocker,
}

impl Voice {
    /// A voice for `sound` as written, on a device at `rate` Hz. The `seed` gives the noise;
    /// the same sound, rate, and seed give the same samples, to the bit, on every platform.
    ///
    /// The sound is checked first (against the vocabulary's ranges and [`Limits::CEILING`]) and
    /// so is the rate: a voice exists only for what the renderer is defined for.
    pub fn new(sound: &Sound, rate: u32, seed: u64) -> Result<Voice, Error> {
        Voice::shifted(sound, rate, seed, &Shift::NONE)
    }

    /// A voice for `sound`'s slot `slot` (§3.4): the seed is a hash of the sound's id and the
    /// slot, and gives the noise and the slot's jitter draws. Slot 0 is the sound as written.
    pub fn slot(sound: &Sound, rate: u32, slot: u32) -> Result<Voice, Error> {
        check::validate_slot(sound, slot)?;
        let seed = slot::seed(&sound.id, slot);
        Voice::shifted(sound, rate, seed, &Shift::of(sound, slot))
    }

    fn shifted(sound: &Sound, rate: u32, seed: u64, shift: &Shift) -> Result<Voice, Error> {
        check::validate_rate(rate)?;
        check::validate(sound, &Limits::CEILING)?;
        let mut layers = [None; Limits::CEILING.layers];
        for (index, (slot, layer)) in layers.iter_mut().zip(&sound.layers).enumerate() {
            *slot = Some(LayerVoice::new(
                layer,
                f64::from(rate),
                Rng::new(seed, index),
                shift,
            ));
        }
        let end = slot::length(sound, shift);
        Ok(Voice {
            rate: f64::from(rate),
            position: 0,
            length: count(end, rate) as u64,
            end,
            layers,
            top: BandTop::new(f64::from(rate)),
            dc: DcBlocker::new(f64::from(rate)),
        })
    }

    /// The whole rendering's length in samples.
    pub fn samples(&self) -> usize {
        self.length as usize
    }

    /// The sound's length in seconds, as this voice renders it (a slot's draw of `jitter.time`
    /// stretches it): the rendering is this and [`TAIL`].
    pub fn seconds(&self) -> f64 {
        self.end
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
        let count = self.layers(out);
        for (offset, sample) in out[..count].iter_mut().enumerate() {
            let mut sum = f64::from(*sample);
            if let Some(top) = &mut self.top {
                sum = top.tick(sum);
            }
            let blocked = self.dc.tick(sum);
            *sample = (blocked * self.fade(self.position + offset as u64)) as f32;
        }
        self.position = self.position.saturating_add(out.len() as u64);
    }

    /// The layers alone, added: the sound before its own two filters and the tail's fade. For the
    /// tests that hold an oscillator to its definition.
    #[cfg(test)]
    pub(crate) fn render_layers(&mut self, out: &mut [f32]) {
        self.layers(out);
        self.position = self.position.saturating_add(out.len() as u64);
    }

    /// Adds the layers into `out`, each times its level; how many samples of `out` are inside
    /// the rendering.
    fn layers(&mut self, out: &mut [f32]) -> usize {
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
                if time >= length && layer.settled() {
                    break;
                }
                *sample += layer.sample(time, self.rate) as f32;
            }
        }
        count
    }

    /// The tail's fade at sample `index`: 1 up to the sound's end, then a raised cosine down
    /// to exactly 0 at the rendering's last sample.
    fn fade(&self, index: u64) -> f64 {
        let time = index as f64 / self.rate;
        if time <= self.end {
            return 1.0;
        }
        let last = (self.length - 1) as f64 / self.rate;
        let share = (time - self.end) / (last - self.end);
        if share >= 1.0 {
            0.0
        } else {
            0.5 * (1.0 + libm::cos(PI * share))
        }
    }
}

/// One rendering of a sound: what the mixer plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Rendering {
    /// Mono, at the rate asked for. The first and the last are zero.
    pub samples: Vec<f32>,
    /// How loud the layers made it, in LUFS, before it was brought to the mix's reference.
    /// `None`: nothing was heard in it, and every sample is zero.
    pub loudness: Option<f64>,
    /// What the samples were multiplied by to bring them there, the sound's `gain` included.
    pub scale: f64,
}

/// Renders the whole of `sound`'s slot `slot` at `rate` Hz and brings it to the loudness `mix`
/// asks for (§4.6): a pure function of the sound, the rate, the slot, and the mix's numbers.
pub fn render(sound: &Sound, rate: u32, slot: u32, mix: &Loudness) -> Result<Rendering, Error> {
    mix.validate()?;
    let mut voice = Voice::slot(sound, rate, slot)?;
    let mut samples = vec![0.0; voice.samples()];
    voice.render(&mut samples);
    let levelled = loudness::level(&mut samples, rate, voice.seconds(), sound.gain, mix);
    Ok(Rendering {
        samples,
        loudness: levelled.loudness,
        scale: levelled.scale,
    })
}
