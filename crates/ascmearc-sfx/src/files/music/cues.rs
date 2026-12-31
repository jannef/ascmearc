//! `music/cues.toml` (docs/design/music.md §12.1): which piece plays where. A place is a moment
//! of the game the client can tell from what the player sees, never from the world; each has at
//! most one cue, and a cue's piece must be one of the folder's.
//!
//! A cue may name a **performer** instead of a place (docs/dev/music.md "A piece placed
//! in the world"): a creature type that makes music (its `performs`, which says at what
//! instrument and how loud). The client plays the piece where the player hears it perform. A
//! creature type has one cue at most, and one with none is silent. A **troupe** performs one piece
//! together: its cue names each performer's voices, each voice one performer's ([`voices`]).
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

use super::MusicPiece;
use serde::Deserialize;
use std::collections::BTreeMap;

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
    /// In a troupe, the voices of the piece that are this one's; empty for one who plays it alone.
    pub voices: Vec<String>,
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
    performers: Option<BTreeMap<String, Vec<String>>>,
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
        let together = form.performers.is_some();
        let alone = |creature| BTreeMap::from([(creature, Vec::new())]);
        match (form.place, form.performer.map(alone), form.performers) {
            (Some(place), None, None) => {
                if cues.iter().any(|cue| cue.place == place) {
                    return Err(format!("the place `{}` has two cues", name(place)));
                }
                cues.push(Cue { place, piece });
            }
            (None, Some(who), None) | (None, None, Some(who)) => {
                if who.is_empty() {
                    return Err(format!("the `performers` of `{piece}` are nobody"));
                }
                if together && who.values().any(Vec::is_empty) {
                    return Err(format!("each of the `performers` of `{piece}` has a voice"));
                }
                for (creature, voices) in who {
                    if performers.iter().any(|p| p.creature == creature) {
                        return Err(format!("the performer `{creature}` has two cues"));
                    }
                    performers.push(Performer {
                        creature,
                        voices,
                        piece: piece.clone(),
                    });
                }
            }
            _ => {
                return Err(format!(
                    "a cue of `{piece}` names a `place`, a `performer`, or `performers`, and one of them"
                ));
            }
        }
    }
    Ok((cues, performers))
}

/// The first fault in how a troupe shares out the voices of `piece`, which `performers` play: each voice is one
/// performer's, and no one else plays the piece.
pub(super) fn voices(performers: &[Performer], piece: &MusicPiece) -> Result<(), String> {
    let id = &piece.id;
    let mine = || performers.iter().filter(|p| p.piece == *id);
    if mine().all(|p| p.voices.is_empty()) {
        return Ok(());
    }
    if let Some(p) = mine().find(|p| p.voices.is_empty()) {
        return Err(format!("`{}` has no voice of `{id}`", p.creature));
    }
    let all = || piece.scenes.iter().flat_map(|scene| &scene.voices);
    if let Some(none) = mine()
        .flat_map(|p| &p.voices)
        .find(|v| !all().any(|a| a == *v))
    {
        return Err(format!("`{id}` has no voice `{none}`"));
    }
    for voice in all() {
        let whose = mine().flat_map(|p| &p.voices).filter(|v| *v == voice);
        match whose.count() {
            1 => {}
            0 => return Err(format!("the voice `{voice}` of `{id}` is nobody's")),
            _ => return Err(format!("the voice `{voice}` of `{id}` is named twice")),
        }
    }
    Ok(())
}

/// A place's name in the file.
pub fn name(place: Place) -> &'static str {
    match place {
        Place::Title => "title",
        Place::Death => "death",
    }
}
