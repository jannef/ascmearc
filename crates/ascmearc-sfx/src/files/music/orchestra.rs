//! `music/orchestra.toml`: who plays and sings, the same in every piece (docs/dev/music.md "The orchestra"). A voice
//! of a score is known by its `V:` id: the instrument or the singer, the seat, the level, and how many play. A piece's
//! own file names only the voices in which it differs, and says only in what.

use super::file::PerformanceFile;
use ascmearc_music::PlayVoice;
use ascmearc_score::fixed::Fixed;
use ascmearc_score::perform::file::{Spanned, VoiceEntry};
use serde::Deserialize;
use std::collections::BTreeSet;

/// Every voice the pieces know by its id. None at all, where a program or a test has only a piece's own.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Orchestra {
    /// `[[voice]]`.
    #[serde(default)]
    pub voice: Vec<Member>,
}

/// `[[voice]]`: one of its voices.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    /// The `V:` id by which every score means it.
    pub id: String,
    /// The sound that plays it, where there are no networks if it has one.
    patch: Option<String>,
    /// The network that sings or plays it.
    network: Option<String>,
    /// dB, for the patch alone.
    louder: Option<Fixed>,
    /// Its seat, -1 left to 1 right.
    pan: Fixed,
    /// Its level, dB.
    #[serde(default)]
    gain: Fixed,
    /// How many play each of its notes.
    players: Option<u32>,
    /// It sings the words under its notes.
    #[serde(default)]
    words: bool,
    /// Its General MIDI program, for the export.
    gm: Option<u32>,
}

impl Orchestra {
    /// Reads the file; an error is told with its line.
    pub fn read(text: &str) -> Result<Orchestra, toml::de::Error> {
        let orchestra: Orchestra = toml::from_str(text)?;
        let mut ids = BTreeSet::new();
        match orchestra.voice.iter().find(|v| !ids.insert(&*v.id)) {
            Some(twice) => Err(serde::de::Error::custom(format!(
                "voice `{}` stands here twice",
                twice.id
            ))),
            None => Ok(orchestra),
        }
    }

    /// The performance `text` of a piece, played by this orchestra: what the piece does not say of its voices is
    /// as it stands here.
    pub fn perform(&self, text: &str) -> Result<PerformanceFile, toml::de::Error> {
        let mut file: PerformanceFile = toml::from_str(text)?;
        let (score, play) = (file.score.get_mut(), file.play.get_mut());
        for own in &mut score.voice {
            let own = own.get_mut();
            if let Some(known) = self.find(own.id.get_ref()) {
                let known = known.seated();
                own.pan = own.pan.take().or(known.pan);
                own.gain = own.gain.take().or(known.gain);
                own.players = own.players.take().or(known.players);
                own.gm = own.gm.take().or(known.gm);
                own.words |= known.words;
            }
        }
        score.known = self.voice.iter().map(Member::seated).collect();
        for own in &mut play.voice {
            let own = own.get_mut();
            if let Some(known) = self.find(own.id.get_ref()) {
                let known = known.playing();
                own.patch = own.patch.take().or(known.patch);
                own.network = own.network.take().or(known.network);
                own.louder = own.louder.or(known.louder);
            }
        }
        file.known = self.voice.iter().map(Member::playing).collect();
        Ok(file)
    }

    fn find(&self, id: &str) -> Option<&Member> {
        self.voice.iter().find(|v| v.id == id)
    }
}

impl Member {
    fn seated(&self) -> VoiceEntry {
        let mut entry = VoiceEntry::new(&self.id);
        entry.pan = Some(here(self.pan));
        entry.gain = Some(here(self.gain));
        entry.players = self.players.map(here);
        entry.words = self.words;
        entry.gm = self.gm.map(here);
        entry
    }

    fn playing(&self) -> PlayVoice {
        let mut voice = PlayVoice::new(&self.id, "");
        voice.patch = self.patch.clone().map(here);
        voice.network = self.network.clone().map(here);
        voice.louder = self.louder;
        voice
    }
}

/// A value of this file has no place in a piece's.
fn here<T>(value: T) -> Spanned<T> {
    Spanned::new(0..0, value)
}

#[cfg(test)]
#[path = "orchestra_tests.rs"]
mod tests;
