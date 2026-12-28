//! What `cargo xtask music --wav` plays otherwise than the game does: with other networks (`--networks`), only the
//! voices that sing (`--voices`), or only some bars (`--bars`). Everything after it is the game's own packer and
//! player ([`crate::music`]).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use ascmearc_assets::NETWORKS;
use ascmearc_score::report::Compiled;
use ascmearc_score::score::Score;
use ascmearc_score::time::Time;

/// The file of a folder that says who sings and plays by its networks.
const ARTISTS: &str = "artists.toml";

/// The networks of a folder, in place of the game's, and who sings and plays by them where it says so.
pub(crate) struct Folder {
    /// Its name, which the WAV's goes on with.
    pub name: String,
    files: Vec<(String, Vec<u8>)>,
    /// Its `artists.toml`, in place of the game's.
    pub artists: Option<String>,
}

impl Folder {
    /// Reads the folder `dir`: it holds the game's networks, each by its name, an `artists.toml` if others shall sing
    /// than the game's own, and no other file. Whether a network fits is for the game's loader to say, as it does of
    /// the game's own.
    pub fn read(dir: &Path) -> Result<Folder, String> {
        let (mut files, mut artists) = (Vec::new(), None);
        for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name == ARTISTS {
                let text = fs::read_to_string(&path);
                artists = Some(text.map_err(|e| format!("{}: {e}", path.display()))?);
                continue;
            }
            if !NETWORKS.iter().any(|(game, _)| *game == name) {
                return Err(format!(
                    "{}: the game has no network of that name",
                    path.display()
                ));
            }
            let file = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            files.push((name.into_owned(), file));
        }
        let missing = (NETWORKS.iter()).find(|(game, _)| !files.iter().any(|(own, _)| own == game));
        if let Some((name, _)) = missing {
            return Err(format!("{}: there is no {name} in it", dir.display()));
        }
        files.sort();
        let name = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        let name = name.file_name().unwrap_or_default().to_string_lossy();
        Ok(Folder {
            name: name.into_owned(),
            files,
            artists,
        })
    }

    pub fn files(&self) -> Vec<(&str, &[u8])> {
        (self.files.iter())
            .map(|(name, file)| (name.as_str(), file.as_slice()))
            .collect()
    }

    /// The names of those that are not the game's own, byte for byte.
    pub fn others(&self) -> Vec<&str> {
        let own = |file: &(&str, &[u8])| NETWORKS.contains(file);
        let others = self.files().into_iter().filter(|file| !own(file));
        others.map(|(name, _)| name).collect()
    }
}

/// `score` with the notes of the voices that sing words, or with those of the others alone; its voices, tempo, and
/// length stay. A network performs a voice by its name and its beat alone, so each sings as it does in the whole.
pub(crate) fn part(score: &Score, sung: bool) -> Score {
    let channel = |note: u32| score.notes[note as usize].channel;
    let singers: BTreeSet<u16> = score.words.iter().map(|word| channel(word.note)).collect();
    let mut part = score.clone();
    part.notes
        .retain(|note| singers.contains(&note.channel) == sung);
    // A note's id is its place.
    let mut ids = vec![None; score.notes.len()];
    for (id, note) in (0..).zip(&mut part.notes) {
        ids[note.id as usize] = Some(id);
        note.id = id;
    }
    let stays = |note: &mut u32| match ids[*note as usize] {
        Some(id) => {
            *note = id;
            true
        }
        None => false,
    };
    part.note_ramps.retain_mut(|ramp| stays(&mut ramp.note));
    part.words.retain_mut(|word| stays(&mut word.note));
    part.marks.retain_mut(|mark| stays(&mut mark.note));
    part
}

/// The seconds from the piece's first beat to the beginning of the first and the end of the last of `bars`, `A-B`:
/// each a bar's number, with `@pass` for one pass of a repeat, or for the last `end`.
pub(crate) fn seconds(piece: &Compiled, bars: &str) -> Result<[f64; 2], String> {
    let (first, last) = bars
        .split_once('-')
        .ok_or_else(|| format!("--bars takes A-B, not \"{bars}\""))?;
    let (from, last) = (
        piece.bar_line(first, "--bars")?,
        piece.bar_line(last, "--bars")?,
    );
    let mut starts = piece.report.bars.iter().map(|bar| bar.start);
    let to = starts
        .find(|&start| start > last)
        .unwrap_or(piece.score.length);
    if from >= to {
        return Err(format!("--bars {bars}: its last bar is before its first"));
    }
    let seconds = |at: Time| {
        let at = piece.score.tempo.seconds_at(at);
        let at = at.ok_or_else(|| format!("--bars {bars}: it is not in the piece"))?;
        Ok::<f64, String>(at.num() as f64 / at.den() as f64)
    };
    Ok([seconds(from)?, seconds(to)?])
}
