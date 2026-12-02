//! `music/cues.toml` (docs/design/music.md §12.1): which piece plays where. A place is a moment
//! of the game the client can tell from what the player sees, never from the world; each has at
//! most one cue, and a cue's piece must be one of the folder's.
//!
//! A cue may name a **performer** instead of a place (#2457; docs/dev/music.md "A piece placed
//! in the world"): a creature type that plays the piece at an instrument, a terrain beside it,
//! as loud there as `loudness` (a noise's loudness, `crate::noise`). The player hears it as
//! they hear any noise, and the client places it at the instrument. A creature type is the
//! performer of one cue at most.
//!
//! ```toml
//! [[cue]]
//! place = "title"
//! piece = "rheingold_vorspiel"
//!
//! [[cue]]
//! performer = "organist"
//! instrument = "portative_organ"
//! loudness = 160
//! piece = "tavern_set"
//! ```

use crate::content::{CreatureId, TerrainId};
use crate::noise::MAX_LOUDNESS;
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

/// A performer's cue: a creature type that plays a piece at an instrument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Performer {
    /// The creature type's id, as written.
    pub creature: String,
    /// The instrument's terrain id, as written: the performer plays while it stands beside
    /// one.
    pub instrument: String,
    /// How loud the playing is at the instrument (1 to `noise::MAX_LOUDNESS`).
    pub loudness: u16,
    /// The piece's id, the files' stem.
    pub piece: String,
    /// The creature type and the terrain, once the content's are loaded (`Pieces::resolve`).
    pub ids: Option<(CreatureId, TerrainId)>,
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
    instrument: Option<String>,
    loudness: Option<u16>,
    piece: String,
}

/// The cues of `text`, in the file's order, if it reads and no place (and no performer) has
/// two: the places' cues, then the performers'. That each piece is there is the loader's to
/// check, once the pieces are loaded; each performer and instrument is looked for once the
/// creatures and the terrain are (`Pieces::resolve`: one not there plays nowhere).
pub(super) fn read(text: &str) -> Result<(Vec<Cue>, Vec<Performer>), String> {
    let file: CuesFile = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut cues: Vec<Cue> = Vec::with_capacity(file.cue.len());
    let mut performers: Vec<Performer> = Vec::new();
    for form in file.cue {
        let CueForm {
            place,
            performer,
            instrument,
            loudness,
            piece,
        } = form;
        match (place, performer) {
            (Some(place), None) => {
                if instrument.is_some() || loudness.is_some() {
                    return Err(format!(
                        "the place `{}`'s cue has an `instrument` or a `loudness`: only a \
                         performer's has",
                        name(place)
                    ));
                }
                if cues.iter().any(|cue| cue.place == place) {
                    return Err(format!("the place `{}` has two cues", name(place)));
                }
                cues.push(Cue { place, piece });
            }
            (None, Some(creature)) => {
                let (Some(instrument), Some(loudness)) = (instrument, loudness) else {
                    return Err(format!(
                        "the performer `{creature}`'s cue needs an `instrument` and a `loudness`"
                    ));
                };
                if !(1..=MAX_LOUDNESS).contains(&loudness) {
                    return Err(format!(
                        "the performer `{creature}`'s `loudness` is {loudness}: 1 to {MAX_LOUDNESS}"
                    ));
                }
                if performers.iter().any(|p| p.creature == creature) {
                    return Err(format!("the performer `{creature}` has two cues"));
                }
                performers.push(Performer {
                    creature,
                    instrument,
                    loudness,
                    piece,
                    ids: None,
                });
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
