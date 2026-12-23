//! What a binary does before its host runs the client, on the desktop and on a page (`main.rs`:
//! `desktop.rs`, `page.rs`): the commands that print and exit
//! ([`file_command`]), then the folders, the log file's name and the crash reports
//! ([`locate`]), then, once the host's log is there to take their lines, the settings, the
//! content, and the run the command line asks for ([`prepare`]), then the client
//! ([`Prepared::start`]).
//!
//! A failure here is [`Failed`]: the binary exits with an error and opens no window. A file
//! command's is told on stderr; `prepare`'s goes through the host's log (stderr and the log
//! file, or the page's console), with the warnings found so far.

use crate::cli::Args;
use crate::client::{Client, Start};
use crate::game::{Game, GameContent};
use crate::input::Bindings;
use crate::settings::{Settings, SettingsStore};
use crate::{game, graveyard, logging, paths, settings, ui};
use ascmearc_simulation::lang::{Arg, Msg};

/// The start failed, and the player was told why: the binary exits with an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed;

/// Tells why through the host's log, after the warnings held, so that the reason reaches the
/// log file and the page's console too; on stderr if no log could be installed, or if
/// its filter (`RUST_LOG`) would drop the error.
fn failed(err: impl std::fmt::Display) -> Failed {
    if tracing::enabled!(tracing::Level::ERROR) {
        logging::log_early_warnings();
        tracing::error!("{err}");
    } else {
        logging::print_early_warnings();
        eprintln!("ascmearc: {err}");
    }
    Failed
}

/// `--paths`, `--move-data`, `--export-keys`, and `--import-keys`: print and exit, with no
/// window and no log file. `None` if the command line asks for none of them.
#[cfg(not(target_arch = "wasm32"))]
pub fn file_command(args: &Args) -> Option<Result<(), Failed>> {
    use crate::move_data;
    if args.paths {
        print!("{}", paths::init(args, true).report());
        logging::print_early_warnings();
        return Some(Ok(()));
    }
    let result = if args.export_keys.is_some() || args.import_keys.is_some() {
        paths::init(args, false);
        let result = settings::keymap::command(args);
        logging::print_early_warnings();
        result
    } else {
        let words = args.move_data.as_ref()?;
        move_data::Target::parse(words).and_then(|target| {
            let platform = paths::Inputs::standard()
                .platform
                .ok_or("No home directory was found.")?;
            move_data::run(
                &target,
                args.dry_run,
                paths::init(args, true),
                &platform,
                paths::exe_game_folder().as_deref(),
                &logging::timestamp(),
            )
        })
    };
    Some(told(result))
}

/// `--install-desktop-entry` (`add`) and `--uninstall-desktop-entry`, the windowed game's alone:
/// a launcher opens no terminal. Said in the language the settings (or `--lang`) name.
#[cfg(not(target_arch = "wasm32"))]
pub fn desktop_entry(args: &Args, add: bool) -> Result<(), Failed> {
    paths::init(args, false);
    ui::text::use_language(&settings::load_for(args).1.language);
    let result = crate::desktop_entry::command(add);
    logging::print_early_warnings();
    told(result)
}

/// Prints what a command that exits said, or why it failed.
#[cfg(not(target_arch = "wasm32"))]
fn told(result: Result<String, String>) -> Result<(), Failed> {
    match result {
        Ok(text) => {
            print!("{text}");
            Ok(())
        }
        Err(text) => {
            eprintln!("ascmearc: {text}");
            Err(Failed)
        }
    }
}

/// What was loaded before there is a client or a log: the content, the settings, the keys,
/// and the run the command line asks for.
pub struct Prepared {
    content: GameContent,
    settings_store: SettingsStore,
    settings: Settings,
    bindings: Bindings,
    /// Why the mods turned on could not be used.
    modless: Option<Msg>,
    run: Option<Game>,
}

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prepared").finish_non_exhaustive()
    }
}

/// Finds the folders, names the run's log file and installs the crash reports' hook. Call it
/// once, after [`file_command`] and before the host installs its log, which on the desktop
/// goes into the file named here (`create_log_file`). A capture or a clip
/// ([`Args::headless`]) has neither: its lines and a panic's go to the console alone, and the
/// player's logs stay as they were.
pub fn locate(args: &Args) {
    for warning in &paths::init(args, false).warnings {
        logging::warn_early(warning.clone());
    }
    if !args.headless() {
        logging::init();
    }
}

/// Loads the settings, the content, and the run the command line asks for. Call it after
/// [`locate`] and after the host installs its log: what it logs (a resumed run's turn)
/// goes there.
pub fn prepare(args: &Args) -> Result<Prepared, Failed> {
    logging::maybe_crash_test();
    let (settings_store, settings, bindings) = settings::load_for(args);
    let (content, modless) = game::load_content(args, &settings).map_err(failed)?;
    // A score's warnings never stop it (docs/design/music.md §4.1): they go to the log.
    for warning in content.2.warnings() {
        logging::warn_early(warning.clone());
    }
    settings::check_language(args, &settings, &content.0).map_err(failed)?;
    // Flags that name what to run skip the menu; otherwise the game starts when the player picks.
    // The main menu and `--screen` are opened at startup (`ui::screens`).
    let run = if args.starts_in_menu() {
        None
    } else {
        Some(Game::start(args, content.0.clone()).map_err(failed)?)
    };
    Ok(Prepared {
        content,
        settings_store,
        settings,
        bindings,
        modless,
        run,
    })
}

impl Prepared {
    /// Starts the client: the warnings held since [`locate`] are logged at its end.
    pub fn start(self, args: &Args) -> Client {
        let graveyard = graveyard::GraveyardStore::from_args(args);
        // The UI's words come from the content too (`ui/text.rs`), in the language chosen.
        ui::text::use_content(self.content.0.clone());
        ui::text::use_language(&self.settings.language);
        // Settings that could not be read turn no mods on, so there is never a notice of both.
        let unread = (self.settings_store.notice.as_ref())
            .map(|(text, file)| ui::text::ui_with(*text, &[("file", Arg::text(file.as_str()))]));
        let modless = (self.modless).map(|why| {
            let why = ("why", Arg::text(ui::text::ui_msg(why)));
            ui::text::ui_with(ui::text::mods_screen::MODLESS, &[why])
        });
        let start = Start {
            content: self.content,
            settings_store: self.settings_store,
            settings: self.settings,
            bindings: self.bindings,
            graveyard,
            notice: unread.or(modless),
            run: self.run,
        };
        Client::new(args, start)
    }
}
