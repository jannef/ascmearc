//! The host thread's half of an output: a frame's [`Audio`] turned into the mixer's
//! [`Command`]s. It runs where allocating and freeing are allowed, and does the work the
//! callback is spared: it reads a buffer's every sample once, gives each buffer a slot of the
//! mixer's table (so the callback finds it by index), turns seconds into frames, and frees the
//! memory the mixer gives back.
//!
//! An output owns the queue between the two threads; the feed is handed a `send` that puts a
//! command on it or gives the command back when the queue is full. What must arrive (the
//! numbers, the levels, buffers, forgets, a stop) then waits here, in order, for the next
//! frame. A play does not wait: a late sound is dropped, never played late (§2.5), and a play
//! is also dropped while anything before it is still waiting, since its buffer may be.

use super::mix::{Command, DELAY_MAX, Garbage, Play, SLOTS};
use super::ramp::frames;
use crate::frontend::{Audio, BUSES};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// What the feed refused, since it was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refused {
    /// Buffers: empty, holding a sample that is not finite, or more than the table has slots.
    pub buffers: u32,
    /// Plays: of a buffer not held, with a delay that is no time, or behind a full queue.
    pub plays: u32,
}

/// The feed of one mixer: made with it, dropped with it.
#[derive(Debug)]
pub struct Feed {
    rate: u32,
    /// The slot each buffer the client knows is in.
    slots: BTreeMap<u32, u16>,
    /// The slots no buffer is in, the lowest last.
    free: Vec<u16>,
    /// Slots forgotten whose memory the mixer still holds.
    leaving: BTreeSet<u16>,
    /// Commands the queue had no room for, oldest first.
    waiting: VecDeque<Command>,
    /// The levels and the hush the mixer was last sent.
    levels: Option<(f32, [f32; BUSES])>,
    hushed: bool,
    refused: Refused,
}

impl Feed {
    /// The feed of a new mixer at `rate` Hz ([`Mixer::rate`](super::Mixer::rate)).
    pub fn new(rate: u32) -> Feed {
        Feed {
            rate,
            slots: BTreeMap::new(),
            free: (0..SLOTS as u16).rev().collect(),
            leaving: BTreeSet::new(),
            waiting: VecDeque::new(),
            levels: None,
            hushed: false,
            refused: Refused::default(),
        }
    }

    pub fn refused(&self) -> Refused {
        self.refused
    }

    /// How many commands are waiting for room in the queue.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// Sends a frame's sound on. `focused` is whether the host's window has the focus;
    /// `send` puts a command on the queue to the mixer, or returns it if the queue is full.
    pub fn frame(
        &mut self,
        audio: Audio,
        focused: bool,
        mut send: impl FnMut(Command) -> Result<(), Command>,
    ) {
        if let Some(mix) = audio.mix {
            self.waiting.push_back(Command::Mix(mix));
        }
        let levels = (audio.params.master, audio.params.buses);
        // By the bits: a level that is no number is sent once, for the mixer to refuse.
        let same = self.levels.is_some_and(|sent| {
            sent.0.to_bits() == levels.0.to_bits()
                && sent.1.map(f32::to_bits) == levels.1.map(f32::to_bits)
        });
        if !same {
            self.levels = Some(levels);
            let (master, buses) = levels;
            self.waiting.push_back(Command::Levels { master, buses });
        }
        let hushed = audio.params.mute_unfocused && !focused;
        if hushed != self.hushed {
            self.hushed = hushed;
            self.waiting.push_back(Command::Hush(hushed));
        }
        for id in audio.forget {
            self.forget(id);
        }
        for buffer in audio.buffers {
            let sound = !buffer.samples.is_empty();
            if !sound || buffer.samples.iter().any(|sample| !sample.is_finite()) {
                self.refused.buffers += 1;
                continue;
            }
            // The same id again replaces the buffer: the old one's slot stays the old one's
            // until its last play has ended.
            self.forget(buffer.id);
            let Some(slot) = self.free.pop() else {
                self.refused.buffers += 1;
                continue;
            };
            self.slots.insert(buffer.id, slot);
            self.waiting.push_back(Command::Buffer {
                slot,
                samples: buffer.samples.into_boxed_slice(),
            });
        }
        if audio.stop {
            self.waiting.push_back(Command::Stop);
        }

        while let Some(command) = self.waiting.pop_front() {
            if let Err(command) = send(command) {
                self.waiting.push_front(command);
                break;
            }
        }

        let mut room = self.waiting.is_empty();
        for play in audio.plays {
            let delay = play.delay;
            let slot = self.slots.get(&play.buffer).copied();
            let (Some(slot), true, true) = (slot, room, (0.0..=DELAY_MAX).contains(&delay)) else {
                self.refused.plays += 1;
                continue;
            };
            let play = Command::Play(Play {
                slot,
                delay: frames(delay, self.rate),
                gain: play.gain,
                pan: play.pan,
                bus: play.bus,
                priority: play.priority,
                group: play.group,
                instances: play.instances,
                duck: play.duck,
            });
            if send(play).is_err() {
                self.refused.plays += 1;
                room = false;
            }
        }
    }

    /// Takes back what the mixer is done with ([`Mixer::garbage`](super::Mixer::garbage), and
    /// a buffer [`Mixer::command`](super::Mixer::command) did not take), and frees it: here,
    /// on the host's thread.
    pub fn garbage(&mut self, garbage: Garbage) {
        if self.leaving.remove(&garbage.slot) {
            self.free.push(garbage.slot);
        } else {
            // The mixer did not take a buffer this feed sent: its slot was not empty, which
            // this feed never arranges. Nothing plays from a slot it cannot account for.
            self.slots.retain(|_, slot| *slot != garbage.slot);
        }
    }

    fn forget(&mut self, id: u32) {
        if let Some(slot) = self.slots.remove(&id) {
            self.leaving.insert(slot);
            self.waiting.push_back(Command::Forget { slot });
        }
    }
}
