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

use crate::frontend::Speakers;
use ascmearc_music::Quality;

/// The most a volume row says, in percent.
pub const PERCENT_MAX: u8 = 100;
/// How far one press moves a volume row, in percent.
pub const PERCENT_STEP: u8 = 10;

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

/// The Speakers setting's values in the screen's order.
pub const SPEAKERS: [Speakers; 7] = [
    Speakers::Auto,
    Speakers::Mono,
    Speakers::Stereo,
    Speakers::TwoOne,
    Speakers::Quad,
    Speakers::FiveOne,
    Speakers::SevenOne,
];

/// A Speakers value's name in the settings file, which is also its name on the screen for
/// every value but `auto` and `mono` (a layout's name is the same in every language).
pub fn speakers_id(speakers: Speakers) -> &'static str {
    match speakers {
        Speakers::Auto => "auto",
        Speakers::Mono => "mono",
        Speakers::Stereo => "stereo",
        Speakers::TwoOne => "2.1",
        Speakers::Quad => "quad",
        Speakers::FiveOne => "5.1",
        Speakers::SevenOne => "7.1",
    }
}

/// The Speakers value after `speakers` (before it, `back`), wrapping.
pub fn next_speakers(speakers: Speakers, back: bool) -> Speakers {
    let at = SPEAKERS.iter().position(|s| *s == speakers).unwrap_or(0);
    let n = SPEAKERS.len();
    SPEAKERS[if back { (at + n - 1) % n } else { (at + 1) % n }]
}

/// The Music quality value after `quality` (before it, `back`), wrapping, in the screen's
/// order: Auto, then the tiers.
pub fn next_quality(quality: Quality, back: bool) -> Quality {
    let all = Quality::ALL;
    let at = all.iter().position(|q| *q == quality).unwrap_or(0);
    let n = all.len();
    all[if back { (at + n - 1) % n } else { (at + 1) % n }]
}

/// A volume row moved by `steps` presses, held from 0 to 100.
pub fn stepped(percent: u8, steps: i32) -> u8 {
    let moved = i32::from(percent) + steps * i32::from(PERCENT_STEP);
    moved.clamp(0, i32::from(PERCENT_MAX)) as u8
}

impl AudioSettings {
    /// The same in both ears (the Speakers row's Mono): every pan and every width is 0, and the
    /// music is told mono, besides the mixer folding the ears into one.
    pub fn mono(&self) -> bool {
        self.speakers == Speakers::Mono
    }

    /// Reads the `[audio]` table; each key on its own, so one bad value costs only itself.
    pub fn read(table: &toml::Table, warnings: &mut Vec<String>) -> AudioSettings {
        let mut audio = AudioSettings::default();
        for (key, value) in table {
            let flag = |slot: &mut bool, warnings: &mut Vec<String>| match value.as_bool() {
                Some(on) => *slot = on,
                None => warnings.push(format!("audio.{key} must be true or false, not {value}")),
            };
            let percent = |slot: &mut u8, warnings: &mut Vec<String>| match value.as_integer() {
                Some(n) => {
                    let held = n.clamp(0, i64::from(PERCENT_MAX)) as u8;
                    if i64::from(held) != n {
                        warnings.push(format!("audio.{key} {n} is not 0 to 100; using {held}"));
                    }
                    *slot = held;
                }
                None => warnings.push(format!("audio.{key} must be a percent, not {value}")),
            };
            match key.as_str() {
                "sound" => flag(&mut audio.sound, warnings),
                "master" => percent(&mut audio.master, warnings),
                "interface" => percent(&mut audio.interface, warnings),
                "game" => percent(&mut audio.game, warnings),
                "alerts" => percent(&mut audio.alerts, warnings),
                "music" => percent(&mut audio.music, warnings),
                "music_quality" => match value.as_str().and_then(Quality::from_id) {
                    Some(quality) => audio.music_quality = quality,
                    None => warnings.push(format!(
                        "unknown music quality {value} (\"auto\", \"low\", \"medium\", \
                             \"high\", \"max\"); using auto"
                    )),
                },
                "mute_unfocused" => flag(&mut audio.mute_unfocused, warnings),
                "reduced" => flag(&mut audio.reduced, warnings),
                "speakers" => {
                    let found = value
                        .as_str()
                        .and_then(|id| SPEAKERS.into_iter().find(|s| speakers_id(*s) == id));
                    match found {
                        Some(speakers) => audio.speakers = speakers,
                        None => warnings.push(format!(
                            "unknown speakers {value} (\"auto\", \"mono\", \"stereo\", \"2.1\", \
                             \"quad\", \"5.1\", \"7.1\"); using auto"
                        )),
                    }
                }
                _ => warnings.push(format!("unknown setting `audio.{key}` = {value} ignored")),
            }
        }
        audio
    }

    /// The `[audio]` table as the file writes it.
    pub fn table(&self) -> toml::Table {
        let mut table = toml::Table::new();
        let mut put = |key: &str, value: toml::Value| {
            table.insert(key.into(), value);
        };
        put("sound", self.sound.into());
        put("master", i64::from(self.master).into());
        put("interface", i64::from(self.interface).into());
        put("game", i64::from(self.game).into());
        put("alerts", i64::from(self.alerts).into());
        put("music", i64::from(self.music).into());
        put("music_quality", self.music_quality.id().into());
        put("mute_unfocused", self.mute_unfocused.into());
        put("speakers", speakers_id(self.speakers).into());
        put("reduced", self.reduced.into());
        table
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (AudioSettings, Vec<String>) {
        let table: toml::Table = toml::from_str(text).expect("toml");
        let mut warnings = Vec::new();
        (AudioSettings::read(&table, &mut warnings), warnings)
    }

    #[test]
    fn the_table_round_trips_and_an_empty_one_is_the_defaults() {
        assert_eq!(read(""), (AudioSettings::default(), vec![]));
        let audio = AudioSettings {
            sound: false,
            master: 30,
            interface: 0,
            game: 70,
            alerts: 100,
            music: 40,
            music_quality: Quality::MAX,
            mute_unfocused: false,
            speakers: Speakers::FiveOne,
            reduced: true,
        };
        let text = toml::to_string(&audio.table()).expect("writes");
        assert_eq!(read(&text), (audio, vec![]));
        for speakers in SPEAKERS {
            let text = format!("speakers = \"{}\"", speakers_id(speakers));
            assert_eq!(read(&text).0.speakers, speakers);
        }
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

    #[test]
    fn rows_step_by_ten_within_their_range_and_speakers_wrap() {
        assert_eq!(stepped(60, 1), 70);
        assert_eq!(stepped(100, 1), 100);
        assert_eq!(stepped(0, -1), 0);
        assert_eq!(stepped(5, -1), 0);
        assert_eq!(next_speakers(Speakers::SevenOne, false), Speakers::Auto);
        assert_eq!(next_speakers(Speakers::Auto, true), Speakers::SevenOne);
        assert_eq!(next_speakers(Speakers::Auto, false), Speakers::Mono);
    }
}
