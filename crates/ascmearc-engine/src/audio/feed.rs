//! The host's half of an output: a frame's [`Audio`] forwarded to the mixer as [`Command`]s,
//! the plain values they are (docs/design/audio.md §2.3). It reads no sample, holds no buffer,
//! frees nothing, and does not know the rate: the mixer turns seconds into frames. It is all
//! the game's thread does for a sound.
//!
//! The levels, the hush, and the speakers are sent when they change, and the mixer's numbers
//! and a stop when they come; what must arrive and finds the ring full is sent at the next
//! frame, in the same order. A play does not wait: one that finds the ring full, or anything
//! before it still waiting, is dropped, since a late sound is never played late (§2.5).
//!
//! The frame's [`SoundSet`](crate::frontend::SoundSet) is not the feed's: the host moves it to
//! the set-up thread's channel, where the buffers are made.

use super::mix::Command;
use crate::frontend::{Audio, BUSES, MixParams, Speakers};

/// The feed of one mixer: made with it, dropped with it.
#[derive(Debug, Default)]
pub struct Feed {
    /// Numbers that came and are not yet sent.
    mix: Option<MixParams>,
    /// What the mixer was last sent (a new mixer is not hushed, and guesses its speakers).
    levels: Option<(f32, [f32; BUSES])>,
    hushed: bool,
    speakers: Speakers,
    /// A stop that came and is not yet sent.
    stop: bool,
    dropped: u32,
}

impl Feed {
    pub fn new() -> Feed {
        Feed::default()
    }

    /// Plays dropped because the ring was full, since it was made.
    pub fn dropped(&self) -> u32 {
        self.dropped
    }

    /// Sends a frame's sound on. `focused` is whether the host's window has the focus; `send`
    /// puts a command on the ring to the mixer and says whether there was room.
    pub fn frame(&mut self, audio: &Audio, focused: bool, mut send: impl FnMut(Command) -> bool) {
        if audio.mix.is_some() {
            self.mix = audio.mix;
        }
        self.stop |= audio.stop;
        let params = audio.params;
        let levels = (params.master, params.buses);
        let hushed = params.mute_unfocused && !focused;

        // In order, each only if everything before it went.
        let mut open = true;
        if let Some(mix) = self.mix {
            open = send(Command::Mix(mix));
            if open {
                self.mix = None;
            }
        }
        // By the bits: a level that is no number is sent once, for the mixer to refuse.
        let bits =
            |(master, buses): (f32, [f32; BUSES])| (master.to_bits(), buses.map(f32::to_bits));
        if open && self.levels.map(bits) != Some(bits(levels)) {
            let (master, buses) = levels;
            open = send(Command::Levels { master, buses });
            if open {
                self.levels = Some(levels);
            }
        }
        if open && self.hushed != hushed {
            open = send(Command::Hush(hushed));
            if open {
                self.hushed = hushed;
            }
        }
        if open && self.speakers != params.speakers {
            open = send(Command::Speakers(params.speakers));
            if open {
                self.speakers = params.speakers;
            }
        }
        if open && self.stop {
            open = send(Command::Stop);
            if open {
                self.stop = false;
            }
        }
        for &play in &audio.plays {
            open = open && send(Command::Play(play));
            if !open {
                self.dropped = self.dropped.wrapping_add(1);
            }
        }
    }
}
