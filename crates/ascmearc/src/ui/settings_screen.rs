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
use super::scroll::Scroll;
use super::text::{self, UiText, settings_screen as T, ui, ui_with};
use crate::looks::{DrawnLight, ParticleLimits, QualityLimits};
use crate::render::console::Console;
use crate::settings::fixed::{self, PageKey};
use crate::settings::graphics_quality;
use crate::settings::multisampling::{self, Multisampling};
use crate::settings::table::{Kind, Lock, SETTINGS, Setting, step};
use crate::settings::{
    DEFAULT_LANGUAGE, GraphicsQuality, MAX_FONT_PX, MIN_FONT_PX, QualitySource, Settings,
};
use ascmearc_simulation::lang::Arg;

/// A page of the settings: Settings opens on the list of them, and each holds a group
/// of rows; Controls is a screen of its own, opened from the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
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

    /// The page's rows: those written out, its settings of the table, and Back.
    fn rows(self) -> Vec<Row> {
        let own: &[Row] = match self {
            Page::Graphics => &[Row::FontSize, Row::GraphicsQuality, Row::Multisampling],
            Page::Language => &[Row::Language],
            _ => &[],
        };
        let settings = (SETTINGS.iter().filter(|s| s.page == self)).map(Row::Setting);
        (own.iter().copied().chain(settings))
            .chain([Row::Back])
            .collect()
    }

    /// The page's number key, 1 for the first.
    fn digit(self) -> usize {
        PAGES.iter().position(|p| *p == self).unwrap_or(0) + 1
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    /// A page, on the list: Enter (or its number) opens it.
    Page(Page),
    FontSize,
    /// Low, Medium, Max (`settings/graphics_quality.rs`): not under the preset.
    GraphicsQuality,
    /// Off, 2×, 4×, of those the adapter offers (`settings/multisampling.rs`): not under the
    /// preset.
    Multisampling,
    Language,
    /// A setting of the table.
    Setting(&'static Setting),
    Files,
    Reset,
    /// On the list, closes Settings; on a page, back to the list.
    Back,
}

impl Row {
    /// Whether the graphics quality's row (`drawn`) leaves the row's pass undrawn, whatever
    /// the switch says.
    fn undrawn(self, drawn: &QualityLimits) -> bool {
        let Row::Setting(setting) = self else {
            return false;
        };
        match setting.path {
            // Flat light is steady.
            ["effects", "flicker"] => drawn.light == DrawnLight::Flat,
            ["effects", "glow"] => !drawn.glow,
            ["effects", "distortion"] => !drawn.distortion,
            ["lighting"] => drawn.light < DrawnLight::Dynamic,
            _ => false,
        }
    }

    /// Whether the row cannot be chosen now, its own value kept: the cursor passes it by, and it
    /// is greyed out. The preset or the Sound switch locks it ([`Lock`]), or the graphics quality
    /// leaves it undrawn (its row of `limits`).
    fn locked(self, settings: &Settings, limits: &ParticleLimits) -> bool {
        let switched = match self {
            Row::Setting(setting) => match setting.lock {
                Lock::Never => false,
                Lock::Preset => settings.reduced_effects,
                Lock::Sound => !settings.audio.sound,
            },
            _ => false,
        };
        switched || self.undrawn(&limits.quality(settings.graphics_quality))
    }

    /// One of the rows that act rather than set (a blank line goes before the first).
    fn is_action(self) -> bool {
        matches!(self, Row::Files | Row::Reset | Row::Back)
    }
}

/// The list Settings opens on: the pages, then the actions.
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
    /// Moved by drawing, so the chosen row stays in view.
    scroll: Scroll,
}

impl SettingsScreen {
    /// The rows shown: the open page's, else the list.
    fn rows(&self) -> Vec<Row> {
        self.page.map_or_else(|| LIST.to_vec(), Page::rows)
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
        let rows = &self.rows();
        let row = rows[self.selected];
        let back = press.nav == Nav::Left;
        let enter = press.nav == Nav::Enter;
        // A held key goes on changing a number, never a choice; Enter leaves a number alone.
        let number = match row {
            Row::FontSize => true,
            Row::Setting(setting) => matches!(setting.kind, Kind::Percent(_)),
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
            Nav::Enter if number => {}
            Nav::Left | Nav::Right | Nav::Enter => match row {
                Row::FontSize => {
                    let px = if back {
                        settings.font_px - 1
                    } else {
                        settings.font_px + 1
                    };
                    settings.font_px = px.clamp(MIN_FONT_PX, MAX_FONT_PX);
                }
                // A quality or a multisampling stepped to is the player's, which the game never
                // changes.
                Row::GraphicsQuality => {
                    let now = &settings.graphics_quality;
                    settings.graphics_quality = step(&GraphicsQuality::ALL, now, back);
                    settings.quality_source = QualitySource::Player;
                }
                Row::Multisampling => {
                    let offered = multisampling::offered(offered);
                    let shown = settings.multisampling.within(offered);
                    settings.multisampling = step(offered, &shown, back);
                    settings.multisampling_source = QualitySource::Player;
                }
                // The player's from now on, whatever `--lang` said; the lighting as well.
                Row::Language => {
                    let codes = text::languages().into_iter().map(|(code, _)| code);
                    settings.language = step(&codes.collect::<Vec<_>>(), &settings.language, back);
                    settings.file_language = None;
                }
                Row::Setting(setting) => {
                    setting.step(settings, back);
                    if setting.path == ["lighting"] {
                        settings.file_lighting = None;
                    }
                }
                Row::Page(page) if enter => return self.open(page),
                Row::Files if enter => return ScreenAction::Open(ScreenName::Files),
                Row::Reset if enter => {
                    *settings = Settings {
                        mods: std::mem::take(&mut settings.mods),
                        ..Settings::default()
                    }
                }
                Row::Back if enter => return self.back(),
                Row::Page(_) | Row::Files | Row::Reset | Row::Back => {}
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
        let lines = lines(&rows);
        // Room for every line, the blank lines around them, the help below them, and the
        // footer: as much as the console has but its top and bottom rows (the message line and
        // the status bar).
        let height = (lines.len() as i32 + 6).min(console.rows() as i32 - 2);
        let title = match self.page {
            Some(page) => ui_with(T::PAGE_TITLE, &[("page", Arg::text(ui(page.label())))]),
            None => ui(T::TITLE),
        };
        let panel = Panel::new(console, &title, 60, height);
        panel.glaze(console);
        let label_w = 22;
        let mut own = settings.clone();
        // The lines start 2 down, or 1 when the panel is cut too short for them and the help
        // line below; past that they scroll. The gap before the actions goes first when cut short.
        let footer_y = panel.y + panel.h - 2;
        let room = |top: i32| (footer_y - 1 - (panel.y + top)).max(1);
        let top = 2 - i32::from(lines.len() as i32 > room(2));
        let mut lines = lines;
        if lines.len() as i32 > room(top) {
            lines.retain(|line| *line != Line::Gap);
        }
        let at = lines.iter().position(|l| *l == Line::Row(self.selected));
        let scroll = &self.scroll;
        scroll.follow(at.unwrap_or(0), room(top), lines.len(), |i| {
            matches!(lines[i], Line::Row(_))
        });
        let top = panel.y + top;
        for (line, y) in lines[scroll.rows()].iter().zip(top..) {
            let Line::Row(i) = *line else {
                continue;
            };
            let row = &rows[i];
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
                Row::Language => (ui(T::LANGUAGE), language_name(&settings.language)),
                Row::Setting(setting) => {
                    let preset = setting.lock == Lock::Preset;
                    let on = matches!(setting.kind, Kind::Switch(on) if *on(&mut own));
                    // The preset and the quality override a row; say so rather than show a lie.
                    let value = match setting.path {
                        ["lighting"] if drawn.light == DrawnLight::Flat => {
                            ui(T::LIGHTING_FLAT_QUALITY)
                        }
                        ["lighting"] if settings.reduced_effects => ui(T::LIGHTING_BASIC_PRESET),
                        ["lighting"] if row.undrawn(&drawn) => ui(T::LIGHTING_BASIC_QUALITY),
                        _ if on && preset && settings.reduced_effects => ui(T::OFF_PRESET),
                        _ if on && row.undrawn(&drawn) => ui(T::OFF_QUALITY),
                        _ => setting.value(&mut own),
                    };
                    // The preset's rows sit under it.
                    let indent = if preset { "  " } else { "" };
                    (format!("{indent}{}", ui(setting.label)), value)
                }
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
        let rows_end = top + scroll.rows().len() as i32;
        scroll.arrows(console, panel.x + panel.w - 3, top, rows_end - 1);
        let help = match rows[self.selected] {
            Row::Page(page) => ui(page.help()),
            Row::FontSize => ui(T::FONT_SIZE_HELP),
            Row::GraphicsQuality => ui(T::GRAPHICS_QUALITY_HELP),
            Row::Multisampling => ui(T::MULTISAMPLING_HELP),
            Row::Language => ui(T::LANGUAGE_HELP),
            Row::Setting(setting) => ui(setting.help),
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
    let mut rows = Page::Sound.rows().into_iter();
    let at = rows.position(|r| matches!(r, Row::Setting(s) if s.path == ["audio", "master"]));
    (digit, at.expect("a master volume row"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::Speakers;
    use crate::input::KeyBinding;
    use crate::settings::{AudioSettings, Lighting, Palette, TemperatureUnit};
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

    /// The row of the table's setting at `path`.
    fn setting(path: &[&str]) -> Row {
        Row::Setting(SETTINGS.iter().find(|s| s.path == path).expect("a setting"))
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
            ..SettingsScreen::default()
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
        while row(&screen) != setting(&["palette"]) {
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

    /// The language row shows the language's own name; English for a code the content lacks.
    #[test]
    fn the_language_row_names_the_language() {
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
        for (page, row) in [
            (Page::Language, Row::Language),
            (Page::Effects, setting(&["lighting"])),
        ] {
            let mut screen = SettingsScreen {
                page: Some(page),
                selected: page.rows().iter().position(|r| *r == row).expect("a row"),
                ..SettingsScreen::default()
            };
            press(&mut screen, &mut s, Nav::Right);
        }
        assert_eq!(s, Settings::default());
        let mut s = flagged();
        let mut screen = SettingsScreen {
            page: None,
            selected: (LIST.iter().position(|r| *r == Row::Reset)).expect("Reset"),
            ..SettingsScreen::default()
        };
        press(&mut screen, &mut s, Nav::Enter);
        assert_eq!(s, Settings::default());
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
            ..SettingsScreen::default()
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
        let rows = Page::Effects.rows().len();
        screen.selected = rows - 4;
        let lines = shown(&screen, &mut console);
        let all = lines.join("\n");
        assert_eq!(arrows(&lines), "↑↓", "{all}");
        let at = |s: &str| lines.iter().position(|l| l.contains(s));
        let row = at("> Reduce motion sickness").expect(&all);
        assert_eq!(at("The whole view stays still"), Some(row + 1), "{all}");
        // At the end: Back shown, nothing below.
        screen.selected = rows - 1;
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
        assert_eq!(row(&screen), setting(&["reduce_motion_sickness"]));
        press(&mut screen, &mut s, Nav::Up);
        assert_eq!(row(&screen), setting(&["reduced_effects"]));
        // Every locked row ignores Left, Right, and Enter, were the cursor on it.
        for (i, row) in screen.rows().into_iter().enumerate() {
            if !row.locked(&s, &ParticleLimits::default()) {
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
        assert_eq!(row(&screen), setting(&["effects", "glyph_animation"]));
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
                (setting(&["effects", "flicker"]), "Light flicker", flat),
                (setting(&["effects", "glow"]), "Bloom and glow", !drawn.glow),
                (
                    setting(&["effects", "distortion"]),
                    "Heat haze",
                    !drawn.distortion,
                ),
                (
                    setting(&["lighting"]),
                    "Lighting",
                    drawn.light < DrawnLight::Dynamic,
                ),
            ] {
                assert_eq!(row.locked(&s, &limits), undrawn, "{quality:?} {row:?}");
                undrawn_rows += usize::from(undrawn);
                screen.selected =
                    (screen.rows().iter().position(|r| *r == row)).expect("on the page");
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
        for (i, row) in screen.rows().into_iter().enumerate() {
            if !row.locked(&s, &ParticleLimits::default()) {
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
        assert_eq!(row(&screen), setting(&["audio", "master"]));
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
                let slides = match row {
                    Row::FontSize => true,
                    Row::Setting(s) => matches!(s.kind, Kind::Percent(_)),
                    _ => false,
                };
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
        assert_eq!(row(&screen), setting(&["lighting"]));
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
