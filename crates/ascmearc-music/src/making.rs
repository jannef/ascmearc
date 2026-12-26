//! One breath on its way to its sound ([`Making`]), with all that it needs in it: whoever has it goes
//! on with it, on any thread, and it is the same samples. [`Hands`] are those a chorus gives its
//! breaths to; without any it makes them itself.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::chorus::Artists;
use crate::sing::{Artist, Line, Performance, Rehearsal, Studio, Take};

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
    line: Line,
    studio: Studio,
    stage: Stage,
    /// When its sound begins, in seconds from the breath's beginning, once that is known.
    pub(crate) first: Option<f32>,
    /// What was made of its sound since it was last taken out.
    pub(crate) sound: Vec<f32>,
    /// Its performance, once, if it had to be performed.
    pub(crate) performance: Option<Performance>,
}

impl Making {
    /// Begins `line`, sung by the artist of that name: performed as it was, or anew, the best of so many
    /// draws. `None` for one that cannot be sung.
    pub(crate) fn new(
        artists: &Arc<Artists>,
        name: &str,
        line: Line,
        performed: Option<&Performance>,
        draws: usize,
    ) -> Option<Self> {
        let artist = artists.get(name)?;
        let mut making = Self {
            artists: Arc::clone(artists),
            name: name.into(),
            studio: Studio::new(artist),
            stage: Stage::Done,
            first: None,
            sound: Vec::new(),
            performance: None,
            line,
        };
        match performed {
            Some(performance) => making.perform(artist, performance)?,
            None => {
                let rehearsal = Rehearsal::new(artist, &making.line, draws)?;
                making.stage = Stage::Rehearsed(Box::new(rehearsal));
            }
        }
        Some(making)
    }

    fn perform(&mut self, artist: &Artist, performance: &Performance) -> Option<()> {
        let take = Take::new(artist, &self.line, performance)?;
        self.first = Some(take.first());
        self.stage = Stage::Made(Box::new(take));
        Some(())
    }

    /// Whether it has no performance yet.
    pub(crate) fn rehearsed(&self) -> bool {
        matches!(self.stage, Stage::Rehearsed(_))
    }

    pub(crate) fn done(&self) -> bool {
        matches!(self.stage, Stage::Done)
    }

    /// Leaves it as it is, with no more sound to come.
    pub(crate) fn give_up(&mut self) {
        self.stage = Stage::Done;
    }

    /// Does one piece of work on it.
    pub(crate) fn go_on(&mut self) {
        let artists = Arc::clone(&self.artists);
        let artist = &artists[&self.name];
        match &mut self.stage {
            Stage::Rehearsed(rehearsal) => {
                if rehearsal.go_on(artist) {
                    return;
                }
                self.performance = rehearsal.performance();
                self.stage = Stage::Done;
                if let Some(performance) = self.performance.take() {
                    // Where nothing sounds in it, it is done.
                    let _ = self.perform(artist, &performance);
                    self.performance = Some(performance);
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
    /// The next that is back; with `wait` it waits for one, and one must be out.
    fn back(&mut self, wait: bool) -> Option<(u64, Box<Making>)>;
}
