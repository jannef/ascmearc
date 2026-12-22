//! The settings screen: a list of pages, each opened by Enter or its number key, and
//! the files screen and Reset under them. Controls opens the controls screen; Graphics holds the
//! font size, the graphics quality, the multisampling, and the color palette; Effects reduced effects and its
//! per-effect switches, the lighting, motion sickness, spell glow, and blood; Sound the
//! `[audio]` rows (docs/design/audio.md §7); Language and units the language, the clock, and
//! the temperature unit (°C or °F). Esc goes from a page back to the list. Changes apply live,
//! because the screen edits the [`Settings`] resource that rendering reads.
//!
//! The rows scroll when the panel is too short for them all: the selected row is always shown,
//! and an arrow at the right edge says there is more above or below.

use super::TEXT_DIM;
use super::cursor;
use super::menu::{HINTS, Nav, Panel, Press};
use super::screens::{ScreenAction, ScreenName};
use super::text::{self, UiText, settings_screen as T, ui, ui_with};
use crate::frontend::Speakers;
use crate::render::console::Console;
use crate::settings::audio::{self, AudioSettings};
use crate::settings::fixed::{self, PageKey};
use crate::settings::graphics_quality;
use crate::settings::multisampling::{self, Multisampling};
use crate::settings::{
    DEFAULT_LANGUAGE, EffectSwitches, MAX_FONT_PX, MIN_FONT_PX, QualitySource, Settings,
};
use ascmearc_core::content::{DrawnLight, ParticleLimits, QualityLimits};
use ascmearc_core::lang::Arg;
use ascmearc_music::Quality;

/// One per-effect switch, listed under the reduced-effects preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Effect {
    GlyphAnimation,
    Flicker,
    Motion,
    Glow,
    Distortion,
    Particles,
    /// Information as much as an effect: reduced effects only stills it.
    SpellGlow,
    ScreenFades,
    ScreenShake,
    Weather,
    /// Not an effect of the preset: reduced effects leaves it as it is.
    Blood,
}

impl Effect {
    fn label(self) -> UiText {
        match self {
            Effect::GlyphAnimation => T::EFFECT_GLYPH_ANIMATION,
            Effect::Flicker => T::EFFECT_FLICKER,
            Effect::Motion => T::EFFECT_MOTION,
            Effect::Glow => T::EFFECT_GLOW,
            Effect::Distortion => T::EFFECT_DISTORTION,
            Effect::Particles => T::EFFECT_PARTICLES,
            Effect::SpellGlow => T::EFFECT_SPELL_GLOW,
            Effect::ScreenFades => T::EFFECT_SCREEN_FADES,
            Effect::ScreenShake => T::EFFECT_SCREEN_SHAKE,
            Effect::Weather => T::EFFECT_WEATHER,
            Effect::Blood => T::EFFECT_BLOOD,
        }
    }

    fn help(self) -> UiText {
        match self {
            Effect::GlyphAnimation => T::EFFECT_GLYPH_ANIMATION_HELP,
            Effect::Flicker => T::EFFECT_FLICKER_HELP,
            Effect::Motion => T::EFFECT_MOTION_HELP,
            Effect::Glow => T::EFFECT_GLOW_HELP,
            Effect::Distortion => T::EFFECT_DISTORTION_HELP,
            Effect::Particles => T::EFFECT_PARTICLES_HELP,
            Effect::SpellGlow => T::EFFECT_SPELL_GLOW_HELP,
            Effect::ScreenFades => T::EFFECT_SCREEN_FADES_HELP,
            Effect::ScreenShake => T::EFFECT_SCREEN_SHAKE_HELP,
            Effect::Weather => T::EFFECT_WEATHER_HELP,
            Effect::Blood => T::EFFECT_BLOOD_HELP,
        }
    }

    fn switch(self, e: &mut EffectSwitches) -> &mut bool {
        match self {
            Effect::GlyphAnimation => &mut e.glyph_animation,
            Effect::Flicker => &mut e.flicker,
            Effect::Motion => &mut e.motion,
            Effect::Glow => &mut e.glow,
            Effect::Distortion => &mut e.distortion,
            Effect::Particles => &mut e.particles,
            Effect::SpellGlow => &mut e.spell_glow,
            Effect::ScreenFades => &mut e.screen_fades,
            Effect::ScreenShake => &mut e.screen_shake,
            Effect::Weather => &mut e.weather,
            Effect::Blood => &mut e.blood,
        }
    }

    /// Whether the reduced-effects preset turns it off.
    fn in_preset(self) -> bool {
        !matches!(self, Effect::Blood | Effect::SpellGlow)
    }
}

/// One row of the Sound group (`settings/audio.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Audio {
    Sound,
    Master,
    Interface,
    Game,
    Alerts,
    Music,
    MusicQuality,
    MuteUnfocused,
    Speakers,
    Reduced,
}

impl Audio {
    fn label(self) -> UiText {
        match self {
            Audio::Sound => T::AUDIO_SOUND,
            Audio::Master => T::AUDIO_MASTER,
            Audio::Interface => T::AUDIO_INTERFACE,
            Audio::Game => T::AUDIO_GAME,
            Audio::Alerts => T::AUDIO_ALERTS,
            Audio::Music => T::AUDIO_MUSIC,
            Audio::MusicQuality => T::AUDIO_MUSIC_QUALITY,
            Audio::MuteUnfocused => T::AUDIO_MUTE_UNFOCUSED,
            Audio::Speakers => T::AUDIO_SPEAKERS,
            Audio::Reduced => T::AUDIO_REDUCED,
        }
    }

    fn help(self) -> UiText {
        match self {
            Audio::Sound => T::AUDIO_SOUND_HELP,
            Audio::Master => T::AUDIO_MASTER_HELP,
            Audio::Interface => T::AUDIO_INTERFACE_HELP,
            Audio::Game => T::AUDIO_GAME_HELP,
            Audio::Alerts => T::AUDIO_ALERTS_HELP,
            Audio::Music => T::AUDIO_MUSIC_HELP,
            // On a page the worker plays the highest tier that fits its memory.
            Audio::MusicQuality if cfg!(target_arch = "wasm32") => T::AUDIO_MUSIC_QUALITY_WEB_HELP,
            Audio::MusicQuality => T::AUDIO_MUSIC_QUALITY_HELP,
            Audio::MuteUnfocused => T::AUDIO_MUTE_UNFOCUSED_HELP,
            Audio::Speakers => T::AUDIO_SPEAKERS_HELP,
            Audio::Reduced => T::AUDIO_REDUCED_HELP,
        }
    }

    /// A volume row's percent.
    fn percent(self, a: &mut AudioSettings) -> Option<&mut u8> {
        match self {
            Audio::Master => Some(&mut a.master),
            Audio::Interface => Some(&mut a.interface),
            Audio::Game => Some(&mut a.game),
            Audio::Alerts => Some(&mut a.alerts),
            Audio::Music => Some(&mut a.music),
            _ => None,
        }
    }

    /// A switch row's switch.
    fn switch(self, a: &mut AudioSettings) -> Option<&mut bool> {
        match self {
            Audio::Sound => Some(&mut a.sound),
            Audio::MuteUnfocused => Some(&mut a.mute_unfocused),
            Audio::Reduced => Some(&mut a.reduced),
            _ => None,
        }
    }

    /// Left and right (`step` −1 or 1): a volume moves a step, the speakers and the music
    /// quality cycle, a switch flips. Enter (`step` 0) flips a switch and steps a choice on.
    fn change(self, a: &mut AudioSettings, step: i32) {
        if let Some(percent) = self.percent(a) {
            *percent = audio::stepped(*percent, step);
        } else if let Some(on) = self.switch(a) {
            *on = !*on;
        } else if self == Audio::MusicQuality {
            a.music_quality = audio::next_quality(a.music_quality, step < 0);
        } else {
            a.speakers = audio::next_speakers(a.speakers, step < 0);
        }
    }

    fn value(self, a: &AudioSettings) -> String {
        let mut a = *a;
        if let Some(&mut percent) = self.percent(&mut a) {
            let percent = Arg::Number(i64::from(percent));
            return ui_with(T::AUDIO_PERCENT, &[("percent", percent)]);
        }
        if let Some(&mut on) = self.switch(&mut a) {
            return ui(if on { T::ON } else { T::OFF });
        }
        if self == Audio::MusicQuality {
            return quality_label(a.music_quality);
        }
        speakers_label(a.speakers)
    }
}

/// The Music quality row's value.
fn quality_label(quality: Quality) -> String {
    ui(match quality {
        Quality::Auto => T::AUDIO_QUALITY_AUTO,
        Quality::Tier(0) => T::AUDIO_QUALITY_LOW,
        Quality::Tier(1) => T::AUDIO_QUALITY_MEDIUM,
        Quality::Tier(2) => T::AUDIO_QUALITY_HIGH,
        Quality::Tier(_) => T::AUDIO_QUALITY_MAX,
    })
}

/// The Speakers row's value: `Auto` and `Mono` are words; the layouts' names are the same in
/// every language.
fn speakers_label(speakers: Speakers) -> String {
    match speakers {
        Speakers::Auto => ui(T::AUDIO_SPEAKERS_AUTO),
        Speakers::Mono => ui(T::AUDIO_SPEAKERS_MONO),
        // lang: label a layout's name, written alike in every language
        Speakers::Stereo => "Stereo".into(),
        // lang: label a layout's name, written alike in every language
        Speakers::Quad => "Quad".into(),
        other => audio::speakers_id(other).into(),
    }
}

/// A page of the settings: Settings opens on the list of them, and each holds a group
/// of rows; Controls is a screen of its own, opened from the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Controls,
    /// Font size, the graphics quality, the color palette.
    Graphics,
    /// Reduced effects and its switches, the lighting, motion sickness, spell glow, blood.
    Effects,
    /// The `[audio]` rows (docs/design/audio.md §7).
    Sound,
    /// The language, the clock, the temperature unit.
    Language,
}

/// The pages in the list's order; a page's number key is its place here, from 1.
const PAGES: [Page; 5] = [
    Page::Controls,
    Page::Graphics,
    Page::Effects,
    Page::Sound,
    Page::Language,
];

impl Page {
    fn label(self) -> UiText {
        match self {
            Page::Controls => T::PAGE_CONTROLS,
            Page::Graphics => T::PAGE_GRAPHICS,
            Page::Effects => T::PAGE_EFFECTS,
            Page::Sound => T::PAGE_SOUND,
            Page::Language => T::PAGE_LANGUAGE,
        }
    }

    fn help(self) -> UiText {
        match self {
            Page::Controls => T::PAGE_CONTROLS_HELP,
            Page::Graphics => T::PAGE_GRAPHICS_HELP,
            Page::Effects => T::PAGE_EFFECTS_HELP,
            Page::Sound => T::PAGE_SOUND_HELP,
            Page::Language => T::PAGE_LANGUAGE_HELP,
        }
    }

    /// The page's rows, Back last; none for Controls, a screen of its own.
    fn rows(self) -> &'static [Row] {
        match self {
            Page::Controls => &[],
            Page::Graphics => GRAPHICS,
            Page::Effects => EFFECTS,
            Page::Sound => SOUND,
            Page::Language => LANGUAGE,
        }
    }

    /// The page's number key, 1 for the first.
    fn digit(self) -> usize {
        PAGES.iter().position(|p| *p == self).unwrap_or(0) + 1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    /// A page, on the list: Enter (or its number) opens it.
    Page(Page),
    FontSize,
    /// Low, Medium, Max (`settings/graphics_quality.rs`): not under the preset.
    GraphicsQuality,
    /// Off, 2×, 4×, of those the adapter offers (`settings/multisampling.rs`): not under the
    /// preset.
    Multisampling,
    ReducedEffects,
    Effect(Effect),
    /// Reduce motion sickness: the effects that move the whole view off
    /// (`EffectSwitches::view_motion`). A setting of its own, not under the preset.
    MotionSickness,
    /// Basic or dynamic light: under the preset, which forces basic.
    Lighting,
    Palette,
    Clock,
    Temperature,
    Language,
    Audio(Audio),
    Files,
    Reset,
    /// On the list, closes Settings; on a page, back to the list.
    Back,
}

impl Row {
    /// Whether the row is one of the reduced-effects preset's: while the preset is on it is
    /// greyed out and the cursor passes it by, its own value kept for when the preset is off.
    fn under_preset(self) -> bool {
        match self {
            Row::Effect(e) => e.in_preset(),
            Row::Lighting => true,
            _ => false,
        }
    }

    /// Whether the row is one of the Sound group's under the Sound switch: while sound is off
    /// nothing plays, so it is locked as the preset's rows are, its value kept.
    fn under_sound(self) -> bool {
        matches!(self, Row::Audio(a) if a != Audio::Sound)
    }

    /// Whether the graphics quality's row (`drawn`) leaves the row's pass undrawn, whatever
    /// the switch says.
    fn undrawn(self, drawn: &QualityLimits) -> bool {
        match self {
            // Flat light is steady.
            Row::Effect(Effect::Flicker) => drawn.light == DrawnLight::Flat,
            Row::Effect(Effect::Glow) => !drawn.glow,
            Row::Effect(Effect::Distortion) => !drawn.distortion,
            Row::Lighting => drawn.light < DrawnLight::Dynamic,
            _ => false,
        }
    }

    /// Whether the row cannot be chosen now: one of the preset's with the preset on, one the
    /// graphics quality leaves undrawn (its row of `limits`), or one under the Sound switch
    /// with sound off.
    fn locked(self, settings: &Settings, limits: &ParticleLimits) -> bool {
        (settings.reduced_effects && self.under_preset())
            || self.undrawn(&limits.quality(settings.graphics_quality))
            || (!settings.audio.sound && self.under_sound())
    }

    /// One of the rows that act rather than set (a blank line goes before the first).
    fn is_action(self) -> bool {
        matches!(self, Row::Files | Row::Reset | Row::Back)
    }
}

/// The list Settings opens on: the pages, then the actions. Each list is a slice in screen
/// order: a new row goes next to its group, never at the end.
const LIST: &[Row] = &[
    Row::Page(Page::Controls),
    Row::Page(Page::Graphics),
    Row::Page(Page::Effects),
    Row::Page(Page::Sound),
    Row::Page(Page::Language),
    Row::Files,
    Row::Reset,
    Row::Back,
];

const GRAPHICS: &[Row] = &[
    Row::FontSize,
    Row::GraphicsQuality,
    Row::Multisampling,
    Row::Palette,
    Row::Back,
];

const EFFECTS: &[Row] = &[
    Row::ReducedEffects,
    Row::Effect(Effect::GlyphAnimation),
    Row::Effect(Effect::Flicker),
    Row::Effect(Effect::Motion),
    Row::Effect(Effect::Glow),
    Row::Effect(Effect::Distortion),
    Row::Effect(Effect::Particles),
    Row::Lighting,
    Row::Effect(Effect::ScreenFades),
    Row::Effect(Effect::ScreenShake),
    Row::Effect(Effect::Weather),
    Row::MotionSickness,
    Row::Effect(Effect::SpellGlow),
    Row::Effect(Effect::Blood),
    Row::Back,
];

const SOUND: &[Row] = &[
    Row::Audio(Audio::Sound),
    Row::Audio(Audio::Master),
    Row::Audio(Audio::Interface),
    Row::Audio(Audio::Game),
    Row::Audio(Audio::Alerts),
    Row::Audio(Audio::Music),
    Row::Audio(Audio::MusicQuality),
    Row::Audio(Audio::MuteUnfocused),
    Row::Audio(Audio::Speakers),
    Row::Audio(Audio::Reduced),
    Row::Back,
];

const LANGUAGE: &[Row] = &[Row::Language, Row::Clock, Row::Temperature, Row::Back];

/// One line of the rows' part of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    /// The row at this index of the rows shown.
    Row(usize),
    /// The blank line before the actions.
    Gap,
}

/// The lines of `rows`: each row, and a gap before the actions.
fn lines(rows: &[Row]) -> Vec<Line> {
    let mut lines = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if row.is_action() && !rows[..i].iter().any(|r| r.is_action()) {
            lines.push(Line::Gap);
        }
        lines.push(Line::Row(i));
    }
    lines
}

/// The first of `count` lines shown out of `lines`: the top, or as little further down as
/// shows the row `selected` on the last line.
fn scrolled(lines: &[Line], selected: usize, count: usize) -> usize {
    let at = (lines.iter())
        .position(|line| *line == Line::Row(selected))
        .unwrap_or(0);
    (at + 1).saturating_sub(count.max(1))
}

/// The row `step` takes the cursor to from `selected` in `rows` (`cursor::up` or
/// `cursor::down`), past the rows locked now.
fn step_past_locked(
    rows: &[Row],
    selected: usize,
    (settings, limits): (&Settings, &ParticleLimits),
    step: fn(usize, usize) -> usize,
) -> usize {
    let mut at = step(selected, rows.len());
    while rows[at].locked(settings, limits) && at != selected {
        at = step(at, rows.len());
    }
    at
}

/// The graphics quality row steps to the next quality or, `back`, the one before, wrapping
/// (`settings/graphics_quality.rs`). A quality stepped to is the player's, which the game never
/// changes.
fn step_quality(settings: &mut Settings, back: bool) {
    settings.graphics_quality = graphics_quality::next(settings.graphics_quality, back);
    settings.quality_source = QualitySource::Player;
}

/// The multisampling row steps to the next of what the adapter `offered` or, `back`, the one
/// before, wrapping (`settings/multisampling.rs`): the player's, which the game never changes.
fn step_multisampling(settings: &mut Settings, offered: &[Multisampling], back: bool) {
    settings.multisampling = multisampling::next(settings.multisampling, offered, back);
    settings.multisampling_source = QualitySource::Player;
}

fn toggle_motion_sickness(settings: &mut Settings) {
    settings.reduce_motion_sickness = !settings.reduce_motion_sickness;
}

/// The lighting row's step: the player's from now on, whatever `--lighting` said.
fn toggle_lighting(settings: &mut Settings) {
    settings.lighting = settings.lighting.toggled();
    settings.file_lighting = None;
}

/// The language row's step, as [`toggle_lighting`] with `--lang`.
fn step_language(settings: &mut Settings, back: bool) {
    settings.language = next_language(&settings.language, back);
    settings.file_language = None;
}

/// The page a press's number key names on the list (the top-row digits, fixed:
/// `settings::fixed::page`; the numpad's are the arrows).
fn numbered(press: &Press) -> Option<Page> {
    match fixed::page(press.binding.as_ref()?)? {
        PageKey::To(n) => PAGES.get(usize::from(n).checked_sub(1)?).copied(),
        PageKey::Next => None,
    }
}

/// Selection state of the settings screen: the page open, if any, and the row selected on it
/// (on the list, while none is).
#[derive(Debug, Default)]
pub struct SettingsScreen {
    page: Option<Page>,
    selected: usize,
}

impl SettingsScreen {
    /// The rows shown: the open page's, else the list.
    fn rows(&self) -> &'static [Row] {
        self.page.map_or(LIST, Page::rows)
    }

    /// Opens `page`: Controls over this screen (the list stays under it, on Controls' row),
    /// any other in place, on its first row (never a locked one).
    fn open(&mut self, page: Page) -> ScreenAction {
        if page == Page::Controls {
            self.selected = page.digit() - 1;
            return ScreenAction::Open(ScreenName::Controls);
        }
        self.page = Some(page);
        self.selected = 0;
        ScreenAction::Stay
    }

    /// Back from a page to the list, on that page's row; from the list, out of Settings.
    fn back(&mut self) -> ScreenAction {
        match self.page.take() {
            Some(page) => {
                self.selected = page.digit() - 1;
                ScreenAction::Stay
            }
            None => ScreenAction::Close,
        }
    }

    /// Applies a key press to `settings`, the multisampling stepping through what the adapter
    /// `offered` (every one while it is not known), the rows each quality leaves undrawn
    /// (`limits`) locked. Returns what the press asks of the screen stack.
    pub fn handle(
        &mut self,
        press: &Press,
        settings: &mut Settings,
        offered: &[Multisampling],
        limits: &ParticleLimits,
    ) -> ScreenAction {
        if self.page.is_none()
            && let Some(page) = numbered(press)
        {
            return self.open(page);
        }
        let rows = self.rows();
        let row = rows[self.selected];
        let step: i32 = match press.nav {
            Nav::Left => -1,
            Nav::Right => 1,
            _ => 0,
        };
        // A held key goes on changing a number (the font size, a volume), never a choice.
        let number = match row {
            Row::FontSize => true,
            Row::Audio(a) => a.percent(&mut settings.audio).is_some(),
            _ => false,
        };
        // A locked row changes nothing (the cursor never stops on one: this is a safeguard).
        let locked = row.locked(settings, limits);
        let past = (&*settings, limits);
        match press.nav {
            Nav::Back => return self.back(),
            Nav::Up => self.selected = step_past_locked(rows, self.selected, past, cursor::up),
            Nav::Down => self.selected = step_past_locked(rows, self.selected, past, cursor::down),
            Nav::Left | Nav::Right | Nav::Enter if locked => {}
            Nav::Left | Nav::Right if press.repeat && !number => {}
            Nav::Left | Nav::Right => match row {
                Row::FontSize => {
                    let px = settings.font_px as i32 + step;
                    settings.font_px = px.clamp(MIN_FONT_PX as i32, MAX_FONT_PX as i32) as u32;
                }
                Row::GraphicsQuality => step_quality(settings, step < 0),
                Row::Multisampling => step_multisampling(settings, offered, step < 0),
                Row::ReducedEffects => settings.reduced_effects = !settings.reduced_effects,
                Row::MotionSickness => toggle_motion_sickness(settings),
                Row::Effect(e) => {
                    let on = e.switch(&mut settings.effects);
                    *on = !*on;
                }
                Row::Lighting => toggle_lighting(settings),
                Row::Palette => settings.palette = settings.palette.cycle(step < 0),
                Row::Clock => settings.clock = settings.clock.toggle(),
                Row::Temperature => settings.temperature = settings.temperature.toggled(),
                Row::Language => step_language(settings, step < 0),
                Row::Audio(a) => a.change(&mut settings.audio, step),
                Row::Page(_) | Row::Files | Row::Reset | Row::Back => {}
            },
            Nav::Enter => match row {
                Row::Page(page) => return self.open(page),
                Row::FontSize => {}
                Row::GraphicsQuality => step_quality(settings, false),
                Row::Multisampling => step_multisampling(settings, offered, false),
                Row::ReducedEffects => settings.reduced_effects = !settings.reduced_effects,
                Row::MotionSickness => toggle_motion_sickness(settings),
                Row::Effect(e) => {
                    let on = e.switch(&mut settings.effects);
                    *on = !*on;
                }
                Row::Lighting => toggle_lighting(settings),
                Row::Palette => settings.palette = settings.palette.cycle(false),
                Row::Clock => settings.clock = settings.clock.toggle(),
                Row::Temperature => settings.temperature = settings.temperature.toggled(),
                Row::Language => step_language(settings, false),
                Row::Audio(a) if a.percent(&mut settings.audio).is_none() => {
                    a.change(&mut settings.audio, 0)
                }
                Row::Audio(_) => {}
                Row::Files => return ScreenAction::Open(ScreenName::Files),
                Row::Reset => {
                    *settings = Settings {
                        mods: std::mem::take(&mut settings.mods),
                        ..Settings::default()
                    }
                }
                Row::Back => return self.back(),
            },
            _ => {}
        }
        ScreenAction::Stay
    }

    /// Draws the screen, the multisampling as drawn: the most the adapter `offered` that is no
    /// more than the setting; a row the graphics quality leaves undrawn (`limits`) says so.
    pub fn draw(
        &self,
        console: &mut Console,
        settings: &Settings,
        offered: &[Multisampling],
        limits: &ParticleLimits,
    ) {
        let rows = self.rows();
        let drawn = limits.quality(settings.graphics_quality);
        let lines = lines(rows);
        // Room for every line, the blank lines around them, the help below them, and the
        // footer: as much as the console has but its top and bottom rows (the message line and
        // the status bar).
        let height = (lines.len() as i32 + 6).min(console.rows() as i32 - 2);
        let title = match self.page {
            Some(page) => ui_with(T::PAGE_TITLE, &[("page", Arg::text(ui(page.label())))]),
            None => ui(T::TITLE),
        };
        let panel = Panel::new(console, &format!(" {title} "), 60, height);
        panel.glaze(console);
        let label_w = 22;
        let mut switches = settings.effects;
        // The lines start 2 down, or 1 when the panel is cut too short for them and the help
        // line below; past that they scroll. The gap before the actions goes first when cut short.
        let footer_y = panel.y + panel.h - 2;
        let room = |top: i32| (footer_y - 1 - (panel.y + top)).max(1) as usize;
        let top = 2 - i32::from(lines.len() > room(2));
        let mut lines = lines;
        if lines.len() > room(top) {
            lines.retain(|line| *line != Line::Gap);
        }
        let count = lines.len().min(room(top));
        let first = scrolled(&lines, self.selected, count);
        for (shown, line) in lines[first..first + count].iter().enumerate() {
            let y = panel.y + top + shown as i32;
            let Line::Row(i) = *line else {
                continue;
            };
            let row = &rows[i];
            let on_off = |on: bool| ui(if on { T::ON } else { T::OFF });
            let (label, value) = match row {
                Row::Page(page) => {
                    let digit = Arg::Number(page.digit() as i64);
                    let name = Arg::text(ui(page.label()));
                    let label = ui_with(T::PAGE_ROW, &[("digit", digit), ("page", name)]);
                    (label, String::new())
                }
                Row::FontSize => (
                    ui(T::FONT_SIZE),
                    ui_with(T::FONT_PX, &[("px", Arg::Number(settings.font_px as i64))]),
                ),
                Row::GraphicsQuality => (
                    ui(T::GRAPHICS_QUALITY),
                    ui(graphics_quality::label(settings.graphics_quality)),
                ),
                Row::Multisampling => {
                    let shown = (settings.multisampling).within(multisampling::offered(offered));
                    (ui(T::MULTISAMPLING), ui(multisampling::label(shown)))
                }
                Row::ReducedEffects => (ui(T::REDUCED_EFFECTS), on_off(settings.reduced_effects)),
                Row::MotionSickness => (
                    ui(T::REDUCE_MOTION_SICKNESS),
                    on_off(settings.reduce_motion_sickness),
                ),
                Row::Effect(e) => {
                    let own = *e.switch(&mut switches);
                    // The preset and the quality override a switch; say so rather than show a
                    // lie.
                    let value = if own && settings.reduced_effects && e.in_preset() {
                        ui(T::OFF_PRESET)
                    } else if own && row.undrawn(&drawn) {
                        ui(T::OFF_QUALITY)
                    } else {
                        on_off(own)
                    };
                    // The preset's switches sit under it; the spell glow and blood are settings
                    // of their own.
                    let indent = if e.in_preset() { "  " } else { "" };
                    (format!("{indent}{}", ui(e.label())), value)
                }
                Row::Lighting => {
                    let value = match drawn.light {
                        DrawnLight::Flat => ui(T::LIGHTING_FLAT_QUALITY),
                        _ if settings.reduced_effects => ui(T::LIGHTING_BASIC_PRESET),
                        DrawnLight::Basic => ui(T::LIGHTING_BASIC_QUALITY),
                        DrawnLight::Dynamic => ui(settings.lighting.label()),
                    };
                    (format!("  {}", ui(T::LIGHTING)), value)
                }
                Row::Palette => (ui(T::COLOR_PALETTE), ui(settings.palette.label())),
                Row::Clock => (ui(T::CLOCK), ui(settings.clock.label())),
                Row::Temperature => (ui(T::TEMPERATURE), ui(settings.temperature.label())),
                Row::Language => (ui(T::LANGUAGE), language_name(&settings.language)),
                Row::Audio(a) => (ui(a.label()), a.value(&settings.audio)),
                Row::Files => (ui(T::FILES), String::new()),
                Row::Reset => (ui(T::RESET), String::new()),
                Row::Back => (ui(T::BACK), String::new()),
            };
            if row.locked(settings, limits) {
                panel.row_dimmed(console, y, &label, &value, label_w);
            } else {
                panel.row_with(
                    console,
                    y,
                    i == self.selected,
                    &label,
                    &value,
                    label_w,
                    true,
                );
            }
        }
        // More above or below: an arrow at the right edge of the first or last line shown.
        let edge = panel.inner_x() + panel.inner_w() - 1;
        if first > 0 {
            console.print(edge, panel.y + top, "↑", TEXT_DIM);
        }
        if first + count < lines.len() {
            console.print(edge, panel.y + top + count as i32 - 1, "↓", TEXT_DIM);
        }
        let rows_end = panel.y + top + count as i32;
        let help = match rows[self.selected] {
            Row::Page(page) => ui(page.help()),
            Row::FontSize => ui(T::FONT_SIZE_HELP),
            Row::GraphicsQuality => ui(T::GRAPHICS_QUALITY_HELP),
            Row::Multisampling => ui(T::MULTISAMPLING_HELP),
            Row::ReducedEffects => ui(T::REDUCED_EFFECTS_HELP),
            Row::MotionSickness => ui(T::REDUCE_MOTION_SICKNESS_HELP),
            Row::Effect(e) => ui(e.help()),
            Row::Lighting => ui(T::LIGHTING_HELP),
            Row::Palette => ui(T::PALETTE_HELP),
            Row::Clock => ui(T::CLOCK_HELP),
            Row::Temperature => ui(T::TEMPERATURE_HELP),
            Row::Language => ui(T::LANGUAGE_HELP),
            Row::Audio(a) => ui(a.help()),
            Row::Files => ui(T::FILES_HELP),
            Row::Reset => ui(T::RESET_HELP),
            Row::Back if self.page.is_some() => ui(T::BACK_PAGE_HELP),
            Row::Back => ui(T::BACK_HELP),
        };
        // Under the last row (rows start 2 down, plus the gap before the actions): a blank line
        // and the help, above the footer. A panel cut short by a small window loses the blank
        // line, never the help, the frame, or the footer.
        let y = (rows_end + 1).min(footer_y - 1);
        console.print_in(panel.inner_x(), y, &help, TEXT_DIM, panel.inner_w());
        let keys = HINTS;
        let footer = match self.page {
            Some(_) => ui_with(
                T::FOOTER,
                &[
                    ("up_down", Arg::text(keys.up_down())),
                    ("left_right", Arg::text(keys.left_right())),
                ],
            ),
            None => ui_with(
                T::FOOTER_LIST,
                &[
                    ("up_down", Arg::text(keys.up_down())),
                    ("confirm", Arg::text(keys.confirm)),
                    ("last", Arg::Number(PAGES.len() as i64)),
                ],
            ),
        };
        panel.footer(console, &footer);
    }
}

/// The language after `code` among the content's (before it, `back`), wrapping; the first
/// when `code` is none of them.
fn next_language(code: &str, back: bool) -> String {
    let codes: Vec<String> = text::languages().into_iter().map(|(c, _)| c).collect();
    cycle(&codes, code, back)
}

/// The code after `code` in `codes` (before it, `back`), wrapping; the first when `code` is
/// none of them.
fn cycle(codes: &[String], code: &str, back: bool) -> String {
    let n = codes.len();
    let next = match codes.iter().position(|c| c == code) {
        Some(i) if back => (i + n - 1) % n,
        Some(i) => (i + 1) % n,
        None => 0,
    };
    codes.get(next).cloned().unwrap_or_else(|| code.to_string())
}

/// The language `code`'s own name for itself ("English", "suomi"), else English's: the game shows
/// English for a code the content lacks.
fn language_name(code: &str) -> String {
    let languages = text::languages();
    let named = |c: &str| {
        languages
            .iter()
            .find(|(l, _)| l == c)
            .map(|(_, n)| n.clone())
    };
    (named(code).or_else(|| named(DEFAULT_LANGUAGE))).unwrap_or_default()
}

/// The Sound page's number key and the master volume row's place on it (how many Downs from
/// its top reach it), for tests that drive the real screen through the client.
#[cfg(test)]
pub(crate) fn master_row() -> (char, usize) {
    let digit = char::from_digit(Page::Sound.digit() as u32, 10).expect("a digit");
    let at = SOUND.iter().position(|r| *r == Row::Audio(Audio::Master));
    (digit, at.expect("a master volume row"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::Speakers;
    use crate::input::KeyBinding;
    use crate::settings::{Lighting, Palette, TemperatureUnit};
    use crate::ui::TEXT;

    /// The console's rows as text.
    fn text(console: &Console) -> Vec<String> {
        (0..console.rows() as i32)
            .map(|y| {
                (0..console.cols() as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect()
            })
            .collect()
    }

    /// Whether the press closes the screen.
    fn press(screen: &mut SettingsScreen, settings: &mut Settings, nav: Nav) -> bool {
        screen.handle(&Press::nav(nav), settings, &[], &ParticleLimits::default())
            == ScreenAction::Close
    }

    /// A top-row digit as the router makes it: the character, and its binding.
    fn digit(n: usize) -> Press {
        let ch = char::from_digit(n as u32, 10).expect("a digit");
        Press {
            binding: Some(KeyBinding::Char(ch.to_string())),
            ..Press::typed(ch)
        }
    }

    /// A screen open on `page`, by its number key, with default settings.
    fn on(page: Page) -> (SettingsScreen, Settings) {
        let (mut screen, mut s) = (SettingsScreen::default(), Settings::default());
        assert_eq!(
            screen.handle(
                &digit(page.digit()),
                &mut s,
                &[],
                &ParticleLimits::default()
            ),
            ScreenAction::Stay
        );
        assert_eq!(screen.page, Some(page));
        (screen, s)
    }

    /// The row the cursor is on.
    fn row(screen: &SettingsScreen) -> Row {
        screen.rows()[screen.selected]
    }

    /// In a window too short for the whole panel (24 rows: 960x540 at the default font size) the
    /// help still shows, above the footer, and nothing runs into the footer or the frame; with
    /// room, too. The list and the longest page alike.
    #[test]
    fn the_help_fits_above_the_footer() {
        let settings = Settings::default();
        let mut console = Console::default();
        let effects = SettingsScreen {
            page: Some(Page::Effects),
            selected: 0,
        };
        let cases = [
            (
                SettingsScreen::default(),
                "The keys of play",
                "open   1–5 page   Esc back",
            ),
            (
                effects,
                "Preset: turns every effect below off.",
                "change   Esc back",
            ),
        ];
        for (screen, help, footer) in cases {
            for rows in [24, 44] {
                console.resize(80, rows);
                screen.draw(&mut console, &settings, &[], &ParticleLimits::default());
                let lines = text(&console);
                let shown = lines.join("\n");
                let at = |s: &str| lines.iter().position(|l| l.contains(s));
                let help = at(help).expect(&shown);
                let footer = at(footer).expect(&shown);
                assert!(help < footer, "{shown}");
                let bottom = (lines.iter()).rposition(|l| l.contains('└')).expect(&shown);
                assert!(help < bottom, "{shown}");
            }
        }
    }

    /// Each page opens by its number or by Enter on its row; Controls opens its own screen over
    /// the list. Esc, or Back, goes from a page to the list, on that page's row, and from the
    /// list out of Settings. A number on a page is no page key.
    #[test]
    fn the_list_opens_each_page_and_back_returns_to_it() {
        for page in PAGES {
            let (mut screen, mut s) = (SettingsScreen::default(), Settings::default());
            let opened = screen.handle(
                &digit(page.digit()),
                &mut s,
                &[],
                &ParticleLimits::default(),
            );
            if page == Page::Controls {
                assert_eq!(opened, ScreenAction::Open(ScreenName::Controls));
                assert_eq!((screen.page, row(&screen)), (None, Row::Page(page)));
                continue;
            }
            assert_eq!((opened, screen.page), (ScreenAction::Stay, Some(page)));
            assert_eq!(screen.selected, 0);
            // A number does nothing on a page: Controls is not opened from here.
            assert_eq!(
                screen.handle(&digit(1), &mut s, &[], &ParticleLimits::default()),
                ScreenAction::Stay
            );
            assert_eq!(screen.page, Some(page));
            assert!(!press(&mut screen, &mut s, Nav::Back));
            assert_eq!((screen.page, row(&screen)), (None, Row::Page(page)));
            // Enter on the row opens it again; the Back row (Up wraps to it) leaves it.
            press(&mut screen, &mut s, Nav::Enter);
            assert_eq!(screen.page, Some(page));
            press(&mut screen, &mut s, Nav::Up);
            assert_eq!(row(&screen), Row::Back);
            assert!(!press(&mut screen, &mut s, Nav::Enter));
            assert_eq!((screen.page, row(&screen)), (None, Row::Page(page)));
            assert!(press(&mut screen, &mut s, Nav::Back));
            assert_eq!(s, Settings::default(), "nothing changed");
        }
        // Enter on Controls' row opens it too; numbers past the last page are nothing.
        let (mut screen, mut s) = (SettingsScreen::default(), Settings::default());
        assert_eq!(
            screen.handle(
                &Press::nav(Nav::Enter),
                &mut s,
                &[],
                &ParticleLimits::default()
            ),
            ScreenAction::Open(ScreenName::Controls)
        );
        assert_eq!(
            screen.handle(&digit(9), &mut s, &[], &ParticleLimits::default()),
            ScreenAction::Stay
        );
        assert_eq!(screen.page, None);
    }

    /// The list's own rows: the files screen, Reset, and Back out of Settings.
    #[test]
    fn the_lists_actions() {
        let (mut screen, mut s) = (SettingsScreen::default(), Settings::default());
        s.font_px = 24;
        for _ in 0..PAGES.len() {
            press(&mut screen, &mut s, Nav::Down);
        }
        assert_eq!(
            screen.handle(
                &Press::nav(Nav::Enter),
                &mut s,
                &[],
                &ParticleLimits::default()
            ),
            ScreenAction::Open(ScreenName::Files)
        );
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Enter);
        assert_eq!(s, Settings::default());
        press(&mut screen, &mut s, Nav::Down);
        assert!(press(&mut screen, &mut s, Nav::Enter));
    }

    #[test]
    fn font_size_steps_and_clamps() {
        let (mut screen, mut s) = on(Page::Graphics);
        press(&mut screen, &mut s, Nav::Right);
        assert_eq!(s.font_px, 19);
        s.font_px = MAX_FONT_PX;
        press(&mut screen, &mut s, Nav::Right);
        assert_eq!(s.font_px, MAX_FONT_PX);
        s.font_px = MIN_FONT_PX;
        press(&mut screen, &mut s, Nav::Left);
        assert_eq!(s.font_px, MIN_FONT_PX);
    }

    #[test]
    fn the_palette_clock_temperature_and_language_rows() {
        let (mut screen, mut s) = on(Page::Graphics);
        while row(&screen) != Row::Palette {
            press(&mut screen, &mut s, Nav::Down);
        }
        press(&mut screen, &mut s, Nav::Right);
        assert_eq!(s.palette, Palette::HighContrast);
        let (mut screen, mut s) = on(Page::Language);
        // The language: steps through the shipped ones, English and Finnish, and back.
        press(&mut screen, &mut s, Nav::Right);
        assert_eq!(s.language, "fi");
        press(&mut screen, &mut s, Nav::Left);
        assert_eq!(s.language, "en");
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Right);
        assert_eq!(s.clock, crate::settings::Clock::H12);
        // The temperature unit: °C by default, °F the other way.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Enter);
        assert_eq!(s.temperature, TemperatureUnit::Fahrenheit);
        press(&mut screen, &mut s, Nav::Left);
        assert_eq!(s.temperature, TemperatureUnit::Celsius);
    }

    /// The language row steps through the content's languages both ways, wrapping, and a code
    /// the content lacks (a settings file's) steps to the first; it shows the language's name.
    #[test]
    fn the_language_row_cycles_through_the_languages() {
        let codes = ["en".to_string(), "fi".to_string(), "xx".to_string()];
        assert_eq!(cycle(&codes, "en", false), "fi");
        assert_eq!(cycle(&codes, "xx", false), "en");
        assert_eq!(cycle(&codes, "en", true), "xx");
        assert_eq!(cycle(&codes, "zz", false), "en");
        assert_eq!(language_name("en"), "English");
        assert_eq!(language_name("zz"), "English");
    }

    #[test]
    fn the_sound_rows_change_their_own_setting() {
        let (mut screen, mut s) = on(Page::Sound);
        // Sound: on and off.
        press(&mut screen, &mut s, Nav::Enter);
        assert!(!s.audio.sound);
        press(&mut screen, &mut s, Nav::Right);
        assert!(s.audio.sound);
        // The volume: steps of ten, held at 0 and 100; Enter does nothing to it.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Left);
        assert_eq!(s.audio.master, 50);
        press(&mut screen, &mut s, Nav::Enter);
        assert_eq!(s.audio.master, 50);
        for _ in 0..8 {
            press(&mut screen, &mut s, Nav::Right);
        }
        assert_eq!(s.audio.master, 100);
        // The three rows, each its own.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Left);
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Left);
        press(&mut screen, &mut s, Nav::Left);
        press(&mut screen, &mut s, Nav::Down);
        for _ in 0..12 {
            press(&mut screen, &mut s, Nav::Left);
        }
        assert_eq!(
            (s.audio.interface, s.audio.game, s.audio.alerts),
            (90, 80, 0)
        );
        // The Music row, under Alerts.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Left);
        press(&mut screen, &mut s, Nav::Left);
        press(&mut screen, &mut s, Nav::Left);
        assert_eq!(s.audio.music, 70);
        // The Music quality: from Auto to Low, back round to Max, and on to Auto.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Right);
        assert_eq!(s.audio.music_quality, ascmearc_music::Quality::Tier(0));
        press(&mut screen, &mut s, Nav::Left);
        press(&mut screen, &mut s, Nav::Left);
        assert_eq!(s.audio.music_quality, ascmearc_music::Quality::MAX);
        press(&mut screen, &mut s, Nav::Enter);
        assert_eq!(s.audio.music_quality, ascmearc_music::Quality::Auto);
        press(&mut screen, &mut s, Nav::Left);
        // The switches, and the speakers both ways round.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Enter);
        assert!(!s.audio.mute_unfocused);
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Left);
        assert_eq!(s.audio.speakers, Speakers::SevenOne);
        press(&mut screen, &mut s, Nav::Enter);
        press(&mut screen, &mut s, Nav::Right);
        assert_eq!(s.audio.speakers, Speakers::Mono);
        assert!(s.audio.mono());
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Enter);
        assert!(s.audio.reduced);
        // Nothing else moved; Reset puts the sound back too.
        let others = Settings {
            audio: AudioSettings::default(),
            ..s.clone()
        };
        assert_eq!(others, Settings::default());
    }

    /// A row the player steps, and Reset, end what a launch flag holds: the file gets the row's.
    #[test]
    fn a_changed_row_is_saved_over_the_launch_flag() {
        let flagged = || Settings {
            language: "fi".into(),
            file_language: Some("fi".into()),
            lighting: Lighting::Dynamic,
            file_lighting: Some(Lighting::Dynamic),
            ..Settings::default()
        };
        let mut s = flagged();
        step_language(&mut s, false);
        toggle_lighting(&mut s);
        assert_eq!(s, Settings::default());
        let mut s = flagged();
        let mut screen = SettingsScreen {
            page: None,
            selected: (LIST.iter().position(|r| *r == Row::Reset)).expect("Reset"),
        };
        press(&mut screen, &mut s, Nav::Enter);
        assert_eq!(s, Settings::default());
    }

    /// The layouts' names are the same in every language; Auto and Mono are words.
    #[test]
    fn the_speakers_say_their_layout() {
        let names: Vec<String> = audio::SPEAKERS.into_iter().map(speakers_label).collect();
        assert_eq!(
            names,
            ["Auto", "Mono", "Stereo", "2.1", "Quad", "5.1", "7.1"]
        );
    }

    /// In a panel too short for every row the rows scroll: the selected row is shown, arrows say
    /// what is above and below, and the help and the footer keep their places.
    #[test]
    fn the_rows_scroll_in_a_short_panel() {
        let settings = Settings::default();
        let mut console = Console::default();
        console.resize(80, 16);
        let mut screen = SettingsScreen {
            page: Some(Page::Effects),
            selected: 0,
        };
        let shown = |screen: &SettingsScreen, console: &mut Console| {
            SettingsScreen::draw(screen, console, &settings, &[], &ParticleLimits::default());
            text(console)
        };
        // The arrows at the rows' right edge, top to bottom (the footer's are its keys).
        let arrows = |lines: &[String]| -> String {
            (lines.iter())
                .filter(|l| !l.contains("select"))
                .flat_map(|l| l.chars().filter(|c| matches!(c, '↑' | '↓')))
                .collect()
        };
        let lines = shown(&screen, &mut console);
        let all = lines.join("\n");
        assert!(
            all.contains("> Reduced effects") && !all.contains("Back"),
            "{all}"
        );
        assert_eq!(arrows(&lines), "↓", "{all}");
        // Further down the rows scroll, the selected row on the last line.
        screen.selected = EFFECTS.len() - 4;
        let lines = shown(&screen, &mut console);
        let all = lines.join("\n");
        assert_eq!(arrows(&lines), "↑↓", "{all}");
        let at = |s: &str| lines.iter().position(|l| l.contains(s));
        let row = at("> Reduce motion sickness").expect(&all);
        assert_eq!(at("The whole view stays still"), Some(row + 1), "{all}");
        // At the end: Back shown, nothing below.
        screen.selected = EFFECTS.len() - 1;
        let lines = shown(&screen, &mut console);
        let all = lines.join("\n");
        assert!(all.contains("> Back") && all.contains("Esc back"), "{all}");
        assert_eq!(arrows(&lines), "↑", "{all}");
    }

    /// With Reduced effects on, the preset's rows are locked: the cursor passes them by
    /// both ways, a press can't change them, they are drawn greyed with no arrows, and their own
    /// values are as they were when the preset goes off again.
    #[test]
    fn the_presets_rows_are_locked_while_it_is_on() {
        let (mut screen, mut s) = on(Page::Effects);
        s.effects.flicker = false;
        let before = s.clone();
        press(&mut screen, &mut s, Nav::Enter);
        assert!(s.reduced_effects);
        // Down from the preset jumps to the first row after it, Up back.
        press(&mut screen, &mut s, Nav::Down);
        assert_eq!(row(&screen), Row::MotionSickness);
        press(&mut screen, &mut s, Nav::Up);
        assert_eq!(row(&screen), Row::ReducedEffects);
        // Every locked row ignores Left, Right, and Enter, were the cursor on it.
        for (i, row) in EFFECTS.iter().enumerate() {
            if !row.under_preset() {
                continue;
            }
            screen.selected = i;
            for nav in [Nav::Left, Nav::Right, Nav::Enter] {
                press(&mut screen, &mut s, nav);
            }
        }
        assert_eq!(s.effects, before.effects, "{s:?}");
        assert_eq!(s.lighting, before.lighting);
        // Greyed, with no arrows: drawn with the cursor on the preset, the rows under it dim.
        screen.selected = 0;
        let mut console = Console::default();
        console.resize(80, 44);
        screen.draw(&mut console, &s, &[], &ParticleLimits::default());
        let lines = text(&console);
        let at = |t: &str| lines.iter().position(|l| l.contains(t)).expect(t);
        for label in ["Glyph animation", "Lighting", "Weather"] {
            let y = at(label);
            let x = lines[y].find(label).unwrap();
            let x = lines[y][..x].chars().count() as i32;
            let cell = console.get(x, y as i32).unwrap();
            assert_eq!(cell.fg, TEXT_DIM, "{label}");
            assert!(!lines[y].contains('<'), "{}", lines[y]);
        }
        let y = at("Reduce motion sickness");
        let x = lines[y].find("Reduce").unwrap();
        let x = lines[y][..x].chars().count() as i32;
        assert_eq!(console.get(x, y as i32).unwrap().fg, TEXT);
        // Off again: the rows are the cursor's once more, their own values unchanged.
        press(&mut screen, &mut s, Nav::Enter);
        assert!(!s.reduced_effects);
        assert_eq!(s, before);
        press(&mut screen, &mut s, Nav::Down);
        assert_eq!(row(&screen), Row::Effect(Effect::GlyphAnimation));
    }

    /// A row whose pass a graphics quality leaves undrawn is locked as the preset's are, and
    /// says why; the player's own switch is kept for a quality that draws it.
    #[test]
    fn the_rows_a_quality_leaves_undrawn_are_locked_and_say_so() {
        let limits = ParticleLimits::default();
        let mut undrawn_rows = 0;
        for quality in crate::settings::GraphicsQuality::ALL {
            let drawn = limits.quality(quality);
            let flat = drawn.light == DrawnLight::Flat;
            let (mut screen, mut s) = on(Page::Effects);
            s.graphics_quality = quality;
            let before = s.clone();
            for (row, label, undrawn) in [
                (Row::Effect(Effect::Flicker), "Light flicker", flat),
                (Row::Effect(Effect::Glow), "Bloom and glow", !drawn.glow),
                (
                    Row::Effect(Effect::Distortion),
                    "Heat haze",
                    !drawn.distortion,
                ),
                (Row::Lighting, "Lighting", drawn.light < DrawnLight::Dynamic),
            ] {
                assert_eq!(row.locked(&s, &limits), undrawn, "{quality:?} {row:?}");
                undrawn_rows += usize::from(undrawn);
                screen.selected = EFFECTS.iter().position(|r| *r == row).expect("on the page");
                if undrawn {
                    for nav in [Nav::Left, Nav::Right, Nav::Enter] {
                        screen.handle(&Press::nav(nav), &mut s, &[], &limits);
                    }
                }
                let mut console = Console::default();
                console.resize(80, 44);
                screen.draw(&mut console, &s, &[], &limits);
                let line = text(&console)
                    .into_iter()
                    .find(|l| l.contains(label))
                    .expect(label);
                assert_eq!(line.contains("(quality)"), undrawn, "{line}");
            }
            assert_eq!(s, before, "{quality:?}");
        }
        assert!(undrawn_rows > 0, "some quality leaves a pass undrawn");
    }

    /// With Sound off, the rows under it are locked as the preset's are: the cursor
    /// passes them by both ways, a press can't change them, they are drawn greyed with no
    /// arrows, and their own values are as they were when sound comes back.
    #[test]
    fn the_sound_rows_are_locked_while_sound_is_off() {
        let (mut screen, mut s) = on(Page::Sound);
        s.audio.master = 30;
        press(&mut screen, &mut s, Nav::Enter);
        assert!(!s.audio.sound);
        let before = s.clone();
        // Down from Sound jumps past the group to Back, Up back.
        press(&mut screen, &mut s, Nav::Down);
        assert_eq!(row(&screen), Row::Back);
        press(&mut screen, &mut s, Nav::Up);
        assert_eq!(screen.selected, 0);
        // Every locked row ignores Left, Right, and Enter, were the cursor on it.
        for (i, row) in SOUND.iter().enumerate() {
            if !row.under_sound() {
                continue;
            }
            screen.selected = i;
            for nav in [Nav::Left, Nav::Right, Nav::Enter] {
                press(&mut screen, &mut s, nav);
            }
        }
        assert_eq!(s, before);
        // Greyed, with no arrows; the Sound row itself not.
        screen.selected = 0;
        let mut console = Console::default();
        console.resize(100, 48);
        screen.draw(&mut console, &s, &[], &ParticleLimits::default());
        let lines = text(&console);
        let at = |t: &str| lines.iter().position(|l| l.contains(t)).expect(t);
        let fg = |label: &str| {
            let y = at(label);
            let x = lines[y].find(label).unwrap();
            let x = lines[y][..x].chars().count() as i32;
            (console.get(x, y as i32).unwrap().fg, lines[y].clone())
        };
        for label in ["Volume", "Music quality", "Speakers", "Reduced audio"] {
            let (color, line) = fg(label);
            assert_eq!(color, TEXT_DIM, "{label}");
            assert!(!line.contains('<'), "{line}");
        }
        assert_eq!(fg("Back").0, TEXT);
        // On again: the rows are the cursor's once more, their own values unchanged.
        press(&mut screen, &mut s, Nav::Enter);
        assert!(s.audio.sound);
        assert_eq!(s.audio.master, 30);
        press(&mut screen, &mut s, Nav::Down);
        assert_eq!(row(&screen), Row::Audio(Audio::Master));
    }

    #[test]
    fn a_held_key_slides_a_number_and_flips_no_switch() {
        let held = Press {
            repeat: true,
            ..Press::nav(Nav::Left)
        };
        for page in [Page::Graphics, Page::Effects, Page::Sound, Page::Language] {
            let (mut screen, mut s) = on(page);
            for (at, row) in page.rows().iter().enumerate() {
                screen.selected = at;
                let before = s.clone();
                screen.handle(&held, &mut s, &[], &ParticleLimits::default());
                let slides = matches!(
                    row,
                    Row::FontSize
                        | Row::Audio(
                            Audio::Master
                                | Audio::Interface
                                | Audio::Game
                                | Audio::Alerts
                                | Audio::Music
                        )
                );
                assert_eq!(s != before, slides, "{row:?}");
            }
        }
    }

    #[test]
    fn effect_rows_flip_their_own_switch() {
        let (mut screen, mut s) = on(Page::Effects);
        // Down past the preset: the first effect is glyph animation.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Enter);
        assert!(!s.effects.glyph_animation && s.effects.particles);
        for _ in 0..5 {
            press(&mut screen, &mut s, Nav::Down);
        }
        // The particles: a switch like the others, whatever the graphics quality.
        press(&mut screen, &mut s, Nav::Left);
        assert!(!s.effects.particles && s.effects.glow);
        press(&mut screen, &mut s, Nav::Enter);
        assert!(s.effects.particles);
        press(&mut screen, &mut s, Nav::Right);
        assert!(!s.effects.particles);
        assert_eq!(
            s.quality_source,
            QualitySource::Unchosen,
            "the quality untouched"
        );
        // The lighting, under the preset: basic or dynamic.
        press(&mut screen, &mut s, Nav::Down);
        assert_eq!(row(&screen), Row::Lighting);
        press(&mut screen, &mut s, Nav::Right);
        assert_eq!(s.lighting, crate::settings::Lighting::Dynamic);
        press(&mut screen, &mut s, Nav::Enter);
        assert_eq!(s.lighting, crate::settings::Lighting::Basic);
        // Past the screen fades: the screen shake, then the weather.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Enter);
        assert!(!s.effects.screen_shake && s.effects.screen_fades && s.effects.weather);
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Enter);
        assert!(!s.effects.weather);
        // Reduce motion sickness, after Weather: on and off again.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Enter);
        assert!(s.reduce_motion_sickness);
        press(&mut screen, &mut s, Nav::Left);
        assert!(!s.reduce_motion_sickness);
        // Then the spell glow, a setting of its own.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Enter);
        assert!(!s.effects.spell_glow && s.effects.blood);
        // Then blood.
        press(&mut screen, &mut s, Nav::Down);
        press(&mut screen, &mut s, Nav::Enter);
        assert!(!s.effects.blood && s.effects.flicker);
        assert!(!s.reduced_effects, "the preset is untouched");
    }

    #[test]
    fn the_graphics_quality_row_steps_both_ways_and_makes_it_the_players() {
        use crate::settings::GraphicsQuality::{Low, Max, Medium};
        let picked = QualitySource::Detected(graphics_quality::Detected {
            adapter: "Apple M5".into(),
            probe: 1,
            ns_per_px: Some(0.04),
        });
        for source in [QualitySource::Unchosen, picked] {
            let (mut screen, mut s) = on(Page::Graphics);
            s.quality_source = source;
            press(&mut screen, &mut s, Nav::Down);
            // Max steps down to Medium, the player's choice the game never changes.
            press(&mut screen, &mut s, Nav::Left);
            assert_eq!(s.graphics_quality, Medium);
            assert_eq!(s.quality_source, QualitySource::Player);
            press(&mut screen, &mut s, Nav::Left);
            assert_eq!(s.graphics_quality, Low);
            // Past either end it wraps; Enter steps on.
            press(&mut screen, &mut s, Nav::Left);
            assert_eq!(s.graphics_quality, Max);
            press(&mut screen, &mut s, Nav::Right);
            assert_eq!(s.graphics_quality, Low);
            press(&mut screen, &mut s, Nav::Enter);
            assert_eq!(s.graphics_quality, Medium);
            assert!(s.effects.particles, "the particles' switch is its own");
        }
    }

    // The multisampling row steps through what the adapter offers alone, both ways and
    // wrapping, as the player's; the graphics quality is its own.
    #[test]
    fn the_multisampling_row_steps_through_what_is_offered_and_makes_it_the_players() {
        use Multisampling::{Four, Off, Two};
        let (mut screen, mut s) = on(Page::Graphics);
        while row(&screen) != Row::Multisampling {
            press(&mut screen, &mut s, Nav::Down);
        }
        let mut step = |s: &mut Settings, nav, offered: &[Multisampling]| {
            screen.handle(&Press::nav(nav), s, offered, &ParticleLimits::default());
            s.multisampling
        };
        let web = [Off, Four];
        assert_eq!(step(&mut s, Nav::Left, &web), Off);
        assert_eq!(s.multisampling_source, QualitySource::Player);
        assert_eq!(step(&mut s, Nav::Left, &web), Four);
        assert_eq!(step(&mut s, Nav::Right, &web), Off);
        assert_eq!(step(&mut s, Nav::Enter, &web), Four);
        assert_eq!(step(&mut s, Nav::Left, &Multisampling::ALL), Two);
        assert_eq!(
            s.quality_source,
            QualitySource::Unchosen,
            "the quality its own"
        );
    }
}
