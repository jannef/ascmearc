//! Some voices of a piece muted, or a stage of all of them left out: it is played again so ([`again`]), from the cursor
//! on, by the same engine and through the same hall and mixer; where the piece is there more than once, for each of its
//! tracks. What sounds goes on until that is there; then the head goes over to it at the same moment. With nothing left
//! out the piece's own track is heard.

use super::App;
use crate::piece::{Without, again};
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
pub(super) const AHEAD: f64 = 120.0;
const FIRST: f64 = 10.0;
/// Seconds of a stretch that are made from its beginning, though the cursor is further on.
const LONG: f64 = 20.0;

/// The piece without some of its voices.
pub(super) struct Run {
    pub without: Without,
    pub track: Arc<Track>,
    /// Up to which frame it is to be made: it ends with this.
    until: Arc<AtomicUsize>,
    pub trouble: Arc<OnceLock<String>>,
}

impl Run {
    fn new(made: &Arc<Made>, without: &Without, from: f64, whole: &Track) -> Run {
        let from = (from.max(0.0) * f64::from(whole.rate)) as usize;
        let until = Arc::new(AtomicUsize::new(from + 1));
        let place = (from, whole.len());
        let (track, fill) = again(made, without.clone(), place, Arc::downgrade(&until));
        let trouble = Arc::<OnceLock<String>>::default();
        let told = Arc::clone(&trouble);
        std::thread::spawn(move || {
            let made = catch_unwind(AssertUnwindSafe(fill));
            if let Err(trouble) = made.unwrap_or_else(|_| Err(BROKE.into())) {
                let _ = told.set(trouble);
            }
        });
        Run {
            without: without.clone(),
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
    /// The stages that are left out ([`crate::piece::STAGES`]).
    pub stages: [bool; 4],
    /// The one that all others were muted for, and what was muted before.
    alone: Option<(u16, BTreeSet<u16>)>,
    /// For each track of the piece.
    sides: Vec<Side>,
    /// What the head was given last.
    handed: Option<Arc<Track>>,
}

/// What is heard in place of a track, and what is to be.
#[derive(Default)]
struct Side {
    now: Option<Run>,
    next: Option<Run>,
}

impl Muting {
    /// What is played in place of `track` with just the voices that are wanted, and whether it is heard yet, or would be.
    pub fn shown(&self, track: usize) -> Option<(&Run, bool)> {
        let Side { now, next } = self.sides.get(track)?;
        let next = next.as_ref().map(|run| (run, false));
        next.or(now.as_ref().map(|run| (run, true)))
    }

    /// All that is not to be heard.
    pub fn without(&self) -> Without {
        Without {
            voices: self.muted.clone(),
            stages: self.stages,
        }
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
    /// Has made and heard what is wanted. The other tracks have it made too, once it is there for the one that is heard:
    /// going over to them is then the same moment of the same voices.
    pub(super) fn follow_muted(&mut self) {
        let (piece, at, heard) = (self.voiced(), self.cursor(), self.track());
        let (Some(open), Some(_)) = (&mut self.session, piece) else {
            return;
        };
        let (desk, muting) = (&open.desk, &mut self.muting);
        desk.clear();
        let without = muting.without();
        let mades = open.entries.iter().filter_map(|entry| entry.made.as_ref());
        if without == Without::default() {
            desk.wanted.other.store(false, Release);
            mades.for_each(|made| made.waits.store(false, Relaxed));
            muting.sides.clear();
            muting.handed = None;
            open.muted.clear();
            return;
        }
        let own = |run: &Option<Run>| {
            let run = run.as_ref();
            run.is_some_and(|run| run.without == without && run.has(at))
        };
        // A stretch from its beginning, for it comes again.
        let from = match self.stretch {
            Some([from, to]) if (from..to).contains(&at) && at - from < LONG => from,
            _ => at,
        };
        let count = open.entries.len();
        muting.sides.resize_with(count, Side::default);
        let (mut busy, mut hurry) = (false, false);
        for n in (heard..count).chain(0..heard) {
            let entry = &open.entries[n];
            let Some(made) = &entry.made else { continue };
            let side = &mut muting.sides[n];
            if own(&side.now) {
                side.next = None;
            } else if !own(&side.next) {
                let new = || Run::new(made, &without, from - 0.1, &entry.track);
                side.next = (!busy).then(new);
            }
            if (side.next.as_ref()).is_some_and(|run| run.there(at, THERE)) {
                side.now = side.next.take();
            }
            for run in [&side.now, &side.next].into_iter().flatten() {
                let until = (at + AHEAD) * f64::from(run.track.rate);
                run.until.store(until as usize, Relaxed);
            }
            busy |= side.next.is_some();
            hurry |= !own(&side.now) || side.now.as_ref().is_some_and(|run| !run.there(at, FIRST));
        }
        let run = muting.sides[heard].now.as_ref();
        if let Some(run) = run
            && !(muting.handed.as_ref()).is_some_and(|last| Arc::ptr_eq(last, &run.track))
        {
            desk.hand(&run.track);
            muting.handed = Some(Arc::clone(&run.track));
        }
        desk.wanted.other.store(run.is_some(), Release);
        let made = open.entries[heard].made.as_ref();
        let names = made.zip(run).map(|(made, run)| made.names(&run.without));
        open.muted = names.unwrap_or_default();
        mades.for_each(|made| made.waits.store(hurry, Relaxed));
    }
}
