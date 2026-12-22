//! The `[audio]` settings (docs/design/audio.md §7): whether there is sound, the volume rows,
//! and how it is placed. The client turns them into the levels a frame carries
//! (`crate::audio`); the host reads none of them but the speakers.
//!
//! ```toml
//! [audio]
//! sound = true           # off: nothing is rendered and nothing plays
//! master = 60            # percent, 0 to 100, in steps of 10
//! interface = 100        # each row against the master
//! game = 100
//! alerts = 100
//! music = 100            # the game's own music, as mixed at 100
//! music_quality = "auto" # "auto", "low", "medium", "high", "max": its sections' players
//! mute_unfocused = true  # desktop: silent while the window is not the active one
//! speakers = "auto"      # "auto", "mono", "stereo", "2.1", "quad", "5.1", "7.1"; mono is
//!                        # the same in both ears: every pan and every width is 0
//! reduced = false        # reduced audio: only the important sounds, no bursts
//! ```

use super::table::Choice;
use crate::frontend::Speakers;
use crate::ui::text::{settings_screen as T, ui};
use ascmearc_music::Quality;

/// The `[audio]` table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioSettings {
    /// Off: nothing is rendered and nothing plays.
    pub sound: bool,
    /// The whole mix, in percent.
    pub master: u8,
    /// The interface's beeps, in percent of the master.
    pub interface: u8,
    /// Steps, doors, blows, spells, and what is heard out of sight.
    pub game: u8,
    /// What the player should not miss.
    pub alerts: u8,
    /// The music (docs/design/music.md §12.4): 100 is as mixed.
    pub music: u8,
    /// How many of its sections' players the music plays (docs/dev/music.md "Section
    /// players"): Auto, the most that fits the budget; Max, all, past it.
    pub music_quality: Quality,
    /// Silent while another window is active (the host knows its focus).
    pub mute_unfocused: bool,
    /// What is plugged in. `Mono` is also the one way to hear the same in both ears
    /// ([`AudioSettings::mono`]).
    pub speakers: Speakers,
    /// Reduced audio: only the important sounds, and no bursts of them.
    pub reduced: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        AudioSettings {
            sound: true,
            master: 60,
            interface: 100,
            game: 100,
            alerts: 100,
            music: 100,
            music_quality: Quality::Auto,
            mute_unfocused: true,
            speakers: Speakers::Auto,
            reduced: false,
        }
    }
}

impl Choice for Speakers {
    const ALL: &'static [Self] = &[
        Speakers::Auto,
        Speakers::Mono,
        Speakers::Stereo,
        Speakers::TwoOne,
        Speakers::Quad,
        Speakers::FiveOne,
        Speakers::SevenOne,
    ];

    fn id(self) -> &'static str {
        match self {
            Speakers::Auto => "auto",
            Speakers::Mono => "mono",
            Speakers::Stereo => "stereo",
            Speakers::TwoOne => "2.1",
            Speakers::Quad => "quad",
            Speakers::FiveOne => "5.1",
            Speakers::SevenOne => "7.1",
        }
    }

    /// `Auto` and `Mono` are words; the layouts' names are the same in every language.
    fn label(self) -> String {
        match self {
            Speakers::Auto => ui(T::AUDIO_SPEAKERS_AUTO),
            Speakers::Mono => ui(T::AUDIO_SPEAKERS_MONO),
            // lang: label a layout's name, written alike in every language
            Speakers::Stereo => "Stereo".into(),
            // lang: label a layout's name, written alike in every language
            Speakers::Quad => "Quad".into(),
            other => other.id().into(),
        }
    }
}

impl Choice for Quality {
    const ALL: &'static [Self] = &Quality::ALL;

    fn id(self) -> &'static str {
        Quality::id(self)
    }

    fn label(self) -> String {
        ui(match self {
            Quality::Auto => T::AUDIO_QUALITY_AUTO,
            Quality::Tier(0) => T::AUDIO_QUALITY_LOW,
            Quality::Tier(1) => T::AUDIO_QUALITY_MEDIUM,
            Quality::Tier(2) => T::AUDIO_QUALITY_HIGH,
            Quality::Tier(_) => T::AUDIO_QUALITY_MAX,
        })
    }
}

impl AudioSettings {
    /// The same in both ears (the Speakers row's Mono): every pan and every width is 0, and the
    /// music is told mono, besides the mixer folding the ears into one.
    pub fn mono(&self) -> bool {
        self.speakers == Speakers::Mono
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (AudioSettings, Vec<String>) {
        let loaded = crate::settings::parse(&format!("[audio]\n{text}"));
        (loaded.settings.audio, loaded.warnings)
    }

    #[test]
    fn a_bad_value_costs_only_itself() {
        let (audio, warnings) = read(
            "master = 250\ngame = \"loud\"\nspeakers = \"9.2\"\nreduced = 1\nalerts = 40\nvolume = 3",
        );
        assert_eq!(audio.master, 100);
        assert_eq!(audio.game, 100);
        assert_eq!(audio.speakers, Speakers::Auto);
        assert!(!audio.reduced);
        assert_eq!(audio.alerts, 40);
        assert_eq!(warnings.len(), 5, "{warnings:?}");
    }

    /// The cut `mono` switch is an unknown setting like any other: the speakers say mono now.
    #[test]
    fn the_cut_mono_switch_is_ignored_and_the_speakers_say_mono() {
        let (audio, warnings) = read("mono = true");
        assert_eq!(audio, AudioSettings::default());
        assert!(!audio.mono());
        assert_eq!(warnings, ["unknown setting `audio.mono` = true ignored"]);
        assert!(read("speakers = \"mono\"").0.mono());
    }

    /// The layouts' names are the same in every language; Auto and Mono are words.
    #[test]
    fn the_speakers_say_their_layout() {
        let names: Vec<String> = Speakers::ALL.iter().map(|s| s.label()).collect();
        assert_eq!(
            names,
            ["Auto", "Mono", "Stereo", "2.1", "Quad", "5.1", "7.1"]
        );
    }
}
