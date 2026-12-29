//! The streaming voice: a sound rendered block by block, and [`render`], which makes a whole
//! rendering and brings it to the mix's loudness.
//!
//! Sample `n` is the moment `t = n / rate`, divided (not times `1 / rate`): rounded once, so a
//! moment the data writes lands on its own sample. A voice is made once and then fills blocks;
//! filling a block never allocates, and making one allocates only a sound's echo, room, and
//! plucks' delay lines, sized from its numbers (`tests/no_alloc.rs`), so a voice can run where
//! the audio is made. [`render`] is a loop over it.
//!
//! **A layer** is its oscillator, shaped by its envelope, through its low-pass and its
//! high-pass, then made rough if asked (`crush_rate`, `crush_bits`, `drive`, in that order),
//! and only then multiplied by its `level`: the rough stages see every layer at full scale,
//! whatever its weight in the sound. **The sound** is its layers added, through its echo and
//! its room if it has them (`space.rs`), the band's top (nothing above 20 kHz is kept, at any
//! rate: `filter.rs`), and the DC blocker. A filter rings past its layer's end, so a layer
//! runs on with silence going in until its stages have nothing left in them.
//!
//! **Stereo**. A layer's `pan`, an echo's `spread`, or a room's `width` that is not 0 makes the
//! sound two channels: each layer is added into each ear at its pan's two gains, in the layers'
//! order; the space is fed the ears' mean; each ear has its own band's top and DC blocker. Every
//! other sound is one channel. An `lfe` adds a plane of its own to either kind: the ears' mean
//! after the DC blocker, through the crossover's low-pass, faded with them.
//!
//! **A full-band noise on its way into `crush_rate` or `drive`** goes through the band's top
//! on its own first. It is the one wave whose size follows the device's rate: the same power
//! in every hertz is twice the power at 96 kHz, all of the surplus above what is heard. A hold
//! or a curve would make something heard of it; taken off before them, they are given the same
//! noise at every rate that carries the band (`rate_tests.rs`). `crush_bits` needs no band
//! limit first: its error is the same size whatever it rounds.
//!
//! **A muffled voice** ([`Voice::muffled`]) has one more filter on each channel, after the band's
//! top and before the DC blocker: the layers' own state-variable low-pass, two poles at the
//! muffle's corner with no peak. It is how a sound heard through a wall or round a corner is
//! rendered: the same sound, duller, a buffer of its own, so the mixer does arithmetic only. Its
//! loudness is then made equal as any rendering's is; how much quieter it plays is the play's gain.
//!
//! **Unison and plucks** (`unison.rs`, `pluck.rs`). A layer in unison runs its oscillator's copies
//! in place of the one; a spread one is a layer of two lanes (`lanes.rs`), its copies panned into
//! them, and the sound's left ear takes its left lane and its right ear its right. A pluck's delay
//! line is the voice's, one vector of every pluck layer's lines, made with the voice and sized from
//! each one's `lowest`.
//!
//! **The end.** A rendering is the sound's length and [`TAIL`] more, and that tail is faded by
//! a raised cosine: the first and the last sample of every rendering are exactly zero.
//!
//! The one thing that is stepped is a phase (an oscillator's, a clock's): a 32-bit fixed-point
//! accumulator, advanced each sample by `freq / rate`. Its pitch is exact to a 2⁻³² share of
//! the rate, and it wraps by overflow. The filters keep their states. Everything else is a
//! formula of the time (`control.rs`), in `f64`; the samples are `f32`.
//!
//! What a voice makes is the sound before its loudness is made equal: that takes the whole buffer
//! (over both ears with the feed folded in), and is [`render`]'s, as is the trim of a spaced
//! sound's silent end. `render` does both over the whole buffer at once and is their definition;
//! [`Finish`](crate::Finish) does them in bounded steps, to the same bits.

use core::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::brass::{self, Bright};
use crate::breath::BreathVoice;
use crate::check::{self, Error};
use crate::control::{Duty, Envelope, Pitch, Sweep};
use crate::filter::{self, BandTop, Coeffs, DcBlocker, Filter, Svf};
use crate::formant::Formants;
use crate::loudness::{self, Loudness};
use crate::noise::{Held, Noise, Rng, TURN};
use crate::osc;
use crate::partials::Bank;
use crate::pluck::{self, Loop};
use crate::rough::{self, Crush, Drive};
use crate::section::Vary;
use crate::singer::{self, OPEN, Store, Throat, Waver};
use crate::slot::{self, Shift};
use crate::sound::{Layer, Limits, Pluck, Scoop, Sound, Wave};
use crate::space::{LowFeed, Space};
use crate::unison::{self, Copies};
use alloc::vec::Vec;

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

impl LayerVoice {
    /// The samples of line a pluck layer needs at `rate`, in any lanes; 0 for any other layer.
    pub(crate) fn line_len(layer: &Layer, rate: f64) -> usize {
        if layer.wave == Wave::Pluck {
            pluck::line_len(layer.pluck.unwrap_or(Pluck::DEFAULT).lowest, rate)
        } else {
            0
        }
    }
}

/// One layer, sounding: a sound's, or a note's (`note.rs`), over `N` lanes (`lanes.rs`): one, or
/// two for a layer whose unison copies are spread.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LayerVoice<const N: usize = 1> {
    /// When the layer starts, in seconds.
    at: f64,
    envelope: Envelope,
    wave: Wave,
    /// The pitch, or the noise's clock; `None` for a full-band noise.
    pitch: Option<Pitch>,
    duty: Duty,
    /// A pitched wave's phase, as a share of 2³².
    phase: u32,
    /// `1 / rate`: a sample's length in seconds.
    period: f64,
    noise: Noise,
    held: Held,
    started: bool,
    /// The band's top for a full-band noise that `crush_rate` or `drive` will take, on a
    /// device that carries more than the band.
    top: Option<BandTop>,
    lowpass: Option<Filter<N>>,
    highpass: Option<Filter<N>>,
    /// A rough stage is one whole stage a lane: no patch has one, and a sound's spread layer
    /// rarely.
    crush: Option<[Crush; N]>,
    /// `crush_bits`, as the number of steps on each side of zero.
    levels: Option<f64>,
    drive: Option<[Drive; N]>,
    /// The low-pass that follows the note's dynamic, in the low-pass's place (`brass.rs`).
    bright: Option<Bright<N>>,
    scoop: Option<Scoop>,
    /// The breath is the source's, the same in every lane.
    breath: Option<BreathVoice>,
    formants: Option<Formants<N>>,
    /// The note's dynamic in dB, which `bright` follows: 0 in a sound.
    dynamic: f64,
    /// The bank of partials in place of the one wave (`partials.rs`); `None`: the one wave.
    bank: Option<Bank>,
    /// A pitched wave's copies, for a layer in unison.
    copies: Option<Copies>,
    /// A pluck's loop; its line is its owner's.
    pluck: Option<Loop>,
    /// A singer's throat, its place among its owner's ([`Store`]).
    throat: Option<u8>,
}

impl<const N: usize> LayerVoice<N> {
    fn new(written: &Layer, rate: f64, rng: Rng, shift: &Shift) -> (LayerVoice<N>, Option<Throat>) {
        let layer = &slot::scaled(written, shift);
        LayerVoice::made(layer, written, rate, rng, shift.time, Envelope::new(layer))
    }

    /// A patch's layer for a note `length` seconds long: its envelope holds until the note's end
    /// and falls from there, and a move with no `over` runs for the note's length (for a layer with
    /// `repeat`, one repeat, as in a sound).
    ///
    /// `vary` is a section player's vibrato (`section.rs`); [`Vary::NONE`] plays it as written.
    pub(crate) fn note(
        written: &Layer,
        rate: f64,
        mut rng: Rng,
        length: f64,
        vary: &Vary,
    ) -> (LayerVoice<N>, Option<Throat>) {
        let mut layer = slot::scaled(written, &Shift::NONE);
        if let Some(singer) = &written.singer {
            // At most a quarter of the note late, so a short note is still sung.
            layer.at += (0.5 * (rng.unit() + 1.0) * singer.late).min(0.25 * length);
        }
        if *vary != Vary::NONE
            && let Some(vibrato) = &mut layer.vibrato
        {
            vibrato.rate *= vary.vibrato_rate;
            vibrato.depth *= vary.vibrato_depth;
        }
        if layer.repeat.is_none() && !layer.struck {
            for value in [
                &mut layer.freq,
                &mut layer.duty,
                &mut layer.lowpass,
                &mut layer.highpass,
                &mut layer.crush_rate,
            ]
            .into_iter()
            .flatten()
            {
                value.over = value.over.or(Some(length));
            }
        }
        let envelope = Envelope::note(&layer, length - layer.at);
        let (mut voice, mut throat) = LayerVoice::made(&layer, written, rate, rng, 1.0, envelope);
        if let Some(pitch) = &mut voice.pitch {
            pitch.set_phase(vary.vibrato_phase);
        }
        if let (Some(singer), Some(throat)) = (&written.singer, &mut throat) {
            throat.is(singer, vary, layer.at);
        }
        (voice, throat)
    }

    /// The layer as `layer` reads (a slot's numbers, or a note's), with the written one's
    /// jumps stretched by `time`.
    fn made(
        layer: &Layer,
        written: &Layer,
        rate: f64,
        mut rng: Rng,
        time: f64,
        envelope: Envelope,
    ) -> (LayerVoice<N>, Option<Throat>) {
        let pitch = layer
            .freq
            .as_ref()
            .map(|freq| Pitch::stretched(layer, freq, &written.jumps, time));
        let throat =
            (written.singer.as_ref()).map(|singer| Throat::new(singer, layer.vibrato, &mut rng));
        let rough = layer.crush_rate.is_some() || layer.drive.is_some();
        let voice = LayerVoice {
            at: layer.at,
            envelope,
            wave: layer.wave,
            pitch,
            duty: Duty::new(layer),
            phase: 0,
            period: 1.0 / rate,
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
                .filter(|_| layer.bright.is_none())
                .map(|corner| Filter::low(layer, corner, rate)),
            highpass: layer
                .highpass
                .as_ref()
                .map(|corner| Filter::high(layer, corner, rate)),
            crush: layer
                .crush_rate
                .as_ref()
                .map(|clock| [Crush::new(Sweep::new(layer, clock)); N]),
            levels: layer.crush_bits.map(rough::levels),
            drive: layer.drive.map(|drive| [Drive::new(drive, rate); N]),
            bright: layer
                .lowpass
                .as_ref()
                .zip(layer.bright)
                .map(|(corner, octaves)| Bright::new(layer, corner, octaves, rate)),
            scoop: layer.scoop,
            // A pitched layer's own noise is never drawn, so the breath takes its stream.
            breath: layer
                .breath
                .as_ref()
                .map(|breath| BreathVoice::new(breath, rate, rng)),
            formants: Formants::new(&layer.formants, rate),
            dynamic: 0.0,
            bank: Bank::new(&written.partials, time, rate),
            copies: (layer.unison.as_ref())
                .filter(|_| layer.wave != Wave::Pluck)
                .map(|unison| Copies::new(unison, rng)),
            pluck: (layer.wave == Wave::Pluck)
                .then(|| Loop::new(&layer.pluck.unwrap_or(Pluck::DEFAULT), rate, rng)),
            throat: None,
        };
        (voice, throat)
    }

    /// The layer's singer is its owner's `index`th.
    pub(crate) fn place_throat(&mut self, index: usize) {
        self.throat = Some(index as u8);
    }

    /// A pluck's line starts at `offset` in the lines the layer is handed; how long it is (0
    /// for any other layer).
    pub(crate) fn place_line(&mut self, offset: usize) -> usize {
        self.pluck.as_mut().map_or(0, |pluck| {
            pluck.place(offset);
            pluck.len()
        })
    }

    /// The layer's first sample falls a little after its start, unless the start is on a
    /// sample. The phase begins where it would be by then, so the wave is the same wave at
    /// every rate.
    ///
    /// A note started at an age begins the same way: its phase is the turns its opening pitch (as
    /// `ratio` has it now) makes in `time`, one multiplication, and never the accumulator run
    /// forward.
    fn start(&mut self, time: f64, ratio: f64, waver: Option<&Waver>) {
        self.started = true;
        let Some(pitch) = &mut self.pitch else { return };
        let turns = pitch.held(0.0, ratio, waver) * time;
        let phase = ((turns - libm::floor(turns)) * TURN) as u32;
        if let Some(bank) = &mut self.bank {
            bank.start(time, turns);
        }
        if self.wave.pitched() {
            self.phase = phase;
            if let Some(copies) = &mut self.copies {
                copies.start(turns);
            }
        } else {
            self.held = Held::new(self.noise.next(), phase);
        }
    }

    /// The oscillator shaped by the envelope in each lane, `time` seconds after the layer
    /// started and before it ends, with the device at `rate`. A pitched wave's pitch is times
    /// `ratio` (1 for a sound; a note's transposition); a noise's clock is not. `store` holds a
    /// pluck's line and a singer's throat. Only a section's copies differ from lane to lane, by
    /// their pans. `SINGS`: whether the layer has a singer, so that one without pays nothing for it.
    fn source<const SINGS: bool>(
        &mut self,
        time: f64,
        rate: f64,
        ratio: f64,
        store: &mut Store,
    ) -> [f64; N] {
        let mut throat = (self.throat)
            .filter(|_| SINGS)
            .map(|index| &mut store.throats[usize::from(index)]);
        if !self.started
            && let (Some(throat), Some(pitch)) = (&mut throat, &self.pitch)
        {
            throat.begin(pitch.written(ratio), rate);
        }
        let ratio = match &self.scoop {
            _ if !self.wave.pitched() => 1.0,
            Some(scoop) if time < scoop.over => ratio * brass::scoop(scoop, time),
            _ => ratio,
        };
        if !self.started {
            self.start(time, ratio, throat.as_deref().map(Throat::waver));
        }
        let gain = self.envelope.gain(time);
        let Some(pitch) = &mut self.pitch else {
            let mut noise = self.noise.next();
            if let Some(top) = &mut self.top {
                // From rest: its first tenth of a millisecond is short of its level, under
                // an envelope that has only begun to rise from zero.
                noise = top.tick(noise);
            }
            return [gain * noise; N];
        };
        let step = match &mut throat {
            Some(throat) => {
                throat.live(time, rate, pitch.written(ratio));
                pitch.held(time, ratio, Some(throat.waver()))
            }
            None => pitch.scaled(time, ratio),
        } * self.period;
        let reach = osc::reach(step, rate);
        if !self.wave.pitched() {
            let noise = &mut self.noise;
            // A shaped noise runs every sample, and the clock takes its value as a tick's
            // smoothing begins.
            let value = if noise.runs() {
                let latest = noise.next();
                self.held.sample(step, reach, || latest)
            } else {
                self.held.sample(step, reach, || noise.next())
            };
            return [gain * value; N];
        }
        // A bank's and a section's pulses read the duty here; the one wave reads it below.
        let open = throat.as_deref().map_or(0.0, Throat::open);
        let round = throat.as_deref().map_or(0.0, Throat::round);
        let duty = || match self.wave {
            Wave::Pulse => self.duty.at(time),
            Wave::Glottal => (self.duty.at(time) + open).clamp(OPEN.0, OPEN.1),
            _ => 0.5,
        };
        let tone = if let Some(pluck) = &mut self.pluck {
            [gain * osc::fade(step) * pluck.tick(step, rate, store.lines); N]
        } else if self.bank.is_some() || self.copies.is_some() {
            let duty = duty();
            let gain = gain * throat.as_deref().map_or(1.0, Throat::loud);
            match (&mut self.bank, &mut self.copies) {
                (Some(bank), _) => [gain * bank.sample(time, step, rate, self.wave, duty); N],
                (None, Some(copies)) => {
                    (copies.lanes::<N>(self.wave, step, rate, (duty, round))).map(|sum| gain * sum)
                }
                (None, None) => unreachable!("one of them is there"),
            }
        } else {
            let fade = osc::fade(step);
            let phase = f64::from(self.phase) / TURN;
            let mut gain = gain;
            if let Some(throat) = &mut throat {
                let cycle = throat.cycle();
                gain *= cycle.gain;
                let before = self.phase;
                self.phase = before.wrapping_add((step * cycle.pace * TURN) as u32);
                if self.phase < before {
                    throat.next_cycle(time);
                }
            } else {
                self.phase = self.phase.wrapping_add((step * TURN) as u32);
            }
            if fade == 0.0 {
                [0.0; N]
            } else {
                let width = reach * step;
                let value = match self.wave {
                    Wave::Sine => osc::sine(phase),
                    Wave::Triangle => osc::triangle(phase, width),
                    Wave::Saw => osc::saw(phase, width),
                    Wave::Glottal => osc::glottal(phase, width, (duty(), round)),
                    _ => osc::pulse(phase, width, self.duty.at(time)),
                };
                [gain * fade * value; N]
            }
        };
        let mut tone = tone;
        if let Some(throat) = &mut throat {
            // Copies in unison open each in its own time: their first formant stays as it is.
            let open = (self.copies.is_none()).then(|| f64::from(self.phase) / TURN < duty());
            throat.source(&mut tone, open);
        }
        match &mut self.breath {
            Some(breath) => {
                let mut breath = gain * breath.tick(time);
                if self.wave == Wave::Glottal {
                    breath *= singer::puff(throat.as_deref(), f64::from(self.phase) / TURN, duty());
                }
                tone.map(|tone| tone + breath)
            }
            None => tone,
        }
    }

    /// Each lane through the layer's filters and its rough stages, in the vocabulary's order:
    /// a stage's coefficients worked once, its state a lane's own.
    fn stages(&mut self, mut x: [f64; N], time: f64, rate: f64, store: &mut Store) -> [f64; N] {
        let voice = x;
        if let Some(lowpass) = &mut self.lowpass {
            lowpass.lanes(&mut x, time, rate);
        }
        if let Some(bright) = &mut self.bright {
            bright.lanes(&mut x, time, rate, self.dynamic);
        }
        if let Some(index) = self.throat {
            store.throats[usize::from(index)].clear(voice, &mut x);
        }
        if let Some(highpass) = &mut self.highpass {
            highpass.lanes(&mut x, time, rate);
        }
        if let Some(formants) = &mut self.formants {
            formants.lanes(&mut x);
        }
        if let Some(index) = self.throat {
            store.throats[usize::from(index)].lanes(&mut x);
        }
        if let Some(crush) = &mut self.crush {
            for (lane, crush) in x.iter_mut().zip(crush) {
                *lane = crush.tick(*lane, time, rate);
            }
        }
        if let Some(levels) = self.levels {
            x = x.map(|lane| rough::bits(lane, levels));
        }
        if let Some(drive) = &mut self.drive {
            for (lane, drive) in x.iter_mut().zip(drive) {
                *lane = drive.tick(*lane);
            }
        }
        x
    }

    /// Whether nothing is left in the layer's stages: once it has ended, it stays silent.
    #[inline(never)]
    pub(crate) fn settled(&self, store: &Store) -> bool {
        self.lowpass.is_none_or(|filter| filter.quiet())
            && self.highpass.is_none_or(|filter| filter.quiet())
            && (self.crush).is_none_or(|crush| crush.iter().all(Crush::quiet))
            && (self.drive).is_none_or(|drive| drive.iter().all(Drive::quiet))
            && self.bright.is_none_or(|bright| bright.quiet())
            && self.formants.is_none_or(|formants| formants.quiet())
            && (self.throat).is_none_or(|index| store.throats[usize::from(index)].quiet())
    }

    /// The layer's sample in each lane `time` seconds after it started; past its end, what
    /// still rings. `ratio` and `store` are [`LayerVoice::source`]'s.
    #[inline(always)]
    pub(crate) fn sample(
        &mut self,
        time: f64,
        rate: f64,
        ratio: f64,
        store: &mut Store,
    ) -> [f64; N] {
        let mut out = [0.0; N];
        self.sample_into(time, rate, ratio, store, &mut out);
        out
    }

    /// [`LayerVoice::sample`] written into `out`: the layer's work is one call, and its lanes come
    /// back through memory, not by value, which would carry a small array in integer registers and
    /// cost a move into and out of them every sample.
    #[inline(never)]
    fn sample_into(
        &mut self,
        time: f64,
        rate: f64,
        ratio: f64,
        store: &mut Store,
        out: &mut [f64; N],
    ) {
        let source = if time < self.envelope.length() {
            match self.throat {
                Some(_) => self.source::<true>(time, rate, ratio, store),
                None => self.source::<false>(time, rate, ratio, store),
            }
        } else {
            [0.0; N]
        };
        let level = self.envelope.level();
        *out = self
            .stages(source, time, rate, store)
            .map(|lane| level * lane);
    }

    /// When the layer starts, in seconds after its sound or note does.
    pub(crate) fn at(&self) -> f64 {
        self.at
    }

    /// The layer's envelope.
    pub(crate) fn envelope(&self) -> &Envelope {
        &self.envelope
    }

    /// The note's dynamic from this sample on, in dB: what `bright` follows.
    pub(crate) fn set_dynamic(&mut self, dynamic: f64) {
        self.dynamic = dynamic;
    }

    /// A note's layer let go early: its fall starts `release` seconds into the layer, if that
    /// is sooner than its note's end.
    pub(crate) fn release_at(&mut self, release: f64) {
        self.envelope.release_at(release);
    }
}

/// A sound being rendered. Made by [`Voice::new`] or [`Voice::slot`] (and given the mix's
/// crossover by [`Voice::fed`] for an LFE feed), then asked for blocks with [`Voice::render`]
/// or [`Voice::render_planes`] until [`Voice::finished`].
///
/// A voice is not made equal: its samples are as loud as the layers make them. [`render`] makes the
/// whole rendering and brings it to the mix's loudness.
///
/// ```
/// use ascmearc_synth::{Layer, Move, Sound, Voice, Wave};
///
/// let mut layer = Layer::new(Wave::Triangle);
/// layer.freq = Some(Move::new(220.0, 440.0)); // an octave up over the layer
/// let sound = Sound::new("rise", vec![layer]);
/// let mut voice = Voice::new(&sound, 48_000, 1)?; // seed 1
/// let mut block = [0.0_f32; 256];
/// while !voice.finished() {
///     voice.render(&mut block); // allocates nothing
/// }
/// # Ok::<(), ascmearc_synth::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct Voice {
    rate: f64,
    /// The next sample's number.
    position: u64,
    /// The rendering's length in samples.
    length: u64,
    /// The sound's length in seconds: where the tail's fade begins.
    end: f64,
    layers: [Option<Lanes>; Limits::CEILING.layers],
    /// Each layer's gains in the two ears, left and right: 1 and 1 in a mono sound.
    gains: [(f64, f64); Limits::CEILING.layers],
    /// The echo and the room, when the sound has either.
    space: Option<Space>,
    top: Option<BandTop>,
    dc: DcBlocker,
    /// A stereo sound's right ear: its own band's top and DC blocker. `None`: one channel.
    right: Option<Ear>,
    /// The sound's `lfe`, in dB.
    lfe: Option<f64>,
    /// The feed's low-pass and gain, once [`Voice::fed`] gave it a crossover.
    feed: Option<LowFeed>,
    /// The muffle's low-pass, once [`Voice::muffled`] gave it a corner.
    muffle: Option<Muffle>,
    /// The plucks' lines, one after another.
    lines: Vec<f32>,
    /// The singers' throats, a singing layer's each.
    throats: Vec<Throat>,
}

/// A sound's layer, in the lanes it renders: one, or two (left and right) for a layer whose
/// copies are spread (`unison.spread`). Chosen when the voice is made, so no sample branches
/// on it.
#[derive(Clone, Copy, Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "held inline, as every layer is: a voice allocates only its lines and throats"
)]
enum Lanes {
    One(LayerVoice<1>),
    Two(LayerVoice<2>),
}

/// A muffled voice's low-pass: one corner, a state for each channel.
#[derive(Clone, Copy, Debug)]
struct Muffle {
    coeffs: Coeffs,
    left: Svf,
    right: Svf,
}

/// The filters a channel has of its own.
#[derive(Clone, Debug)]
struct Ear {
    top: Option<BandTop>,
    dc: DcBlocker,
}

/// A layer's gains in the two ears: constant power, and both exactly 1 in the middle, so a centred
/// layer is the same samples in both ears as it is in a mono sound.
pub(crate) fn pan_gains(pan: f64) -> (f64, f64) {
    if pan == 0.0 {
        return (1.0, 1.0);
    }
    let angle = (pan + 1.0) * PI / 4.0;
    let root = libm::sqrt(2.0);
    (root * libm::cos(angle), root * libm::sin(angle))
}

/// The tail's fade at sample `index` of a rendering `length` samples long whose sound ends at
/// `end` seconds: 1 up to the end, then a raised cosine down to exactly 0 at the last sample.
pub(crate) fn fade(index: u64, rate: f64, end: f64, length: u64) -> f64 {
    let time = index as f64 / rate;
    if time <= end {
        return 1.0;
    }
    let last = (length - 1) as f64 / rate;
    let share = (time - end) / (last - end);
    if share >= 1.0 {
        0.0
    } else {
        0.5 * (1.0 + libm::cos(PI * share))
    }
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

    /// A voice for `sound`'s slot `slot`: the seed is a hash of the sound's id (or its `seed`) and
    /// the slot, and gives the noise and the slot's jitter draws. Slot 0 is the sound as written.
    pub fn slot(sound: &Sound, rate: u32, slot: u32) -> Result<Voice, Error> {
        check::validate_slot(sound, slot)?;
        let seed = slot::seed(sound.seed_name(), slot);
        Voice::shifted(sound, rate, seed, &Shift::of(sound, slot))
    }

    fn shifted(sound: &Sound, rate: u32, seed: u64, shift: &Shift) -> Result<Voice, Error> {
        check::validate_rate(rate)?;
        check::validate(sound, &Limits::CEILING)?;
        let mut layers = [None; Limits::CEILING.layers];
        let mut gains = [(1.0, 1.0); Limits::CEILING.layers];
        let mut lines = 0;
        let mut throats = Vec::new();
        for (index, (slot, layer)) in layers.iter_mut().zip(&sound.layers).enumerate() {
            let (rate, rng) = (f64::from(rate), Rng::new(seed, index));
            *slot = Some(if unison::spread(layer) {
                let (mut voice, throat) = LayerVoice::new(layer, rate, rng, shift);
                if let Some(throat) = throat {
                    voice.place_throat(throats.len());
                    throats.push(throat);
                }
                lines += voice.place_line(lines);
                Lanes::Two(voice)
            } else {
                let (mut voice, throat) = LayerVoice::new(layer, rate, rng, shift);
                if let Some(throat) = throat {
                    voice.place_throat(throats.len());
                    throats.push(throat);
                }
                lines += voice.place_line(lines);
                Lanes::One(voice)
            });
            gains[index] = pan_gains(layer.pan);
        }
        let end = slot::length(sound, shift);
        let stereo = sound.stereo();
        Ok(Voice {
            rate: f64::from(rate),
            position: 0,
            length: count(end, rate) as u64,
            end,
            layers,
            gains,
            space: Space::new(
                sound.echo.as_ref(),
                sound.reverb.as_ref(),
                f64::from(rate),
                stereo,
            ),
            top: BandTop::new(f64::from(rate)),
            dc: DcBlocker::new(f64::from(rate)),
            right: stereo.then(|| Ear {
                top: BandTop::new(f64::from(rate)),
                dc: DcBlocker::new(f64::from(rate)),
            }),
            lfe: sound.lfe,
            feed: None,
            muffle: None,
            lines: vec![0.0; lines],
            throats,
        })
    }

    /// The voice, muffled: every channel through a two-pole low-pass at `corner` Hz, with no peak,
    /// after the band's top. Made before its first block. A corner outside [`check::range::MUFFLE`]
    /// is refused.
    pub fn muffled(mut self, corner: f64) -> Result<Voice, Error> {
        let range = check::range::MUFFLE;
        if !range.holds(corner) {
            return Err(Error {
                layer: None,
                field: "muffle",
                problem: check::Problem::OutOfRange {
                    value: corner,
                    range,
                },
            });
        }
        self.muffle = Some(Muffle {
            coeffs: Coeffs::new(corner, FRAC_1_SQRT_2, self.rate),
            left: Svf::default(),
            right: Svf::default(),
        });
        Ok(self)
    }

    /// The voice, with its sound's LFE feed made at `crossover` Hz ([`Loudness::crossover`]). A
    /// sound with no `lfe` is unchanged. Without this a voice makes no feed.
    pub fn fed(mut self, crossover: f64) -> Result<Voice, Error> {
        let range = crate::loudness::range::CROSSOVER;
        if !range.holds(crossover) {
            return Err(Error {
                layer: None,
                field: "lfe.crossover",
                problem: check::Problem::OutOfRange {
                    value: crossover,
                    range,
                },
            });
        }
        self.feed = self.lfe.map(|lfe| LowFeed::new(crossover, lfe, self.rate));
        Ok(self)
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

    /// How many channels the voice makes: 2 for a stereo sound, else 1.
    pub fn channels(&self) -> usize {
        if self.right.is_some() { 2 } else { 1 }
    }

    /// Whether the voice makes an LFE feed: its sound has an `lfe`, and [`Voice::fed`] gave it
    /// a crossover.
    pub fn has_feed(&self) -> bool {
        self.feed.is_some()
    }

    /// Fills `out` with the next samples of a one-channel voice: [`Voice::render_planes`]
    /// with no right ear and no feed. Past the rendering's end it fills with zeros.
    ///
    /// The blocks' sizes do not matter: any cut of the rendering into blocks gives the same
    /// samples.
    ///
    /// # Panics
    ///
    /// If the voice has two channels (a stereo sound): render it with
    /// [`Voice::render_planes`].
    pub fn render(&mut self, out: &mut [f32]) {
        self.render_planes(out, None, None);
    }

    /// Fills the next samples of each plane, all of one length: `left` (the one channel of a
    /// mono sound), `right` (given exactly when the voice has two channels), and `feed`, if
    /// given, with the LFE feed (zeros when the voice makes none). Past the rendering's end it
    /// fills with zeros, and any cut into blocks gives the same samples in every plane.
    ///
    /// # Panics
    ///
    /// If `right` is given to a one-channel voice or left out of a two-channel one, or a
    /// plane's length is not `left`'s.
    pub fn render_planes(
        &mut self,
        left: &mut [f32],
        mut right: Option<&mut [f32]>,
        mut feed: Option<&mut [f32]>,
    ) {
        assert_eq!(
            right.is_some(),
            self.right.is_some(),
            "a stereo voice renders two ears, a mono one one"
        );
        if let Some(right) = &right {
            assert_eq!(right.len(), left.len());
        }
        if let Some(feed) = &mut feed {
            assert_eq!(feed.len(), left.len());
            feed.fill(0.0);
        }
        let count = self.layers(left, right.as_deref_mut());
        let (rate, end, length) = (self.rate, self.end, self.length);
        for offset in 0..count {
            let fade = fade(self.position + offset as u64, rate, end, length);
            // Each channel after the space, its band's top, and its DC blocker.
            let (l, r) = match (&mut right, &mut self.right) {
                (Some(right), Some(ear)) => {
                    let (mut l, mut r) = (f64::from(left[offset]), f64::from(right[offset]));
                    if let Some(space) = &mut self.space {
                        (l, r) = space.tick_stereo(l, r);
                    }
                    if let Some(top) = &mut self.top {
                        l = top.tick(l);
                    }
                    if let Some(top) = &mut ear.top {
                        r = top.tick(r);
                    }
                    if let Some(muffle) = &mut self.muffle {
                        l = muffle.left.tick(&muffle.coeffs, l).0;
                        r = muffle.right.tick(&muffle.coeffs, r).0;
                    }
                    let (l, r) = (self.dc.tick(l), ear.dc.tick(r));
                    right[offset] = filter::flush(r * fade) as f32;
                    (l, Some(r))
                }
                _ => {
                    let mut sum = f64::from(left[offset]);
                    if let Some(space) = &mut self.space {
                        sum = space.tick(sum);
                    }
                    if let Some(top) = &mut self.top {
                        sum = top.tick(sum);
                    }
                    if let Some(muffle) = &mut self.muffle {
                        sum = muffle.left.tick(&muffle.coeffs, sum).0;
                    }
                    (self.dc.tick(sum), None)
                }
            };
            // A sample under 10⁻²⁰ is written as zero, so no plane holds a subnormal.
            left[offset] = filter::flush(l * fade) as f32;
            if let Some(low_pass) = &mut self.feed {
                // The feed is taken from the ears' mean before the fade, and faded with them.
                let mid = r.map_or(l, |r| 0.5 * (l + r));
                let low = low_pass.tick(mid);
                if let Some(feed) = &mut feed {
                    feed[offset] = filter::flush(low * fade) as f32;
                }
            }
        }
        self.position = self.position.saturating_add(left.len() as u64);
    }

    /// The layers alone, added: the sound before its own two filters and the tail's fade. For the
    /// tests that hold an oscillator to its definition.
    #[cfg(test)]
    pub(crate) fn render_layers(&mut self, out: &mut [f32]) {
        self.layers(out, None);
        self.position = self.position.saturating_add(out.len() as u64);
    }

    /// The layers added and then given the echo and the room: what goes into the band's top
    /// and the DC blocker. For the tests that bound what those make of it.
    #[cfg(test)]
    pub(crate) fn render_spaced(&mut self, left: &mut [f32], mut right: Option<&mut [f32]>) {
        let count = self.layers(left, right.as_deref_mut());
        if let Some(space) = &mut self.space {
            for offset in 0..count {
                match &mut right {
                    Some(right) => {
                        let (l, r) =
                            space.tick_stereo(f64::from(left[offset]), f64::from(right[offset]));
                        left[offset] = l as f32;
                        right[offset] = r as f32;
                    }
                    None => left[offset] = space.tick(f64::from(left[offset])) as f32,
                }
            }
        }
        self.position = self.position.saturating_add(left.len() as u64);
    }

    /// Adds the layers into `left` (and `right`, for a stereo sound), each times its level and
    /// its gain in that ear, in the layers' order; how many samples are inside the rendering.
    fn layers(&mut self, left: &mut [f32], mut right: Option<&mut [f32]>) -> usize {
        left.fill(0.0);
        if let Some(right) = &mut right {
            right.fill(0.0);
        }
        let remaining = self.length.saturating_sub(self.position);
        let count = left
            .len()
            .min(usize::try_from(remaining).unwrap_or(usize::MAX));
        let span = Span {
            position: self.position,
            rate: self.rate,
            count,
        };
        let store = &mut Store {
            lines: &mut self.lines,
            throats: &mut self.throats,
        };
        for (layer, &gains) in self.layers.iter_mut().zip(&self.gains) {
            let ears = (&mut *left, right.as_deref_mut());
            match layer {
                Some(Lanes::One(layer)) => span.add(layer, gains, store, ears),
                Some(Lanes::Two(layer)) => span.add(layer, gains, store, ears),
                None => {}
            }
        }
        count
    }
}

/// The samples of a block the layers are added over.
#[derive(Clone, Copy)]
struct Span {
    /// The block's first sample's number.
    position: u64,
    rate: f64,
    /// Samples of the block inside the rendering.
    count: usize,
}

impl Span {
    /// Adds `layer` into `left` (and `right`, for a stereo sound) times its gain in each ear:
    /// a one-lane layer's lane in both ears, a two-lane layer's left lane in the left and its
    /// right in the right.
    fn add<const N: usize>(
        self,
        layer: &mut LayerVoice<N>,
        (to_left, to_right): (f64, f64),
        store: &mut Store,
        (left, mut right): (&mut [f32], Option<&mut [f32]>),
    ) {
        let length = layer.envelope.length();
        for offset in 0..self.count {
            let time = (self.position + offset as u64) as f64 / self.rate - layer.at;
            if time < 0.0 {
                continue;
            }
            if time >= length && layer.settled(store) {
                break;
            }
            let lanes = layer.sample(time, self.rate, 1.0, store);
            match &mut right {
                Some(right) => {
                    left[offset] += (to_left * lanes[0]) as f32;
                    right[offset] += (to_right * lanes[N - 1]) as f32;
                }
                None => left[offset] += lanes[0] as f32,
            }
        }
    }
}

/// One rendering of a sound: what the mixer plays. **Planar**: each channel's frames in turn (one
/// channel, or left then right), then the LFE feed's when it has one.
///
/// More fields may be added: it is made by this crate only.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Rendering {
    /// The planes, at the rate asked for. The first and the last sample of each are zero.
    pub samples: Vec<f32>,
    /// 1, or 2 for a stereo sound.
    pub channels: usize,
    /// Whether a last plane holds the feed for a subwoofer.
    pub feed: bool,
    /// How loud the layers made it, before it was brought to the mix's reference.
    pub loudness: Measured,
    /// What the samples were multiplied by to bring them there, the sound's `gain` included
    /// (for [`render_unlevelled`]'s, the gain alone).
    pub scale: f64,
}

/// How loud a [`Rendering`]'s layers made it: what [`render`] measured.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Measured {
    /// Its loudest window, in LUFS.
    Lufs(f64),
    /// Nothing was heard in it, and every sample is zero.
    Silence,
    /// It was not measured: [`render_unlevelled`]'s.
    Unmeasured,
}

impl Measured {
    /// A measure's result: `None` is silence.
    pub(crate) fn of(loudness: Option<f64>) -> Measured {
        loudness.map_or(Measured::Silence, Measured::Lufs)
    }

    /// The loudness in LUFS, when it was measured and something was heard.
    pub fn lufs(self) -> Option<f64> {
        match self {
            Measured::Lufs(lufs) => Some(lufs),
            Measured::Silence | Measured::Unmeasured => None,
        }
    }
}

impl Rendering {
    /// How many planes it has: its channels, and the feed.
    pub fn planes(&self) -> usize {
        self.channels + usize::from(self.feed)
    }

    /// Samples in each plane.
    pub fn frames(&self) -> usize {
        self.samples.len() / self.planes()
    }

    /// Plane `index`: a channel (0, then 1 for the right ear), then the feed.
    pub fn plane(&self, index: usize) -> &[f32] {
        let frames = self.frames();
        &self.samples[index * frames..(index + 1) * frames]
    }

    /// The LFE feed's plane, when it has one.
    pub fn feed_plane(&self) -> Option<&[f32]> {
        self.feed.then(|| self.plane(self.channels))
    }

    /// Each channel as a listener with no subwoofer hears it: the feed added.
    pub fn heard(&self) -> Vec<Vec<f32>> {
        (0..self.channels)
            .map(|channel| loudness::folded(self.plane(channel), self.feed_plane()))
            .collect()
    }

    /// Cuts the silent end of a rendering: [`TAIL`] after the last sample, in any plane, that is
    /// louder than `trim` dB under the rendering's peak, faded by the raised cosine of the tail, so
    /// the last sample of each plane is still exactly zero. A rendering with no such end to cut is
    /// left as it is.
    fn trim(&mut self, rate: u32, trim: f64) {
        let frames = self.frames();
        let peak = self
            .samples
            .iter()
            .fold(0.0_f64, |peak, &sample| peak.max(f64::from(sample).abs()));
        let floor = trim_floor(peak, trim);
        let loud = (0..self.planes())
            .filter_map(|plane| {
                self.plane(plane)
                    .iter()
                    .rposition(|&sample| f64::from(sample).abs() > floor)
            })
            .max();
        let Some(last_loud) = loud else { return };
        let Some(kept) = trim_kept(last_loud, frames, rate) else {
            return;
        };
        let mut samples = Vec::with_capacity(kept * self.planes());
        for plane in 0..self.planes() {
            let source = self.plane(plane);
            samples.extend_from_slice(&source[..=last_loud]);
            for (frame, &sample) in source.iter().enumerate().take(kept).skip(last_loud + 1) {
                samples.push(trim_fade(sample, frame, last_loud, kept));
            }
        }
        self.samples = samples;
    }
}

/// The trim's floor: `trim` dB under the rendering's `peak`.
pub(crate) fn trim_floor(peak: f64, trim: f64) -> f64 {
    peak * libm::pow(10.0, trim / 20.0)
}

/// How many frames of `frames` the trim keeps when the last loud one is `last_loud`:
/// [`TAIL`] more. `None` when that is all of them, and nothing is cut.
pub(crate) fn trim_kept(last_loud: usize, frames: usize, rate: u32) -> Option<usize> {
    let kept = (last_loud + 1 + count(0.0, rate)).min(frames);
    (kept < frames).then_some(kept)
}

/// Frame `frame`'s sample after the last loud one, faded by the raised cosine to zero at the
/// last kept frame, `kept − 1`.
pub(crate) fn trim_fade(sample: f32, frame: usize, last_loud: usize, kept: usize) -> f32 {
    let span = (kept - 1 - last_loud) as f64;
    let share = (frame - last_loud) as f64 / span;
    let gain = if share >= 1.0 {
        0.0
    } else {
        0.5 * (1.0 + libm::cos(PI * share))
    };
    (f64::from(sample) * gain) as f32
}

/// Renders the whole of `sound`'s slot `slot` at `rate` Hz and brings it to the loudness `mix` asks
/// for: a pure function of the sound, the rate, the slot, and the mix's numbers.
pub fn render(sound: &Sound, rate: u32, slot: u32, mix: &Loudness) -> Result<Rendering, Error> {
    render_voice(voice_for(sound, rate, slot, mix, None)?, sound, rate, mix)
}

/// [`render`], muffled at `corner` Hz ([`Voice::muffled`]): a sound heard through a wall or
/// round a corner, brought to the mix's loudness as every rendering is.
pub fn render_muffled(
    sound: &Sound,
    rate: u32,
    slot: u32,
    mix: &Loudness,
    corner: f64,
) -> Result<Rendering, Error> {
    render_voice(
        voice_for(sound, rate, slot, mix, Some(corner))?,
        sound,
        rate,
        mix,
    )
}

/// Renders the whole of `sound`'s slot `slot` at `rate` Hz **without making it equal**: the
/// samples as its layers made them, multiplied by the sound's `gain` (decibels) and nothing
/// else: no loudness measured ([`Measured::Unmeasured`]), no peak ceiling, no trim of a spaced
/// sound's end, and no LFE feed (its corner is the mix's: [`Voice::fed`] gives one). For a
/// caller that levels its sounds itself.
pub fn render_unlevelled(sound: &Sound, rate: u32, slot: u32) -> Result<Rendering, Error> {
    let mut voice = Voice::slot(sound, rate, slot)?;
    let mut samples = vec![0.0; planar_len(&voice)];
    voice.fill(&mut samples, 0, voice.samples());
    let scale = libm::pow(10.0, sound.gain / 20.0);
    for sample in &mut samples {
        *sample = loudness::scaled(*sample, scale);
    }
    Ok(Rendering {
        samples,
        channels: voice.channels(),
        feed: false,
        loudness: Measured::Unmeasured,
        scale,
    })
}

fn render_voice(
    mut voice: Voice,
    sound: &Sound,
    rate: u32,
    mix: &Loudness,
) -> Result<Rendering, Error> {
    let mut samples = vec![0.0; planar_len(&voice)];
    voice.fill(&mut samples, 0, voice.samples());
    Ok(finish(&voice, samples, sound, rate, mix))
}

/// The voice [`render`] runs for `sound`'s slot `slot`, with the mix's feed and, when given, the
/// muffle's corner: the mix's numbers and the sound checked first.
pub(crate) fn voice_for(
    sound: &Sound,
    rate: u32,
    slot: u32,
    mix: &Loudness,
    muffle: Option<f64>,
) -> Result<Voice, Error> {
    mix.validate()?;
    let voice = Voice::slot(sound, rate, slot)?.fed(mix.crossover)?;
    match muffle {
        Some(corner) => voice.muffled(corner),
        None => Ok(voice),
    }
}

/// How many samples a planar rendering of `voice` holds: every plane's frames.
pub(crate) fn planar_len(voice: &Voice) -> usize {
    voice.samples() * (voice.channels() + usize::from(voice.has_feed()))
}

impl Voice {
    /// Renders frames `from` to `from + count` of the voice into `samples`, a planar buffer of
    /// [`planar_len`] (each plane's frames in turn). Called with consecutive spans, from 0, it
    /// fills what one call over the whole would: any cut into blocks gives the same samples.
    pub(crate) fn fill(&mut self, samples: &mut [f32], from: usize, count: usize) {
        let (frames, channels, feed) = (self.samples(), self.channels(), self.has_feed());
        let (ears, low) = samples.split_at_mut(frames * channels);
        let (left, right) = ears.split_at_mut(frames);
        let span = from..from + count;
        let right = (channels == 2).then(|| &mut right[span.clone()]);
        let low = feed.then(|| &mut low[span.clone()]);
        self.render_planes(&mut left[span], right, low);
    }
}

/// The end of [`render`], after its voice filled `samples`: the rendering brought to the mix's
/// loudness, and a spaced sound's silent end cut.
pub(crate) fn finish(
    voice: &Voice,
    mut samples: Vec<f32>,
    sound: &Sound,
    rate: u32,
    mix: &Loudness,
) -> Rendering {
    let (channels, feed) = (voice.channels(), voice.has_feed());
    let levelled = if channels == 1 && !feed {
        loudness::level(&mut samples, rate, voice.seconds(), sound.gain, mix)
    } else {
        loudness::level_planes(
            &mut samples,
            channels,
            feed,
            rate,
            voice.seconds(),
            sound.gain,
            mix,
        )
    };
    let mut rendering = Rendering {
        samples,
        channels,
        feed,
        loudness: Measured::of(levelled.loudness),
        scale: levelled.scale,
    };
    if sound.spaced() && levelled.loudness.is_some() {
        rendering.trim(rate, mix.trim);
    }
    rendering
}
