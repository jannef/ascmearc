//! `seams.toml`: where one piece runs on into another, and the pieces joined there
//! (`ascmearc_score::join`). A **programme** is the pieces a cue names with `+` between them: each
//! leads into the next over their seam, and the last one's loop leads back to the first's beginning. It
//! is one more piece, compiled and packed as any, so nothing after the loader knows of a seam.
//!
//! Its size is the cost: the whole *Rheingold* (2.5 hours at the density of the pieces we have)
//! would be about 25 MiB timed, and its tempo, counted over the common multiple of every piece's
//! tempo base, may pass the exact arithmetic. Past the limits, or to choose the next piece while
//! one plays, a player would have to read ahead over the seams instead; the file would stay as it
//! is.

use super::file::PerformanceFile;
use ascmearc_music::Playback;
use ascmearc_score::join::{JoinError, Seam};
use ascmearc_score::report::Compiled;
use ascmearc_score::score::Score;
use ascmearc_score::time::Time;
use serde::Deserialize;

/// The file as it is written.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SeamsFile {
    #[serde(default)]
    seam: Vec<SeamForm>,
}

/// One seam: README.toml says what each key is.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SeamForm {
    pub from: String,
    leave: String,
    pub into: String,
    enter: String,
    #[serde(default)]
    tied: Vec<String>,
    #[serde(default)]
    voices: Vec<(String, String)>,
}

/// The seams of `text`, no two between the same pieces.
pub(super) fn read(text: &str) -> Result<Vec<SeamForm>, String> {
    let file: SeamsFile = toml::from_str(text).map_err(|e| e.to_string())?;
    for (k, SeamForm { from, into, .. }) in file.seam.iter().enumerate() {
        if (file.seam[..k].iter()).any(|s| (&s.from, &s.into) == (from, into)) {
            return Err(format!("`{from}` has two seams into `{into}`"));
        }
    }
    Ok(file.seam)
}

/// A piece, or some joined: what `pack` takes, and where the first of them is left.
pub(super) struct Joined {
    pub score: Score,
    pub play: Playback,
    pub left: Time,
}

impl SeamForm {
    /// `first` up to the seam, then `next`, which begins with the piece `entered`.
    pub fn join(
        &self,
        first: &(PerformanceFile, Compiled),
        entered: &Compiled,
        next: &Joined,
    ) -> Result<Joined, String> {
        let (file, left) = first;
        let (left, play) = ((left, &left.score), file.play.get_ref());
        if play.hall() != next.play.hall() {
            return Err("one asks for the hall and the other does not".into());
        }
        let seam = Seam {
            leave: left.0.bar_line(&self.leave, "`leave`")?,
            enter: entered.bar_line(&self.enter, "`enter`")?,
            same: self.same((left.1, play), entered, next)?,
            tied: (self.tied.iter())
                .map(|id| voice(left.1, id, &self.from))
                .collect::<Result<_, _>>()?,
        };
        if seam.enter >= next.left {
            return Err(format!(
                "entered at bar line {}, where `{}` has already been left",
                self.enter, self.into
            ));
        }
        let name = |c: u16| &left.1.channels[usize::from(c)].id;
        if let Some(&c) = (seam.tied.iter()).find(|c| !seam.same.iter().any(|s| s.0 == **c)) {
            return Err(format!(
                "voice {} is tied, and no voice of `{}` with its patch and players goes on with it",
                name(c),
                self.into
            ));
        }
        let score = left.1.join(&next.score, &seam).map_err(|e| match e {
            JoinError::Untied(c) => format!(
                "voice {} is tied, and none of its notes held to the line begins again in `{}`",
                name(c),
                self.into
            ),
            e => e.to_string(),
        })?;
        // The entries in the channels' order: the first's, then those only the next has. How many of a
        // voice's notes may sound at once was each piece's own to keep.
        let more = (next.score.channels.iter().enumerate())
            .filter(|(b, _)| !seam.same.iter().any(|s| usize::from(s.1) == *b))
            .map(|(_, c)| patch(&next.play, &c.id));
        let patches = (left.1.channels.iter())
            .map(|c| patch(play, &c.id))
            .chain(more);
        let mut joined = Playback::default();
        joined.hall.clone_from(&play.hall);
        for (channel, patch) in score.channels.iter().zip(patches) {
            joined = joined.voice(&channel.id, patch.unwrap_or_default());
        }
        Ok(Joined {
            score,
            play: joined,
            left: seam.leave,
        })
    }

    /// The channels that go on as one: those `voices` names, whose patch and players must be the same,
    /// then those of one name where they are.
    fn same(
        &self,
        (left, play): (&Score, &Playback),
        entered: &Compiled,
        next: &Joined,
    ) -> Result<Vec<(u16, u16)>, String> {
        let alike = |(a, b): (u16, u16)| {
            let (from, to) = (
                &left.channels[usize::from(a)],
                &next.score.channels[usize::from(b)],
            );
            patch(play, &from.id) == patch(&next.play, &to.id) && from.players == to.players
        };
        let taken = |same: &[(u16, u16)], (a, b)| same.iter().any(|s| s.0 == a || s.1 == b);
        let mut same: Vec<(u16, u16)> = Vec::new();
        for (a, b) in &self.voices {
            let pair = (
                voice(left, a, &self.from)?,
                voice(&entered.score, b, &self.into)?,
            );
            if taken(&same, pair) {
                return Err(format!(
                    "`voices` names {a} and {b}, and one of them is in another pair"
                ));
            }
            if !alike(pair) {
                return Err(format!(
                    "`voices` names {a} and {b}, whose patches or players differ"
                ));
            }
            same.push(pair);
        }
        for (a, channel) in left.channels.iter().enumerate() {
            let b = next.score.channels.iter().position(|c| c.id == channel.id);
            let pair = b.map(|b| (a as u16, b as u16));
            same.extend(pair.filter(|&p| !taken(&same, p) && alike(p)));
        }
        Ok(same)
    }
}

/// The channel of `score`, the piece `piece`, that the seam calls `id`.
fn voice(score: &Score, id: &str, piece: &str) -> Result<u16, String> {
    let channel = score.channels.iter().position(|c| c.id == id);
    (channel.and_then(|c| u16::try_from(c).ok()))
        .ok_or_else(|| format!("`{piece}` has no voice `{id}`"))
}

/// The patch `play` gives the voice `id`.
fn patch<'a>(play: &'a Playback, id: &str) -> Option<&'a str> {
    let entry = play.voice[play.find(id)?].get_ref();
    Some(entry.patch.as_ref()?.get_ref())
}
