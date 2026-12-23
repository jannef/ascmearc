//! The director for a shown turn (docs/design/audio.md §5.4, §5.5; PRs 7 and 8): the turn's
//! perceived happenings ([`Perceived`], `turn.rs`) turned into plays by the event map, put where
//! they happened, with the burst rules that keep forty events from being a machine gun and then
//! a wall of noise.
//!
//! A pure function of the happenings, the content, and the settings, so a test gives it a turn
//! and reads the list. In order:
//!
//! 1. **The map**: each happening's entries, at its moment plus the entry's `delay` and its
//!    `delay_per_cell` for each cell the happening is away. Reduced audio keeps only sounds of
//!    `[reduced].priority` and up.
//! 2. **The place** (§5.4) of a `spatial` sound: its pan, `[place].pan_width` at
//!    `[place].pan_cells` to a side, and for a seen happening `[place].distance_db` quieter a
//!    cell away, at most `[place].distance_max`. A **heard** sound takes its volume's gain
//!    (`[heard.*]`) and nothing finer, and its muffle class's rendering where the volume has a
//!    low-pass: core has already carried the noise round corners and through doors. With the
//!    Speakers on Mono nothing is placed left or right.
//! 3. **Merging**: plays of one sound that fall within `[turn].stagger` of each other are one
//!    play, at the earliest one's moment and the loudest one's gain, place, and rendering.
//! 4. **The turn's cap**: at most `[turn].plays` (`[reduced].plays`), the highest priorities,
//!    then the earliest.
//! 5. **Stagger**: what falls within `stagger` of the play before it is put `stagger` after it,
//!    in the order of the moments and then of the events: the ear hears a quick sequence where
//!    it would otherwise hear a smear.
//!
//! The cooldown is the schedule's (`audio/mod.rs`), at the moment a play starts; the voices and
//! instances are the mixer's.

use super::set::Packed;
use super::turn::Perceived;
use super::ui::Request;
use super::{bus, duck, jitter, linear};
use crate::frontend::Play;
use crate::settings::AudioSettings;
use ascmearc_sfx::files::{Heard, HeardVolume, Key, SoundMix, Sounds, Trigger};
use ascmearc_simulation::noise::Volume;

/// A play asked for, before the burst rules have placed it.
#[derive(Clone, Copy, Debug)]
struct Asked<'a> {
    sound: &'a ascmearc_sfx::GameSound,
    /// Its group in the set: the sound's index.
    group: u32,
    /// Seconds after the turn was shown.
    at: f64,
    /// dB.
    gain: f64,
    /// −1 left to 1 right.
    pan: f32,
    /// The muffle class's corner: the rendering it plays. None: the sound's own.
    muffle: Option<f64>,
    /// The happening's place among the turn's: the order among equals.
    order: usize,
}

/// Where `seen` puts a play of a sound under `mix` (§5.4): its pan, its gain in dB, and its
/// muffle class ([`placing`]).
fn place(seen: &Perceived, mix: &SoundMix, spatial: bool, mono: bool) -> (f32, f64, Option<f64>) {
    let heard = (seen.happening.trigger == Trigger::Heard)
        .then(|| seen.happening.fact(Key::Volume))
        .flatten()
        .and_then(|volume| Volume::ALL.get(volume as usize).copied());
    placing(seen.place, heard, mix, spatial, mono)
}

/// The mix's numbers of what is heard at `volume`.
pub(super) fn heard(heard: &Heard, volume: Volume) -> HeardVolume {
    match volume {
        Volume::Faint => heard.faint,
        Volume::Clear => heard.clear,
        Volume::Loud => heard.loud,
    }
}

/// Where a sound at `offset` (cells right of and below the listener; none for one with no
/// place) is put under `mix` (§5.4), `heard` its volume when the player hears it and does not
/// see it: its pan, its gain in dB, and its muffle class. A `spatial` sound seen is panned and
/// is quieter the farther away it is; a heard one is panned and takes its volume's gain and
/// muffle, and nothing of the distance. A sound that is not `spatial` is in the middle at its
/// own gain, but a heard one is still as loud and as muffled as its volume. The one law for
/// the effects and for a piece placed in the world (`music.rs`).
pub(super) fn placing(
    offset: Option<(i32, i32)>,
    heard: Option<Volume>,
    mix: &SoundMix,
    spatial: bool,
    mono: bool,
) -> (f32, f64, Option<f64>) {
    let place = &mix.place;
    let pan = match offset {
        Some((dx, _)) if spatial && !mono => {
            (f64::from(dx) / place.pan_cells).clamp(-1.0, 1.0) * place.pan_width
        }
        _ => 0.0,
    } as f32;
    match heard {
        Some(volume) => {
            let heard = self::heard(&mix.heard, volume);
            (pan, heard.gain, heard.lowpass)
        }
        None if spatial => {
            let cells = offset.map_or(0, |(dx, dy)| dx.abs().max(dy.abs()));
            let away = f64::from(cells) * place.distance_db;
            (pan, -away.min(place.distance_max), None)
        }
        None => (pan, 0.0, None),
    }
}

/// The plays of a shown turn's happenings `seen` under `settings`, by the map of `sounds`,
/// numbered in `packed`'s set. `count` picks each play's loudness jitter, and moves on with every
/// play.
pub fn requests(
    seen: &[Perceived],
    sounds: &Sounds,
    packed: &Packed,
    settings: &AudioSettings,
    count: &mut u32,
) -> Vec<Request> {
    let mix = sounds.mix();
    let stagger = mix.turn.stagger;
    let mut asked: Vec<Asked> = Vec::new();
    for (order, seen) in seen.iter().enumerate() {
        for entry in sounds.map().plays(&seen.happening) {
            let (Some(sound), Some(group)) = (sounds.get(&entry.sound), packed.index(&entry.sound))
            else {
                continue;
            };
            if settings.reduced && sound.mix.priority < mix.reduced.priority {
                continue;
            }
            let (pan, gain, muffle) = place(seen, mix, sound.mix.spatial, settings.mono());
            let play = Asked {
                sound,
                group,
                at: seen.at + entry.delay + entry.delay_per_cell * f64::from(seen.cells()),
                gain: entry.gain + gain,
                pan,
                muffle,
                order,
            };
            // One sound within the stagger of another of it is one play: the earliest, the
            // loudest's gain, place, and rendering.
            match (asked.iter_mut()).find(|a| a.group == group && (a.at - play.at).abs() <= stagger)
            {
                Some(kept) => {
                    kept.at = kept.at.min(play.at);
                    if play.gain > kept.gain {
                        (kept.gain, kept.pan, kept.muffle) = (play.gain, play.pan, play.muffle);
                    }
                }
                None => asked.push(play),
            }
        }
    }
    let cap = if settings.reduced {
        mix.reduced.plays
    } else {
        mix.turn.plays
    } as usize;
    // The highest priorities, then the earliest, then the first.
    asked.sort_by(|a, b| {
        (b.sound.mix.priority.cmp(&a.sound.mix.priority))
            .then(a.at.total_cmp(&b.at))
            .then(a.order.cmp(&b.order))
    });
    asked.truncate(cap);
    asked.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.order.cmp(&b.order)));
    let mut last: Option<f64> = None;
    for play in &mut asked {
        if let Some(last) = last
            && play.at < last + stagger
        {
            play.at = last + stagger;
        }
        last = Some(play.at);
    }
    let mut requests = Vec::with_capacity(asked.len());
    for play in asked {
        let Some(buffer) = packed.number(&play.sound.sound.id, 0, play.muffle) else {
            continue;
        };
        let gain = play.gain + jitter(&play.sound.mix, play.group, *count);
        *count = count.wrapping_add(1);
        requests.push(Request {
            play: Play {
                buffer,
                delay: 0.0,
                gain: linear(gain),
                pan: play.pan,
                width: if settings.mono() { 0.0 } else { 1.0 },
                bus: bus(play.sound.mix.category),
                priority: play.sound.mix.priority.min(u32::from(u8::MAX)) as u8,
                group: play.group,
                instances: play.sound.mix.instances.min(u32::from(u8::MAX)) as u8,
                duck: duck(&play.sound.mix, settings),
            },
            slots: play.sound.sound.variations.max(1),
            delay: play.at,
            cooldown: play.sound.mix.cooldown,
            turn: true,
        });
    }
    requests
}
