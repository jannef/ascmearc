//! What is open: the tracks, what each is of and called, and the marks on them.

use crate::head::Desk;
use crate::marks::{Kind, Made, Mark, Marks, Section, Source, TrackRow};
use crate::piece::{self, Bar, bar_at};
use crate::trace::Made as Recipe;
use crate::track::Track;
use crate::wav;
use ascmearc_synth::loudness::integrated;
use std::collections::BTreeMap;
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
    /// The sections to listen to.
    pub sections: Vec<Asked>,
    /// What the files are cut out of: one for all, or one for each.
    pub lyrics: Vec<Cut>,
    /// What is asked of who listens.
    pub ask: Option<String>,
    /// What who asked knows this time by.
    pub key: Option<String>,
}

/// An end of a section, in seconds or as a bar line.
#[derive(Clone, Debug, PartialEq)]
pub enum End {
    Second(f64),
    Bar(String),
}

impl End {
    /// `201.5`, or `b141`.
    fn read(text: &str) -> Option<End> {
        match text.strip_prefix('b') {
            Some(bar) => Some(End::Bar(bar.into())),
            None => text.parse().ok().map(End::Second),
        }
    }
}

/// What a file is cut out of: a piece's id, and where in it the file begins.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut(String, End);

impl std::str::FromStr for Cut {
    type Err = String;

    /// `rheingold_loge@201.5`, or `rheingold_loge@b141`.
    fn from_str(text: &str) -> Result<Cut, String> {
        let cut = text.split_once('@');
        let cut = cut.and_then(|(id, at)| Some(Cut(id.into(), End::read(at)?)));
        cut.ok_or_else(|| format!("no words: {text}; it is ID@FROM, as rheingold_loge@201.5"))
    }
}

/// A section as it was asked for: its ends and its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked([End; 2], String);

impl std::str::FromStr for Asked {
    type Err = String;

    /// `1.36-1.52:nur`, or `b12-b14:nur` for bars.
    fn from_str(text: &str) -> Result<Asked, String> {
        let trouble =
            || format!("no section: {text}; it is FROM-TO[:NAME], as 1.36-1.52:nur or b12-b14");
        let (ends, name) = text.split_once(':').unwrap_or((text, ""));
        let (from, to) = ends.split_once('-').ok_or_else(trouble)?;
        let end = |end| End::read(end).ok_or_else(trouble);
        let ends = [end(from)?, end(to)?];
        Ok(Asked(ends, name.into()))
    }
}

impl Request {
    pub fn files(paths: Vec<PathBuf>, hidden: bool) -> Request {
        Request {
            sources: paths.into_iter().map(Source::File).collect(),
            hidden,
            ..Request::default()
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
    /// What it was made from, of a piece.
    pub made: Option<Arc<Recipe>>,
    /// The piece that a file is cut out of, for its words, and the second of it where the file begins.
    pub cut: Option<(Arc<Recipe>, f64)>,
}

#[derive(Debug)]
pub struct Session {
    pub entries: Vec<Entry>,
    pub desk: Arc<Desk>,
    pub marks: Marks,
    /// The voices of a piece that are left out of what is heard.
    pub muted: Vec<String>,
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

/// Whether two moments are one, but for the way to the nearest sample.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-4
}

/// `count` numbers in an order drawn by chance.
fn drawn(count: usize) -> Vec<usize> {
    let mut order: Vec<_> = (0..count).collect();
    let chance = RandomState::new();
    order.sort_by_cached_key(|n| chance.hash_one(n));
    order
}

/// Tells the files among `entries`, as they were asked for, what they are cut out of.
fn cut(entries: &mut [Entry], lyrics: &[Cut]) -> Result<(), String> {
    let files = entries.iter_mut().filter(|entry| entry.made.is_none());
    let files: Vec<_> = files.collect();
    if ![0, 1, files.len()].contains(&lyrics.len()) {
        let (all, files) = (lyrics.len(), files.len());
        return Err(format!("{all} times --lyrics for {files} files"));
    }
    let mut pieces = BTreeMap::new();
    // One goes on for all.
    for (entry, Cut(id, from)) in files.into_iter().zip(lyrics.iter().cycle()) {
        if !pieces.contains_key(id) {
            let piece = piece::open(id, None)?;
            pieces.insert(id, (piece.made, piece.bars));
        }
        let (made, bars) = &pieces[id];
        entry.cut = Some((Arc::clone(made), second(from, bars)?));
    }
    Ok(())
}

/// The second that `end` is, with these `bars`.
fn second<'a>(end: &End, bars: impl IntoIterator<Item = &'a Bar>) -> Result<f64, String> {
    let name = match end {
        End::Second(at) => return Ok(*at),
        End::Bar(name) => name,
    };
    let bar = bars.into_iter().find(|bar| bar.name == *name);
    bar.map(|bar| bar.at).ok_or(format!("no bar {name}"))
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
            let (track, bars, facts, made) = match source {
                Source::File(path) => {
                    let path = path
                        .canonicalize()
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    let (track, read) = wav::open(&path)?;
                    read()?;
                    row.source = Source::File(path);
                    row.samples_hash = Some(format!("{:016x}", track.hash()));
                    let facts = fill(&track, || Ok(()));
                    (track, Vec::new(), facts, None)
                }
                Source::Piece(_) | Source::Taught { .. } => {
                    if let Source::Taught { networks, .. } = &mut row.source {
                        let blame = |e| format!("{}: {e}", networks.display());
                        *networks = networks.canonicalize().map_err(blame)?;
                    }
                    let piece = match &row.source {
                        Source::Taught { piece, networks } => piece::open(piece, Some(networks)),
                        _ => piece::open(&row.name, None),
                    }?;
                    row.samples_hash = piece.hash.map(|hash| format!("{hash:016x}"));
                    row.commit = piece::commit();
                    let facts = fill(&piece.track, piece.fill);
                    (piece.track, piece.bars, facts, Some(piece.made))
                }
            };
            row.rate = track.rate;
            entries.push(Entry {
                row,
                track,
                bars,
                facts,
                made,
                cut: None,
            });
        }
        // The marks go by the names.
        for n in 1..entries.len() {
            let (before, own) = entries.split_at_mut(n);
            let name = &mut own[0].row.name;
            let same = |entry: &&Entry| entry.row.source.name() == *name;
            match before.iter().filter(same).count() {
                0 => {}
                same => *name += &format!(" ({})", same + 1),
            }
        }
        cut(&mut entries, &request.lyrics)?;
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
        let mut marks = Marks::open(dir, rows, hide)?;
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
        let bars = || entries.iter().flat_map(|entry| &entry.bars);
        if let Some(name) = &request.bar {
            desk.wanted.jump(second(&End::Bar(name.clone()), bars())?);
        }
        let seconds = entries.iter().map(|entry| entry.track.seconds());
        let seconds = seconds.fold(0.0, f64::max);
        let mut sections = Vec::new();
        for (number, Asked(ends, name)) in (1..).zip(&request.sections) {
            let (from, to) = (second(&ends[0], bars())?, second(&ends[1], bars())?);
            if !(0.0 <= from && from < to && to <= seconds) {
                return Err(format!("no section {from}-{to}: there are {seconds} s"));
            }
            let name = match name.is_empty() {
                true => number.to_string(),
                false => name.clone(),
            };
            sections.push(Section {
                from,
                to,
                name,
                own: false,
                first: None,
                removed: false,
            });
        }
        marks.ask(request.ask.clone(), sections);
        marks.name(request.key.clone());
        Ok(Session {
            desk: Arc::new(desk),
            entries,
            marks,
            muted: Vec::new(),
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

    /// Moves the ends of every mark that has just the `old` ones, on whichever track.
    pub fn reshape(&mut self, old: [f64; 2], ends: [f64; 2]) {
        for track in 0..self.entries.len() {
            // All first: after a small move a mark is still where it was, but for the way to the nearest sample.
            let marks = self.marks.standing();
            let there = marks.filter(|(number, mark)| {
                self.is_on(*number, track) && same(mark.from, old[0]) && same(mark.to, old[1])
            });
            let there: Vec<_> = there.map(|(number, _)| number).collect();
            for number in there {
                self.move_mark(number, track, ends);
            }
        }
    }

    fn move_mark(&mut self, number: usize, track: usize, ends: [f64; 2]) {
        let ([from, to], samples) = self.ends(track, ends);
        let bar = bar_at(&self.entries[track].bars, from).map(str::to_string);
        self.marks.change(number, |mark| {
            (mark.from, mark.to, mark.bar) = (from, to, bar);
            [mark.from_sample, mark.to_sample] = samples;
            // That was of the old ends.
            mark.trace = None;
        });
    }

    /// Whether `ends` are those of section `number`.
    pub fn is_section(&self, number: usize, [from, to]: [f64; 2]) -> bool {
        let section = &self.marks.sections()[number];
        !section.removed && same(section.from, from) && same(section.to, to)
    }

    /// The mark that has just these ends on `track`.
    pub fn marked(&self, track: usize, [from, to]: [f64; 2]) -> Option<usize> {
        let mut marks = self.marks.standing();
        let found = marks.find(|(number, mark)| {
            self.is_on(*number, track) && same(mark.from, from) && same(mark.to, to)
        });
        found.map(|(number, _)| number)
    }

    /// The mark that has the comment on just these ends of `track`; else the first there.
    pub fn commented(&self, track: usize, ends: [f64; 2]) -> Option<usize> {
        let [from, to] = ends;
        let mut all = self.marks.standing().filter(|(number, mark)| {
            self.is_on(*number, track) && same(mark.from, from) && same(mark.to, to)
        });
        let written = all.find(|(_, mark)| !mark.note.is_empty());
        (written.map(|(number, _)| number)).or_else(|| self.marked(track, ends))
    }

    /// Marks `track` from the one end to the other, in the `section` that is chosen or else in the narrowest around it,
    /// and says the mark's number.
    pub fn mark(
        &mut self,
        track: usize,
        kind: Kind,
        ends: [f64; 2],
        made: Made,
        section: Option<usize>,
    ) -> usize {
        let ([from, to], [from_sample, to_sample]) = self.ends(track, ends);
        let entry = &self.entries[track];
        let section = section.or_else(|| self.marks.around([from, to]));
        let mark = Mark {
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
            section: None,
            section_number: None,
            commit: entry.row.commit.clone(),
            trace: None,
            muted: self.muted.clone(),
            hidden: self.marks.hidden(),
            removed: false,
        };
        self.marks.add(mark, section)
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
