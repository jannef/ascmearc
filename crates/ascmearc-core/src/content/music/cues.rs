//! `music/cues.toml` (docs/design/music.md §12.1): which piece plays where. A place is a moment
//! of the game the client can tell from what the player sees, never from the world; each has at
//! most one cue, and a cue's piece must be one of the folder's.
//!
//! A cue may name a **performer** instead of a place (docs/dev/music.md "A piece placed
//! in the world"): a creature type that makes music (its `performs`, which says at what
//! instrument and how loud). The client plays the piece where the player hears it perform. A
//! creature type has one cue at most, and one with none is silent.
//!
//! ```toml
//! [[cue]]
//! place = "title"
//! piece = "rheingold_vorspiel"
//!
//! [[cue]]
//! performer = "organist"
//! piece = "tavern_set"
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

/// A performer's cue: the piece a creature type plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Performer {
    /// The creature type's id, as written.
    pub creature: String,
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
    place: Option<Place>,
    performer: Option<String>,
    piece: String,
}

/// The cues of `text`, in the file's order, if it reads and no place (and no performer) has
/// two: the places' cues, then the performers'. That each piece is there is the loader's to
/// check, once the pieces are loaded; each performer is looked for once the creatures are
/// (`Pieces::check_performers`).
pub(super) fn read(text: &str) -> Result<(Vec<Cue>, Vec<Performer>), String> {
    let file: CuesFile = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut cues: Vec<Cue> = Vec::with_capacity(file.cue.len());
    let mut performers: Vec<Performer> = Vec::new();
    for form in file.cue {
        let piece = form.piece;
        match (form.place, form.performer) {
            (Some(place), None) => {
                if cues.iter().any(|cue| cue.place == place) {
                    return Err(format!("the place `{}` has two cues", name(place)));
                }
                cues.push(Cue { place, piece });
            }
            (None, Some(creature)) => {
                if performers.iter().any(|p| p.creature == creature) {
                    return Err(format!("the performer `{creature}` has two cues"));
                }
                performers.push(Performer { creature, piece });
            }
            _ => {
                return Err(format!(
                    "a cue of `{piece}` names a `place` or a `performer`, and not both"
                ));
            }
        }
    }
    Ok((cues, performers))
}

/// A place's name in the file.
pub fn name(place: Place) -> &'static str {
    match place {
        Place::Title => "title",
        Place::Death => "death",
    }
}
