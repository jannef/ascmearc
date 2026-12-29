//! One breath on its way to its sound ([`Making`]), with all that it needs in it: whoever has it goes
//! on with it, on any thread, and it is the same samples. [`Hands`] are those a chorus gives its
//! breaths to; without any it makes them itself.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::time::Duration;

use crate::chorus::Artists;
use crate::sing::{Artist, Line, Performance, Rehearsal, Studio, Take};

fn artist_of<'a>(artists: &'a Artists, name: &str, which: usize) -> Option<&'a Artist> {
    artists.get(name)?.get(which)
}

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
    /// Which of the artists of that name.
    which: usize,
    line: Line,
    studio: Studio,
    stage: Stage,
    /// How it was performed, until somebody keeps it.
    pub(crate) performance: Option<Performance>,
    /// When its sound begins, in seconds from the breath's beginning, once that is known.
    pub(crate) first: Option<f32>,
    /// What was made of its sound, until it is taken out.
    pub(crate) sound: Vec<f32>,
    /// Where the music is, in seconds from the breath's beginning: what lies before is not wanted.
    pub(crate) now: Option<f32>,
    /// That the sound begins anew at `first`, and what was taken out before is another's.
    pub(crate) skipped: bool,
    /// What its limiter turned down, once all of its sound is there.
    #[cfg(feature = "watched")]
    pub(crate) held: Option<ascmearc_neural::Down>,
    /// That its next work fails.
    #[cfg(test)]
    pub(crate) fails: bool,
}

impl Making {
    /// Begins `line`, sung by that one of the artists of that name: performed as it was, or anew.
    /// `None` for one that cannot be sung.
    pub(crate) fn new(
        artists: &Arc<Artists>,
        (name, which): (&str, usize),
        line: Line,
        performed: Option<&Performance>,
    ) -> Option<Self> {
        let artist = artist_of(artists, name, which)?;
        let mut first = None;
        let stage = match performed {
            Some(performance) => {
                let take = Take::new(artist, &line, performance)?;
                first = Some(take.first());
                Stage::Made(Box::new(take))
            }
            None => Stage::Rehearsed(Box::new(Rehearsal::new(artist, &line)?)),
        };
        Some(Self {
            artists: Arc::clone(artists),
            name: name.into(),
            which,
            studio: Studio::new(artist),
            line,
            stage,
            performance: None,
            first,
            sound: Vec::new(),
            now: None,
            skipped: false,
            #[cfg(feature = "watched")]
            held: None,
            #[cfg(test)]
            fails: false,
        })
    }

    /// The same without some of its stages.
    #[cfg(feature = "watched")]
    pub(crate) fn without(mut self, off: crate::sing::Off) -> Self {
        self.studio.off = off;
        self
    }

    #[cfg(any(test, feature = "watched"))]
    pub(crate) fn line(&self) -> &Line {
        &self.line
    }

    /// Its artist's name, and which of that name.
    #[cfg(feature = "watched")]
    pub(crate) fn artist(&self) -> (String, usize) {
        (self.name.clone(), self.which)
    }

    pub(crate) fn done(&self) -> bool {
        matches!(self.stage, Stage::Done)
    }

    /// Does one piece of work on it. If that panics, the breath ends there and the music goes on: the same
    /// work would panic again. The panic's own line is in the log.
    pub(crate) fn go_on(&mut self) {
        #[cfg(feature = "std")]
        {
            use std::panic::{AssertUnwindSafe, catch_unwind};
            if catch_unwind(AssertUnwindSafe(|| self.work())).is_err() {
                self.stage = Stage::Done;
            }
        }
        #[cfg(not(feature = "std"))]
        self.work();
    }

    fn work(&mut self) {
        #[cfg(test)]
        assert!(!self.fails || self.done(), "asked to fail");
        let Some(artist) = artist_of(&self.artists, &self.name, self.which) else {
            self.stage = Stage::Done;
            return;
        };
        match &mut self.stage {
            Stage::Rehearsed(rehearsal) => {
                if rehearsal.go_on(artist) {
                    return;
                }
                self.performance = rehearsal.performance();
                // Where nothing sounds in it, it is done.
                let performance = self.performance.as_ref();
                let take = performance.and_then(|sung| Take::new(artist, &self.line, sung));
                self.first = take.as_ref().map(Take::first);
                self.stage = take.map_or(Stage::Done, |take| Stage::Made(Box::new(take)));
            }
            Stage::Made(take) => {
                if self.now.is_some_and(|now| take.skip(artist, now)) {
                    (self.first, self.skipped) = (Some(take.first()), true);
                    self.sound.clear();
                }
                if !take.go_on(artist, &mut self.studio, &mut self.sound) {
                    #[cfg(feature = "watched")]
                    {
                        self.held = Some(take.held()).filter(|held| held.samples > 0);
                    }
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
