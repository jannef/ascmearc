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
//! ring says the audio side's end is gone.

use super::mix::{Command, Garbage, Mixer, Supply};
use rtrb::{Consumer, Producer};
use std::sync::Arc;

/// A buffer as the desktop holds it: by reference, the set-up thread keeping the other.
pub type Samples = Arc<[f32]>;

/// The callback's state.
#[derive(Debug)]
pub struct Callback {
    mixer: Mixer<Samples>,
    commands: Consumer<Command>,
    supplies: Consumer<Supply<Samples>>,
    garbage: Producer<Garbage<Samples>>,
    misses: Producer<u32>,
    /// What [`Callback::fill`] produced last, in `f32` frames, for a device of another sample
    /// format: made with the callback, never grown.
    scratch: Box<[f32]>,
}

impl Callback {
    /// The state for `mixer` and the audio thread's ends of the rings; `scratch` frames of
    /// working memory for [`Callback::fill_with`].
    pub fn new(
        mixer: Mixer<Samples>,
        commands: Consumer<Command>,
        supplies: Consumer<Supply<Samples>>,
        garbage: Producer<Garbage<Samples>>,
        misses: Producer<u32>,
        scratch: usize,
    ) -> Callback {
        let channels = mixer.channels();
        Callback {
            mixer,
            commands,
            supplies,
            garbage,
            misses,
            scratch: vec![0.0; scratch.max(1) * channels].into_boxed_slice(),
        }
    }

    pub fn mixer(&self) -> &Mixer<Samples> {
        &self.mixer
    }

    /// Takes what the rings hold, then mixes `out`'s frames (interleaved, the device's
    /// channels): one block.
    pub fn fill(&mut self, out: &mut [f32]) {
        self.take();
        self.mixer.process(out);
        self.give();
    }

    /// [`Callback::fill`] for a device of another sample format: the block is mixed in `f32`
    /// in pieces of the scratch's size, and each sample written by `put`.
    pub fn fill_with<T>(&mut self, out: &mut [T], put: impl Fn(f32) -> T) {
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
    }

    /// The buffers first, then the commands, so that a play whose buffer came in the same
    /// block finds it.
    fn take(&mut self) {
        // Only while the mixer has room to keep one it would refuse: then it never gives one
        // back, and nothing need be held here.
        while self.mixer.can_supply() {
            let Ok(supply) = self.supplies.pop() else {
                break;
            };
            if let Err(back) = self.mixer.supply(supply) {
                // Cannot happen by `can_supply`; the reference goes, which frees nothing.
                drop(back);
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
}

impl Drop for Callback {
    fn drop(&mut self) {
        // What the rings still held for it, first (a refused buffer comes back with the rest).
        while let Ok(command) = self.commands.pop() {
            self.mixer.command(command);
        }
        while let Some(item) = self.mixer.let_go() {
            if let Err(rtrb::PushError::Full(item)) = self.garbage.push(item) {
                drop(item);
            }
        }
        // Buffers handed over and never taken stay in the supply ring, which the set-up thread
        // empties once this end is gone.
    }
}
