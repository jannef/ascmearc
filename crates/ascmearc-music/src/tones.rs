//! What the tones that a score asks for ([`Score::tones`](ascmearc_score::score::Score::tones)) do to
//! each instrument: a mute on the strings, a hand in a horn's bell. A tone changes how strong a sound
//! is at each frequency, and nothing else: up to [`BELLS`] peaking filters in a row, the synth's own
//! ([`Formant`]). A patch has them after its own formants. A network's voice has the same curve laid on
//! its partials and its breath before they sound. So one row of numbers serves both, and a note with
//! no tone has none of it.
//!
//! A tone is a note's, from its beginning to its end. How loud a patch is, is measured without it: a
//! mute takes from an instrument's loudness what it takes.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ascmearc_synth::check::range;
use ascmearc_synth::sound::{FORMANT_PLACES, MAX_FORMANTS};
use ascmearc_synth::{Formant, Sound};

/// The most filters of a tone.
pub const BELLS: usize = MAX_FORMANTS;

/// The tones of every instrument, as a file has them.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Tones {
    /// One for each tone of one or more instruments.
    #[cfg_attr(feature = "serde", serde(default))]
    pub tone: Vec<Tone>,
}

/// What one tone does to some patches, and to the networks that play in their place.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Tone {
    /// What a score calls it: `muted`.
    pub id: String,
    /// The patches that have it.
    pub patches: Vec<String>,
    /// Its filters, one after the other.
    pub bells: Vec<Formant>,
}

impl Tones {
    /// Whether every number is within what a filter takes, and no instrument has a tone twice.
    ///
    /// # Errors
    ///
    /// Which is not, and why.
    pub fn check(&self) -> Result<(), String> {
        for (k, tone) in self.tone.iter().enumerate() {
            let id = &tone.id;
            check(&tone.bells).map_err(|why| format!("the tone `{id}`: {why}"))?;
            for patch in &tone.patches {
                let before = self.tone[..k].iter().find(|other| other.id == *id);
                if before.is_some_and(|other| other.patches.contains(patch)) {
                    return Err(format!("a second tone `{id}` of the patch `{patch}`"));
                }
            }
        }
        Ok(())
    }

    /// The filters of the tone `id` on the patch `patch`.
    #[must_use]
    pub fn find(&self, id: &str, patch: &str) -> Option<&[Formant]> {
        let of = |tone: &&Tone| tone.id == id && tone.patches.iter().any(|own| own == patch);
        self.tone.iter().find(of).map(|tone| &*tone.bells)
    }
}

/// Whether `bells` are a tone's.
pub(crate) fn check(bells: &[Formant]) -> Result<(), String> {
    if !(1..=BELLS).contains(&bells.len()) {
        return Err(format!("{} bells: 1 to {BELLS}", bells.len()));
    }
    for bell in bells {
        for (field, value, range) in [
            ("freq", bell.freq, range::CORNER),
            ("gain", bell.gain, range::FORMANT_GAIN),
            ("q", bell.q, range::Q),
        ] {
            if !range.holds(value) {
                return Err(format!(
                    "{field} = {value} is outside {} to {}",
                    range.min, range.max
                ));
            }
        }
    }
    Ok(())
}

/// `patch` with `bells` after the formants of each of its layers; `None` for one that has no room for
/// them.
pub(crate) fn toned(patch: &Sound, bells: &[Formant]) -> Option<Sound> {
    let mut patch = patch.clone();
    for layer in &mut patch.layers {
        let own = layer.formants.iter().flatten().count();
        if own + bells.len() > FORMANT_PLACES {
            return None;
        }
        let places = layer.formants.iter_mut().filter(|place| place.is_none());
        places
            .zip(bells)
            .for_each(|(place, bell)| *place = Some(*bell));
    }
    Some(patch)
}
