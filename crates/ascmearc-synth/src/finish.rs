//! The end of [`render`](crate::render) in steps (docs/design/audio.md §2.3, §2.4): a filled
//! buffer measured, brought to the mix's loudness, and a spaced sound's silent end cut (§4.6,
//! §4.9), a block of frames a step, so that the set-up thread can take a message between two.
//!
//! **The same bits as `render`**, which does each stage over the whole buffer at once and stays
//! the definition: [`Finish`] is held to it for every built-in sound at every rate
//! (`crates/ascmearc-core/src/content/sound/finish_tests.rs`) and for generated sounds
//! (`proptests.rs`). The stages, each [`BLOCK`] frames a step:
//!
//! 1. **Measure**: the loudest window (a running measure, which keeps no running sums but runs a
//!    second weighting a window behind) and the peak, over what a listener with no subwoofer
//!    hears (each ear with the feed added).
//! 2. **Scale**: every plane multiplied by the scale (or zeroed, for silence); for a spaced
//!    sound, the peak of the result kept, for the trim.
//! 3. **Find** (a spaced sound): each plane read from its end for the last sample over the
//!    trim's floor.
//! 4. **Cut**: the kept frames of each plane moved down to their place in the shorter buffer,
//!    in place (a plane's new place is never after its old one), the last 5 ms faded, and the
//!    buffer shortened.
//!
//! A step allocates nothing: the buffer is the one it was given, cut in place (its capacity
//! is kept).
//!
//! [`InSteps`] is the whole of [`render`](crate::render) (or
//! [`render_muffled`](crate::render_muffled)) in such steps: the voice made, its frames filled a
//! block a step, and then its finish's steps. It is what a set-up thread's maker runs.

use crate::check::Error;
use crate::loudness::{self, Loudness, Momentary};
use crate::sound::Sound;
use crate::voice::{self, Rendering, Voice};

/// The most frames one step works on, in every plane: the maker's block (§2.4).
pub const BLOCK: usize = 4096;

/// A filled buffer being finished: see the module's notes.
#[derive(Clone, Debug)]
pub struct Finish {
    samples: Vec<f32>,
    channels: usize,
    feed: bool,
    frames: usize,
    rate: u32,
    gain: f64,
    spaced: bool,
    mix: Loudness,
    loudness: Option<f64>,
    scale: f64,
    /// The loudest window, measured in the first stage.
    meter: Momentary,
    stage: Stage,
}

#[derive(Clone, Debug)]
enum Stage {
    /// The loudest window and the peak of what is heard.
    Measure { peak: f64 },
    /// Every sample before `at` is scaled; `peak` is theirs, after.
    Scale { at: usize, peak: f64 },
    /// Plane `plane` is read back from frame `at`; `loud` is the last frame over `floor` in
    /// the planes before.
    Find {
        floor: f64,
        plane: usize,
        at: usize,
        loud: Option<usize>,
    },
    /// The first `at` samples of the cut buffer are in place.
    Cut {
        last_loud: usize,
        kept: usize,
        at: usize,
    },
    /// The rendering has been handed over.
    Done,
}

impl Finish {
    /// Begins the finish of `samples`, the planar buffer `voice` filled (each plane's frames in
    /// turn: [`Voice::render_planes`]'s planes, all of [`Voice::samples`] frames) for `sound` at
    /// `rate`, with the mix's numbers (checked when the voice was made).
    ///
    /// # Panics
    ///
    /// If `samples` is not every plane's frames.
    pub fn new(
        voice: &Voice,
        samples: Vec<f32>,
        sound: &Sound,
        rate: u32,
        mix: &Loudness,
    ) -> Finish {
        Finish::of(voice, samples, (sound.gain, sound.spaced()), rate, mix)
    }

    /// [`Finish::new`] with the two numbers it reads of the sound: its `gain`, and whether it
    /// is [`Sound::spaced`].
    fn of(
        voice: &Voice,
        samples: Vec<f32>,
        (gain, spaced): (f64, bool),
        rate: u32,
        mix: &Loudness,
    ) -> Finish {
        let (channels, feed, frames) = (voice.channels(), voice.has_feed(), voice.samples());
        assert_eq!(
            samples.len(),
            frames * (channels + usize::from(feed)),
            "a buffer of every plane's frames"
        );
        let window = mix.window_for(voice.seconds());
        Finish {
            samples,
            channels,
            feed,
            frames,
            rate,
            gain,
            spaced,
            mix: *mix,
            loudness: None,
            scale: 0.0,
            meter: Momentary::new(channels, frames, rate, window),
            stage: Stage::Measure { peak: 0.0 },
        }
    }

    /// The next step, of at most [`BLOCK`] frames: `None` while there are more, then the
    /// rendering, the same as [`render`](crate::render)'s.
    ///
    /// # Panics
    ///
    /// If called again after it has given the rendering.
    pub fn step(&mut self) -> Option<Rendering> {
        let planes = self.channels + usize::from(self.feed);
        match &mut self.stage {
            Stage::Measure { peak } => {
                let meter = &mut self.meter;
                let (samples, frames, channels) = (&self.samples, self.frames, self.channels);
                let feed = self.feed.then_some(channels * frames);
                let heard = |channel: usize, frame: usize| {
                    let sample = samples[channel * frames + frame];
                    match feed {
                        Some(low) => loudness::fold(sample, samples[low + frame]),
                        None => sample,
                    }
                };
                let from = meter.measured();
                let count = BLOCK.min(frames - from);
                meter.measure(count, heard);
                for frame in from..from + count {
                    for channel in 0..channels {
                        *peak = peak.max(f64::from(heard(channel, frame)).abs());
                    }
                }
                if meter.measured() == frames {
                    self.loudness = meter.loudness();
                    if let Some(loudness) = self.loudness {
                        self.scale = loudness::scale_for(loudness, *peak, self.gain, &self.mix);
                    }
                    self.stage = Stage::Scale { at: 0, peak: 0.0 };
                }
            }
            Stage::Scale { at, peak } => {
                let end = (*at + BLOCK * planes).min(self.samples.len());
                for sample in &mut self.samples[*at..end] {
                    *sample = match self.loudness {
                        Some(_) => loudness::scaled(*sample, self.scale),
                        None => 0.0,
                    };
                    *peak = peak.max(f64::from(*sample).abs());
                }
                *at = end;
                if end == self.samples.len() {
                    self.stage = if self.spaced && self.loudness.is_some() {
                        Stage::Find {
                            floor: voice::trim_floor(*peak, self.mix.trim),
                            plane: 0,
                            at: self.frames,
                            loud: None,
                        }
                    } else {
                        Stage::Done
                    };
                }
            }
            Stage::Find {
                floor,
                plane,
                at,
                loud,
            } => {
                // Frames up to the last loud one already found cannot raise it.
                let after = loud.map_or(0, |loud| loud + 1);
                let from = at.saturating_sub(BLOCK).max(after);
                let source = &self.samples[*plane * self.frames..(*plane + 1) * self.frames];
                let found = source[from..*at]
                    .iter()
                    .rposition(|&sample| f64::from(sample).abs() > *floor);
                *at = from;
                if let Some(offset) = found {
                    *loud = Some(from + offset);
                }
                if found.is_some() || *at == after {
                    *plane += 1;
                    *at = self.frames;
                }
                if *plane == planes {
                    let kept = loud
                        .and_then(|last_loud| voice::trim_kept(last_loud, self.frames, self.rate));
                    self.stage = match (*loud, kept) {
                        (Some(last_loud), Some(kept)) => Stage::Cut {
                            last_loud,
                            kept,
                            at: 0,
                        },
                        _ => Stage::Done,
                    };
                }
            }
            Stage::Cut {
                last_loud,
                kept,
                at,
            } => {
                let (last_loud, kept) = (*last_loud, *kept);
                let end = (*at + BLOCK * planes).min(kept * planes);
                for index in *at..end {
                    let (plane, frame) = (index / kept, index % kept);
                    // The source is never before `index`, and nothing after `index` has been
                    // written yet: what is read is still the scaled sample.
                    let sample = self.samples[plane * self.frames + frame];
                    self.samples[index] = if frame <= last_loud {
                        sample
                    } else {
                        voice::trim_fade(sample, frame, last_loud, kept)
                    };
                }
                *at = end;
                if end == kept * planes {
                    self.samples.truncate(end);
                    self.stage = Stage::Done;
                }
            }
            Stage::Done => panic!("the finish has given its rendering"),
        }
        if !matches!(self.stage, Stage::Done) {
            return None;
        }
        Some(Rendering {
            samples: std::mem::take(&mut self.samples),
            channels: self.channels,
            feed: self.feed,
            loudness: voice::Measured::of(self.loudness),
            scale: self.scale,
        })
    }
}

/// A slot of a sound rendered in steps of at most [`BLOCK`] frames: the same bits as
/// [`render`](crate::render), or as [`render_muffled`](crate::render_muffled) when it is given
/// a muffle's corner. Its frames are filled a block a step, and then its [`Finish`] takes its
/// own steps. Making it allocates the buffer; a step allocates nothing.
#[derive(Debug)]
pub struct InSteps {
    voice: Voice,
    samples: Vec<f32>,
    made: usize,
    /// The sound's `gain`, and whether it is spaced: what its finish reads of it.
    sound: (f64, bool),
    rate: u32,
    mix: Loudness,
    finish: Option<Finish>,
}

impl InSteps {
    /// Begins slot `slot` of `sound` at `rate` Hz with the mix's numbers, muffled at `muffle`
    /// Hz when given: the sound, the rate, the slot, the mix's numbers, and the muffle checked
    /// first, as [`render`](crate::render) checks them.
    pub fn new(
        sound: &Sound,
        rate: u32,
        slot: u32,
        mix: &Loudness,
        muffle: Option<f64>,
    ) -> Result<InSteps, Error> {
        let voice = voice::voice_for(sound, rate, slot, mix, muffle)?;
        Ok(InSteps {
            samples: vec![0.0; voice::planar_len(&voice)],
            voice,
            made: 0,
            sound: (sound.gain, sound.spaced()),
            rate,
            mix: *mix,
            finish: None,
        })
    }

    /// The next step: [`BLOCK`] frames filled, then the finish's steps of [`BLOCK`] frames each
    /// ([`Finish::step`]). `None` while there are more, then the rendering.
    ///
    /// # Panics
    ///
    /// If called again after it has given the rendering.
    pub fn step(&mut self) -> Option<Rendering> {
        let frames = self.voice.samples();
        if self.made < frames {
            let count = BLOCK.min(frames - self.made);
            self.voice.fill(&mut self.samples, self.made, count);
            self.made += count;
            return None;
        }
        let finish = match &mut self.finish {
            Some(finish) => finish,
            None => {
                let samples = std::mem::take(&mut self.samples);
                let finish = Finish::of(&self.voice, samples, self.sound, self.rate, &self.mix);
                self.finish.insert(finish)
            }
        };
        finish.step()
    }
}
