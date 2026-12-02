//! The director for a shown turn (docs/design/audio.md §5.5, PR 7): the turn's perceived
//! happenings ([`Perceived`], `turn.rs`) turned into plays by the event map, with the burst rules
//! that keep forty events from being a machine gun and then a wall of noise.
//!
//! A pure function of the happenings, the content, and the settings, so a test gives it a turn
//! and reads the list. In order:
//!
//! 1. **The map**: each happening's entries, at its moment plus the entry's `delay`. Reduced
//!    audio keeps only sounds of `[reduced].priority` and up.
//! 2. **Merging**: plays of one sound that fall within `[turn].stagger` of each other are one
//!    play, at the earliest one's moment and the loudest one's gain.
//! 3. **The turn's cap**: at most `[turn].plays` (`[reduced].plays`), the highest priorities,
//!    then the earliest.
//! 4. **Stagger**: what falls within `stagger` of the play before it is put `stagger` after it,
//!    in the order of the moments and then of the events: the ear hears a quick sequence where
//!    it would otherwise hear a smear.
//!
//! The cooldown is the schedule's (`audio/mod.rs`), at the moment a play starts; the voices and
//! instances are the mixer's. Every play is in the middle (pan and distance are PR 8's).

use super::set::Packed;
use super::turn::Perceived;
use super::ui::Request;
use super::{bus, linear};
use crate::frontend::Play;
use crate::settings::AudioSettings;
use ascmearc_core::content::Content;

/// A play asked for, before the burst rules have placed it.
#[derive(Clone, Copy, Debug)]
struct Asked<'a> {
    sound: &'a ascmearc_synth::Sound,
    /// Its group in the set: the sound's index.
    group: u32,
    /// Seconds after the turn was shown.
    at: f64,
    /// dB.
    gain: f64,
    /// The happening's place among the turn's: the order among equals.
    order: usize,
}

/// The plays of a shown turn's happenings `seen` under `settings`, by `content`'s map, numbered
/// in `packed`'s set. `count` picks each play's variation slot and moves on with every play.
pub fn requests(
    seen: &[Perceived],
    content: &Content,
    packed: &Packed,
    settings: &AudioSettings,
    count: &mut u32,
) -> Vec<Request> {
    let sounds = content.sounds();
    let mix = sounds.mix();
    let stagger = mix.turn.stagger;
    let mut asked: Vec<Asked> = Vec::new();
    for (order, seen) in seen.iter().enumerate() {
        for entry in sounds.map().plays(&seen.happening) {
            let (Some(sound), Some(group)) = (sounds.get(&entry.sound), packed.index(&entry.sound))
            else {
                continue;
            };
            if settings.reduced && sound.priority < mix.reduced.priority {
                continue;
            }
            let play = Asked {
                sound,
                group,
                at: seen.at + entry.delay,
                gain: entry.gain,
                order,
            };
            // One sound within the stagger of another of it is one play: the earliest, the
            // loudest.
            match (asked.iter_mut()).find(|a| a.group == group && (a.at - play.at).abs() <= stagger)
            {
                Some(kept) => {
                    kept.at = kept.at.min(play.at);
                    kept.gain = kept.gain.max(play.gain);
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
        (b.sound.priority.cmp(&a.sound.priority))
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
        let slot = *count % play.sound.variations.max(1);
        let Some(buffer) = packed.number(&play.sound.id, slot) else {
            continue;
        };
        *count = count.wrapping_add(1);
        requests.push(Request {
            play: Play {
                buffer,
                delay: 0.0,
                gain: linear(play.gain),
                // In the middle until the places of PR 8 (§5.4).
                pan: 0.0,
                width: if settings.mono { 0.0 } else { 1.0 },
                bus: bus(play.sound.category),
                priority: play.sound.priority.min(u32::from(u8::MAX)) as u8,
                group: play.group,
                instances: play.sound.instances.min(u32::from(u8::MAX)) as u8,
                duck: linear(-play.sound.duck),
            },
            delay: play.at,
            cooldown: play.sound.cooldown,
            turn: true,
        });
    }
    requests
}
