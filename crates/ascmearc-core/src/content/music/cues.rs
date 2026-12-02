//! `music/cues.toml` (docs/design/music.md §12.1): which piece plays where. A place is a moment
//! of the game the client can tell from what the player sees, never from the world; each has at
//! most one cue, and a cue's piece must be one of the folder's.
//!
//! ```toml
//! [[cue]]
//! place = "title"
//! piece = "rheingold_vorspiel"
//! ```

use serde::Deserialize;

/// Where music is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// There is no run: the main menu and every screen over it (Settings, Controls, the new
    /// run's screens).
    Title,
    /// The death screen is open: the run has ended, and its epitaph is shown.
    Death,
}

/// One cue: the piece that plays in a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cue {
    pub place: Place,
    /// The piece's id, the files' stem.
    pub piece: String,
}

/// The file as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CuesFile {
    #[serde(default)]
    cue: Vec<CueForm>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CueForm {
    place: Place,
    piece: String,
}

/// The cues of `text`, in the file's order, if it reads and no place has two. That each piece
/// is there is the loader's to check, once the pieces are loaded.
pub(super) fn read(text: &str) -> Result<Vec<Cue>, String> {
    let file: CuesFile = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut cues: Vec<Cue> = Vec::with_capacity(file.cue.len());
    for CueForm { place, piece } in file.cue {
        if cues.iter().any(|cue| cue.place == place) {
            return Err(format!("the place `{}` has two cues", name(place)));
        }
        cues.push(Cue { place, piece });
    }
    Ok(cues)
}

/// A place's name in the file.
pub fn name(place: Place) -> &'static str {
    match place {
        Place::Title => "title",
        Place::Death => "death",
    }
}
