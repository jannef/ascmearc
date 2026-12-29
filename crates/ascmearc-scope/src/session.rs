//! What is open: the tracks, what each is of and called, and the marks on them.

use crate::head::Desk;
use crate::marks::{Kind, Made, Mark, Marks, Source, TrackRow};
use crate::piece::{self, Bar, bar_at};
use crate::track::Track;
use crate::wav;
use ascmearc_synth::loudness::integrated;
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// What to open.
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub sources: Vec<Source>,
    /// Whether to hide the names, in a drawn order.
    pub hidden: bool,
    /// The bar of the first piece to begin at.
    pub bar: Option<String>,
}

impl Request {
    pub fn files(paths: Vec<PathBuf>, hidden: bool) -> Request {
        Request {
            sources: paths.into_iter().map(Source::File).collect(),
            hidden,
            bar: None,
        }
    }

    pub fn piece(id: String) -> Request {
        Request {
            sources: vec![Source::Piece(id)],
            ..Request::default()
        }
    }
}

/// What is known of a track once it is all there.
#[derive(Debug, Default)]
pub struct Facts {
    /// Its loudness in LUFS, unless it is silent.
    pub loudness: OnceLock<Option<f64>>,
    /// Why it was not made to its end.
    pub trouble: OnceLock<String>,
}

#[derive(Debug)]
pub struct Entry {
    pub row: TrackRow,
    pub track: Arc<Track>,
    pub bars: Vec<Bar>,
    pub facts: Arc<Facts>,
}

#[derive(Debug)]
pub struct Session {
    pub entries: Vec<Entry>,
    pub desk: Arc<Desk>,
    pub marks: Marks,
}

/// Fills a track on a thread of its own, and then looks at the whole. It holds the track only then: `by` stops once
/// nobody else does.
fn fill(
    track: &Arc<Track>,
    by: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Arc<Facts> {
    let facts = Arc::<Facts>::default();
    let (track, known) = (Arc::downgrade(track), Arc::clone(&facts));
    std::thread::spawn(move || {
        if let Err(trouble) = by() {
            let _ = known.trouble.set(trouble);
        }
        let Some(track) = track.upgrade() else { return };
        let [left, right] = track.channels();
        let _ = known.loudness.set(integrated(&[&left, &right], track.rate));
    });
    facts
}

/// Whether a name says nothing already: one letter or a number, as files have that were hidden before.
fn says_nothing(name: &str) -> bool {
    name.chars().count() == 1 || name.chars().all(|c| c.is_ascii_digit())
}

/// `source`, or for a folder each WAV in it, by name.
fn unfolded(source: &Source) -> Result<Vec<Source>, String> {
    let Source::File(dir) = source else {
        return Ok(vec![source.clone()]);
    };
    if !dir.is_dir() {
        return Ok(vec![source.clone()]);
    }
    let blame = |error: &dyn std::fmt::Display| format!("{}: {error}", dir.display());
    let inside = std::fs::read_dir(dir).map_err(|e| blame(&e))?;
    let mut paths: Vec<_> = inside.flatten().map(|entry| entry.path()).collect();
    paths.retain(|path| wav::is(path));
    paths.sort_by_key(|path| (path.as_os_str().len(), path.clone()));
    match paths.is_empty() {
        true => Err(blame(&"there is no WAV in it")),
        false => Ok(paths.into_iter().map(Source::File).collect()),
    }
}

/// `count` numbers in an order drawn by chance.
fn drawn(count: usize) -> Vec<usize> {
    let mut order: Vec<_> = (0..count).collect();
    let chance = RandomState::new();
    order.sort_by_cached_key(|n| chance.hash_one(n));
    order
}

impl Session {
    /// Opens what is asked for, with its marks in `dir`. Files are read whole here; a piece plays on by itself.
    pub fn open(request: &Request, dir: &Path) -> Result<Session, String> {
        let mut entries = Vec::new();
        let sources: Result<Vec<_>, String> = request.sources.iter().map(unfolded).collect();
        for source in sources?.iter().flatten() {
            let mut row = TrackRow {
                name: source.name(),
                source: source.clone(),
                rate: 0,
                samples_hash: None,
                commit: None,
                verdict: String::new(),
            };
            let (track, bars, facts) = match source {
                Source::File(path) => {
                    let path = path
                        .canonicalize()
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    let (track, read) = wav::open(&path)?;
                    read()?;
                    row.source = Source::File(path);
                    row.samples_hash = Some(format!("{:016x}", track.hash()));
                    let facts = fill(&track, || Ok(()));
                    (track, Vec::new(), facts)
                }
                Source::Piece(id) => {
                    let (track, bars, play) = piece::open(id)?;
                    row.commit = piece::commit();
                    let facts = fill(&track, play);
                    (track, bars, facts)
                }
            };
            row.rate = track.rate;
            entries.push(Entry {
                row,
                track,
                bars,
                facts,
            });
        }
        if entries.is_empty() {
            return Err("nothing to open".into());
        }
        let hide = request.hidden && !entries.iter().all(|entry| says_nothing(&entry.row.name));
        if hide {
            let order = drawn(entries.len());
            let mut old: Vec<_> = entries.into_iter().map(Some).collect();
            entries = order.iter().filter_map(|&n| old[n].take()).collect();
            for (entry, letter) in entries.iter_mut().zip('A'..) {
                entry.row.name = letter.to_string();
            }
        }
        let rows = entries.iter().map(|entry| entry.row.clone()).collect();
        let marks = Marks::open(dir, rows, hide)?;
        // As they were called when they were marked before.
        let place = |entry: &Entry| {
            let same = |row: &TrackRow| row.source == entry.row.source;
            marks.tracks().iter().position(same)
        };
        entries.sort_by_key(place);
        for (entry, row) in entries.iter_mut().zip(marks.tracks()) {
            entry.row.name.clone_from(&row.name);
        }
        let desk = Desk::new(entries.iter().map(|entry| Arc::clone(&entry.track)));
        if let Some(name) = &request.bar {
            let mut bars = entries.iter().flat_map(|entry| &entry.bars);
            let bar = bars
                .find(|bar| bar.name == *name)
                .ok_or(format!("no bar {name}"))?;
            desk.wanted.jump(bar.at);
        }
        Ok(Session {
            desk: Arc::new(desk),
            entries,
            marks,
        })
    }

    /// What the window calls a track: with what it is of, once that may be told.
    pub fn title(&self, track: usize) -> String {
        let row = &self.entries[track].row;
        let real = row.source.name();
        match self.marks.hidden() || row.name == real {
            true => row.name.clone(),
            false => format!("{}: {real}", row.name),
        }
    }

    /// Seconds of the longest.
    pub fn seconds(&self) -> f64 {
        let all = self.entries.iter().map(|entry| entry.track.seconds());
        all.fold(0.0, f64::max)
    }

    /// `ends` in seconds at a track's nearest samples, and those.
    fn ends(&self, track: usize, ends: [f64; 2]) -> ([f64; 2], [u64; 2]) {
        let rate = f64::from(self.entries[track].track.rate);
        let samples = ends.map(|at| (at * rate).round() as u64);
        (samples.map(|at| at as f64 / rate), samples)
    }

    /// Whether mark `number` is on `track`.
    pub fn is_on(&self, number: usize, track: usize) -> bool {
        self.marks.all()[number].track == self.entries[track].row.name
    }

    /// Moves the ends of mark `number`, which is on `track`.
    pub fn reshape(&mut self, number: usize, track: usize, ends: [f64; 2]) {
        let ([from, to], samples) = self.ends(track, ends);
        let bar = bar_at(&self.entries[track].bars, from).map(str::to_string);
        self.marks.change(number, |mark| {
            (mark.from, mark.to, mark.bar) = (from, to, bar);
            [mark.from_sample, mark.to_sample] = samples;
        });
    }

    /// Marks `track` from the one end to the other, and says the mark's number.
    pub fn mark(&mut self, track: usize, kind: Kind, ends: [f64; 2], made: Made) -> usize {
        let ([from, to], [from_sample, to_sample]) = self.ends(track, ends);
        let entry = &self.entries[track];
        self.marks.add(Mark {
            kind,
            from,
            to,
            from_sample,
            to_sample,
            strength: 2,
            note: String::new(),
            made,
            track: entry.row.name.clone(),
            source: entry.row.source.clone(),
            bar: bar_at(&entry.bars, from).map(str::to_string),
            commit: entry.row.commit.clone(),
            hidden: self.marks.hidden(),
            removed: false,
        })
    }

    /// Has every track sound as loud as the quietest, or as it is. A track that is not all there yet stays as it is.
    pub fn even(&self, evened: bool) {
        let loudness = |entry: &Entry| entry.facts.loudness.get().copied().flatten();
        let quietest = self
            .entries
            .iter()
            .filter_map(loudness)
            .fold(f64::INFINITY, f64::min);
        for (entry, gain) in self.entries.iter().zip(&self.desk.wanted.gains) {
            let over = loudness(entry)
                .filter(|_| evened)
                .map_or(0.0, |own| own - quietest);
            gain.set(10_f64.powf(-over / 20.0));
        }
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
pub(crate) mod tests;
