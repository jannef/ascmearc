//! Some voices of a piece muted: it is played again without them ([`again`]), from the cursor on, by the same engine
//! and through the same hall and mixer. What sounds goes on until that is there; then the head goes over to it at the
//! same moment. With nothing muted the piece's own track is heard.

use super::App;
use crate::piece::again;
use crate::trace::Made;
use crate::track::Track;
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::{Arc, OnceLock};

/// What is said when its thread is gone.
const BROKE: &str = "It broke off. The terminal says why; a bug.";
/// Seconds that must be there before it is heard.
const THERE: f64 = 0.5;
/// Seconds that it is made ahead of the cursor, and those for which the piece's own track waits.
const AHEAD: f64 = 120.0;
const FIRST: f64 = 10.0;
/// Seconds of a stretch that are made from its beginning, though the cursor is further on.
const LONG: f64 = 20.0;

/// The piece without some of its voices.
pub(super) struct Run {
    pub muted: BTreeSet<u16>,
    pub track: Arc<Track>,
    /// Up to which frame it is to be made: it ends with this.
    until: Arc<AtomicUsize>,
    pub trouble: Arc<OnceLock<String>>,
}

impl Run {
    fn new(made: &Arc<Made>, muted: &BTreeSet<u16>, from: f64, whole: &Track) -> Run {
        let from = (from.max(0.0) * f64::from(whole.rate)) as usize;
        let until = Arc::new(AtomicUsize::new(from + 1));
        let place = (from, whole.len());
        let (track, fill) = again(made, muted.clone(), place, Arc::downgrade(&until));
        let trouble = Arc::<OnceLock<String>>::default();
        let told = Arc::clone(&trouble);
        std::thread::spawn(move || {
            let made = catch_unwind(AssertUnwindSafe(fill));
            if let Err(trouble) = made.unwrap_or_else(|_| Err(BROKE.into())) {
                let _ = told.set(trouble);
            }
        });
        Run {
            muted: muted.clone(),
            track,
            until,
            trouble,
        }
    }

    /// The seconds that are there.
    pub fn ends(&self) -> [f64; 2] {
        let rate = f64::from(self.track.rate);
        [self.track.begins(), self.track.ready()].map(|at| at as f64 / rate)
    }

    /// Whether it has `at`, or will soon.
    fn has(&self, at: f64) -> bool {
        let [begins, ready] = self.ends();
        begins <= at && at < ready + FIRST
    }

    /// Whether so many seconds from `at` on are there, or all there will be.
    pub fn there(&self, at: f64, seconds: f64) -> bool {
        self.track.done() || at + seconds <= self.ends()[1]
    }
}

#[derive(Default)]
pub(super) struct Muting {
    pub muted: BTreeSet<u16>,
    /// The one that all others were muted for, and what was muted before.
    alone: Option<(u16, BTreeSet<u16>)>,
    /// What is heard, and what is to be.
    now: Option<Run>,
    next: Option<Run>,
}

impl Muting {
    /// What is played with just the voices that are wanted, and whether it is heard yet.
    pub fn shown(&self) -> Option<(&Run, bool)> {
        let next = self.next.as_ref().map(|run| (run, false));
        next.or(self.now.as_ref().map(|run| (run, true)))
    }

    pub fn mute(&mut self, channel: u16) {
        if !self.muted.remove(&channel) {
            self.muted.insert(channel);
        }
        self.alone = None;
    }

    /// Whether all others are muted for this one.
    pub fn is_alone(&self, channel: u16) -> bool {
        self.alone.as_ref().is_some_and(|(one, _)| *one == channel)
    }

    /// Mutes all but `channel`; the second time all is as it was before.
    pub fn only(&mut self, channel: u16, made: &Made) {
        let before = match self.alone.take() {
            Some((one, before)) if one == channel => {
                self.muted = before;
                return;
            }
            Some((_, before)) => before,
            None => self.muted.clone(),
        };
        let all = made.voices.iter().map(|voice| voice.channel);
        self.muted = all.filter(|one| *one != channel).collect();
        self.alone = Some((channel, before));
    }

    pub fn unmute(&mut self) {
        (self.muted, self.alone) = Default::default();
    }
}

impl App {
    /// Has made and heard what is wanted.
    pub(super) fn follow_muted(&mut self) {
        let (made, at) = (self.voiced(), self.cursor());
        let (Some(open), Some(made)) = (&mut self.session, made) else {
            return;
        };
        let (desk, muting) = (&open.desk, &mut self.muting);
        desk.clear();
        if muting.muted.is_empty() {
            desk.wanted.other.store(false, Release);
            made.waits.store(false, Relaxed);
            (muting.now, muting.next) = (None, None);
            open.muted.clear();
            return;
        }
        let muted = &muting.muted;
        let own = |run: &Option<Run>| {
            let run = run.as_ref();
            run.is_some_and(|run| run.muted == *muted && run.has(at))
        };
        if own(&muting.now) {
            muting.next = None;
        } else if !own(&muting.next) {
            // A stretch from its beginning, for it comes again.
            let from = match self.stretch {
                Some([from, to]) if (from..to).contains(&at) && at - from < LONG => from,
                _ => at,
            };
            let whole = &open.entries[0].track;
            muting.next = Some(Run::new(&made, muted, from - 0.1, whole));
        }
        if (muting.next.as_ref()).is_some_and(|run| run.there(at, THERE)) {
            muting.now = muting.next.take();
            if let Some(run) = &muting.now {
                desk.hand(&run.track);
                desk.wanted.other.store(true, Release);
                open.muted = made.names(&run.muted);
            }
        }
        for run in [&muting.now, &muting.next].into_iter().flatten() {
            let until = (at + AHEAD) * f64::from(run.track.rate);
            run.until.store(until as usize, Relaxed);
        }
        let hurry = muting.shown().is_some_and(|(run, _)| !run.there(at, FIRST));
        made.waits.store(hurry, Relaxed);
    }
}
