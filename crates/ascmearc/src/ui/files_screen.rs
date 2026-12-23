//! Settings > Files: where the settings, the graveyard, saves, snapshots, and logs are for this
//! launch, why
//! (portable or the platform's folders), and an Open folder action for each. The
//! same facts as `ascmearc --paths`, from `paths.rs`.

use super::cursor;
use super::menu::{ESC_BACK, HINTS, Nav, Panel, Press, truncated_head, wrap_hard};
use super::screens::ScreenAction;
use super::text::{files_screen as T, ui, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::paths::{Entry, Locations, Reason};
use crate::render::console::Console;
use ascmearc_simulation::lang::Arg;
use std::path::Path;

type Opener = fn(&Path) -> Result<(), String>;

/// Selection state of the Files screen.
#[derive(Debug)]
pub struct FilesScreen {
    mode: String,
    entries: Vec<Entry>,
    warnings: Vec<String>,
    browser: bool,
    selected: usize,
    /// What the last Open folder did.
    status: Option<String>,
    opener: Opener,
}

impl FilesScreen {
    pub fn new(locations: &Locations) -> Self {
        Self::with_opener(locations, crate::paths::open_folder)
    }

    fn with_opener(locations: &Locations, opener: Opener) -> Self {
        let browser = locations.config.reason == Reason::Browser;
        Self {
            mode: locations.mode_line(),
            entries: if browser {
                Vec::new()
            } else {
                locations.entries()
            },
            warnings: locations.warnings.clone(),
            browser,
            selected: 0,
            status: None,
            opener,
        }
    }

    /// Entries, then Back.
    fn rows(&self) -> usize {
        self.entries.len() + 1
    }

    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        match press.nav {
            Nav::Back => return ScreenAction::Close,
            Nav::Up => self.selected = cursor::up(self.selected, self.rows()),
            Nav::Down => self.selected = cursor::down(self.selected, self.rows()),
            Nav::Enter => match self.entries.get(self.selected) {
                None => return ScreenAction::Close,
                Some(entry) => {
                    self.status = Some(match &entry.dir {
                        None => ui_with(T::NOWHERE, &[("label", Arg::text(ui(entry.label)))]),
                        Some(dir) => match (self.opener)(dir) {
                            Ok(()) => {
                                let folder = dir.display().to_string();
                                ui_with(T::OPENED, &[("folder", Arg::text(folder))])
                            }
                            Err(e) => e,
                        },
                    });
                }
            },
            _ => {}
        }
        ScreenAction::Stay
    }

    pub fn draw(&self, console: &mut Console) {
        let panel = Panel::new(console, &ui(T::TITLE), 80, 31);
        panel.glaze(console);
        let (x, w) = (panel.inner_x(), panel.inner_w());
        let mut y = panel.y + 2;
        let text = |console: &mut Console, y: &mut i32, s: &str, color| {
            for line in wrap_hard(s, w) {
                console.print(x, *y, &line, color);
                *y += 1;
            }
        };
        text(console, &mut y, &self.mode, TEXT);
        if self.browser {
            y += 1;
            text(console, &mut y, &ui(T::BROWSER), TEXT_DIM);
        }
        y += 1;
        for (i, e) in self.entries.iter().enumerate() {
            let selected = i == self.selected;
            let color = if selected { ACCENT } else { TEXT };
            panel.mark(console, (x, y), selected, Some(HINTS.confirm));
            console.hot.tall(3);
            console.print(x + 2, y, &ui(e.label), color);
            console.print(x + 14, y, &ui(e.what), TEXT_DIM);
            let place = match &e.dir {
                Some(dir) => truncated_head(&dir.display().to_string(), (w - 4).max(0) as usize),
                None => ui(T::NOT_STORED),
            };
            console.print(x + 2, y + 1, &place, color);
            console.print(x + 2, y + 2, &e.reason.describe(), TEXT_DIM);
            y += 4;
        }
        let back = self.entries.len();
        let color = if self.selected == back { ACCENT } else { TEXT };
        panel.mark(console, (x, y), self.selected == back, Some(HINTS.confirm));
        console.print(x + 2, y, &ui(T::BACK), color);
        y += 2;
        if let Some(status) = &self.status {
            text(console, &mut y, status, ACCENT);
        }
        for warning in &self.warnings {
            text(console, &mut y, warning, ACCENT);
        }
        let footer = if self.entries.is_empty() {
            ui(ESC_BACK)
        } else {
            let keys = HINTS;
            let (up_down, confirm) = (keys.up_down(), keys.confirm);
            ui_with(
                T::FOOTER,
                &[
                    ("up_down", Arg::text(up_down)),
                    ("confirm", Arg::text(confirm)),
                ],
            )
        };
        panel.footer(console, &footer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::{Inputs, Platform, resolve};
    use std::path::PathBuf;
    use std::sync::Mutex;

    static OPENED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    fn record(dir: &Path) -> Result<(), String> {
        OPENED.lock().unwrap().push(dir.to_path_buf());
        Ok(())
    }

    fn refuse(_: &Path) -> Result<(), String> {
        Err("Cannot run xdg-open: not found.".into())
    }

    fn locations() -> Locations {
        let inputs = Inputs {
            platform: Some(Platform {
                config: "/p/config".into(),
                data: "/p/data".into(),
                logs: "/p/logs".into(),
            }),
            ..Inputs::default()
        };
        resolve(&inputs, &|_| false)
    }

    fn press(screen: &mut FilesScreen, nav: Nav) -> ScreenAction {
        screen.handle(&Press::nav(nav))
    }

    #[test]
    fn enter_opens_the_selected_folder_and_back_closes() {
        let mut screen = FilesScreen::with_opener(&locations(), record);
        // Past the settings and the graveyard (the config folder) to the saves.
        press(&mut screen, Nav::Down);
        press(&mut screen, Nav::Down);
        assert_eq!(press(&mut screen, Nav::Enter), ScreenAction::Stay);
        assert_eq!(
            OPENED.lock().unwrap().as_slice(),
            [PathBuf::from("/p/data/saves")]
        );
        assert!(
            screen
                .status
                .as_deref()
                .unwrap()
                .starts_with("Opened /p/data")
        );
        for _ in 0..3 {
            press(&mut screen, Nav::Down);
        }
        assert_eq!(press(&mut screen, Nav::Enter), ScreenAction::Close);
        assert_eq!(press(&mut screen, Nav::Back), ScreenAction::Close);
    }

    #[test]
    fn a_failed_open_is_shown_not_fatal() {
        let mut screen = FilesScreen::with_opener(&locations(), refuse);
        assert_eq!(press(&mut screen, Nav::Enter), ScreenAction::Stay);
        assert_eq!(
            screen.status.as_deref(),
            Some("Cannot run xdg-open: not found.")
        );
    }

    #[test]
    fn the_web_has_nothing_to_open() {
        let inputs = Inputs {
            web: true,
            ..Inputs::default()
        };
        let mut screen = FilesScreen::with_opener(&resolve(&inputs, &|_| false), refuse);
        assert!(screen.browser && screen.entries.is_empty());
        assert_eq!(press(&mut screen, Nav::Enter), ScreenAction::Close);
    }

    #[test]
    fn long_words_are_broken_to_fit() {
        assert_eq!(wrap_hard("ab /abcdefgh", 5), ["ab", "/abcd", "efgh"]);
    }

    #[test]
    fn long_paths_keep_their_end() {
        assert_eq!(truncated_head("/a/b", 10), "/a/b");
        assert_eq!(truncated_head("/very/long/path/here", 8), "…th/here");
    }
}
