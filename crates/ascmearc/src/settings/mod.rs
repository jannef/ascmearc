//! Player settings: font size, reduced effects, color palette, sound, key bindings.
//!
//! They live in `settings.toml` in the platform config directory, or under the key
//! `ascmearc/settings.toml` in the browser's local storage on the web (`storage.rs`). A missing or damaged file means defaults
//! plus a logged warning, never a crash. Every change is applied live and written back at once.
//! Captures and replays use defaults and never touch the file unless `--config-dir` is given.
//!
//! ```toml
//! game_version = "0.29.0" # the build that wrote the file; an older build never heals it
//! font_px = 18            # logical pixels, `MIN_FONT_PX` to `MAX_FONT_PX`
//! reduced_effects = false # preset: forces every effect below off, and basic lighting
//! reduce_motion_sickness = false # effects that move the whole view off (`view_motion`)
//! lighting = "basic"      # "basic" (per cell, smoothed) or "dynamic" (lights drawn per pixel)
//! palette = "default"     # "default", "high-contrast", "colorblind"
//! clock = "24h"           # "24h" (14:32) or "12h" (2:32 PM)
//! temperature = "celsius" # the status bar's unit: "celsius" (°C) or "fahrenheit" (°F)
//! language = "en"         # the language shown, a folder under assets/lang/ ("en", "fi")
//! graphics_quality = "max" # "low", "medium", "max"; left out: the game picks one (`graphics_quality.rs`)
//! multisampling = "4x"    # "off", "2x", "4x"; left out: the game picks one (`multisampling.rs`)
//! mods = ["pride_month"]  # desktop: the mods turned on, folder names under mods/, in load order
//!
//! [effects]               # per-effect switches, all on by default
//! glyph_animation = true  # wave, pulse, shimmer, cycle; heard sounds ripple in
//! flicker = true          # light flicker: firelight varies in intensity and hue
//! motion = true           # whatever moves or plays out over time (`EffectSwitches::motion`)
//! glow = true             # bloom and glyph glow
//! distortion = true       # heat haze; the depth blur of a tower window's view
//! particles = true
//! spell_glow = true       # the glow of buffed and hexed creatures' glyphs; still, not off, with reduced effects
//! screen_fades = true     # level-change fade, flashes, spell effects darkening the view, slow eyes
//! screen_shake = true     # the view shakes when a spell effect lands near the player
//! weather = true          # rain falling, splashing, and rings on water
//! blood = true            # blood stains; not part of reduced effects
//!
//! [audio]                 # sound (`audio.rs`; docs/design/audio.md §7)
//! sound = true            # off: nothing is rendered and nothing plays
//! master = 60             # percent, 0 to 100; the rows below are each against it
//! interface = 100
//! game = 100
//! alerts = 100
//! music = 100
//! mute_unfocused = true   # desktop: silent while another window is active
//! speakers = "auto"       # "auto", "mono", "stereo", "2.1", "quad", "5.1", "7.1"; mono: the same
//!                         # in both ears
//! reduced = false         # reduced audio
//!
//! [quality_detect]        # what the game picked `graphics_quality` for; gone once the player picks
//! adapter = "Apple M5"    # the GPU's name, as the host said it
//! probe = 1               # the version of the host's fill measure
//! ns_per_px = 0.036       # the measure; left out for a GPU picked by its kind
//!
//! [multisampling_detect]  # what the game picked `multisampling` for, as `[quality_detect]`
//! adapter = "Apple M5"
//! probe = 1
//! ns_per_px = 0.036
//!
//! [bindings]              # command id -> keys; a character, or a key name like "ArrowUp"
//! move_n = ["k", "Numpad8", "ArrowUp"]
//! ```

pub mod audio;
pub mod bindings;
pub mod clock;
pub mod fixed;
pub mod graphics_quality;
pub mod keymap;
pub mod keys;
pub mod lighting;
pub mod mods;
pub mod multisampling;
pub mod palette;

use crate::cli::Args;
use crate::client::watch::{Seen, Tracked};
use crate::input::Bindings;
use crate::storage::{self, Backend, Folder};
use crate::ui::text::{UiText, settings as T, ui_with};
use ascmearc_core::content::{DrawnLight, QualityLimits};
use ascmearc_core::lang::Arg;
use ascmearc_core::temperature::Temperature;
pub use audio::AudioSettings;
pub use clock::Clock;
pub use graphics_quality::{GraphicsQuality, QualitySource};
pub use lighting::Lighting;
pub use multisampling::Multisampling;
pub use palette::{Palette, Role};
use std::io::ErrorKind;

pub const MIN_FONT_PX: u32 = 12;
pub const MAX_FONT_PX: u32 = 36;
pub const DEFAULT_FONT_PX: u32 = 18;

const FILE_NAME: &str = "settings.toml";

/// The language shown until the player chooses one: no guess from the system's locale.
pub const DEFAULT_LANGUAGE: &str = "en";

/// The display and accessibility settings (`Client::settings`). Key bindings are the
/// [`Bindings`] beside them.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Font size in logical pixels.
    pub font_px: u32,
    /// Reduced effects (the `--reduced-effects` flag forces this on regardless).
    pub reduced_effects: bool,
    /// Reduce motion sickness: the effects that move the whole view off
    /// ([`EffectSwitches::view_motion`]).
    pub reduce_motion_sickness: bool,
    /// Per-effect switches; an effect runs only when its switch is on and reduced effects is off.
    pub effects: EffectSwitches,
    /// How the map is lit; basic with reduced effects ([`Settings::effective_lighting`]).
    pub lighting: Lighting,
    pub palette: Palette,
    /// How times of day are written (status bar, death screen).
    pub clock: Clock,
    /// The unit the status bar shows the temperature in (applied only when it is shown).
    pub temperature: TemperatureUnit,
    /// The code of the language the game is shown in (`assets/lang/<code>/`; `ui::text`), English
    /// when the content has no such language. `--lang` sets it for the session.
    pub language: String,
    /// What the file says where `--lang` or `--lighting` holds instead: written back as it was,
    /// until the player changes that row (`None` then, and without the flag).
    pub file_language: Option<String>,
    pub file_lighting: Option<Lighting>,
    /// The mods turned on, by folder name, in the order they are laid (desktop; `mods.rs`). Set by
    /// the Mods screen's Apply once the content has loaded with them.
    pub mods: Vec<String>,
    /// What the graphics may cost (the particles' budgets, the costly passes drawn), and where
    /// that came from (`graphics_quality.rs`).
    pub graphics_quality: GraphicsQuality,
    pub quality_source: QualitySource,
    /// The scene's samples a pixel, and where that came from (`multisampling.rs`): picked as
    /// the graphics quality is, and kept apart from it.
    pub multisampling: Multisampling,
    pub multisampling_source: QualitySource,
    /// The `[audio]` table: sound on or off, the volume rows, the speakers.
    pub audio: AudioSettings,
}

/// How temperatures are shown: degrees Celsius (the default) or
/// Fahrenheit, whole degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TemperatureUnit {
    #[default]
    Celsius,
    Fahrenheit,
}

impl TemperatureUnit {
    pub const ALL: [TemperatureUnit; 2] = [TemperatureUnit::Celsius, TemperatureUnit::Fahrenheit];

    /// Name in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            TemperatureUnit::Celsius => "celsius",
            TemperatureUnit::Fahrenheit => "fahrenheit",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|u| u.id() == id)
    }

    /// Name shown in the settings screen.
    pub fn label(self) -> UiText {
        match self {
            TemperatureUnit::Celsius => T::UNIT_CELSIUS,
            TemperatureUnit::Fahrenheit => T::UNIT_FAHRENHEIT,
        }
    }

    /// The other unit.
    pub fn toggled(self) -> Self {
        match self {
            TemperatureUnit::Celsius => TemperatureUnit::Fahrenheit,
            TemperatureUnit::Fahrenheit => TemperatureUnit::Celsius,
        }
    }

    /// `t` as the status bar shows it, in whole degrees: `4 °C`, `-3 °C`, `39 °F`.
    pub fn show(self, t: Temperature) -> String {
        let (text, degrees) = match self {
            TemperatureUnit::Celsius => (T::DEGREES_CELSIUS, t.celsius()),
            TemperatureUnit::Fahrenheit => (T::DEGREES_FAHRENHEIT, t.fahrenheit()),
        };
        ui_with(text, &[("degrees", Arg::Number(i64::from(degrees)))])
    }
}

/// Which visual effects run. In [`Settings`] these are the player's per-effect
/// switches; the `Effects` resource in rendering holds the effective values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectSwitches {
    /// Glyph animation: wave, pulse, shimmer, cycle, and heard-sound markers rippling in (the
    /// markers themselves stay: they are information).
    pub glyph_animation: bool,
    /// Light flicker: per-source modulation of intensity and hue (light stability).
    pub flicker: bool,
    /// Motion, the one home of its scope: whatever moves across the map or plays out over a
    /// turn's visual time is behind this switch. That is creatures sliding and lunging, the
    /// camera easing, missiles flying, spell effects playing out, flames' heat rising, the spell
    /// glow's glints, a struck creature's flinch, a seen death's morph into its corpse, light
    /// that grows easing in (`render/rising_light.rs`), and new text settling from a touch
    /// brighter (`ui/settle.rs`); a
    /// new effect of that kind reads it too. Off (and with reduced effects), each shows where it
    /// ends, still, or not at all. The settings file's comment and `docs/dev/settings.md` point here.
    pub motion: bool,
    /// Bloom and glyph glow, the embers a fire spell leaves (`ui/embers.rs`), and the fog of
    /// smoke, dust, or falling snow, glowing about a light (`ui/air_glow.rs`).
    pub glow: bool,
    /// Heat haze, and the depth blur of a tower window's view of the ground.
    pub distortion: bool,
    pub particles: bool,
    /// Spell glow: the glyph of every seen actor with a buff's or a hex's status glows and
    /// glints. Information, not decoration: reduced effects only stills it (no glints), so it
    /// stays as set, as blood does.
    pub spell_glow: bool,
    /// The level-change fade, screen flashes, bright spell effects darkening the rest of the
    /// view while they peak, slow eyes (`ui/slow_eyes.rs`: the view a little dark after a
    /// sharp step into the dark, a little bright after one into the light), the dark trace a
    /// lightning bolt leaves (`ui/afterimage.rs`), and the vignette with a hard blow's shadow on
    /// the side it came from (`ui/vignette.rs`).
    pub screen_fades: bool,
    /// The view shaking when a spell effect (a trap's fireball) lands near the player.
    pub screen_shake: bool,
    /// Weather drawn over the map: rain falling, splashing, and rings on still water. A switch of
    /// its own (not `particles`): it moves over the whole view, not around a few sources. The
    /// weather itself (its light, the status bar) does not depend on it.
    pub weather: bool,
    /// Blood stains on floors and walls. A content preference rather than an
    /// effect: reduced effects leaves it as it is.
    pub blood: bool,
    /// Whole-view motion, the class of effects that can cause motion sickness: each effect
    /// declares whether it is one by reading this beside its own switch. Today that is the world
    /// swaying (`ui/sway.rs`); any later effect that moves the whole view joins it, while local
    /// ones (a blast's shock ripple, `ui/spells.rs`) do not. Not a switch of the file: it is on
    /// in [`Settings::effects`], and [`Settings::effective_effects`] turns it off with
    /// [`Settings::reduce_motion_sickness`] (and reduced effects, as every effect).
    pub view_motion: bool,
}

impl EffectSwitches {
    pub const ALL_ON: Self = Self {
        glyph_animation: true,
        flicker: true,
        motion: true,
        glow: true,
        distortion: true,
        particles: true,
        spell_glow: true,
        screen_fades: true,
        screen_shake: true,
        weather: true,
        blood: true,
        view_motion: true,
    };
    pub const ALL_OFF: Self = Self {
        glyph_animation: false,
        flicker: false,
        motion: false,
        glow: false,
        distortion: false,
        particles: false,
        spell_glow: false,
        screen_fades: false,
        screen_shake: false,
        weather: false,
        blood: false,
        view_motion: false,
    };

    /// The effective switches: each as set, and when `reduced` every effect off; blood stays
    /// as set (it is a content preference, not an effect), and so does the spell glow (information:
    /// still, without `motion`).
    pub fn effective(self, reduced: bool) -> Self {
        if reduced {
            Self {
                blood: self.blood,
                spell_glow: self.spell_glow,
                ..Self::ALL_OFF
            }
        } else {
            self
        }
    }

    /// The switches as the graphics quality's row (`drawn`) lets them be: each as set where
    /// its pass is drawn, off where it is not.
    pub fn within(self, drawn: &QualityLimits) -> Self {
        Self {
            glow: self.glow && drawn.glow,
            distortion: self.distortion && drawn.distortion,
            ..self
        }
    }

    /// The setting names, for the file.
    const KEYS: [&'static str; 11] = [
        "glyph_animation",
        "flicker",
        "motion",
        "glow",
        "distortion",
        "particles",
        "spell_glow",
        "screen_fades",
        "screen_shake",
        "weather",
        "blood",
    ];

    fn to_map(self) -> std::collections::BTreeMap<&'static str, bool> {
        let mut copy = self;
        Self::KEYS
            .iter()
            .map(|&k| (k, *copy.slot(k).expect("known key")))
            .collect()
    }

    fn slot(&mut self, key: &str) -> Option<&mut bool> {
        Some(match key {
            "glyph_animation" => &mut self.glyph_animation,
            "flicker" => &mut self.flicker,
            "motion" => &mut self.motion,
            "glow" => &mut self.glow,
            "distortion" => &mut self.distortion,
            "particles" => &mut self.particles,
            "spell_glow" => &mut self.spell_glow,
            "screen_fades" => &mut self.screen_fades,
            "screen_shake" => &mut self.screen_shake,
            "weather" => &mut self.weather,
            "blood" => &mut self.blood,
            _ => return None,
        })
    }
}

impl Default for EffectSwitches {
    fn default() -> Self {
        Self::ALL_ON
    }
}

impl Settings {
    /// The effects that actually run; `force_reduced` is the `--reduced-effects` flag.
    pub fn effective_effects(&self, force_reduced: bool) -> EffectSwitches {
        let mut effects = (self.effects).effective(force_reduced || self.reduced_effects);
        effects.view_motion &= !self.reduce_motion_sickness;
        effects
    }

    /// How the map reads its light: as the lighting setting says
    /// ([`Settings::effective_lighting`]), and no more than the graphics quality draws (`most`).
    pub fn light_mode(&self, force_reduced: bool, most: DrawnLight) -> crate::frontend::LightMode {
        use crate::frontend::LightMode;
        let set = match self.effective_lighting(force_reduced) {
            Lighting::Dynamic => DrawnLight::Dynamic,
            Lighting::Basic => DrawnLight::Basic,
        };
        match set.min(most) {
            DrawnLight::Flat => LightMode::Flat,
            DrawnLight::Basic => LightMode::Basic,
            DrawnLight::Dynamic => LightMode::Dynamic,
        }
    }

    /// Whether noticed creatures shade the light behind them and open cells beside solid
    /// terrain are drawn shadowed (docs/dev/rendering.md "The effects, one line each"): never
    /// with reduced effects (`force_reduced` as above), nor where the graphics quality draws
    /// the game's light and no more (`most`).
    pub fn shadows(&self, force_reduced: bool, most: DrawnLight) -> bool {
        !(force_reduced || self.reduced_effects) && most > DrawnLight::Flat
    }

    /// The lighting drawn: as set, basic with reduced effects (`force_reduced` as above).
    pub fn effective_lighting(&self, force_reduced: bool) -> Lighting {
        self.lighting
            .effective(force_reduced || self.reduced_effects)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            font_px: DEFAULT_FONT_PX,
            reduced_effects: false,
            reduce_motion_sickness: false,
            effects: EffectSwitches::ALL_ON,
            lighting: Lighting::Basic,
            palette: Palette::Default,
            clock: Clock::H24,
            temperature: TemperatureUnit::Celsius,
            language: DEFAULT_LANGUAGE.to_string(),
            file_language: None,
            file_lighting: None,
            mods: Vec::new(),
            graphics_quality: GraphicsQuality::Max,
            quality_source: QualitySource::Unchosen,
            multisampling: Multisampling::Four,
            multisampling_source: QualitySource::Unchosen,
            audio: AudioSettings::default(),
        }
    }
}

/// What reading the settings file produced.
#[derive(Debug)]
pub struct Loaded {
    pub settings: Settings,
    pub bindings: Bindings,
    /// Problems found, each worth a log line; the rest of the file was still used.
    pub warnings: Vec<String>,
    /// The file could not be read at all (an I/O error, not UTF-8, not TOML): it is set aside as
    /// `settings.toml.bad` so the defaults are never written over it.
    damaged: bool,
    /// The file's `game_version`: the build that wrote it, if it says.
    written_by: Option<String>,
}

impl Loaded {
    fn defaults() -> Self {
        Self {
            settings: Settings::default(),
            bindings: Bindings::default(),
            warnings: Vec::new(),
            damaged: false,
            written_by: None,
        }
    }

    fn damaged(warnings: Vec<String>) -> Self {
        Self {
            damaged: true,
            warnings,
            ..Self::defaults()
        }
    }
}

/// Parses `settings.toml` text. Each setting is read on its own, so one bad value does not
/// cost the others.
pub fn parse(text: &str) -> Loaded {
    let table: toml::Table = match toml::from_str(text) {
        Ok(table) => table,
        Err(err) => {
            let message = format!("settings file is not valid TOML ({err}); using defaults");
            return Loaded::damaged(vec![message]);
        }
    };
    let mut warnings = Vec::new();
    let mut settings = Settings::default();
    for (key, value) in &table {
        if ![
            "game_version",
            "font_px",
            "reduced_effects",
            "reduce_motion_sickness",
            "effects",
            "audio",
            "lighting",
            "palette",
            "clock",
            "temperature",
            "language",
            "graphics_quality",
            "mods",
            "quality_detect",
            "multisampling",
            "multisampling_detect",
            "bindings",
        ]
        .contains(&key.as_str())
        {
            warnings.push(format!("unknown setting `{key}` = {value} ignored"));
        }
    }
    let written_by = match table.get("game_version") {
        Some(toml::Value::String(version)) => Some(version.clone()),
        Some(value) => {
            warnings.push(format!("game_version {value} is not a version; ignored"));
            None
        }
        None => None,
    };
    if let Some(value) = table.get("font_px") {
        match value
            .as_integer()
            .or_else(|| value.as_float().map(|f| f.round() as i64))
        {
            Some(px) => {
                let clamped = px.clamp(MIN_FONT_PX.into(), MAX_FONT_PX.into()) as u32;
                if i64::from(clamped) != px {
                    warnings.push(format!("font_px {px} out of range; using {clamped}"));
                }
                settings.font_px = clamped;
            }
            None => warnings.push(format!(
                "font_px must be a number, not {value}; using the default"
            )),
        }
    }
    if let Some(value) = table.get("reduced_effects") {
        match value.as_bool() {
            Some(on) => settings.reduced_effects = on,
            None => warnings.push(format!(
                "reduced_effects must be true or false, not {value}"
            )),
        }
    }
    if let Some(value) = table.get("reduce_motion_sickness") {
        match value.as_bool() {
            Some(on) => settings.reduce_motion_sickness = on,
            None => warnings.push(format!(
                "reduce_motion_sickness must be true or false, not {value}"
            )),
        }
    }
    match table.get("effects") {
        Some(toml::Value::Table(t)) => {
            for (key, value) in t {
                match settings.effects.slot(key) {
                    None => warnings.push(format!("unknown effect `{key}` = {value} ignored")),
                    Some(slot) => match value.as_bool() {
                        Some(on) => *slot = on,
                        None => warnings
                            .push(format!("effects.{key} must be true or false, not {value}")),
                    },
                }
            }
        }
        Some(value) => warnings.push(format!(
            "effects must be a table, not {value}; using the defaults"
        )),
        None => {}
    }
    match table.get("audio") {
        Some(toml::Value::Table(t)) => settings.audio = AudioSettings::read(t, &mut warnings),
        Some(value) => warnings.push(format!(
            "audio must be a table, not {value}; using the defaults"
        )),
        None => {}
    }
    if let Some(value) = table.get("lighting") {
        match value.as_str().and_then(Lighting::from_id) {
            Some(lighting) => settings.lighting = lighting,
            None => warnings.push(format!(
                "unknown lighting {value} (\"basic\" or \"dynamic\"); using basic"
            )),
        }
    }
    if let Some(value) = table.get("palette") {
        match value.as_str().and_then(Palette::from_id) {
            Some(palette) => settings.palette = palette,
            None => warnings.push(format!("unknown palette {value}; using the default")),
        }
    }
    if let Some(value) = table.get("clock") {
        match value.as_str().and_then(Clock::from_id) {
            Some(clock) => settings.clock = clock,
            None => warnings.push(format!("unknown clock {value}; using the default")),
        }
    }
    if let Some(value) = table.get("temperature") {
        match value.as_str().and_then(TemperatureUnit::from_id) {
            Some(unit) => settings.temperature = unit,
            None => warnings.push(format!(
                "unknown temperature unit {value} (\"celsius\" or \"fahrenheit\"); using °C"
            )),
        }
    }
    if let Some(value) = table.get("language") {
        match value.as_str().filter(|code| !code.is_empty()) {
            Some(code) => settings.language = code.to_string(),
            None => warnings.push(format!("language {value} is not a code; using English")),
        }
    }
    if let Some(value) = table.get("graphics_quality") {
        match value.as_str().and_then(GraphicsQuality::from_name) {
            Some(quality) => {
                settings.graphics_quality = quality;
                settings.quality_source = QualitySource::Player;
            }
            None => warnings.push(format!(
                "unknown graphics quality {value} (\"low\", \"medium\", or \"max\")"
            )),
        }
    }
    // The game's pick stands only with the quality it picked.
    if let Some(value) = table.get("quality_detect")
        && settings.quality_source == QualitySource::Player
    {
        match graphics_quality::read_detected(value) {
            Some(detected) => settings.quality_source = QualitySource::Detected(detected),
            None => warnings.push("quality_detect is not readable; the quality stays".into()),
        }
    }
    if let Some(value) = table.get("multisampling") {
        match value.as_str().and_then(multisampling::from_id) {
            Some(chosen) => {
                settings.multisampling = chosen;
                settings.multisampling_source = QualitySource::Player;
            }
            None => warnings.push(format!(
                "unknown multisampling {value} (\"off\", \"2x\", or \"4x\")"
            )),
        }
    }
    // As the quality's: the game's pick stands only with what it picked.
    if let Some(value) = table.get("multisampling_detect")
        && settings.multisampling_source == QualitySource::Player
    {
        match graphics_quality::read_detected(value) {
            Some(detected) => settings.multisampling_source = QualitySource::Detected(detected),
            None => warnings.push("multisampling_detect is not readable; it stays".into()),
        }
    }
    if let Some(value) = table.get("mods") {
        let ids = (value.as_array()).and_then(|a| {
            a.iter()
                .map(|v| v.as_str().map(String::from))
                .collect::<Option<Vec<_>>>()
        });
        match ids {
            Some(ids) => settings.mods = ids,
            None => warnings.push(format!(
                "mods must be a list of folder names, not {value}; no mods are on"
            )),
        }
    }
    let bindings = match table.get("bindings") {
        Some(toml::Value::Table(t)) => Bindings::from_table(t, &mut warnings),
        Some(value) => {
            warnings.push(format!(
                "bindings must be a table, not {value}; using the default keys"
            ));
            Bindings::default()
        }
        None => Bindings::default(),
    };
    Loaded {
        settings,
        bindings,
        warnings,
        damaged: false,
        written_by,
    }
}

/// Whether `found` (a settings file's `game_version`) is a newer version than `this`: compared
/// number by number (`0.25.10` after `0.25.9`), a pre-release or build suffix ignored.
fn newer_version(found: &str, this: &str) -> bool {
    let numbers = |version: &str| -> Vec<u64> {
        let release = version.split(['-', '+']).next().unwrap_or_default();
        (release.split('.'))
            .map(|n| n.trim().parse().unwrap_or(0))
            .collect()
    };
    numbers(found) > numbers(this)
}

#[derive(serde::Serialize)]
struct FileOut<'a> {
    game_version: &'a str,
    font_px: u32,
    reduced_effects: bool,
    reduce_motion_sickness: bool,
    lighting: &'a str,
    palette: &'a str,
    clock: &'a str,
    temperature: &'a str,
    language: &'a str,
    /// Written once someone chose it.
    #[serde(skip_serializing_if = "Option::is_none")]
    graphics_quality: Option<&'static str>,
    /// Written once someone chose it.
    #[serde(skip_serializing_if = "Option::is_none")]
    multisampling: Option<&'static str>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    mods: &'a [String],
    effects: std::collections::BTreeMap<&'static str, toml::Value>,
    audio: toml::Table,
    #[serde(skip_serializing_if = "Option::is_none")]
    quality_detect: Option<graphics_quality::DetectedOut<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    multisampling_detect: Option<graphics_quality::DetectedOut<'a>>,
    bindings: std::collections::BTreeMap<String, Vec<String>>,
}

/// The `[effects]` table: the switches.
fn effects_out(settings: &Settings) -> std::collections::BTreeMap<&'static str, toml::Value> {
    (settings.effects.to_map().into_iter())
        .map(|(key, on)| (key, toml::Value::Boolean(on)))
        .collect()
}

/// The `settings.toml` text for these settings.
pub fn to_toml(settings: &Settings, bindings: &Bindings) -> String {
    let out = FileOut {
        game_version: ascmearc_core::GAME_VERSION,
        font_px: settings.font_px,
        reduced_effects: settings.reduced_effects,
        reduce_motion_sickness: settings.reduce_motion_sickness,
        lighting: settings.file_lighting.unwrap_or(settings.lighting).id(),
        palette: settings.palette.id(),
        clock: settings.clock.id(),
        temperature: settings.temperature.id(),
        language: (settings.file_language.as_ref()).unwrap_or(&settings.language),
        graphics_quality: (settings.quality_source != QualitySource::Unchosen)
            .then(|| settings.graphics_quality.name()),
        multisampling: (settings.multisampling_source != QualitySource::Unchosen)
            .then(|| multisampling::id(settings.multisampling)),
        mods: &settings.mods,
        effects: effects_out(settings),
        audio: settings.audio.table(),
        quality_detect: graphics_quality::DetectedOut::of(&settings.quality_source),
        multisampling_detect: graphics_quality::DetectedOut::of(&settings.multisampling_source),
        bindings: bindings.to_map(),
    };
    toml::to_string_pretty(&out).unwrap_or_default()
}

/// Where the settings file lives; `None` means settings are not stored.
#[derive(Debug, Clone, Default)]
pub struct SettingsStore {
    backend: Option<Backend>,
    /// What the main menu tells of a file [`SettingsStore::load`] could not read, and the name
    /// the file has now.
    pub notice: Option<(UiText, String)>,
}

impl SettingsStore {
    /// The store for this run's command line.
    pub fn from_args(args: &Args) -> Self {
        let backend = match &args.config_dir {
            Some(dir) => Some(Backend::Dir(dir.clone())),
            // Captures and replays are reproducible dev tools: no player settings in or out.
            None if args.headless() || args.replay.is_some() => None,
            None => storage::default_backend(Folder::Config, "settings last for this session only"),
        };
        Self {
            backend,
            notice: None,
        }
    }

    /// Whether the settings are kept: a choice made now lasts.
    pub fn stores(&self) -> bool {
        self.backend.is_some()
    }

    #[cfg(test)]
    pub fn at(dir: std::path::PathBuf) -> Self {
        Self {
            backend: Some(Backend::Dir(dir)),
            notice: None,
        }
    }

    /// Reads the file. Missing means defaults, silently; unreadable or damaged means defaults
    /// with a warning and a notice, and the file is renamed `settings.toml.bad` (as an unusable
    /// save is), so the first change in Settings does not write the defaults over the player's
    /// keys; `.bad2` to `.bad9` where an earlier one is still there, as that may be the one with
    /// the keys. Where it cannot be renamed, the store keeps nothing from then on.
    /// A file that read but had entries dropped or replaced (each a warning, with the value: an
    /// unknown setting, effect, or command, a value out of range or of the wrong type) is written
    /// back at once from what was loaded, so its warnings are logged on this start only; unless a
    /// newer build wrote it (its `game_version`): this build leaves it as it is, so the newer
    /// build's entries are kept, and warns on every start.
    pub fn load(&mut self) -> Loaded {
        let Some(backend) = self.backend.clone() else {
            return Loaded::defaults();
        };
        let place = backend.describe(FILE_NAME);
        let mut loaded = match backend.read(FILE_NAME) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => {
                    let mut loaded = parse(&text);
                    for w in &mut loaded.warnings {
                        *w = format!("{place}: {w}");
                    }
                    let newer = (loaded.written_by.as_deref())
                        .is_some_and(|v| newer_version(v, ascmearc_core::GAME_VERSION));
                    if !loaded.damaged && !newer && !loaded.warnings.is_empty() {
                        // Healed once: the file is rewritten without what it could not use.
                        if let Err(e) = self.save(&loaded.settings, &loaded.bindings) {
                            loaded.warnings.push(e);
                        }
                    }
                    loaded
                }
                Err(_) => Loaded::damaged(vec![format!(
                    "cannot read {place}: not UTF-8; using defaults"
                )]),
            },
            Err(e) if e.kind() == ErrorKind::NotFound => Loaded::defaults(),
            Err(e) => Loaded::damaged(vec![format!("cannot read {place}: {e}; using defaults")]),
        };
        if loaded.damaged {
            let free = (["", "2", "3", "4", "5", "6", "7", "8", "9"].iter())
                .map(|n| format!("{FILE_NAME}.bad{n}"))
                .find(|bad| {
                    backend
                        .read(bad)
                        .is_err_and(|e| e.kind() == ErrorKind::NotFound)
                });
            let renamed = (free.ok_or(ErrorKind::AlreadyExists.into()))
                .and_then(|bad| backend.rename(FILE_NAME, &bad).map(|()| bad));
            let (notice, warning) = match renamed {
                Ok(bad) => {
                    let warning = format!("the file was kept as {}", backend.describe(&bad));
                    ((T::FILE_SET_ASIDE, bad), warning)
                }
                Err(e) => {
                    self.backend = None;
                    let why = format!("cannot set the file aside, so no settings are saved: {e}");
                    ((T::FILE_LEFT, FILE_NAME.to_string()), why)
                }
            };
            self.notice = Some(notice);
            loaded.warnings.push(warning);
        }
        loaded
    }

    /// Where the settings file is, for messages; `None` where settings are not stored.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn place(&self) -> Option<String> {
        (self.backend.as_ref()).map(|backend| backend.describe(FILE_NAME))
    }

    /// Where Controls' Export keys and Import keys go: `ascmearc-keys.toml` beside the settings
    /// file on the desktop, the browser (a download, a file picker) on the web, nowhere where
    /// settings are not stored.
    pub fn keymap(&self) -> keymap::KeymapFile {
        if cfg!(target_arch = "wasm32") {
            return keymap::KeymapFile::Browser;
        }
        match &self.backend {
            Some(Backend::Dir(dir)) => keymap::KeymapFile::Path(dir.join(keymap::FILE_NAME)),
            _ => keymap::KeymapFile::Nowhere,
        }
    }

    /// Writes the file atomically. A no-op where settings are not stored.
    pub fn save(&self, settings: &Settings, bindings: &Bindings) -> Result<(), String> {
        let Some(backend) = &self.backend else {
            return Ok(());
        };
        backend
            .write(FILE_NAME, to_toml(settings, bindings).as_bytes())
            .map_err(|e| format!("cannot write {}: {e}", backend.describe(FILE_NAME)))
    }
}

/// Loads the settings for this run, logging what was wrong with the file (if anything). With
/// `--reset-keys` every key is put back to its default, and the file is written at once.
pub fn load_for(args: &Args) -> (SettingsStore, Settings, Bindings) {
    let mut store = SettingsStore::from_args(args);
    let mut loaded = store.load();
    for warning in &loaded.warnings {
        crate::logging::warn_early(warning.clone());
    }
    if args.reset_keys {
        loaded.bindings = Bindings::default();
        match store.save(&loaded.settings, &loaded.bindings) {
            Ok(()) => eprintln!("ascmearc: every key is back to its default"),
            Err(e) => crate::logging::warn_early(format!("keys reset for this launch only: {e}")),
        }
    }
    // `--lang` and `--lighting` hold for this launch; the file keeps its own.
    let settings = &mut loaded.settings;
    if let Some(code) = &args.lang {
        settings.file_language = Some(std::mem::replace(&mut settings.language, code.clone()));
    }
    if let Some(lighting) = args.lighting {
        settings.file_lighting = Some(std::mem::replace(&mut settings.lighting, lighting));
    }
    (store, loaded.settings, loaded.bindings)
}

/// Whether the content has the language the settings name: `--lang` with a code it lacks is an
/// error; a settings file's is a warning, and the game is shown in English.
pub fn check_language(
    args: &Args,
    settings: &Settings,
    content: &ascmearc_core::content::Content,
) -> Result<(), String> {
    if content.has_language(&settings.language) {
        return Ok(());
    }
    let known: Vec<&str> = content.languages().map(|l| l.code()).collect();
    let why = format!(
        "unknown language `{}` (known: {})",
        settings.language,
        known.join(", ")
    );
    match args.lang {
        Some(_) => Err(why),
        None => {
            crate::logging::warn_early(format!("{why}; showing English"));
            Ok(())
        }
    }
}

/// Shows the game in the language the settings name, from the frame it changed in: a step of
/// `Client::frame` after the keys are routed (one of which changed it) and before the UI
/// rebuilds and redraws (`ui::draw` redraws only on a change, so a later switch would show the
/// old language until the next key). `seen` is the client's memory of the settings it showed.
pub fn apply_language(seen: &mut Seen, settings: &Tracked<Settings>) {
    if seen.changed(settings.revision()) {
        crate::ui::text::use_language(&settings.language);
    }
}

/// The settings and the keys as the client last looked at them to write them
/// (`Client::persisted`).
#[derive(Debug, Default)]
pub struct Persisted {
    settings: Seen,
    bindings: Seen,
}

impl Persisted {
    /// Writes the settings file after any change (not for the values loaded at startup, which
    /// the first look finds). A step of `Client::frame`, after the frame's steps: a change
    /// is on disk in the frame that made it, the last one before the exit too.
    pub(crate) fn persist(
        &mut self,
        settings: &Tracked<Settings>,
        bindings: &Tracked<Bindings>,
        store: &SettingsStore,
    ) {
        let settings_changed = self.settings.changed_since_first(settings.revision());
        let bindings_changed = self.bindings.changed_since_first(bindings.revision());
        if (settings_changed || bindings_changed)
            && let Err(e) = store.save(settings, bindings)
        {
            tracing::warn!("{e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{KeyBinding, KeyCommand};
    use std::path::PathBuf;

    fn temp_store(name: &str) -> SettingsStore {
        let dir =
            std::env::temp_dir().join(format!("ascmearc-settings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        SettingsStore::at(dir)
    }

    #[test]
    fn settings_round_trip_through_disk() {
        let mut store = temp_store("roundtrip");
        let settings = Settings {
            font_px: 24,
            reduced_effects: true,
            reduce_motion_sickness: true,
            effects: EffectSwitches {
                particles: false,
                spell_glow: false,
                flicker: false,
                screen_shake: false,
                weather: false,
                blood: false,
                ..EffectSwitches::ALL_ON
            },
            lighting: Lighting::Dynamic,
            palette: Palette::Colorblind,
            clock: Clock::H12,
            temperature: TemperatureUnit::Fahrenheit,
            language: "fi".into(),
            file_language: None,
            file_lighting: None,
            mods: vec!["pride_month".into(), "other".into()],
            graphics_quality: GraphicsQuality::Low,
            quality_source: QualitySource::Player,
            multisampling: Multisampling::Two,
            multisampling_source: QualitySource::Player,
            audio: AudioSettings {
                master: 40,
                speakers: crate::frontend::Speakers::TwoOne,
                ..AudioSettings::default()
            },
        };
        let mut bindings = Bindings::default();
        bindings
            .bind_primary(KeyCommand::Wait, KeyBinding::Char("w".into()))
            .expect("free key");
        let chord = KeyBinding::from_text("Ctrl+r").expect("a key");
        bindings
            .bind_primary(KeyCommand::Read, chord)
            .expect("free key");
        store.save(&settings, &bindings).expect("save");
        let loaded = store.load();
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.settings, settings);
        assert_eq!(loaded.bindings.to_map(), bindings.to_map());
    }

    #[test]
    fn the_mods_are_a_list_of_names() {
        let loaded = parse("mods = [\"b\", \"a\"]\n");
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.settings.mods, ["b", "a"]);
        let bad = parse("mods = \"a\"\n");
        assert_eq!(bad.warnings.len(), 1);
        assert!(bad.settings.mods.is_empty());
        let none = to_toml(&Settings::default(), &Bindings::default());
        assert!(!none.contains("mods"), "{none}");
    }

    #[test]
    fn old_files_without_effects_load_with_everything_on() {
        let loaded = parse("font_px = 20\nreduced_effects = false\npalette = \"default\"\n");
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.settings.effects, EffectSwitches::ALL_ON);
        assert_eq!(loaded.settings.temperature, TemperatureUnit::Celsius);
    }

    #[test]
    fn the_temperature_unit_reads_and_shows_whole_degrees() {
        let loaded = parse("temperature = \"fahrenheit\"\n");
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.settings.temperature, TemperatureUnit::Fahrenheit);
        let loaded = parse("temperature = \"kelvin\"\n");
        assert_eq!(loaded.settings.temperature, TemperatureUnit::Celsius);
        assert_eq!(loaded.warnings.len(), 1);
        // Whole degrees, rounded half away from zero; never "-0".
        let show = |unit: TemperatureUnit, tenths| unit.show(Temperature::from_tenths(tenths));
        use TemperatureUnit::{Celsius, Fahrenheit};
        assert_eq!(show(Celsius, 44), "4 °C");
        assert_eq!(show(Celsius, 45), "5 °C");
        assert_eq!(show(Celsius, -4), "0 °C");
        assert_eq!(show(Celsius, -35), "-4 °C");
        assert_eq!(show(Fahrenheit, 0), "32 °F");
        assert_eq!(show(Fahrenheit, 44), "40 °F");
        assert_eq!(show(Fahrenheit, -35), "26 °F");
        assert_eq!(show(Fahrenheit, -178), "0 °F");
        assert_eq!(Celsius.toggled(), Fahrenheit);
        assert_eq!(Fahrenheit.toggled(), Celsius);
    }

    #[test]
    fn bad_effect_values_fall_back_one_by_one() {
        let loaded =
            parse("[effects]\nglow = false\nparticles = \"no\"\nsparkles = true\nmotion = false\n");
        let e = loaded.settings.effects;
        assert!(!e.glow && !e.motion);
        assert!(e.particles && e.flicker && e.distortion);
        assert_eq!(loaded.warnings.len(), 2, "{:?}", loaded.warnings);
        let loaded = parse("effects = 3\n");
        assert_eq!(loaded.settings.effects, EffectSwitches::ALL_ON);
        assert_eq!(loaded.warnings.len(), 1);
    }

    #[test]
    fn the_graphics_quality_is_written_once_chosen_with_what_the_game_picked_it_for() {
        // Nobody chose: no quality in the file, so the next launch picks one.
        let unchosen = Settings::default();
        let text = to_toml(&unchosen, &Bindings::default());
        assert!(!text.contains("graphics_quality") && !text.contains("quality_detect"));
        assert_eq!(
            parse(&text).settings.quality_source,
            QualitySource::Unchosen
        );
        assert_eq!(parse(&text).settings.graphics_quality, GraphicsQuality::Max);

        // The game's pick: the quality, and what it was picked for.
        let picked = Settings {
            graphics_quality: GraphicsQuality::Medium,
            quality_source: QualitySource::Detected(graphics_quality::Detected {
                adapter: "Apple M5".into(),
                probe: 1,
                ns_per_px: Some(0.25),
            }),
            ..Settings::default()
        };
        let text = to_toml(&picked, &Bindings::default());
        assert!(text.contains("graphics_quality = \"medium\""), "{text}");
        let loaded = parse(&text);
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.settings, picked);
        let by_kind = Settings {
            graphics_quality: GraphicsQuality::Max,
            quality_source: QualitySource::Detected(graphics_quality::Detected {
                adapter: "Radeon".into(),
                probe: 1,
                ns_per_px: None,
            }),
            ..Settings::default()
        };
        let text = to_toml(&by_kind, &Bindings::default());
        assert!(!text.contains("ns_per_px"));
        assert_eq!(parse(&text).settings, by_kind);

        // The player's: the quality alone.
        let chosen = Settings {
            graphics_quality: GraphicsQuality::Low,
            quality_source: QualitySource::Player,
            ..Settings::default()
        };
        let text = to_toml(&chosen, &Bindings::default());
        assert!(!text.contains("quality_detect"));
        assert_eq!(parse(&text).settings, chosen);
    }

    // The multisampling is written as the quality is, once chosen, with what the game picked it
    // for in a table of its own, and read back apart from the quality.
    #[test]
    fn the_multisampling_is_written_once_chosen_apart_from_the_quality() {
        let unchosen = Settings::default();
        let text = to_toml(&unchosen, &Bindings::default());
        assert!(!text.contains("multisampling"), "{text}");
        assert_eq!(parse(&text).settings, unchosen);

        let detected = |adapter: &str| {
            QualitySource::Detected(graphics_quality::Detected {
                adapter: adapter.into(),
                probe: 1,
                ns_per_px: Some(0.25),
            })
        };
        // The game's pick of the multisampling, the quality the player's.
        let picked = Settings {
            graphics_quality: GraphicsQuality::Low,
            quality_source: QualitySource::Player,
            multisampling: Multisampling::Two,
            multisampling_source: detected("Apple M5"),
            ..Settings::default()
        };
        let text = to_toml(&picked, &Bindings::default());
        assert!(text.contains("multisampling = \"2x\""), "{text}");
        assert!(text.contains("[multisampling_detect]"), "{text}");
        assert!(!text.contains("[quality_detect]"), "{text}");
        let loaded = parse(&text);
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.settings, picked);

        // The player's multisampling, the quality the game's.
        let chosen = Settings {
            quality_source: detected("Radeon"),
            multisampling: Multisampling::Off,
            multisampling_source: QualitySource::Player,
            ..Settings::default()
        };
        let text = to_toml(&chosen, &Bindings::default());
        assert!(text.contains("multisampling = \"off\""), "{text}");
        assert!(!text.contains("multisampling_detect"), "{text}");
        assert_eq!(parse(&text).settings, chosen);

        // A bad one is a warning, and nobody's.
        let loaded = parse("multisampling = \"8x\"\n");
        assert_eq!(
            loaded.settings.multisampling_source,
            QualitySource::Unchosen
        );
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
    }

    #[test]
    fn a_bad_graphics_quality_is_a_warning_and_a_pick_without_its_quality_is_none() {
        let loaded = parse("graphics_quality = \"lots\"\n");
        assert_eq!(loaded.settings.quality_source, QualitySource::Unchosen);
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
        // `[quality_detect]` without the quality it picked counts for nothing.
        let text = "[quality_detect]\nadapter = \"Apple M5\"\nprobe = 1\n";
        let loaded = parse(text);
        assert_eq!(loaded.settings.quality_source, QualitySource::Unchosen);
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        // And one that cannot be read leaves the quality as the player's.
        let text = "graphics_quality = \"low\"\n[quality_detect]\nadapter = 3\n";
        let loaded = parse(text);
        assert_eq!(loaded.settings.quality_source, QualitySource::Player);
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
        // A file from before it: its `particle_amount` and `[particle_detect]` are unknown
        // keys, warned of and dropped, so the quality is nobody's and the game picks it again.
        let old = "[effects]\nparticle_amount = \"low\"\n\
                   [particle_detect]\nadapter = \"Apple M5\"\nprobe = 1\n";
        let loaded = parse(old);
        assert_eq!(loaded.settings.quality_source, QualitySource::Unchosen);
        assert_eq!(loaded.settings.graphics_quality, GraphicsQuality::Max);
        assert!(loaded.settings.effects.particles);
        assert_eq!(loaded.warnings.len(), 2, "{:?}", loaded.warnings);
        let text = to_toml(&loaded.settings, &Bindings::default());
        assert!(!text.contains("particle_"), "{text}");
    }

    #[test]
    fn effective_effects_combine_switches_and_the_preset() {
        let mut s = Settings::default();
        s.effects.particles = false;
        let e = s.effective_effects(false);
        assert!(!e.particles && e.glow && e.flicker);
        // Reduced effects turns every effect off, but blood and the spell glow stay as set.
        let reduced = EffectSwitches {
            blood: true,
            spell_glow: true,
            ..EffectSwitches::ALL_OFF
        };
        s.reduced_effects = true;
        assert_eq!(s.effective_effects(false), reduced);
        s.reduced_effects = false;
        assert_eq!(s.effective_effects(true), reduced);
        s.effects.blood = false;
        assert!(!s.effective_effects(true).blood && !s.effective_effects(false).blood);
        // Turning the preset off again restores the individual switches.
        assert!(s.effective_effects(false).glow);
    }

    /// The graphics quality decides what is drawn: the player's switches turn a pass off where
    /// the quality draws it, never on where it does not.
    #[test]
    fn the_quality_draws_no_more_than_its_row() {
        use crate::frontend::LightMode;
        let row = |glow| QualityLimits {
            glow,
            distortion: false,
            ..ascmearc_core::content::ParticleLimits::default().quality(GraphicsQuality::Max)
        };
        let mut s = Settings::default();
        let e = s.effective_effects(false).within(&row(true));
        assert_eq!(
            e,
            EffectSwitches {
                distortion: false,
                ..EffectSwitches::ALL_ON
            }
        );
        s.effects.glow = false;
        assert!(!s.effective_effects(false).within(&row(true)).glow);
        s.effects.glow = true;
        assert!(!s.effective_effects(false).within(&row(false)).glow);
        // The light: the lesser of the setting's and the quality's.
        let modes = |s: &Settings| {
            [DrawnLight::Flat, DrawnLight::Basic, DrawnLight::Dynamic]
                .map(|m| s.light_mode(false, m))
        };
        s.lighting = Lighting::Dynamic;
        let all = [LightMode::Flat, LightMode::Basic, LightMode::Dynamic];
        assert_eq!(modes(&s), all);
        s.lighting = Lighting::Basic;
        assert_eq!(
            modes(&s),
            [LightMode::Flat, LightMode::Basic, LightMode::Basic]
        );
        // No shadows in flat light, nor with reduced effects.
        assert!(s.shadows(false, DrawnLight::Basic));
        assert!(!s.shadows(false, DrawnLight::Flat));
        assert!(!s.shadows(true, DrawnLight::Dynamic));
    }

    /// Reduce motion sickness turns off only the effects that move the whole view; reduced
    /// effects turns them off too.
    #[test]
    fn reduce_motion_sickness_turns_off_whole_view_motion_only() {
        let mut s = Settings::default();
        assert!(s.effective_effects(false).view_motion);
        s.reduce_motion_sickness = true;
        let e = s.effective_effects(false);
        assert!(!e.view_motion);
        assert_eq!(
            EffectSwitches {
                view_motion: true,
                ..e
            },
            EffectSwitches::ALL_ON,
            "every other effect stays as set"
        );
        s.reduce_motion_sickness = false;
        assert!(!s.effective_effects(true).view_motion, "reduced effects");
        let loaded = parse("reduce_motion_sickness = true\n");
        assert!(loaded.settings.reduce_motion_sickness && loaded.warnings.is_empty());
        let text = to_toml(&loaded.settings, &Bindings::default());
        assert!(text.contains("reduce_motion_sickness = true"), "{text}");
        assert!(!text.contains("view_motion"), "not a switch of the file");
    }

    #[test]
    fn the_clock_setting_parses_and_a_bad_value_costs_only_itself() {
        assert_eq!(parse("clock = \"12h\"\n").settings.clock, Clock::H12);
        let loaded = parse("clock = \"noon\"\nfont_px = 20\n");
        assert_eq!(loaded.settings.clock, Clock::H24);
        assert_eq!(loaded.settings.font_px, 20);
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
        assert_eq!(parse("font_px = 20\n").settings.clock, Clock::H24);
    }

    /// English by default, any code read as written (the content decides whether it has it),
    /// and a value that is no code costs only itself.
    #[test]
    fn the_language_setting_parses_and_a_bad_value_costs_only_itself() {
        assert_eq!(parse("").settings.language, "en");
        assert_eq!(parse("language = \"fi\"\n").settings.language, "fi");
        let loaded = parse("language = 3\nfont_px = 20\n");
        assert_eq!(loaded.settings.language, "en");
        assert_eq!(loaded.settings.font_px, 20);
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
    }

    #[test]
    fn missing_file_means_defaults_without_warnings() {
        let loaded = temp_store("missing").load();
        assert_eq!(loaded.settings, Settings::default());
        assert!(loaded.warnings.is_empty());
    }

    #[test]
    fn damaged_file_falls_back_to_defaults_with_a_warning() {
        let mut store = temp_store("damaged");
        let backend = store.backend.clone().expect("backend");
        backend.write(FILE_NAME, b"font_px = [[[").expect("write");
        let loaded = store.load();
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(loaded.bindings.0, Bindings::default().0);
        assert_eq!(loaded.warnings.len(), 2);
        assert!(loaded.warnings[0].contains("not valid TOML"));
        assert!(loaded.warnings[1].contains("settings.toml.bad"));
        // Set aside, never overwritten: the next save (a change in Settings) leaves it be.
        assert_eq!(
            backend.read("settings.toml.bad").expect("bad"),
            b"font_px = [[["
        );
        store
            .save(&Settings::default(), &Bindings::default())
            .expect("save");
        assert_eq!(
            backend.read("settings.toml.bad").expect("bad"),
            b"font_px = [[["
        );
        assert!(store.load().warnings.is_empty());
    }

    #[test]
    fn bad_values_cost_only_themselves() {
        let loaded = parse(
            "font_px = 400\nreduced_effects = \"yes\"\npalette = \"neon\"\nmystery = 1\n\
             [bindings]\nwait = [\"w\"]\n",
        );
        assert_eq!(loaded.settings.font_px, MAX_FONT_PX);
        assert!(!loaded.settings.reduced_effects);
        assert_eq!(loaded.settings.palette, Palette::Default);
        assert_eq!(loaded.warnings.len(), 4, "{:?}", loaded.warnings);
        assert_eq!(
            loaded.bindings.keys_of(KeyCommand::Wait)[0],
            &KeyBinding::Char("w".into())
        );
    }

    /// The text of the store's settings file.
    fn file_text(store: &SettingsStore) -> String {
        let backend = store.backend.clone().expect("backend");
        String::from_utf8(backend.read(FILE_NAME).expect("file")).expect("UTF-8")
    }

    /// An entry the game no longer knows (an effect since cut) is warned about once: the file
    /// is rewritten without it, keeping everything else, and the next start is quiet.
    #[test]
    fn a_file_with_dropped_entries_is_rewritten_once() {
        let mut store = temp_store("heal-effect");
        let backend = store.backend.clone().expect("backend");
        let text = "font_px = 22\nmods = [\"b\", \"a\"]\n\
                    [effects]\ncircles = true\nglow = false\n\
                    [bindings]\nwait = [\"w\"]\n";
        backend.write(FILE_NAME, text.as_bytes()).expect("write");
        let loaded = store.load();
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
        assert!(loaded.warnings[0].contains("unknown effect `circles`"));
        let rewritten = file_text(&store);
        assert!(!rewritten.contains("circles"), "{rewritten}");
        let again = store.load();
        assert!(again.warnings.is_empty(), "{:?}", again.warnings);
        assert_eq!(again.settings, loaded.settings);
        assert_eq!(again.bindings.to_map(), loaded.bindings.to_map());
        assert_eq!(again.settings.font_px, 22);
        assert_eq!(again.settings.mods, ["b", "a"]);
        assert!(!again.settings.effects.glow);
        assert_eq!(
            again.bindings.keys_of(KeyCommand::Wait)[0],
            &KeyBinding::Char("w".into())
        );
        assert_eq!(file_text(&store), rewritten, "a clean file is left alone");
    }

    #[test]
    fn unknown_top_level_keys_are_dropped_from_the_file() {
        let mut store = temp_store("heal-top");
        let backend = store.backend.clone().expect("backend");
        backend
            .write(FILE_NAME, b"mystery = 1\nfont_px = 400\n")
            .expect("write");
        let loaded = store.load();
        assert_eq!(loaded.warnings.len(), 2, "{:?}", loaded.warnings);
        let rewritten = file_text(&store);
        assert!(!rewritten.contains("mystery"), "{rewritten}");
        assert!(rewritten.contains(&format!("font_px = {MAX_FONT_PX}")));
        assert!(store.load().warnings.is_empty());
    }

    /// A file that does not read at all is never rewritten: it is set aside byte for byte, and
    /// nothing is written in its place until a setting is changed.
    #[test]
    fn a_damaged_file_is_not_rewritten() {
        let mut store = temp_store("heal-damaged");
        let backend = store.backend.clone().expect("backend");
        let bytes = b"[effects]\ncircles = true\nfont_px = [[[";
        backend.write(FILE_NAME, bytes).expect("write");
        store.load();
        assert_eq!(backend.read("settings.toml.bad").expect("bad"), bytes);
        let missing = backend.read(FILE_NAME).expect_err("not written");
        assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
        let mut bad_utf8 = temp_store("heal-utf8");
        let backend = bad_utf8.backend.clone().expect("backend");
        backend
            .write(FILE_NAME, b"font_px = \xff\n")
            .expect("write");
        bad_utf8.load();
        assert_eq!(
            backend.read("settings.toml.bad").expect("bad"),
            b"font_px = \xff\n"
        );
    }

    /// A dropped entry's value is in its warning, so the log keeps what the player had typed
    /// after the file is rewritten without it.
    #[test]
    fn a_dropped_entry_is_warned_with_its_value() {
        let loaded = parse(
            "fnt_px = 22\nreduced_effects = \"yes\"\n[effects]\ncircles = true\n\
             [bindings]\nwiat = [\"x\", \"ctrl+y\"]\n",
        );
        assert_eq!(
            loaded.warnings,
            [
                "unknown setting `fnt_px` = 22 ignored",
                "reduced_effects must be true or false, not \"yes\"",
                "unknown effect `circles` = true ignored",
                "bindings: unknown command `wiat` = [\"x\", \"ctrl+y\"] ignored",
            ]
        );
    }

    #[test]
    fn versions_compare_number_by_number() {
        assert!(newer_version("0.25.10", "0.25.9"));
        assert!(newer_version("1.0.0", "0.99.99"));
        assert!(!newer_version("0.25.0", "0.25.0"));
        assert!(!newer_version("0.24.3", "0.25.0"));
        assert!(!newer_version("0.25.0-dev", "0.25.0"));
        assert!(!newer_version("nonsense", "0.25.0"));
    }

    /// Every file written is stamped with the version of the build that wrote it.
    #[test]
    fn the_file_names_the_version_that_wrote_it() {
        let text = to_toml(&Settings::default(), &Bindings::default());
        let table: toml::Table = toml::from_str(&text).expect("TOML");
        assert_eq!(
            table["game_version"].as_str(),
            Some(ascmearc_core::GAME_VERSION)
        );
        assert!(parse(&text).warnings.is_empty());
        let loaded = parse("game_version = 25\n");
        assert_eq!(loaded.warnings.len(), 1, "{:?}", loaded.warnings);
        assert_eq!(loaded.written_by, None);
    }

    /// A newer build's file (an effect or a command this build lacks) is read as far as this
    /// build knows it and left as it is: switching back to the newer build finds its entries.
    #[test]
    fn a_newer_builds_file_is_not_rewritten() {
        let mut store = temp_store("heal-newer");
        let backend = store.backend.clone().expect("backend");
        let text = "game_version = \"999.0.0\"\nfont_px = 22\n\
                    [effects]\nsparkles = false\n[bindings]\nwait = [\"w\"]\nfly = [\"F\"]\n";
        backend.write(FILE_NAME, text.as_bytes()).expect("write");
        for _ in 0..2 {
            let loaded = store.load();
            assert_eq!(loaded.warnings.len(), 2, "{:?}", loaded.warnings);
            assert_eq!(loaded.settings.font_px, 22);
            assert_eq!(
                loaded.bindings.keys_of(KeyCommand::Wait)[0],
                &KeyBinding::Char("w".into())
            );
            assert_eq!(file_text(&store), text, "left as the newer build wrote it");
        }
    }

    /// An older build's file is healed and stamped with this version.
    #[test]
    fn an_older_builds_file_is_rewritten_with_this_version() {
        let mut store = temp_store("heal-older");
        let backend = store.backend.clone().expect("backend");
        let text = "game_version = \"0.0.1\"\nfont_px = 22\n[effects]\ncircles = true\n";
        backend.write(FILE_NAME, text.as_bytes()).expect("write");
        assert_eq!(store.load().warnings.len(), 1);
        let rewritten = file_text(&store);
        assert!(!rewritten.contains("circles"), "{rewritten}");
        let version = format!("game_version = \"{}\"", ascmearc_core::GAME_VERSION);
        assert!(rewritten.contains(&version), "{rewritten}");
        let again = store.load();
        assert!(again.warnings.is_empty(), "{:?}", again.warnings);
        assert_eq!(again.settings.font_px, 22);
    }

    /// A heal whose write fails is one more warning, and the file stays as it was.
    #[test]
    fn a_failed_rewrite_is_one_more_warning() {
        let mut store = temp_store("heal-unwritable");
        let Some(Backend::Dir(dir)) = store.backend.clone() else {
            unreachable!()
        };
        let text = "[effects]\ncircles = true\n";
        std::fs::create_dir_all(dir.join(format!("{FILE_NAME}.tmp"))).expect("dir");
        std::fs::write(dir.join(FILE_NAME), text).expect("write");
        let loaded = store.load();
        assert_eq!(loaded.warnings.len(), 2, "{:?}", loaded.warnings);
        assert!(loaded.warnings[0].contains("unknown effect `circles`"));
        assert!(loaded.warnings[1].starts_with("cannot write"));
        assert_eq!(file_text(&store), text);
    }

    /// A file that cannot be read (an I/O error: here a folder has its name) is set aside as a
    /// damaged one is; one that cannot be set aside is never written over.
    #[test]
    fn an_unreadable_file_is_set_aside_or_left_alone() {
        let mut store = temp_store("unreadable");
        let Some(Backend::Dir(dir)) = store.backend.clone() else {
            unreachable!()
        };
        let bad = dir.join("settings.toml.bad");
        std::fs::create_dir_all(dir.join(FILE_NAME).join("old")).expect("dir");
        let loaded = store.load();
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(loaded.warnings.len(), 2, "{:?}", loaded.warnings);
        assert!(loaded.warnings[0].starts_with("cannot read"));
        assert!(bad.join("old").is_dir(), "set aside");
        let aside = |name: &str| Some((T::FILE_SET_ASIDE, name.to_string()));
        assert_eq!(store.notice, aside("settings.toml.bad"));

        // The next ones do not replace it, until every name is taken.
        let unread = || std::fs::write(dir.join(FILE_NAME), b"font_px = \xff\n").expect("write");
        for n in 2..=9 {
            unread();
            store.load();
            assert_eq!(store.notice, aside(&format!("settings.toml.bad{n}")));
        }
        assert!(bad.join("old").is_dir(), "the first is kept");
        unread();
        store.load();
        (store.save(&Settings::default(), &Bindings::default())).expect("nothing to write");
        let text = std::fs::read(dir.join(FILE_NAME)).expect("still there");
        assert_eq!(text, b"font_px = \xff\n");
        assert_eq!(store.notice, Some((T::FILE_LEFT, FILE_NAME.to_string())));
    }

    #[test]
    fn a_launch_flag_is_not_saved_with_another_setting() {
        use clap::Parser;
        let Some(Backend::Dir(dir)) = temp_store("launch-flags").backend else {
            unreachable!()
        };
        let dir = dir.to_str().expect("UTF-8");
        let flags = ["--lang", "fi", "--lighting", "dynamic"];
        let args = Args::parse_from(["ascmearc", "--config-dir", dir].iter().chain(&flags));
        let (mut store, mut settings, bindings) = load_for(&args);
        let shown = (settings.language.as_str(), settings.lighting);
        assert_eq!(shown, ("fi", Lighting::Dynamic));
        settings.font_px = 20;
        store.save(&settings, &bindings).expect("save");
        let saved = store.load().settings;
        let expected = Settings {
            font_px: 20,
            ..Settings::default()
        };
        assert_eq!(saved, expected);
    }

    #[test]
    fn captures_do_not_read_player_settings() {
        use clap::Parser;
        let args = Args::parse_from(["ascmearc", "--capture", "x.png"]);
        assert!(SettingsStore::from_args(&args).backend.is_none());
        let args = Args::parse_from(["ascmearc", "--capture", "x.png", "--config-dir", "cfg"]);
        assert_eq!(
            SettingsStore::from_args(&args).backend,
            Some(Backend::Dir(PathBuf::from("cfg")))
        );
    }

    #[test]
    fn reset_keys_puts_the_defaults_back_and_saves_them() {
        use clap::Parser;
        let mut store = temp_store("reset-keys");
        let Some(Backend::Dir(dir)) = store.backend.clone() else {
            unreachable!()
        };
        let mut bindings = Bindings::default();
        let w = KeyBinding::from_text("w").unwrap();
        bindings.bind_primary(KeyCommand::Back, w).unwrap();
        let settings = Settings {
            font_px: 20,
            ..Settings::default()
        };
        store.save(&settings, &bindings).unwrap();
        let dir = dir.to_str().unwrap();
        let args = Args::parse_from(["ascmearc", "--config-dir", dir, "--reset-keys"]);
        let (_, loaded, keys) = load_for(&args);
        assert_eq!(keys.to_map(), Bindings::default().to_map());
        assert_eq!(loaded.font_px, 20, "the other settings stay");
        // Saved: the next launch without the flag has the defaults too.
        assert_eq!(store.load().bindings.to_map(), Bindings::default().to_map());
    }
}
