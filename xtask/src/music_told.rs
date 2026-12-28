//! What a file tells the networks' voices of a piece in place of what they work out (`cargo xtask music --wav --told
//! FILE`): how each breath in it is performed, moment by moment, and when its sounds are said, as measured on a
//! recording or by another performer. What it leaves out, the game works out, and all that follows is the game's.
//! `--tell` writes such a file of what the game itself works out, and that one told again is the same WAV, but for a
//! voice of several players: it is what the first of them performs, and all are told it.
//!
//! ```toml
//! [[breath]]
//! voice = "2"  # the score's voice
//! number = 1   # its first breath
//! first = -0.2 # when its first moment is, in seconds from the breath's beginning
//! # one for each hundredth of a second: MIDI key, dB over the singer's middle loudness, and dB over its middle brightness
//! moments = [[60.0, -3.5, 0.2], [60.1, -3.0, 0.2]]
//! # all its sounds in order, each with when it begins and ends
//! sounds = [["m", -0.08, 0.0], ["a", 0.0, 1.5]]
//! ```
//!
//! Whose voice sings is for the piece's own performance file to say, which names the network of each voice.

use std::collections::BTreeMap;
use std::path::Path;

use ascmearc_music::sing::Performance;
use ascmearc_music::{Cast, Given, TimedScore};
use ascmearc_neural::{Moment, Sign};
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
    first: Option<f32>,
    moments: Option<Vec<[f32; 3]>>,
    sounds: Option<Vec<(String, f32, f32)>>,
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

/// The signs of the sounds of a file, with their times. Which r one is, before a vowel or not, what follows tells.
fn said(sounds: &[(String, f32, f32)]) -> Result<Vec<(Sign, [f32; 2])>, String> {
    let sign = |ipa: &str| Sign::of(ipa).ok_or_else(|| format!("nobody says \"{ipa}\""));
    let mut said = Vec::new();
    for (k, (ipa, from, to)) in sounds.iter().enumerate() {
        let next = sounds.get(k + 1).map(|(ipa, ..)| sign(ipa)).transpose()?;
        let own = match next.is_some_and(Sign::is_vowel) {
            true => sign(ipa)?,
            false => sign(ipa)?.closes(),
        };
        said.push((own, [*from, *to]));
    }
    Ok(said)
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
        let performance = match (breath.first, breath.moments) {
            (Some(first), Some(moments)) => {
                let moments = moments.into_iter();
                let moments = moments.map(|[key, level, bright]| Moment { key, level, bright });
                Some(Performance {
                    first,
                    moments: moments.collect(),
                })
            }
            (None, None) => None,
            _ => return Err(wrong("first and moments go together".into())),
        };
        let told = Given {
            performance,
            said: breath
                .sounds
                .map(|sounds| said(&sounds))
                .transpose()
                .map_err(wrong)?,
        };
        if given.insert(place as u32, told).is_some() {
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
    let mut file = String::new();
    for (place, given) in performed {
        let begins = timed.breath(place).map_or(0.0, |breath| breath.at as f64);
        let (voice, number) = names[place as usize].clone();
        let moments = |performance: &Performance| {
            let moments = performance.moments.iter();
            moments.map(|m| [m.key, m.level, m.bright]).collect()
        };
        let sound = |(sign, [from, to]): (Sign, [f32; 2])| (sign.ipa().to_string(), from, to);
        let breath = Breath {
            voice,
            number,
            first: given
                .performance
                .as_ref()
                .map(|performance| performance.first),
            moments: given.performance.as_ref().map(moments),
            sounds: given.said.map(|said| said.into_iter().map(sound).collect()),
        };
        let told = Told {
            breath: vec![breath],
        };
        let told = toml::to_string(&told).map_err(|e| e.to_string())?;
        let begins = begins / f64::from(timed.rate());
        file += &format!("# begins {begins:.4} s after the piece's first beat\n{told}\n");
    }
    Ok(file)
}
