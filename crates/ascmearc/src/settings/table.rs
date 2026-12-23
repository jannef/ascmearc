//! The settings with nothing special about how they are kept, one row each: where the file has
//! it, its row on the settings screen, and what it holds. Reading and writing the file, and the
//! screen's rows, values, help, and steps, all walk [`SETTINGS`]. Written out beside it are the
//! font size, the graphics quality, the multisampling, the language, and the mods.

use super::Settings;
use crate::ui::settings_screen::Page;
use crate::ui::text::{UiText, settings_screen as T, ui, ui_with};
use ascmearc_simulation::lang::Arg;

/// The most a volume says, in percent.
const PERCENT_MAX: u8 = 100;
/// How far one press moves a volume, in percent.
const PERCENT_STEP: i32 = 10;

/// A value that is one of a few, stepped through in the order of `ALL`.
pub trait Choice: Copy + PartialEq + 'static {
    const ALL: &'static [Self];

    /// Name in the settings file.
    fn id(self) -> &'static str;

    /// Name on the settings screen.
    fn label(self) -> String;
}

/// A setting's [`Choice`], whichever type it is.
pub trait Chosen {
    fn ids(&self) -> Vec<&'static str>;
    fn id(&self) -> &'static str;
    fn label(&self) -> String;
    /// Sets the value named `id`; false where there is none.
    fn set(&mut self, id: &str) -> bool;
    fn step(&mut self, back: bool);
}

impl<C: Choice> Chosen for C {
    fn ids(&self) -> Vec<&'static str> {
        C::ALL.iter().map(|c| Choice::id(*c)).collect()
    }

    fn id(&self) -> &'static str {
        Choice::id(*self)
    }

    fn label(&self) -> String {
        Choice::label(*self)
    }

    fn set(&mut self, id: &str) -> bool {
        let found = C::ALL.iter().find(|c| Choice::id(**c) == id);
        if let Some(found) = found {
            *self = *found;
        }
        found.is_some()
    }

    fn step(&mut self, back: bool) {
        *self = step(C::ALL, self, back);
    }
}

/// The one after `now` in `all` (before it, `back`), wrapping; the first when `now` is none of
/// them.
pub fn step<C: PartialEq + Clone>(all: &[C], now: &C, back: bool) -> C {
    let n = all.len();
    let next = match all.iter().position(|c| c == now) {
        Some(at) if back => (at + n - 1) % n,
        Some(at) => (at + 1) % n,
        None => 0,
    };
    all.get(next).unwrap_or(now).clone()
}

/// What a setting holds, and where [`Settings`] has it.
#[derive(Clone, Copy)]
pub enum Kind {
    Switch(fn(&mut Settings) -> &mut bool),
    Percent(fn(&mut Settings) -> &mut u8),
    Choice(fn(&mut Settings) -> &mut dyn Chosen),
}

/// What locks a setting's row, its own value kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    Never,
    /// Reduced effects, while it is on.
    Preset,
    /// The Sound switch, while it is off: nothing plays.
    Sound,
}

pub struct Setting {
    /// The page of the settings screen it is on.
    pub page: Page,
    pub lock: Lock,
    /// Its key in the settings file, after its table's name if it is in one.
    pub path: &'static [&'static str],
    pub label: UiText,
    pub help: UiText,
    pub kind: Kind,
}

/// One row a setting; its path is both the field of [`Settings`] and the key in the file.
macro_rules! settings {
    ($($page:ident $lock:ident $kind:ident $($path:ident).+: $label:expr, $help:expr;)+) => {
        /// Every setting of the table, a page's in the screen's order.
        pub static SETTINGS: &[Setting] = &[$(Setting {
            page: Page::$page,
            lock: Lock::$lock,
            path: &[$(stringify!($path)),+],
            label: $label,
            help: $help,
            kind: Kind::$kind(|s| &mut s.$($path).+),
        }),+];
    };
}

settings! {
    Graphics Never Choice palette: T::COLOR_PALETTE, T::PALETTE_HELP;

    Effects Never Switch reduced_effects: T::REDUCED_EFFECTS, T::REDUCED_EFFECTS_HELP;
    Effects Preset Switch effects.glyph_animation:
        T::EFFECT_GLYPH_ANIMATION, T::EFFECT_GLYPH_ANIMATION_HELP;
    Effects Preset Switch effects.flicker: T::EFFECT_FLICKER, T::EFFECT_FLICKER_HELP;
    Effects Preset Switch effects.motion: T::EFFECT_MOTION, T::EFFECT_MOTION_HELP;
    Effects Preset Switch effects.glow: T::EFFECT_GLOW, T::EFFECT_GLOW_HELP;
    Effects Preset Switch effects.distortion: T::EFFECT_DISTORTION, T::EFFECT_DISTORTION_HELP;
    Effects Preset Switch effects.particles: T::EFFECT_PARTICLES, T::EFFECT_PARTICLES_HELP;
    Effects Preset Choice lighting: T::LIGHTING, T::LIGHTING_HELP;
    Effects Preset Switch effects.screen_fades:
        T::EFFECT_SCREEN_FADES, T::EFFECT_SCREEN_FADES_HELP;
    Effects Preset Switch effects.screen_shake:
        T::EFFECT_SCREEN_SHAKE, T::EFFECT_SCREEN_SHAKE_HELP;
    Effects Preset Switch effects.weather: T::EFFECT_WEATHER, T::EFFECT_WEATHER_HELP;
    Effects Never Switch reduce_motion_sickness:
        T::REDUCE_MOTION_SICKNESS, T::REDUCE_MOTION_SICKNESS_HELP;
    // Information, and a content preference: `EffectSwitches::effective` leaves both as set.
    Effects Never Switch effects.spell_glow: T::EFFECT_SPELL_GLOW, T::EFFECT_SPELL_GLOW_HELP;
    Effects Never Switch effects.blood: T::EFFECT_BLOOD, T::EFFECT_BLOOD_HELP;

    Sound Never Switch audio.sound: T::AUDIO_SOUND, T::AUDIO_SOUND_HELP;
    Sound Sound Percent audio.master: T::AUDIO_MASTER, T::AUDIO_MASTER_HELP;
    Sound Sound Percent audio.interface: T::AUDIO_INTERFACE, T::AUDIO_INTERFACE_HELP;
    Sound Sound Percent audio.game: T::AUDIO_GAME, T::AUDIO_GAME_HELP;
    Sound Sound Percent audio.alerts: T::AUDIO_ALERTS, T::AUDIO_ALERTS_HELP;
    Sound Sound Percent audio.music: T::AUDIO_MUSIC, T::AUDIO_MUSIC_HELP;
    Sound Sound Choice audio.music_quality: T::AUDIO_MUSIC_QUALITY,
        // On a page the worker plays the highest tier that fits its memory.
        if cfg!(target_arch = "wasm32") {
            T::AUDIO_MUSIC_QUALITY_WEB_HELP
        } else {
            T::AUDIO_MUSIC_QUALITY_HELP
        };
    Sound Sound Switch audio.mute_unfocused:
        T::AUDIO_MUTE_UNFOCUSED, T::AUDIO_MUTE_UNFOCUSED_HELP;
    Sound Sound Choice audio.speakers: T::AUDIO_SPEAKERS, T::AUDIO_SPEAKERS_HELP;
    Sound Sound Switch audio.reduced: T::AUDIO_REDUCED, T::AUDIO_REDUCED_HELP;

    Language Never Choice clock: T::CLOCK, T::CLOCK_HELP;
    Language Never Choice temperature: T::TEMPERATURE, T::TEMPERATURE_HELP;
}

impl Setting {
    /// Takes its value from the settings `file`, where it has one; else says what is wrong with
    /// that value.
    pub fn read(&self, file: &toml::Table, settings: &mut Settings) -> Result<(), String> {
        let value = (file.get(self.path[0]))
            .and_then(|top| self.path[1..].iter().try_fold(top, |at, key| at.get(key)));
        let Some(value) = value else {
            return Ok(());
        };
        let name = self.path.join(".");
        match self.kind {
            Kind::Switch(on) => {
                *on(settings) = (value.as_bool())
                    .ok_or_else(|| format!("{name} must be true or false, not {value}"))?;
            }
            Kind::Percent(percent) => {
                let n = (value.as_integer())
                    .ok_or_else(|| format!("{name} must be a percent, not {value}"))?;
                let held = n.clamp(0, PERCENT_MAX.into()) as u8;
                *percent(settings) = held;
                if i64::from(held) != n {
                    return Err(format!("{name} {n} is not 0 to 100; using {held}"));
                }
            }
            Kind::Choice(chosen) => {
                let chosen = chosen(settings);
                if !value.as_str().is_some_and(|id| chosen.set(id)) {
                    let (ids, id) = (chosen.ids(), chosen.id());
                    return Err(format!(
                        "{name} must be one of {ids:?}, not {value}; using {id:?}"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Puts its value into the settings `file`.
    pub fn write(&self, settings: &mut Settings, file: &mut toml::Table) {
        let value: toml::Value = match self.kind {
            Kind::Switch(on) => (*on(settings)).into(),
            Kind::Percent(percent) => i64::from(*percent(settings)).into(),
            Kind::Choice(chosen) => chosen(settings).id().into(),
        };
        let (key, table) = match *self.path {
            [table, key] => {
                let table = file.entry(table).or_insert(toml::Table::new().into());
                (key, table.as_table_mut().expect("a table of the file"))
            }
            _ => (self.path[0], file),
        };
        table.insert(key.into(), value);
    }

    /// Its value as the settings screen writes it.
    pub fn value(&self, settings: &mut Settings) -> String {
        match self.kind {
            Kind::Switch(on) => ui(if *on(settings) { T::ON } else { T::OFF }),
            Kind::Percent(percent) => {
                let percent = Arg::Number(i64::from(*percent(settings)));
                ui_with(T::AUDIO_PERCENT, &[("percent", percent)])
            }
            Kind::Choice(chosen) => chosen(settings).label(),
        }
    }

    /// One press on its row: a switch flips, a volume moves within its range, a choice goes on
    /// (or, `back`, to the one before).
    pub fn step(&self, settings: &mut Settings, back: bool) {
        match self.kind {
            Kind::Switch(on) => *on(settings) ^= true,
            Kind::Percent(percent) => {
                let percent = percent(settings);
                let moved = i32::from(*percent) + if back { -PERCENT_STEP } else { PERCENT_STEP };
                *percent = moved.clamp(0, PERCENT_MAX.into()) as u8;
            }
            Kind::Choice(chosen) => chosen(settings).step(back),
        }
    }
}

impl PartialEq for Setting {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path
    }
}

impl std::fmt::Debug for Setting {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:?}", self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Bindings;
    use crate::settings::{parse, to_toml};

    /// Every value a press reaches is written under the setting's own key and read back.
    #[test]
    fn each_setting_steps_and_comes_back_from_the_file() {
        for setting in SETTINGS {
            let mut settings = Settings::default();
            for back in [false; 12].into_iter().chain([true; 12]) {
                let before = settings.clone();
                setting.step(&mut settings, back);
                let at_the_end = matches!(setting.kind, Kind::Percent(_));
                assert!(at_the_end || settings != before, "{setting:?} moves");
                let loaded = parse(&to_toml(&settings, &Bindings::default()));
                assert_eq!(loaded.warnings, [""; 0]);
                assert_eq!(loaded.settings, settings, "{setting:?}");
            }
        }
    }

    #[test]
    fn a_step_wraps_both_ways_and_starts_over_from_a_value_not_there() {
        let all = ["en", "fi", "xx"];
        assert_eq!(step(&all, &"en", false), "fi");
        assert_eq!(step(&all, &"xx", false), "en");
        assert_eq!(step(&all, &"en", true), "xx");
        assert_eq!(step(&all, &"zz", true), "en");
        assert_eq!(step(&[], &"zz", false), "zz");
    }
}
