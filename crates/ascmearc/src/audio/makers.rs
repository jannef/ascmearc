//! The makers the game gives the host (docs/design/audio.md §2.4): the synthesiser's
//! [`set::Maker`] behind the seam's [`BufferMaker`]. The host calls it on its set-up thread and
//! nowhere else; the game's thread never does.

use crate::frontend::{Buffer, BufferMaker, Step};
use ascmearc_synth::set;

/// The sound set's buffers, rendered by the synthesiser.
#[derive(Debug, Default)]
pub struct SetMaker(set::Maker);

impl BufferMaker for SetMaker {
    fn load(&mut self, bytes: &[u8]) -> Result<u32, String> {
        self.0.load(bytes)
    }

    fn begin(&mut self, buffer: u32, rate: u32) -> bool {
        self.0.begin(buffer, rate)
    }

    fn step(&mut self) -> Step<Buffer> {
        match self.0.step() {
            set::Step::More => Step::More,
            set::Step::Failed(why) => Step::Failed(why),
            set::Step::Done(rendering) => Step::Done(Buffer {
                channels: rendering.channels as u8,
                lfe: rendering.feed,
                samples: rendering.samples,
            }),
        }
    }
}
