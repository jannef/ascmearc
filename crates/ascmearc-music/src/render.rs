//! The offline rendering (design §10.6): the timed score built and the **real** cursor and
//! player run on one thread, with the block sizes given. It is what `cargo xtask music --wav`
//! writes, what every golden hash holds, and what the block property varies: there is no
//! second implementation of playback for a test to disagree with.
//!
//! It is the stream's output: no slot gain, no bus, no master, no limiter.

use crate::Error;
use crate::stream::MusicStream;
use crate::timed::{Quality, Timed};

/// `packed` played on a device at `rate` Hz at `quality` for `frames` frames, or to its end if it ends
/// first, in blocks of the sizes in `blocks` taken in turn (one of 512 frames when there are
/// none; sizes of 0 are skipped): stereo, interleaved, at the device's rate.
pub fn render(
    packed: &[u8],
    (rate, quality): (u32, Quality),
    blocks: &[usize],
    frames: u64,
) -> Result<Vec<f32>, Error> {
    let timed = Timed::build(packed, rate, quality)?;
    let mut stream = MusicStream::new(timed)?;
    let sizes: Vec<usize> = match blocks
        .iter()
        .copied()
        .filter(|&b| b > 0)
        .collect::<Vec<_>>()
    {
        sizes if sizes.is_empty() => vec![512],
        sizes => sizes,
    };
    let total = usize::try_from(frames).map_err(|_| Error::new("too many frames"))?;
    let mut out = vec![0.0_f32; 2 * total];
    let mut done = 0;
    for &size in sizes.iter().cycle() {
        if done == total {
            break;
        }
        let end = (done + size).min(total);
        let more = stream.render(&mut out[2 * done..2 * end]);
        done = end;
        if !more {
            out.truncate(2 * done);
            break;
        }
    }
    Ok(out)
}
