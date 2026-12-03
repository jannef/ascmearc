//! A piece's performance file, `music/<id>.toml` (docs/dev/music.md "The performance file"):
//! the file's schema, which is the game's. Two halves, each a top-level table: `[score]`, the
//! score crate's `Performance` (how the score is played: pans, gains, tempo, loop, ...), and
//! `[play]`, the music crate's `Playback` (which patch plays each voice, how many of its notes
//! may sound at once, the hall). Each half is read by its own crate's types, unknown fields
//! refused, every value with its place; the two are joined here by the voices' ids.

use ascmearc_music::Playback;
use ascmearc_score::Diagnostic;
use ascmearc_score::perform::Sources;
use ascmearc_score::perform::file::{Performance, Spanned};
use ascmearc_score::score::Score;
use serde::Deserialize;

/// `music/<id>.toml`: the score's half and the player's.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerformanceFile {
    /// `[score]`: how the score is played, the score crate's.
    pub score: Spanned<Performance>,
    /// `[play]`: what the player needs besides the score, the music crate's.
    pub play: Spanned<Playback>,
}

impl PerformanceFile {
    /// The halves joined by the voices' ids, against `score` (compiled from `[score]`): every
    /// `[[play.voice]]` names a voice of the score, once, and every voice of the score has
    /// one. Each refusal is placed at the reference: an entry at its `id`, a voice with none at
    /// its `[[score.voice]]`'s `id` (the compile has matched one to every voice).
    pub fn join(&self, score: &Score, sources: &Sources<'_>) -> Result<(), Diagnostic> {
        let play = &self.play.get_ref().voice;
        for (k, entry) in play.iter().enumerate() {
            let id = &entry.get_ref().id;
            if !score.channels.iter().any(|c| c.id == *id.get_ref()) {
                let all: Vec<&str> = score.channels.iter().map(|c| c.id.as_str()).collect();
                return Err(sources.performance_error(
                    id.span(),
                    format!(
                        "the score has no voice \"{}\" (its voices: {})",
                        id.get_ref(),
                        all.join(", ")
                    ),
                ));
            }
            if (play[..k].iter()).any(|o| o.get_ref().id.get_ref() == id.get_ref()) {
                return Err(sources.performance_error(
                    id.span(),
                    format!("voice \"{}\" has a second [[play.voice]]", id.get_ref()),
                ));
            }
        }
        for channel in &score.channels {
            if self.play.get_ref().find(&channel.id).is_some() {
                continue;
            }
            let at = (self.score.get_ref().voice.iter())
                .map(|v| &v.get_ref().id)
                .find(|id| *id.get_ref() == channel.id)
                .map_or(0..0, Spanned::span);
            return Err(sources.performance_error(
                at,
                format!(
                    "voice \"{}\" has no [[play.voice]]: give each voice of the score one",
                    channel.id
                ),
            ));
        }
        Ok(())
    }
}
