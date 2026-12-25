//! The numbers of a singing patch as one flat, bounded list, for whoever searches for a voice: each
//! with a name, its value, and the least and most the loader lets it be; and the patch set back
//! from such a list. The whole choices (the part, the vowels, how many octaves, every which cycle
//! growls) are not in it: they are the patch's.
//!
//! ```
//! use ascmearc_synth::numbers::{numbers, set_numbers};
//! use ascmearc_synth::{Layer, Move, Part, Singer, Sound, Vowel, Wave};
//!
//! let mut layer = Layer::new(Wave::Glottal);
//! layer.freq = Some(Move::fixed(220.0));
//! layer.singer = Some(Box::new(Singer::new(Part::Alto, Vowel::Ah)));
//! let mut patch = Sound::new("alto", vec![layer]);
//! let mut list = numbers(&patch);
//! let size = list.iter_mut().find(|n| n.name == "layer.1.singer.size").unwrap();
//! assert_eq!((size.value, size.low, size.high), (1.0, 0.7, 1.4));
//! size.value = 0.9;
//! set_numbers(&mut patch, &list).unwrap();
//! assert_eq!(numbers(&patch), list);
//! ```

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::check::{Range, range};
use crate::singer_numbers::Which;
use crate::sound::{Layer, Move, Sound};

/// One number of a patch.
#[derive(Clone, Debug, PartialEq)]
pub struct Number {
    /// Its path in the patch, layers, vowels, and formants counted from 1:
    /// `layer.1.singer.formants.2.freq`.
    pub name: String,
    /// Its value.
    pub value: f64,
    /// The least it may be.
    pub low: f64,
    /// The most.
    pub high: f64,
}

/// Every number of `patch`'s singing layers, in a fixed order: each layer's own (its pulse, its
/// envelope, its filters, its breath) and then its singer's. A number its patch leaves out and that
/// has no default is not there.
pub fn numbers(patch: &Sound) -> Vec<Number> {
    let mut list = Vec::new();
    each(&mut patch.clone(), &mut |name, value, range| {
        list.push(Number {
            name,
            value: *value,
            low: range.min,
            high: range.max,
        });
    });
    list
}

/// Sets each number of `patch` that `list` names to its value there; the others stay. The first
/// name that is none of `patch`'s numbers is given back, and nothing is set then. The values are
/// [`validate_patch`](crate::validate_patch)'s to check.
pub fn set_numbers(patch: &mut Sound, list: &[Number]) -> Result<(), String> {
    let mut known = Vec::new();
    each(&mut patch.clone(), &mut |name, _, _| known.push(name));
    if let Some(number) = list.iter().find(|number| !known.contains(&number.name)) {
        return Err(number.name.clone());
    }
    each(patch, &mut |name, value, _| {
        if let Some(number) = list.iter().find(|number| number.name == name) {
            *value = number.value;
        }
    });
    Ok(())
}

fn each(patch: &mut Sound, call: &mut dyn FnMut(String, &mut f64, Range)) {
    for (k, layer) in patch.layers.iter_mut().enumerate() {
        if layer.singer.is_none() {
            continue;
        }
        let mut named = |field: &str, value: &mut f64, range| {
            call(format!("layer.{}.{field}", k + 1), value, range)
        };
        own(layer, &mut named);
        let Some(singer) = &mut layer.singer else {
            continue;
        };
        singer.numbers(&mut |field, which, value, range| {
            let path = match which {
                Which::One => field.to_string(),
                Which::Formant(0, n, name) => format!("singer.formants.{}.{name}", n + 1),
                Which::Formant(say, n, name) => {
                    format!("singer.vowels.{say}.formants.{}.{name}", n + 1)
                }
                Which::Say(say, name) => format!("singer.vowels.{say}.{name}"),
            };
            named(&path, value, range);
        });
    }
}

/// The numbers of a singing layer beside its singer's. Not its `freq`, which is the patch's root, nor
/// its `at` and `hold`, its crush, its jumps, and its unison, which are no part of a voice.
fn own(layer: &mut Layer, named: &mut impl FnMut(&str, &mut f64, Range)) {
    // A plain number is one number: both ends move with it.
    let mut moving = |name: &str, value: &mut Option<Move>, range| {
        let Some(value) = value else { return };
        if value.from == value.to && value.over.is_none() {
            named(name, &mut value.from, range);
            value.to = value.from;
            return;
        }
        named(&format!("{name}.from"), &mut value.from, range);
        named(&format!("{name}.to"), &mut value.to, range);
        if let Some(over) = &mut value.over {
            named(&format!("{name}.over"), over, range::OVER);
        }
    };
    moving("duty", &mut layer.duty, range::DUTY);
    moving("lowpass", &mut layer.lowpass, range::CORNER);
    moving("highpass", &mut layer.highpass, range::CORNER);
    if let Some(resonance) = &mut layer.resonance {
        named("resonance", resonance, range::RESONANCE);
    }
    named("level", &mut layer.level, range::LEVEL);
    named("attack", &mut layer.attack, range::ATTACK);
    named("decay", &mut layer.decay, range::DECAY);
    if let Some(bright) = &mut layer.bright {
        named("bright", bright, range::BRIGHT);
    }
    if let Some(drive) = &mut layer.drive {
        named("drive", drive, range::DRIVE);
    }
    if let Some(tremolo) = &mut layer.tremolo {
        named("tremolo.depth", &mut tremolo.depth, range::TREMOLO_DEPTH);
        named("tremolo.rate", &mut tremolo.rate, range::TREMOLO_RATE);
    }
    for (n, formant) in layer.formants.iter_mut().flatten().enumerate() {
        let n = n + 1;
        named(
            &format!("formants.{n}.freq"),
            &mut formant.freq,
            range::CORNER,
        );
        named(
            &format!("formants.{n}.gain"),
            &mut formant.gain,
            range::FORMANT_GAIN,
        );
        named(&format!("formants.{n}.q"), &mut formant.q, range::Q);
    }
    if let Some(vibrato) = &mut layer.vibrato {
        named("vibrato.depth", &mut vibrato.depth, range::VIBRATO_DEPTH);
        named("vibrato.rate", &mut vibrato.rate, range::VIBRATO_RATE);
        named("vibrato.after", &mut vibrato.after, range::VIBRATO_AFTER);
    }
    if let Some(scoop) = &mut layer.scoop {
        named("scoop.semitones", &mut scoop.semitones, range::SCOOP);
        named("scoop.over", &mut scoop.over, range::SCOOP_OVER);
    }
    if let Some(breath) = &mut layer.breath {
        named("breath.level", &mut breath.level, range::BREATH_LEVEL);
        named("breath.centre", &mut breath.centre, range::CORNER);
        if let Some(q) = &mut breath.q {
            named("breath.q", q, range::Q);
        }
        if let Some(onset) = &mut breath.onset {
            named("breath.onset.level", &mut onset.level, range::ONSET_LEVEL);
            named("breath.onset.fall", &mut onset.fall, range::SCOOP_OVER);
        }
    }
}
