//! The marks: what was heard, where, and how it was marked. They live in a text file of their own for each set of
//! tracks, in the platform's data folder, where no clean-up comes, and never in git. The file is written anew after
//! each change, whole, beside the old one and then in its place, so that nothing is lost in between. A mark taken away
//! stays in it as `removed`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Click,
    Crackle,
    Whistle,
    Hiss,
    /// A sound that overwhelms the others: an s, as a rule.
    TooStrong,
    HarshStart,
    VolumeJump,
    Hurried,
    Distant,
    Good,
    Other,
}

impl Kind {
    pub const ALL: [Kind; 11] = [
        Kind::Click,
        Kind::Crackle,
        Kind::Whistle,
        Kind::Hiss,
        Kind::TooStrong,
        Kind::HarshStart,
        Kind::VolumeJump,
        Kind::Hurried,
        Kind::Distant,
        Kind::Good,
        Kind::Other,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Click => "click",
            Kind::Crackle => "crackle",
            Kind::Whistle => "whistle",
            Kind::Hiss => "hiss",
            Kind::TooStrong => "too strong",
            Kind::HarshStart => "harsh start",
            Kind::VolumeJump => "volume jump",
            Kind::Hurried => "hurried",
            Kind::Distant => "distant",
            Kind::Good => "good",
            Kind::Other => "other",
        }
    }
}

/// How a mark's place came about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Made {
    /// A key tapped while it played: a little after what was heard, by as long as a hand takes.
    Tapped,
    /// A key held down for as long as it was heard.
    Held,
    /// At the cursor, while nothing played.
    Placed,
    /// Over the stretch that was chosen: dragged with the mouse, or a section.
    Dragged,
}

/// What a track is of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    File(PathBuf),
    Piece(String),
    /// A piece by the networks of a folder, and not by the game's own.
    Taught {
        piece: String,
        networks: PathBuf,
    },
}

impl Source {
    pub fn name(&self) -> String {
        match self {
            Source::File(path) => path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            Source::Piece(id) => id.clone(),
            Source::Taught { piece, networks } => {
                let folder = networks.file_name().unwrap_or_default();
                format!("{piece} by {}", folder.to_string_lossy())
            }
        }
    }
}

/// A track as the file has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackRow {
    /// What the window calls it.
    pub name: String,
    #[serde(flatten)]
    pub source: Source,
    pub rate: u32,
    /// Of a file's samples, or of the networks in a folder: others of the same name have another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub samples_hash: Option<String>,
    /// Of a piece: the commit its engine and score were at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// What is said of the whole track.
    #[serde(default)]
    pub verdict: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub kind: Kind,
    /// Seconds of the track. A point has twice the same.
    pub from: f64,
    pub to: f64,
    pub from_sample: u64,
    pub to_sample: u64,
    /// 1 slight, 2 clear, 3 harsh.
    pub strength: u8,
    #[serde(default)]
    pub note: String,
    pub made: Made,
    /// The track's name in the window, and what it is of.
    pub track: String,
    #[serde(flatten)]
    pub source: Source,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar: Option<String>,
    /// The name of the section it is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// Its number in the window's list, from 1: two may have one name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_number: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// What it was made of, as it was asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace: Option<String>,
    /// What a piece was heard without when it was made: voices that were muted, and stages.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub muted: Vec<String>,
    /// Whether the names were hidden when it was made.
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}

/// A stretch of all tracks that is to be listened to. It says of no fault.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    /// Seconds.
    pub from: f64,
    pub to: f64,
    pub name: String,
    /// Whether it was made in the window, and not by who asked.
    pub own: bool,
    /// The ends that were asked for, if they were moved since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    /// Whether the window hides what the tracks are of: not from the moment it was asked.
    hidden: bool,
    /// What was asked of who listens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ask: Option<String>,
    /// What who asked knows it by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(default, rename = "track")]
    tracks: Vec<TrackRow>,
    #[serde(default, rename = "section")]
    sections: Vec<Section>,
    #[serde(default, rename = "mark")]
    marks: Vec<Mark>,
}

/// The marks of one set of tracks, and their file.
#[derive(Debug)]
pub struct Marks {
    pub path: PathBuf,
    file: File,
    /// The file as it was last read or written, locked: no other window writes over it.
    held: Option<fs::File>,
    /// What went wrong when it was last written.
    pub trouble: Option<String>,
}

/// The folder for them.
pub fn folder() -> Result<PathBuf, String> {
    let dirs = directories::ProjectDirs::from("", "", "ascmearc").ok_or("no home folder")?;
    Ok(dirs.data_dir().join("scope-marks"))
}

impl Marks {
    /// Those of `tracks`: the newest file in `dir` of the same ones, whatever their order and names then, or a new one,
    /// which is not written before there is something to keep. Those made while the names were known are not for `hidden` tracks:
    /// the old names would tell. No two windows have the same.
    pub fn open(dir: &Path, tracks: Vec<TrackRow>, hidden: bool) -> Result<Marks, String> {
        let same = |file: &File| {
            let of = |row: &TrackRow| {
                let TrackRow {
                    source,
                    rate,
                    samples_hash,
                    commit,
                    ..
                } = row.clone();
                (format!("{source:?}"), rate, samples_hash, commit)
            };
            let of = |rows: &[TrackRow]| {
                let mut rows: Vec<_> = rows.iter().map(of).collect();
                rows.sort();
                rows
            };
            of(&file.tracks) == of(&tracks)
        };
        let files = fs::read_dir(dir).into_iter().flatten().flatten();
        let mut paths: Vec<_> = files.map(|entry| entry.path()).collect();
        paths.sort();
        let read = |path: PathBuf| {
            let file: File = toml::from_str(&fs::read_to_string(&path).ok()?).ok()?;
            (same(&file) && (file.hidden || !hidden)).then_some((path, file))
        };
        if let Some((path, mut file)) = paths.into_iter().rev().find_map(read) {
            file.hidden = hidden;
            let held = fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if let Err(fs::TryLockError::WouldBlock) = held.try_lock() {
                return Err("these tracks are open in a window already".into());
            }
            return Ok(Marks {
                path,
                file,
                held: Some(held),
                trouble: None,
            });
        }
        Ok(Marks {
            path: free(dir),
            held: None,
            file: File {
                hidden,
                tracks,
                ..File::default()
            },
            trouble: None,
        })
    }

    /// What is asked, and the sections given for that, in the place of those that were given before; with none those
    /// stay. Those made in the window stay after them; one that is asked for again is as it was left.
    pub fn ask(&mut self, ask: Option<String>, mut given: Vec<Section>) {
        self.file.ask = ask.or(self.file.ask.take());
        if !given.is_empty() {
            for new in &mut given {
                let first = |old: &Section| old.first.unwrap_or([old.from, old.to]);
                let same =
                    |old: &&Section| old.name == new.name && first(old) == [new.from, new.to];
                if let Some(old) = self.file.sections.iter().find(same) {
                    *new = old.clone();
                }
            }
            let before = std::mem::take(&mut self.file.sections);
            given.extend(before.iter().filter(|section| section.own).cloned());
            self.file.sections = given;
            // Each mark goes with its section, or keeps the name alone of one that is gone.
            for mark in &mut self.file.marks {
                let old = mark
                    .section_number
                    .and_then(|number| before.get(number.checked_sub(1)?));
                let now = |old| self.file.sections.iter().position(|section| section == old);
                mark.section_number = old.and_then(now).map(|number| number + 1);
            }
        }
        // The first files had no numbers, and the name of any section around the mark.
        for number in 0..self.file.marks.len() {
            let mark = &self.file.marks[number];
            let mut names = self.file.sections.iter().map(|section| &section.name);
            if mark.section_number.is_none()
                && names.any(|name| Some(name) == mark.section.as_ref())
            {
                let section = self.around([mark.from, mark.to]);
                self.put(number, section);
            }
        }
    }

    /// The narrowest section that the middle of these ends is in.
    pub fn around(&self, [from, to]: [f64; 2]) -> Option<usize> {
        let middle = (from + to) / 2.0;
        let all = self.file.sections.iter().enumerate();
        let around = all.filter(|(_, one)| !one.removed && (one.from..=one.to).contains(&middle));
        let wide = |(_, one): &(usize, &Section)| one.to - one.from;
        around
            .min_by(|a, b| wide(a).total_cmp(&wide(b)))
            .map(|(number, _)| number)
    }

    fn put(&mut self, mark: usize, section: Option<usize>) {
        let mark = &mut self.file.marks[mark];
        mark.section = section.map(|number| self.file.sections[number].name.clone());
        mark.section_number = section.map(|number| number + 1);
    }

    /// The key of this time; one from before was of another.
    pub fn name(&mut self, key: Option<String>) {
        self.file.key = key;
    }

    pub fn key(&self) -> Option<&str> {
        self.file.key.as_deref()
    }

    /// Writes the file, and says what is in it.
    pub fn save(&mut self) -> Result<Vec<u8>, String> {
        self.write();
        match &self.trouble {
            Some(trouble) => Err(trouble.clone()),
            None => fs::read(&self.path).map_err(|e| e.to_string()),
        }
    }

    pub fn asked(&self) -> Option<&str> {
        self.file.ask.as_deref()
    }

    pub fn sections(&self) -> &[Section] {
        &self.file.sections
    }

    /// Keeps a stretch as a section named by its number, which it says.
    pub fn keep(&mut self, [from, to]: [f64; 2]) -> usize {
        let number = self.file.sections.len();
        self.file.sections.push(Section {
            from,
            to,
            name: (number + 1).to_string(),
            own: true,
            first: None,
            removed: false,
        });
        self.write();
        number
    }

    /// Calls a section by another name, in its marks too.
    pub fn rename(&mut self, number: usize, name: String) {
        self.file.sections[number].name.clone_from(&name);
        for mark in &mut self.file.marks {
            if mark.section_number == Some(number + 1) {
                mark.section = Some(name.clone());
            }
        }
        self.write();
    }

    /// Moves the ends of a section. Those of one that was asked for are kept beside.
    pub fn place(&mut self, number: usize, ends: [f64; 2]) {
        let section = &mut self.file.sections[number];
        if !section.own {
            section.first.get_or_insert([section.from, section.to]);
        }
        [section.from, section.to] = ends;
        self.write();
    }

    /// Takes a section away or brings it back. What was marked in it stays.
    pub fn remove(&mut self, number: usize, removed: bool) {
        self.file.sections[number].removed = removed;
        self.write();
    }

    /// The names are told.
    pub fn tell(&mut self) {
        self.file.hidden = false;
        if self.path.exists() {
            self.write();
        }
    }

    pub fn hidden(&self) -> bool {
        self.file.hidden
    }

    /// What is said of the track called `name`.
    pub fn judge(&mut self, name: &str, verdict: String) {
        if let Some(track) = self.file.tracks.iter_mut().find(|track| track.name == name) {
            track.verdict = verdict;
            self.write();
        }
    }

    /// The tracks as the file calls them.
    pub fn tracks(&self) -> &[TrackRow] {
        &self.file.tracks
    }

    /// All of them, those taken away too: a mark keeps its number.
    pub fn all(&self) -> &[Mark] {
        &self.file.marks
    }

    /// Those that stand, with their numbers.
    pub fn standing(&self) -> impl Iterator<Item = (usize, &Mark)> {
        self.file
            .marks
            .iter()
            .enumerate()
            .filter(|(_, mark)| !mark.removed)
    }

    /// Adds one, in that section, and says its number.
    pub fn add(&mut self, mark: Mark, section: Option<usize>) -> usize {
        self.file.marks.push(mark);
        let number = self.file.marks.len() - 1;
        self.put(number, section);
        self.write();
        number
    }

    pub fn change(&mut self, number: usize, how: impl FnOnce(&mut Mark)) {
        if let Some(mark) = self.file.marks.get_mut(number) {
            how(mark);
            self.write();
        }
    }

    fn write(&mut self) {
        if self.held.is_none()
            && let Some(dir) = self.path.parent()
        {
            // Another window may have taken the name meanwhile.
            self.path = free(dir);
        }
        let mut write = || -> Result<(), String> {
            let dir = self.path.parent().ok_or("no folder")?;
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let text = toml::to_string(&self.file).map_err(|e| e.to_string())?;
            let new = self.path.with_extension("new");
            fs::write(&new, text).map_err(|e| e.to_string())?;
            let file = fs::File::open(&new).map_err(|e| e.to_string())?;
            // A disk that knows no locks still keeps the marks.
            let _ = file.try_lock();
            fs::rename(&new, &self.path).map_err(|e| e.to_string())?;
            self.held = Some(file);
            Ok(())
        };
        self.trouble = write().err();
    }
}

/// A name for a new file in `dir`.
fn free(dir: &Path) -> PathBuf {
    let stem = stamp(SystemTime::now());
    let mut names = (1..).map(|n| match n {
        1 => dir.join(format!("{stem}.toml")),
        _ => dir.join(format!("{stem}-{n}.toml")),
    });
    names.find(|path| !path.exists()).unwrap_or_default()
}

/// A moment as a file's name: `2026-12-29-0714`, in universal time.
fn stamp(at: SystemTime) -> String {
    let seconds = at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let (days, minutes) = (seconds / 86_400, seconds / 60 % 1440);
    // Howard Hinnant's `civil_from_days`, for days after 1970: years begin in March.
    let day = days + 719_468;
    let (era, of_era) = (day / 146_097, day % 146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let part = (5 * of_year + 2) / 153;
    let month = if part < 10 { part + 3 } else { part - 9 };
    let year = year + era * 400 + u64::from(month <= 2);
    let day = of_year - (153 * part + 2) / 5 + 1;
    let (hour, minute) = (minutes / 60, minutes % 60);
    format!("{year:04}-{month:02}-{day:02}-{hour:02}{minute:02}")
}

#[cfg(test)]
#[path = "marks_tests.rs"]
pub(crate) mod tests;
