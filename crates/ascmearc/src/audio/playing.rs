//! A piece sounding, as the seam's [`Stream`]: [`Playing`]. One that networks sing and play may be more than
//! the machine can do. Then, once no player is left to go ([`Scenes::overtaxed`]), the same piece on its
//! patches alone goes on from the same place, and the two cross over [`OVER`].

use crate::frontend::{Mark, Stream};
use ascmearc_music::scenes::{Make, Timed};
use ascmearc_music::{Reel, Scenes};
use ascmearc_sfx::music::CONTROLS;
use ascmearc_synth::Crew;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Seconds that the patches rise over, and the networks fall.
const OVER: f64 = 1.0;

/// See the module's documentation.
pub(super) struct Playing<C> {
    stream: Scenes<C>,
    /// The piece on its patches, and what makes its streams.
    relief: Option<(Reel, Make<C>)>,
    /// What fell behind, the frames that it has sounded on for, and its block.
    leaves: Option<(Scenes<C>, usize, Vec<f32>)>,
    /// Frames made; breaths lost that the log was not told of; and when it was told last.
    made: u64,
    lost: u64,
    told: Option<u64>,
    /// Where the frames are counted that the patches make in the networks' place, and whether they do.
    pub(super) instead: Option<(Arc<AtomicU64>, bool)>,
    /// What each control was last set to.
    controls: [Option<f32>; CONTROLS],
}

impl<C: Crew<Timed>> Playing<C> {
    pub(super) fn new(stream: Scenes<C>, relief: Option<(Reel, Make<C>)>) -> Self {
        Self {
            stream,
            relief,
            leaves: None,
            made: 0,
            lost: 0,
            told: None,
            instead: None,
            controls: [None; CONTROLS],
        }
    }

    /// The patches go on from here, if it is time for them; until then the scene that sounds is timed for them too.
    fn relieve(&mut self) {
        let Some((reel, _)) = &mut self.relief else {
            return;
        };
        let mark = self.stream.mark();
        if !self.stream.overtaxed() {
            // One that cannot be timed is not there to go on with.
            let _ = reel.step(mark.0);
            return;
        }
        let Some((reel, make)) = self.relief.take() else {
            return;
        };
        if let Ok(mut stream) = Scenes::new(reel, Some(mark), make) {
            for (control, value) in (0..).zip(self.controls) {
                if let Some(value) = value {
                    ascmearc_sfx::music::set_scenes(&mut stream, control, value);
                }
            }
            let old = std::mem::replace(&mut self.stream, stream);
            self.leaves = Some((old, 0, Vec::new()));
            (self.instead.iter_mut()).for_each(|(_, patched)| *patched = true);
        }
    }
}

impl<C: Crew<Timed> + Send> Stream for Playing<C> {
    fn rears(&self) -> bool {
        self.stream.rears()
    }

    fn ready(&mut self, frames: usize, hurry: bool) -> bool {
        self.stream.ready(frames, hurry)
    }

    fn late_work(&mut self) -> bool {
        self.stream.late_work()
    }

    fn news(&mut self) -> Option<String> {
        if let Some((players, ahead)) = self.stream.step() {
            let by = match players {
                0 => "nobody, and on its patches where it can".into(),
                1 => "one player a voice".into(),
                players => format!("{players} players a voice"),
            };
            return Some(format!(
                "the music goes on with {by}: {ahead:.2} s of it were made ahead"
            ));
        }
        self.lost += self.stream.lost();
        // A second's in one line.
        let timed = self.stream.now().timed();
        let second = u64::from(timed.rate() * timed.rate_divisor());
        if self.lost == 0 || self.told.is_some_and(|told| self.made < told + second) {
            return None;
        }
        self.told = Some(self.made);
        let lost = std::mem::take(&mut self.lost);
        Some(format!(
            "{lost} breath(s) of the music fell silent for want of time"
        ))
    }

    fn render(&mut self, out: &mut [f32]) -> bool {
        self.relieve();
        let more = self.stream.render(out);
        let timed = self.stream.now().timed();
        let over = OVER * f64::from(timed.rate() * timed.rate_divisor());
        let wide = if self.stream.rears() { 4 } else { 2 };
        let frames = (out.len() / wide) as u64;
        self.made += frames;
        if let Some((instead, true)) = &self.instead {
            instead.fetch_add(frames, Relaxed);
        }
        if let Some((old, gone, block)) = &mut self.leaves {
            block.resize(out.len(), 0.0);
            old.render(block);
            for (frame, old) in out.chunks_mut(wide).zip(block.chunks(wide)) {
                let share = (*gone as f64 / over).min(1.0) as f32;
                for (new, old) in frame.iter_mut().zip(old) {
                    *new = *new * share.sqrt() + old * (1.0 - share).sqrt();
                }
                *gone += 1;
            }
            if *gone as f64 >= over {
                self.leaves = None;
            }
        }
        more
    }

    fn set(&mut self, control: u16, value: f32) {
        if let Some(last) = self.controls.get_mut(usize::from(control)) {
            *last = Some(value);
        }
        ascmearc_sfx::music::set_scenes(&mut self.stream, control, value);
        if let Some((old, ..)) = &mut self.leaves {
            ascmearc_sfx::music::set_scenes(old, control, value);
        }
    }

    fn mark(&self) -> Mark {
        Mark(ascmearc_sfx::music::scene_words(self.stream.mark()))
    }
}
