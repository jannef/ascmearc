//! The callback's state (docs/design/audio.md §2.3, §2.6): the mixer and its ends of the four
//! rings, owned by the system's audio thread for as long as the device is open. Each block it
//! takes what the rings hold, mixes, and hands back what it let go of. It allocates nothing,
//! frees nothing, locks nothing, and logs nothing (`tests/audio_output.rs` runs it under
//! `assert_no_alloc` on a fake device).
//!
//! **Its `Drop` is the door everything leaves by when the device closes**: it lets the mixer go
//! of what it holds, one item at a time, onto the garbage ring, on whatever thread the system
//! drops it. By the ring's size everything fits; if something did not, a buffer's reference
//! is simply dropped, which frees nothing, since the set-up thread keeps its own until the
//! ring says the audio side's end is gone, and a stream is forgotten, never freed there.
//!
//! **A panic in the mixer stays here** (#3242): it is caught in the block, which is silence, as
//! is every block after it; the mixer is asked nothing more, and [`Callback::lost`] tells the
//! set-up thread, which ends the sound for the run. Uncaught, it would end the system's audio
//! thread (Linux, Windows) or, through CoreAudio's C frame, abort the process (macOS). Its
//! `Drop` then hands nothing back: the mixer's state is not to be trusted, and what it holds is
//! dropped with it.

use super::mix::{Command, Garbage, Mixer, Supply};
use super::slots::Left;
use crate::frontend::Stream;
use rtrb::{Consumer, Producer};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A buffer as the desktop holds it: by reference, the set-up thread keeping the other.
pub type Samples = Arc<[f32]>;

/// A stream as the desktop holds it: boxed, made and freed by the set-up thread.
pub type Streamed = Box<dyn Stream>;

/// The callback's state.
#[derive(Debug)]
pub struct Callback {
    mixer: Mixer<Samples, Streamed>,
    commands: Consumer<Command>,
    supplies: Consumer<Supply<Samples, Streamed>>,
    /// A supply the mixer gave back (a start waiting for a place in its slot): offered again
    /// first, before anything behind it in the ring.
    waiting: Option<Supply<Samples, Streamed>>,
    garbage: Producer<Garbage<Samples, Streamed>>,
    misses: Producer<u32>,
    /// What [`Callback::fill`] produced last, in `f32` frames, for a device of another sample
    /// format: made with the callback, never grown.
    scratch: Box<[f32]>,
    /// The mixer panicked: shared with the set-up thread, which reads it at its wake.
    lost: Arc<AtomicBool>,
}

impl Callback {
    /// The state for `mixer` and the audio thread's ends of the rings; `scratch` frames of
    /// working memory for [`Callback::fill_with`].
    pub fn new(
        mixer: Mixer<Samples, Streamed>,
        commands: Consumer<Command>,
        supplies: Consumer<Supply<Samples, Streamed>>,
        garbage: Producer<Garbage<Samples, Streamed>>,
        misses: Producer<u32>,
        scratch: usize,
    ) -> Callback {
        let channels = mixer.channels();
        Callback {
            mixer,
            commands,
            supplies,
            waiting: None,
            garbage,
            misses,
            scratch: vec![0.0; scratch.max(1) * channels].into_boxed_slice(),
            lost: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Set once the mixer has panicked: for the set-up thread to read.
    pub fn lost(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.lost)
    }

    fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    pub fn mixer(&self) -> &Mixer<Samples, Streamed> {
        &self.mixer
    }

    /// Takes what the rings hold, then mixes `out`'s frames (interleaved, the device's
    /// channels): one block.
    pub fn fill(&mut self, out: &mut [f32]) {
        let mixed = !self.is_lost()
            && catch_unwind(AssertUnwindSafe(|| {
                self.take();
                self.mixer.process(out);
                self.give();
            }))
            .is_ok();
        if !mixed {
            self.lose();
            out.fill(0.0);
        }
    }

    /// [`Callback::fill`] for a device of another sample format: the block is mixed in `f32`
    /// in pieces of the scratch's size, and each sample written by `put`.
    pub fn fill_with<T>(&mut self, out: &mut [T], put: impl Fn(f32) -> T) {
        let mixed = !self.is_lost()
            && catch_unwind(AssertUnwindSafe(|| {
                self.take();
                let piece = self.scratch.len();
                for chunk in out.chunks_mut(piece) {
                    let scratch = &mut self.scratch[..chunk.len()];
                    self.mixer.process(scratch);
                    for (sample, &value) in chunk.iter_mut().zip(scratch.iter()) {
                        *sample = put(value);
                    }
                }
                self.give();
            }))
            .is_ok();
        if !mixed {
            self.lose();
            for sample in out {
                *sample = put(0.0);
            }
        }
    }

    /// The mixer panicked (or had): it is not asked again.
    fn lose(&self) {
        self.lost.store(true, Ordering::Relaxed);
    }

    /// The supplies first, then the commands, so that a play whose buffer came in the same
    /// block finds it.
    fn take(&mut self) {
        // Only while the mixer has room to keep one it would refuse. What it gives back (a
        // start whose slot has no free place yet) waits here and is offered first next time,
        // so nothing behind it in the ring overtakes it.
        while self.mixer.can_supply() {
            let supply = match self.waiting.take() {
                Some(supply) => supply,
                None => match self.supplies.pop() {
                    Ok(supply) => supply,
                    Err(_) => break,
                },
            };
            if let Err(back) = self.mixer.supply(supply) {
                self.waiting = Some(back);
                break;
            }
        }
        while let Ok(command) = self.commands.pop() {
            self.mixer.command(command);
        }
    }

    fn give(&mut self) {
        let garbage = &mut self.garbage;
        self.mixer.garbage(|item| {
            garbage
                .push(item)
                .map_err(|rtrb::PushError::Full(item)| item)
        });
        let misses = &mut self.misses;
        self.mixer.misses(|number| misses.push(number).is_ok());
    }

    /// Onto the garbage ring. With no room (the ring's size says it cannot happen) a buffer's
    /// reference is dropped, which frees nothing, and a stream is forgotten, never freed here.
    fn throw(&mut self, item: Garbage<Samples, Streamed>) {
        match self.garbage.push(item) {
            Err(rtrb::PushError::Full(stream @ Garbage::Stream { .. })) => std::mem::forget(stream),
            Err(rtrb::PushError::Full(buffer)) => drop(buffer),
            Ok(()) => {}
        }
    }
}

impl Drop for Callback {
    fn drop(&mut self) {
        if self.is_lost() {
            return;
        }
        // What the rings still held for it, first (a refused buffer comes back with the rest).
        while let Ok(command) = self.commands.pop() {
            self.mixer.command(command);
        }
        // A supply that was waiting was never taken: it goes back with its name.
        match self.waiting.take() {
            Some(Supply::Start {
                slot,
                serial,
                stream,
                ..
            }) => self.throw(Garbage::Stream {
                slot,
                serial,
                left: Left::Refused,
                stream,
            }),
            Some(Supply::Buffer {
                number, samples, ..
            }) => self.throw(Garbage::Refused { number, samples }),
            _ => {}
        }
        while let Some(item) = self.mixer.let_go() {
            self.throw(item);
        }
        // Buffers and streams handed over and never taken stay in the supply ring, which the
        // set-up thread empties once this end is gone.
    }
}
