//! What the song talents do (they enhance Music's songs), in the wiki's words
//! (`ascmearc_simulation::talent::SongEffect`): one arm a variant, beside the area's enum and sum
//! in `ascmearc-simulation/src/talent/song.rs`.

use super::buff;
use ascmearc_simulation::content::Content;
use ascmearc_simulation::talent::SongEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &SongEffect) -> String {
    match effect.clone() {
        SongEffect::CheaperSong { song, by } => {
            let name = (content.songs().id(&song))
                .map_or(song.clone(), |id| content.songs().get(id).name.clone());
            format!("{name} (a song, Music's use) costs {by} less, never below 1")
        }
        SongEffect::Virtuoso { status: id } => format!(
            "every song costs nothing and gives a degree more; a song on yourself gives {} instead",
            buff(content, &content.status(id.id()).id)
        ),
    }
}
