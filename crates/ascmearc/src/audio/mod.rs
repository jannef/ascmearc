//! The client's sound (docs/design/audio.md §2, `docs/dev/audio.md` "In the game"): what the
//! game's thread does for a sound, which is to say what should be heard and nothing more. It
//! renders nothing, holds no buffer, and frees none (the owner's rule): the host's set-up
//! thread renders, with the maker this module gives it, and its audio thread mixes.
//!
//! - `set.rs`: the sound set packed once, and a buffer's number.
//! - `makers.rs`: the makers given to the host.
//!
//! Each frame [`Sound::frame`] says the levels (from the `[audio]` settings), the mixer's
//! numbers when they changed (from the content's mix and limits files: the first of them is
//! what lets the host open a device), and the sound set once a device is open. With the sound
//! off the mixer's numbers are never sent, so no device opens and nothing is rendered; turned
//! off later, the master is 0. `--no-audio` gives the host no maker at all.

mod makers;
mod set;

use crate::frontend::{
    Audio, AudioParams, BUS_ALERTS, BUS_COMBAT, BUS_INTERFACE, BUS_MAGIC, BUS_WORLD, BUSES,
    BufferMaker, InputEvent, MixParams,
};
use crate::settings::AudioSettings;
use ascmearc_core::content::Content;
use ascmearc_synth::Category;
pub use makers::SetMaker;
pub use set::Packed;
use std::sync::Arc;

/// The client's side of the sound.
#[derive(Debug)]
pub struct Sound {
    /// `--no-audio`: the host gets no maker.
    off: bool,
    /// Whether the host has said a device is open (`AudioOpened`), and not closed since.
    open: bool,
    /// The content the numbers and the set are of; another (the Mods screen's Apply) sends
    /// them again.
    content: Option<Arc<Content>>,
    /// The mixer's numbers last sent: they are sent again only when they change.
    mix: Option<MixParams>,
    /// The content's set, packed when it is first sent.
    packed: Option<Packed>,
    /// Whether the content's set has been sent. The host keeps it across devices: a device
    /// that opens again needs nothing from the client.
    sent: bool,
}

impl Sound {
    /// The client's sound; `no_audio` is `--no-audio`.
    pub fn new(no_audio: bool) -> Sound {
        Sound {
            off: no_audio,
            open: false,
            content: None,
            mix: None,
            packed: None,
            sent: false,
        }
    }

    /// The maker the host renders the set's buffers with, asked for once when it starts; none
    /// with `--no-audio`.
    pub fn maker(&self) -> Option<Box<dyn BufferMaker>> {
        (!self.off).then(|| Box::new(SetMaker::default()) as Box<dyn BufferMaker>)
    }

    /// The host's news: a device opened or closed.
    pub fn event(&mut self, event: &InputEvent) {
        match event {
            InputEvent::AudioOpened { .. } => self.open = true,
            InputEvent::AudioClosed => self.open = false,
            _ => {}
        }
    }

    /// This frame's sound, for `content` under `settings`.
    pub fn frame(&mut self, settings: &AudioSettings, content: &Arc<Content>) -> Audio {
        let mut audio = Audio {
            params: params(settings),
            ..Audio::default()
        };
        if self.off || !settings.sound {
            return audio;
        }
        if !self
            .content
            .as_ref()
            .is_some_and(|of| Arc::ptr_eq(of, content))
        {
            self.content = Some(Arc::clone(content));
            (self.packed, self.sent) = (None, false);
            let mix = mix_params(content);
            if self.mix != Some(mix) {
                self.mix = Some(mix);
                audio.mix = Some(mix);
            }
        }
        if self.open && !self.sent {
            self.sent = true;
            let packed = self.packed.get_or_insert_with(|| Packed::of(content));
            audio.sounds = Some(packed.set.clone());
        }
        audio
    }
}

/// A volume row's gain: `(percent / 100)²`, which the ear hears as an even slider; 0 is silence.
fn gain(percent: u8) -> f32 {
    let share = f32::from(percent) / 100.0;
    share * share
}

/// The bus a category of sound plays on.
pub fn bus(category: Category) -> u8 {
    match category {
        Category::Interface => BUS_INTERFACE,
        Category::World => BUS_WORLD,
        Category::Combat => BUS_COMBAT,
        Category::Magic => BUS_MAGIC,
        Category::Alerts => BUS_ALERTS,
    }
}

/// The levels and the speakers: the master, and the three rows on the five buses (§6.2). Music
/// and ambience have no row yet and play at the master.
fn params(settings: &AudioSettings) -> AudioParams {
    let mut buses = [1.0; BUSES];
    buses[usize::from(BUS_INTERFACE)] = gain(settings.interface);
    for bus in [BUS_WORLD, BUS_COMBAT, BUS_MAGIC] {
        buses[usize::from(bus)] = gain(settings.game);
    }
    buses[usize::from(BUS_ALERTS)] = gain(settings.alerts);
    AudioParams {
        master: if settings.sound {
            gain(settings.master)
        } else {
            0.0
        },
        buses,
        mute_unfocused: settings.mute_unfocused,
        speakers: settings.speakers,
    }
}

/// Decibels as a linear gain.
fn linear(db: f64) -> f32 {
    10f64.powf(db / 20.0) as f32
}

/// The mixer's numbers from the content's mix file, and the cache's size from its limits.
fn mix_params(content: &Content) -> MixParams {
    let sounds = content.sounds();
    let mix = sounds.mix();
    let mut spares = [false; BUSES];
    for &category in &mix.duck.spares {
        spares[usize::from(bus(category))] = true;
    }
    MixParams {
        voices: mix.voices.count,
        steal_fade: mix.voices.steal_fade as f32,
        smooth: mix.levels.smooth as f32,
        duck_attack: mix.duck.attack as f32,
        duck_release: mix.duck.release as f32,
        spares,
        limiter_ceiling: linear(mix.limiter.ceiling),
        limiter_lookahead: mix.limiter.lookahead as f32,
        limiter_release: mix.limiter.release as f32,
        wake: mix.setup.wake as f32,
        cache_mb: sounds.limits().cache_mb as f32,
    }
}

#[cfg(test)]
mod tests;
