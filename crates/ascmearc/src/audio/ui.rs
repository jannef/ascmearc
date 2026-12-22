//! The interface's sounds (docs/design/audio.md §5.2's `ui` trigger, §7; PR 6b): what the
//! interface did this frame, raised at its choke points (the key router and the settings'
//! copy it keeps), turned into plays by the event map (`map.toml`).
//!
//! A pure function of the frame's acts, the content, and the settings: no clock, no world.
//! Nothing here reads the run, so nothing hidden can sound. The burst rules that matter to a
//! frame of the interface are applied here: reduced audio's priority, and the turn's cap (the
//! frame is the interface's turn), the highest priorities first, then the earliest; two plays of
//! one sound in a frame are one. The cooldown is the schedule's (`audio/mod.rs`), at the moment
//! a play starts.

use super::set::Packed;
use super::{bus, duck, jitter, linear};
use crate::frontend::{BUS_ALERTS, BUS_INTERFACE, BUS_WORLD, Play};
use crate::settings::AudioSettings;
use ascmearc_sfx::GameSound;
use ascmearc_sfx::files::{Sounds, UiAct};

/// One thing the interface did: an act and, for a changed volume, the bus its row governs, so
/// that the sound is heard at the new level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ui {
    pub act: UiAct,
    pub bus: Option<u8>,
}

impl Ui {
    /// The act `act`, on its sound's own bus.
    pub fn act(act: UiAct) -> Ui {
        Ui { act, bus: None }
    }

    /// A volume row changed from `before` to `after`, if one did: the first changed of the
    /// master (heard on the interface's bus), Interface, Game (on the world's), and Alerts. The
    /// Music row plays nothing: it is heard at once in the music itself.
    pub fn volume(before: &AudioSettings, after: &AudioSettings) -> Option<Ui> {
        let rows = [
            (before.master, after.master, BUS_INTERFACE),
            (before.interface, after.interface, BUS_INTERFACE),
            (before.game, after.game, BUS_WORLD),
            (before.alerts, after.alerts, BUS_ALERTS),
        ];
        let (_, _, bus) = rows.into_iter().find(|(was, is, _)| was != is)?;
        Some(Ui {
            act: UiAct::Volume,
            bus: Some(bus),
        })
    }
}

/// A play asked for, with what the schedule needs of its sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    /// The play, of the sound's first variation slot: the schedule picks the slot it starts with.
    pub play: Play,
    /// How many slots the sound has, at least 1: their buffers follow the first's.
    pub slots: u32,
    /// Seconds from now.
    pub delay: f64,
    /// The sound's cooldown: the least time between two of its starts.
    pub cooldown: f64,
    /// Whether a shown turn asked for it: new input completes the turn, and drops what of it
    /// still waits (but an alert).
    pub turn: bool,
}

impl Request {
    /// The play of `sound`, the set's `group`, from `buffer` under `settings`, `gain` dB loud but
    /// for its jitter, which `count` picks: at once, in the middle, as wide as made.
    pub fn new(
        sound: &GameSound,
        group: u32,
        buffer: u32,
        gain: f64,
        count: u32,
        settings: &AudioSettings,
    ) -> Self {
        let mix = &sound.mix;
        Self {
            play: Play {
                buffer,
                delay: 0.0,
                gain: linear(gain + jitter(mix, group, count)),
                pan: 0.0,
                width: if settings.mono() { 0.0 } else { 1.0 },
                bus: bus(mix.category),
                priority: mix.priority.min(u32::from(u8::MAX)) as u8,
                group,
                instances: mix.instances.min(u32::from(u8::MAX)) as u8,
                duck: duck(mix, settings),
            },
            slots: sound.sound.variations.max(1),
            delay: 0.0,
            cooldown: mix.cooldown,
            turn: false,
        }
    }
}

/// The plays of `acts` under `settings`, by the map of `sounds`, numbered in `packed`'s set.
/// `count` picks each play's loudness jitter, and moves on with every play.
pub fn requests(
    acts: &[Ui],
    sounds: &Sounds,
    packed: &Packed,
    settings: &AudioSettings,
    count: &mut u32,
) -> Vec<Request> {
    let mix = sounds.mix();
    let mut asked: Vec<(u32, Request)> = Vec::new();
    for ui in acts {
        for entry in sounds.map().ui(ui.act) {
            let (Some(sound), Some(group)) = (sounds.get(&entry.sound), packed.index(&entry.sound))
            else {
                continue;
            };
            if settings.reduced && sound.mix.priority < mix.reduced.priority {
                continue;
            }
            let Some(buffer) = packed.number(&entry.sound, 0, None) else {
                continue;
            };
            // The interface's sounds have no place (§5.4).
            let mut request = Request::new(sound, group, buffer, entry.gain, *count, settings);
            request.delay = entry.delay;
            request.play.bus = ui.bus.unwrap_or(request.play.bus);
            // One sound at one moment is one play, the louder.
            let same = |(g, r): &&mut (u32, Request)| *g == group && r.delay == request.delay;
            match asked.iter_mut().find(same) {
                Some((_, kept)) if kept.play.gain < request.play.gain => *kept = request,
                Some(_) => {}
                None => {
                    *count = count.wrapping_add(1);
                    asked.push((group, request));
                }
            }
        }
    }
    let cap = if settings.reduced {
        mix.reduced.plays
    } else {
        mix.turn.plays
    } as usize;
    if asked.len() > cap {
        // The highest priorities, then the earliest: a stable sort keeps the order among equals.
        let mut ranked: Vec<usize> = (0..asked.len()).collect();
        ranked.sort_by_key(|&i| std::cmp::Reverse(asked[i].1.play.priority));
        ranked.truncate(cap);
        ranked.sort_unstable();
        asked = ranked.into_iter().map(|i| asked[i]).collect();
    }
    asked.into_iter().map(|(_, request)| request).collect()
}
