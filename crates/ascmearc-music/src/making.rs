//! One breath on its way to its sound ([`Making`]), with all that it needs in it: whoever has it goes
//! on with it, on any thread, and it is the same samples. [`Hands`] are those a chorus gives its
//! breaths to; without any it makes them itself.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::time::Duration;

use crate::chorus::{Artists, artist_of};
use crate::sing::{Line, Performance, Rehearsal, Studio, Take};

/// How far a breath is.
#[derive(Debug)]
enum Stage {
    Rehearsed(Box<Rehearsal>),
    Made(Box<Take>),
    /// All of its sound is there; also of one that cannot be sung.
    Done,
}

/// A breath on its way.
#[derive(Debug)]
pub(crate) struct Making {
    artists: Arc<Artists>,
    name: String,
    /// Which of those who sing or play the voice.
    player: u16,
    line: Line,
    draws: usize,
    studio: Studio,
    stage: Stage,
    performance: Option<Performance>,
    /// Whether the performance is new, and nobody has kept it.
    fresh: bool,
    /// When its sound begins, in seconds from the breath's beginning, once that is known.
    pub(crate) first: Option<f32>,
    /// What was made of its sound since it was last taken out.
    sound: Vec<f32>,
    /// Samples taken out, and those of them that must be made once more.
    taken: usize,
    again: usize,
    /// Whether work on it broke off in the middle.
    pub(crate) broken: bool,
}

impl Making {
    /// Begins `line`, sung by that player of the artists of that name: performed as it was, or anew, the best of so many
    /// draws. `None` for one that cannot be sung.
    pub(crate) fn new(
        artists: &Arc<Artists>,
        (name, player): (&str, u16),
        line: Line,
        performed: Option<&Performance>,
        draws: usize,
    ) -> Option<Self> {
        let mut making = Self {
            artists: Arc::clone(artists),
            name: name.into(),
            player,
            studio: Studio::new(artist_of(artists, name, player)?),
            line,
            draws,
            stage: Stage::Done,
            performance: performed.cloned(),
            fresh: false,
            first: None,
            sound: Vec::new(),
            taken: 0,
            again: 0,
            broken: false,
        };
        making.begin()?;
        Some(making)
    }

    /// Begins its take if there is a performance, or else its rehearsal.
    fn begin(&mut self) -> Option<()> {
        let artist = artist_of(&self.artists, &self.name, self.player)?;
        self.stage = Stage::Done;
        self.stage = match &self.performance {
            Some(performance) => {
                let take = Take::new(artist, &self.line, performance)?;
                self.first = Some(take.first());
                Stage::Made(Box::new(take))
            }
            None => {
                let rehearsal = Rehearsal::new(artist, &self.line, self.draws)?;
                Stage::Rehearsed(Box::new(rehearsal))
            }
        };
        Some(())
    }

    /// Mends one that broke off: from the beginning, up to where it was.
    pub(crate) fn mend(&mut self) {
        self.sound.clear();
        self.again = self.taken;
        if let Some(artist) = artist_of(&self.artists, &self.name, self.player) {
            self.studio = Studio::new(artist);
        }
        let _ = self.begin();
    }

    /// Lays what was made of its sound behind `sound`.
    pub(crate) fn hand_over(&mut self, sound: &mut Vec<f32>) {
        let known = self.again.min(self.sound.len());
        self.again -= known;
        self.taken += self.sound.len() - known;
        sound.extend(self.sound.drain(..).skip(known));
    }

    /// Its performance, once, if it had to be performed.
    pub(crate) fn performed(&mut self) -> Option<Performance> {
        let fresh = core::mem::take(&mut self.fresh);
        self.performance.as_ref().filter(|_| fresh).cloned()
    }

    pub(crate) fn done(&self) -> bool {
        matches!(self.stage, Stage::Done)
    }

    /// Does one piece of work on it.
    pub(crate) fn go_on(&mut self) {
        let artists = Arc::clone(&self.artists);
        let Some(artist) = artist_of(&artists, &self.name, self.player) else {
            return;
        };
        match &mut self.stage {
            Stage::Rehearsed(rehearsal) => {
                if rehearsal.go_on(artist) {
                    return;
                }
                self.performance = rehearsal.performance();
                self.stage = Stage::Done;
                if self.performance.is_some() {
                    self.fresh = true;
                    // Where nothing sounds in it, it is done.
                    let _ = self.begin();
                }
            }
            Stage::Made(take) => {
                if !take.go_on(artist, &mut self.studio, &mut self.sound) {
                    self.stage = Stage::Done;
                }
            }
            Stage::Done => {}
        }
    }
}

/// Others who make a chorus's breaths. Each comes back after some of the work, to be given again.
pub(crate) trait Hands: core::fmt::Debug + Send {
    /// Gives them breath `serial`, whose sound is missed in so many microseconds.
    fn give(&mut self, serial: u64, spare: i64, making: Box<Making>);
    /// Takes breath `serial` back if nobody has begun on it.
    fn recall(&mut self, serial: u64) -> Option<Box<Making>>;
    /// The next that is back, waited for so long at most; for `Duration::MAX` one must be out.
    fn back(&mut self, wait: Duration) -> Option<(u64, Box<Making>)>;
}
