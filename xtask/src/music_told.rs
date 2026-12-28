//! What a file tells the networks' voices of a piece in place of what they work out (`cargo xtask music --wav --told
//! FILE`): how each breath in it is performed, moment by moment, as measured on a recording or by another
//! performer. Everything else is the game's, the voice, the words, and all that follows. `--tell` writes such a file of what the
//! game itself performs, and that one told again is the same WAV, but for a voice of several players: it is
//! what the first of them performs, and all are told it.
//!
//! ```toml
//! [[breath]]
//! voice = "2"  # the score's voice
//! number = 1   # its first breath
//! first = -0.2 # when its first moment is, in seconds from the breath's beginning
//! # one for each hundredth of a second: MIDI key, dB over the singer's middle loudness, and dB over its middle brightness
//! moments = [[60.0, -3.5, 0.2], [60.1, -3.0, 0.2]]
//! ```
//!
//! Whose voice sings is for the piece's own performance file to say, which names the network of each voice.

use std::collections::BTreeMap;
use std::path::Path;

use ascmearc_music::sing::Performance;
use ascmearc_music::{Cast, TimedScore};
use ascmearc_neural::Moment;
use ascmearc_score::score::Score;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Told {
    breath: Vec<Breath>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Breath {
    voice: String,
    number: u32,
    first: f32,
    moments: Vec<[f32; 3]>,
}

/// The voice of each breath of `timed`, and which of that voice's it is, from 1 on: the same whichever other voices
/// the score has beside it.
fn names<B: AsRef<[u8]>>(score: &Score, timed: &TimedScore<B>) -> Vec<(String, u32)> {
    let mut counts = BTreeMap::new();
    let breaths = (0..timed.breaths()).filter_map(|k| timed.breath(k));
    let name = |channel: u16| {
        let count = counts.entry(channel).or_insert(0);
        *count += 1;
        (score.channels[usize::from(channel)].id.clone(), *count)
    };
    breaths.map(|breath| breath.channel).map(name).collect()
}

/// `cast` told what the file `path` says of the breaths of `timed`, the timed `score`.
pub(crate) fn told<B: AsRef<[u8]>>(
    path: &Path,
    score: &Score,
    timed: &TimedScore<B>,
    cast: Cast,
) -> Result<Cast, String> {
    let wrong = |what: String| format!("{}: {what}", path.display());
    let text = std::fs::read_to_string(path).map_err(|e| wrong(e.to_string()))?;
    let file: Told = toml::from_str(&text).map_err(|e| wrong(e.to_string()))?;
    let names = names(score, timed);
    let mut given = BTreeMap::new();
    for breath in file.breath {
        let name = (breath.voice, breath.number);
        let place = names.iter().position(|own| *own == name);
        let place = place.ok_or_else(|| {
            wrong(format!(
                "voice {} has no breath {} that a network sings",
                name.0, name.1
            ))
        })?;
        let moments = breath.moments.iter();
        let moments = moments.map(|&[key, level, bright]| Moment { key, level, bright });
        let performance = Performance {
            first: breath.first,
            moments: moments.collect(),
        };
        if given.insert(place as u32, performance).is_some() {
            return Err(wrong(format!(
                "breath {} of voice {} is told twice",
                name.1, name.0
            )));
        }
    }
    Ok(cast.given(given))
}

/// The file of what `cast` performs in `timed`, the timed `score`.
pub(crate) fn tell<B: AsRef<[u8]>>(
    score: &Score,
    timed: &TimedScore<B>,
    cast: &Cast,
) -> Result<String, String> {
    let performed = cast.performs(timed).map_err(|e| e.to_string())?;
    let names = names(score, timed);
    let breath = performed.into_iter().map(|(place, performance)| {
        let (voice, number) = names[place as usize].clone();
        let moments = performance.moments.iter();
        Breath {
            voice,
            number,
            first: performance.first,
            moments: moments.map(|m| [m.key, m.level, m.bright]).collect(),
        }
    });
    let told = Told {
        breath: breath.collect(),
    };
    toml::to_string(&told).map_err(|e| e.to_string())
}
