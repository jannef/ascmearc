//! The mixer's stream slots (docs/design/music.md §11.3): music now, ambience later. A slot has
//! **two places**, so that a stream started in a slot that is in use fades in over the one it
//! replaces, which fades out over the same time, and then leaves. A place holds a stream, its
//! serial, its bus, its own gain (a [`Ramp`], straight and per sample: a fade of seconds), and
//! what it is doing.
//!
//! - **A third stream for a slot** (both places taken: one still fading under the current)
//!   sends the older over the steal fade at once and is not taken: it waits, first in its ring,
//!   until that place is free, a steal fade at the most.
//! - **A stream whose `render` says it has ended** leaves its place, as *ended*.
//! - **Nothing leaves without its name**: what is done goes back through the mixer's garbage
//!   door as `(slot, serial, how it left, the stream)`, and what the door cannot take stays,
//!   silent, and is offered again first.
//!
//! The streams are rendered here into a scratch made with the slots, a mixer's piece (at most
//! `BLOCK` frames) at a time, and added onto their buses' left and right, and the rear pair
//! of a stream with rears (a hall, #2452) onto the bus's rear plane; a stream has no feed for
//! a subwoofer. Nothing here allocates or frees.

use super::mix::{BLOCK, Scratch};
use super::ramp::Ramp;
use crate::frontend::Stream;

/// How many stream slots a mixer has.
pub const STREAMS: usize = 8;

/// How a stream left the mixer, given back with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// It was sounding when the mixer let go of everything (the device closed under it).
    Current,
    /// It had been replaced or stopped, and had faded out (or was fading, when the mixer let
    /// go of everything).
    Leaving,
    /// Its `render` said there was no more.
    Ended,
    /// The mixer did not take it: its slot or its bus does not exist, or a number of its start
    /// was not finite. It never sounded.
    Refused,
}

/// What a place's stream is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// The slot's current stream: the one its commands move.
    Playing,
    /// Fading out, to leave once its gain is 0.
    Leaving,
    /// Said it has no more: not asked again.
    Ended,
}

/// One place of a slot.
#[derive(Debug)]
struct Place<S> {
    stream: S,
    serial: u32,
    bus: u8,
    gain: Ramp,
    /// When it started, counted in starts: the older of two places is the lower.
    order: u64,
    state: State,
}

impl<S> Place<S> {
    /// Whether it is ready to leave.
    fn done(&self) -> bool {
        match self.state {
            State::Playing => false,
            State::Leaving => self.gain.steady() && self.gain.value() == 0.0,
            State::Ended => true,
        }
    }

    /// Sends it out over `frames` frames, or sooner if it is going already.
    fn leave(&mut self, frames: u32) {
        let going = self.state != State::Playing && self.gain.target() == 0.0;
        if going && self.gain.left() <= frames {
            return;
        }
        if self.state == State::Playing {
            self.state = State::Leaving;
        }
        self.gain.aim(0.0, frames);
    }
}

/// A stream started: the parts of the start the slots keep.
#[derive(Debug)]
pub(super) struct Start<S> {
    pub slot: usize,
    pub serial: u32,
    pub stream: S,
    pub bus: u8,
    pub gain: f32,
    /// In frames: the new one's fade in, and the old one's fade out.
    pub fade: u32,
}

/// The slots, with the scratch their streams are rendered into.
#[derive(Debug)]
pub(super) struct Slots<S> {
    places: [[Option<Place<S>>; 2]; STREAMS],
    /// Starts taken since the slots were made.
    started: u64,
    /// One piece of a stream's frames, interleaved: two samples a frame, or four with rears.
    frames: Box<[f32; 4 * BLOCK]>,
}

impl<S: Stream> Slots<S> {
    pub fn new() -> Slots<S> {
        Slots {
            places: [const { [None, None] }; STREAMS],
            started: 0,
            frames: Box::new([0.0; 4 * BLOCK]),
        }
    }

    /// How many places hold a stream: fading, ended, and waiting to leave ones too.
    pub fn held(&self) -> usize {
        self.places.iter().flatten().flatten().count()
    }

    /// Starts a stream in its slot, the slot's current one fading out over its fade; `Err`
    /// gives it back when both places are taken, after sending the older over `steal` frames.
    pub fn start(&mut self, start: Start<S>, steal: u32) -> Result<(), Start<S>> {
        let places = &mut self.places[start.slot];
        let Some(free) = places.iter().position(Option::is_none) else {
            if let Some(older) = places.iter_mut().flatten().min_by_key(|place| place.order) {
                older.leave(steal);
            }
            return Err(start);
        };
        for place in places.iter_mut().flatten() {
            if place.state == State::Playing {
                place.leave(start.fade);
            }
        }
        let mut gain = Ramp::at(0.0);
        gain.aim(start.gain, start.fade);
        places[free] = Some(Place {
            stream: start.stream,
            serial: start.serial,
            bus: start.bus,
            gain,
            order: self.started,
            state: State::Playing,
        });
        self.started += 1;
        Ok(())
    }

    /// The slot's current stream, if it has one.
    fn current(&mut self, slot: usize) -> Option<&mut Place<S>> {
        (self.places[slot].iter_mut().flatten()).find(|place| place.state == State::Playing)
    }

    /// The current stream's gain moves to `gain` over `frames`.
    pub fn gain(&mut self, slot: usize, gain: f32, frames: u32) {
        if let Some(place) = self.current(slot) {
            place.gain.aim(gain, frames);
        }
    }

    /// A control of the current stream.
    pub fn set(&mut self, slot: usize, control: u16, value: f32) {
        if let Some(place) = self.current(slot) {
            place.stream.set(control, value);
        }
    }

    /// The current stream fades out over `frames` and leaves.
    pub fn stop(&mut self, slot: usize, frames: u32) {
        if let Some(place) = self.current(slot) {
            place.leave(frames);
        }
    }

    /// Renders `count` frames (at most [`BLOCK`]) of every stream that sounds onto its bus.
    pub fn mix(&mut self, count: usize, scratch: &mut Scratch) {
        for place in self.places.iter_mut().flatten().flatten() {
            if place.done() {
                continue;
            }
            let rears = place.stream.rears();
            let frames = &mut self.frames[..if rears { 4 } else { 2 } * count];
            frames.fill(0.0);
            if !place.stream.render(frames) {
                place.state = State::Ended;
            }
            let [left, right, _, rear_left, rear_right] = scratch.bus(place.bus, count);
            if rears {
                for (frame, four) in frames.as_chunks::<4>().0.iter().enumerate() {
                    let gain = place.gain.advance();
                    left[frame] += four[0] * gain;
                    right[frame] += four[1] * gain;
                    rear_left[frame] += four[2] * gain;
                    rear_right[frame] += four[3] * gain;
                }
            } else {
                for (frame, pair) in frames.as_chunks::<2>().0.iter().enumerate() {
                    let gain = place.gain.advance();
                    left[frame] += pair[0] * gain;
                    right[frame] += pair[1] * gain;
                }
            }
        }
    }

    /// The next place ready to leave, as `(slot, place)`; with `all`, every place that holds a
    /// stream.
    pub fn next(&self, all: bool) -> Option<(usize, usize)> {
        (0..STREAMS)
            .flat_map(|slot| [(slot, 0), (slot, 1)])
            .find(|&(slot, index)| {
                self.places[slot][index]
                    .as_ref()
                    .is_some_and(|place| all || place.done())
            })
    }

    /// Takes the stream out of a place, with its name: `(serial, how it left, the stream)`.
    pub fn take(&mut self, slot: usize, index: usize) -> Option<(u32, Left, S)> {
        let place = self.places[slot][index].take()?;
        let left = match place.state {
            State::Playing => Left::Current,
            State::Leaving => Left::Leaving,
            State::Ended => Left::Ended,
        };
        Some((place.serial, left, place.stream))
    }

    /// Puts back a stream the garbage door could not take, as it was taken: silent, and ready
    /// to leave again.
    pub fn put_back(&mut self, slot: usize, index: usize, serial: u32, left: Left, stream: S) {
        self.places[slot][index] = Some(Place {
            stream,
            serial,
            bus: 0,
            gain: Ramp::at(0.0),
            order: 0,
            state: if left == Left::Ended {
                State::Ended
            } else {
                State::Leaving
            },
        });
    }
}
