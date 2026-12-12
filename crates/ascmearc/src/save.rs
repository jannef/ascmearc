//! Saving and resuming: one save per character, autosave, dev snapshots, and quit handling.
//!
//! The core turns a world into bytes (`ascmearc_core::save`); this module owns where they live.
//! Every character has its own save, `saves/<id>.sav` in the data folder (`paths::SAVES_DIR`),
//! with its summary beside it for the list of saved characters ([`characters`]); its dev
//! snapshot is `snapshots/<id>.sav`. The run in progress knows its id (`Game::save_id`), and
//! every way of saving writes that character's files only: autosave, quitting, closing the
//! window, the web page-hide save, and the snapshots. Death deletes that character's files and
//! no one else's.
//!
//! Saving never panics or aborts the game: failures become a message in the log. Files live in a
//! directory natively and in `localStorage` on the web (`storage.rs`); the envelope and checks are
//! the same. On the web the page being hidden or closed also saves (see `web_hooks`).

mod characters;

pub use characters::{SavedCharacter, Summary, now, played_text};

use crate::cli::Args;
use crate::client::queue::Queue;
use crate::client::watch::Tracked;
use crate::game::Game;
use crate::paths::{SAVES_DIR, SNAPSHOTS_DIR};
use crate::storage::{self, Backend, Folder};
use crate::ui::text;
use ascmearc_core::World;
use ascmearc_core::content::Content;
use ascmearc_core::lang::{Arg, Msg};
use ascmearc_core::save;
use std::sync::Arc;

/// Autosave interval, in turns.
const AUTOSAVE_TURNS: u64 = 50;

/// What reading a character's save found.
#[derive(Debug)]
pub enum Resume {
    /// Saving is disabled or there is no such save.
    NoSave,
    /// Boxed: a world is large.
    Loaded(Box<World>),
    /// The save could not be used; the message is for the player (`ui/save.toml`'s
    /// `could_not_*`).
    Failed(Msg),
}

/// Where saves live, and whether saving is on at all.
#[derive(Debug, Clone)]
pub struct SaveStore {
    /// `None` disables saving (capture mode without `--save-dir`, no resolvable data directory,
    /// or no browser storage).
    backend: Option<Backend>,
    /// Saves are read but never written, renamed, or deleted: captures and replays with
    /// `--save-dir` (the list of saved characters in a capture).
    read_only: bool,
    /// Dev snapshots (F5/F9) are available.
    dev: bool,
}

/// Why a save could not be resumed, `text` with its `error` (the store's or the save's own words).
fn failed(text: text::UiText, error: impl std::fmt::Display) -> Msg {
    // lang: error the store's or the save's own words
    Msg::from(text).role("error", Arg::text(error.to_string()))
}

/// Why a save could not be read: a refused generator or a damaged save in the player's words
/// (the decoder's own detail logged), else the save's own.
fn reason(error: &save::SaveError) -> Arg {
    match error {
        save::SaveError::GeneratorMismatch => Msg::from(text::save::OTHER_GENERATOR).into(),
        save::SaveError::Corrupt(why) => {
            tracing::warn!("a damaged save: {why}");
            Msg::from(text::save::DAMAGED).into()
        }
        // lang: error the save's own words
        other => Arg::text(other.to_string()),
    }
}

/// The save of character `id`.
fn save_file(id: &str) -> String {
    format!("{SAVES_DIR}/{id}.sav")
}

/// Where an unusable save of character `id` is kept.
fn bad_file(id: &str) -> String {
    format!("{SAVES_DIR}/{id}.sav.bad")
}

/// The summary of character `id`, beside its save.
fn summary_file(id: &str) -> String {
    format!("{SAVES_DIR}/{id}.toml")
}

/// The dev snapshot of character `id`.
fn snapshot_file(id: &str) -> String {
    format!("{SNAPSHOTS_DIR}/{id}.sav")
}

impl SaveStore {
    /// The store for this run's command line.
    pub fn from_args(args: &Args) -> Self {
        // Captures and replays are dev tools: they must never touch the player's saves. Given a
        // save folder, they may read it.
        let dev_tool = args.headless() || args.replay.is_some();
        let backend = if dev_tool {
            args.save_dir.clone().map(Backend::Dir)
        } else {
            args.save_dir
                .clone()
                .map(Backend::Dir)
                .or_else(|| storage::default_backend(Folder::Data, "progress will not be saved"))
        };
        Self {
            backend,
            read_only: dev_tool,
            dev: cfg!(debug_assertions) || args.dev,
        }
    }

    /// Whether the command line asks to resume the character played last.
    /// Replays and recordings always start a fresh run, so they reproduce from the scenario.
    pub fn resumes(args: &Args) -> bool {
        !args.new && !args.headless() && args.replay.is_none() && args.record.is_none()
    }

    /// The backend files may be written to, renamed in, and deleted from.
    fn writable(&self) -> Option<&Backend> {
        self.backend.as_ref().filter(|_| !self.read_only)
    }

    /// Every saved character (a save, with its summary if that can be read), the one played last
    /// first. An unusable save, kept as `.sav.bad`, is not one.
    pub fn characters(&self) -> Vec<SavedCharacter> {
        let Some(backend) = &self.backend else {
            return Vec::new();
        };
        let names = backend.list(SAVES_DIR).unwrap_or_else(|e| {
            tracing::warn!("cannot list the saves: {e}");
            Vec::new()
        });
        let mut characters: Vec<SavedCharacter> = (names.iter())
            .filter_map(|name| name.strip_suffix(".sav"))
            .map(|id| SavedCharacter {
                id: id.to_string(),
                summary: (backend.read(&summary_file(id)).ok())
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .and_then(|text| Summary::from_text(&text)),
            })
            .collect();
        characters::sort(&mut characters);
        characters
    }

    /// The character played last that this version can continue, if any is saved: the one
    /// Continue resumes (a save of another version is skipped).
    pub fn last_played(&self) -> Option<SavedCharacter> {
        self.characters().into_iter().find(SavedCharacter::playable)
    }

    /// A new save id for a character named `name`, taken by no file of another character (its
    /// save, a kept unusable save, its summary, or its snapshot).
    pub fn new_id(&self, name: &str) -> String {
        let listed = |dir: &str| {
            (self.backend.as_ref())
                .and_then(|b| b.list(dir).ok())
                .unwrap_or_default()
        };
        let (saves, snapshots) = (listed(SAVES_DIR), listed(SNAPSHOTS_DIR));
        characters::fresh_id(name, |id| {
            let mine = |file: &String| file.split_once('.').is_some_and(|(stem, _)| stem == id);
            saves.iter().chain(&snapshots).any(mine)
        })
    }

    /// Reads character `id`'s save. An unusable save is renamed to `<id>.sav.bad` (never
    /// deleted), and its summary goes, so the list no longer shows it; a save made by another
    /// version of the game is left as it is (`ascmearc_core::save`: saves are pinned).
    pub fn resume(&self, id: &str, content: &Arc<Content>) -> Resume {
        let Some(backend) = &self.backend else {
            return Resume::NoSave;
        };
        let bytes = match backend.read(&save_file(id)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Resume::NoSave,
            Err(e) => return Resume::Failed(failed(text::save::COULD_NOT_READ, e)),
        };
        match save::decode(&bytes, content.clone()) {
            Ok(world) => Resume::Loaded(Box::new(world)),
            // Another version's save is kept as it is, listed as that version's.
            Err(err @ save::SaveError::OtherVersion { .. }) => {
                Resume::Failed(failed(text::save::COULD_NOT_RESUME, err))
            }
            Err(err) => {
                let err = reason(&err);
                let kept = match self.writable() {
                    Some(backend) => match backend.rename(&save_file(id), &bad_file(id)) {
                        Ok(()) => {
                            let _ = backend.remove(&summary_file(id));
                            // lang: error a file's path
                            Some(Arg::text(bad_file(id)))
                        }
                        Err(_) => None,
                    },
                    None => None,
                };
                Resume::Failed(match kept {
                    Some(file) => Msg::from(text::save::COULD_NOT_RESUME_KEPT)
                        .role("error", err)
                        .role("file", file),
                    None => Msg::from(text::save::COULD_NOT_RESUME_LEFT).role("error", err),
                })
            }
        }
    }

    /// Writes character `id`'s save and its summary. A run that is over (in death, or by an
    /// ending) is never saved: that character's files are deleted instead (permadeath), whatever asks to save it
    /// (autosave, quitting, closing the window).
    pub fn save_run(&self, id: &str, world: &World) -> Result<(), String> {
        if world.run_over() {
            return self.delete_character(id);
        }
        self.write(&save_file(id), world)?;
        let Some(backend) = self.writable() else {
            return Ok(());
        };
        let summary = Summary::of(world, characters::now());
        backend
            .write(&summary_file(id), summary.to_text().as_bytes())
            .map_err(|e| format!("Could not save: {e}."))
    }

    /// Deletes character `id`'s files: its save, its summary, and its dev snapshot (the
    /// character died, or the player deleted it). Nothing of another character's, and nothing
    /// kept as unusable. A file that is not there is no error.
    pub fn delete_character(&self, id: &str) -> Result<(), String> {
        let Some(backend) = self.writable() else {
            return Ok(());
        };
        for file in [save_file(id), summary_file(id), snapshot_file(id)] {
            backend
                .remove(&file)
                .map_err(|e| format!("Could not delete the save: {e}."))?;
        }
        Ok(())
    }

    /// Writes character `id`'s dev snapshot. Returns `Ok(false)` when snapshots are unavailable.
    pub fn save_snapshot(&self, id: &str, world: &World) -> Result<bool, String> {
        if !self.dev {
            return Ok(false);
        }
        self.write(&snapshot_file(id), world).map(|()| true)
    }

    /// Reads character `id`'s dev snapshot.
    pub fn load_snapshot(&self, id: &str, content: &Arc<Content>) -> Result<World, String> {
        let backend = self.backend.as_ref().filter(|_| self.dev);
        let backend = backend.ok_or("Snapshots are unavailable.")?;
        let bytes = backend
            .read(&snapshot_file(id))
            .map_err(|e| format!("No snapshot to load ({e})."))?;
        save::decode(&bytes, content.clone()).map_err(|e| format!("Could not load snapshot: {e}."))
    }

    fn write(&self, name: &str, world: &World) -> Result<(), String> {
        let Some(backend) = self.writable() else {
            return Ok(());
        };
        // A state that cannot be encoded writes nothing: the save already there is kept (#1580).
        let bytes = save::try_encode(world).map_err(|e| format!("Could not save: {e}."))?;
        backend
            .write(name, &bytes)
            .map_err(|e| format!("Could not save: {e}."))
    }
}

/// Asks the client to save or load. Input writes them into the client's queue
/// (`Client::save_commands`), and [`Saving::commands`] acts on them after the frame's actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveCommand {
    /// Save the run, then quit.
    SaveAndQuit,
    /// Dev: write the quick snapshot.
    Snapshot,
    /// Dev: replace the world with the quick snapshot.
    LoadSnapshot,
}

/// A character's save, how far its count of turns has come, and its level: an autosave (or the
/// web's parked copy) is due when one of them is new.
type SavedAt = (String, u64, String);

/// What the client remembers of its saving from frame to frame (`Client::saving`). Its steps
/// run in `Client::frame` after the frame's actions are applied: [`Saving::commands`], then
/// [`Saving::autosave`], then on the web `Saving::park`; [`Saving::on_quit`] in the last frame.
#[derive(Debug, Default)]
pub struct Saving {
    /// Set once the quit command has saved, so the last frame does not save again.
    quit_saved: bool,
    /// What the last autosave wrote.
    autosaved: Option<SavedAt>,
    /// Web: `Some` once the page's listeners are installed, with what is parked for them.
    #[cfg(target_arch = "wasm32")]
    parks: Option<Option<SavedAt>>,
}

impl Saving {
    /// The saving of a client whose saves are in `store`. On the web a store that can be
    /// written also saves when the page is hidden or closed. A hidden tab runs no frames, so no
    /// step of a frame can do it: after each turn a copy of the state (cheap: 2 to 25 µs
    /// natively in release, the vast level the dearest, #1565; encoding is not, 0.2 to 10 ms)
    /// and the character's summary are parked in `storage::web` (`Saving::park`), and the
    /// `visibilitychange`/`pagehide` listeners installed here encode and write them as the
    /// character's files, so hiding the page loses no turn.
    #[cfg_attr(not(target_arch = "wasm32"), allow(unused_variables))]
    pub fn new(store: &SaveStore) -> Self {
        #[cfg(target_arch = "wasm32")]
        if store.writable().is_some() {
            crate::storage::web::hook_page_hide();
            return Self {
                parks: Some(None),
                ..Self::default()
            };
        }
        Self::default()
    }

    /// Whether the quit command has saved the run (so the last frame leaves it be).
    #[cfg(test)]
    pub(crate) fn saved_to_quit(&self) -> bool {
        self.quit_saved
    }

    /// Acts on the frame's save commands. Whether the client should end: the run was saved to
    /// quit (on the web the page is reloaded instead).
    pub(crate) fn commands(
        &mut self,
        commands: &Queue<SaveCommand>,
        store: &SaveStore,
        game: &mut Tracked<Game>,
    ) -> bool {
        let mut quit = false;
        for command in commands.read() {
            let id = game.save_id.clone();
            match command {
                SaveCommand::SaveAndQuit => match store.save_run(&id, &game.world) {
                    Ok(()) => {
                        game.world.notice(text::save::GAME_SAVED);
                        self.quit_saved = true;
                        // A web page cannot close itself: reload to a fresh main menu instead.
                        #[cfg(target_arch = "wasm32")]
                        crate::storage::web::reload();
                        quit = cfg!(not(target_arch = "wasm32"));
                    }
                    Err(e) => {
                        // lang: error the store's own words
                        let error = Arg::text(e);
                        game.world
                            .notice(Msg::from(text::save::TRY_AGAIN).role("error", error));
                    }
                },
                SaveCommand::Snapshot => match store.save_snapshot(&id, &game.world) {
                    Ok(true) => game.world.notice(text::save::SNAPSHOT_SAVED),
                    Ok(false) => {}
                    // lang: error the store's own words
                    Err(e) => game.world.notice(ascmearc_core::lang::literal(e)),
                },
                SaveCommand::LoadSnapshot => match store.load_snapshot(&id, game.world.content()) {
                    Ok(world) => {
                        game.world = world;
                        game.last_outcome = Default::default();
                        game.mark_read();
                        game.world.notice(text::save::SNAPSHOT_LOADED);
                    }
                    // lang: error the store's own words
                    Err(e) => game.world.notice(ascmearc_core::lang::literal(e)),
                },
            }
        }
        quit
    }

    /// Saves the character as soon as a run starts or is resumed (so a new character is on the
    /// list at once), then every [`AUTOSAVE_TURNS`] turns and whenever the level changes.
    pub(crate) fn autosave(&mut self, store: &SaveStore, game: &mut Tracked<Game>) {
        let key = (
            game.save_id.clone(),
            game.world.turn() / AUTOSAVE_TURNS,
            game.world.perception().level_id().to_string(),
        );
        if self.autosaved.replace(key.clone()).as_ref() == Some(&key) {
            return;
        }
        if let Err(e) = store.save_run(&key.0, &game.world) {
            // lang: error the store's own words
            game.world.notice(ascmearc_core::lang::literal(e));
        }
    }

    /// Web: parks the run as it is after this frame's turn for the page's listeners
    /// ([`Saving::new`]), or nothing when there is no run to save.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn park(&mut self, game: Option<&Game>) {
        use crate::storage::web;
        let Some(parked) = &mut self.parks else {
            return;
        };
        // No run, or one that is over (never saved again): nothing to save on hiding.
        let Some(game) = game.filter(|g| !g.world.run_over()) else {
            if parked.take().is_some() {
                web::set_pending(None);
            }
            return;
        };
        let key = (
            game.save_id.clone(),
            game.world.turn(),
            game.world.perception().level_id().to_string(),
        );
        if parked.as_ref() != Some(&key) {
            let summary = Summary::of(&game.world, characters::now());
            web::set_pending(Some(web::Pending {
                state: game.world.state().clone(),
                fingerprint: game.world.fingerprint(),
                file: save_file(&game.save_id),
                beside: (summary_file(&game.save_id), summary.to_text()),
            }));
            *parked = Some(key);
        }
    }

    /// The frame that ends the client (`Client::frame`, when it answers `Frame::quit`): a
    /// window closed, or any other exit that skipped the quit command, still saves the run. On
    /// the web the page is then reloaded (to the main menu): a host that ended would leave it
    /// frozen.
    pub(crate) fn on_quit(&self, store: &SaveStore, game: Option<&Game>) {
        // No game: the player quit from the main menu.
        if let Some(game) = game
            && !self.quit_saved
            && let Err(e) = store.save_run(&game.save_id, &game.world)
        {
            // To the log file too (#1591): a game started from a desktop shortcut has no terminal.
            tracing::error!("{e}");
        }
        #[cfg(target_arch = "wasm32")]
        crate::storage::web::reload();
    }
}

/// The saved characters' fixture (`tests/golden/saved-characters`) as the tests read it: copied
/// once into a folder of this process's own, with `@VERSION@` in its summaries written as this
/// version, so a release bumps nothing in it (#1532; Osric's names another version on purpose).
#[cfg(test)]
pub(crate) fn saved_characters_fixture() -> std::path::PathBuf {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    (DIR.get_or_init(|| {
        let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/golden/saved-characters/saves");
        let root =
            std::env::temp_dir().join(format!("ascmearc-saved-characters-{}", std::process::id()));
        let to = root.join("saves");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&to).expect("the fixture's copy");
        for entry in std::fs::read_dir(&from).expect("the fixture") {
            let path = entry.expect("a fixture file").path();
            let mut bytes = std::fs::read(&path).expect("a fixture file");
            if path.extension().is_some_and(|e| e == "toml") {
                let text = String::from_utf8(bytes).expect("a summary is text");
                bytes = (text.replace("@VERSION@", ascmearc_core::GAME_VERSION)).into_bytes();
            }
            std::fs::write(to.join(path.file_name().expect("a name")), bytes).expect("a copy");
        }
        root
    }))
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::character::CharacterSpec;
    use ascmearc_core::{Action, Dir};

    fn content() -> Arc<Content> {
        Arc::new(ascmearc_assets::content().expect("content"))
    }

    fn store(name: &str) -> SaveStore {
        let dir = std::env::temp_dir().join(format!("ascmearc-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        SaveStore {
            backend: Some(Backend::Dir(dir)),
            read_only: false,
            dev: true,
        }
    }

    fn dir(store: &SaveStore) -> std::path::PathBuf {
        let Some(Backend::Dir(dir)) = &store.backend else {
            panic!("dir backend");
        };
        dir.clone()
    }

    fn world() -> World {
        let mut w = World::new(content(), "showcase", None).expect("world");
        w.apply(&Action::Move(Dir::E));
        w
    }

    /// A fresh run as a dwarf warrior named `name`.
    fn dwarf(name: &str) -> World {
        let spec: CharacterSpec = "dwarf,female,warrior".parse().expect("a character");
        World::with_character_named(content(), "showcase", Some(3), Some(&spec), Some(name))
            .expect("world")
    }

    fn ids(store: &SaveStore) -> Vec<String> {
        store.characters().into_iter().map(|c| c.id).collect()
    }

    #[test]
    fn a_characters_save_round_trips_through_disk() {
        let s = store("roundtrip");
        assert!(matches!(s.resume("tamsin-1", &content()), Resume::NoSave));
        let w = world();
        let id = s.new_id("Tamsin");
        assert_eq!(id, "tamsin-1");
        s.save_run(&id, &w).expect("save");
        let Resume::Loaded(restored) = s.resume(&id, &content()) else {
            panic!("expected a loaded world");
        };
        assert_eq!(restored.state(), w.state());
        let dir = dir(&s);
        assert!(dir.join("saves/tamsin-1.sav").is_file());
        assert!(!dir.join("saves/tamsin-1.sav.tmp").exists());
        // Its summary lies beside it, for the list.
        let listed = s.characters();
        assert_eq!(listed.len(), 1);
        let summary = listed[0].summary.clone().expect("a summary");
        assert_eq!((summary.name.as_str(), summary.level), ("Tamsin", 1));
        assert_eq!(summary.race_and_class(&content()), "Human Thief");
        assert_eq!(s.last_played().map(|c| c.id), Some(id));
    }

    #[test]
    fn two_characters_of_one_name_have_saves_of_their_own() {
        let s = store("namesakes");
        let (first, second) = (dwarf("Brakka"), dwarf("Brakka"));
        let a = s.new_id("Brakka");
        s.save_run(&a, &first).expect("save");
        let b = s.new_id("Brakka");
        assert_eq!((a.as_str(), b.as_str()), ("brakka-1", "brakka-2"));
        let mut moved = second;
        moved.apply(&Action::Move(Dir::N));
        s.save_run(&b, &moved).expect("save");
        assert_eq!(s.characters().len(), 2);
        let Resume::Loaded(one) = s.resume(&a, &content()) else {
            panic!("first");
        };
        let Resume::Loaded(two) = s.resume(&b, &content()) else {
            panic!("second");
        };
        assert_eq!(one.state(), first.state());
        assert_eq!(two.state(), moved.state());
        // A snapshot or a kept unusable save also takes its id.
        s.save_snapshot("brakka-3", &first).expect("snapshot");
        assert_eq!(s.new_id("Brakka"), "brakka-4");
    }

    #[test]
    fn unreadable_save_is_kept_as_bad_and_leaves_the_list() {
        let s = store("bad");
        s.save_run("tamsin-1", &world()).expect("save");
        s.save_run("brakka-1", &dwarf("Brakka")).expect("save");
        let dir = dir(&s);
        std::fs::write(dir.join("saves/tamsin-1.sav"), b"garbage").expect("write");
        let Resume::Failed(msg) = s.resume("tamsin-1", &content()) else {
            panic!("expected failure");
        };
        let msg = crate::ui::text::ui_msg_in(&content(), msg);
        assert!(msg.contains("not an Ascmearc save"), "{msg}");
        assert!(!dir.join("saves/tamsin-1.sav").exists());
        assert_eq!(
            std::fs::read(dir.join("saves/tamsin-1.sav.bad")).expect("bad"),
            b"garbage"
        );
        assert_eq!(ids(&s), ["brakka-1"]);
        // Its id stays taken, so a new Tamsin never overwrites what was kept.
        assert_eq!(s.new_id("Tamsin"), "tamsin-2");
    }

    /// A save of another world generator is refused in the player's words.
    #[test]
    fn a_save_of_another_generator_says_so() {
        use std::io::{Read, Write};
        let s = store("generator");
        s.save_run("tamsin-1", &world()).expect("save");
        let file = dir(&s).join("saves/tamsin-1.sav");
        let mut plain = Vec::new();
        let bytes = std::fs::read(&file).expect("read");
        flate2::read::GzDecoder::new(&bytes[..])
            .read_to_end(&mut plain)
            .expect("gunzip");
        // The header's magic, version, and fingerprint, then the generators' version.
        type Head = (String, String, u64, u32);
        let ((magic, version, fingerprint, mapgen), rest): (Head, _) =
            postcard::take_from_bytes(&plain).expect("a header");
        let head = (magic, version, fingerprint, mapgen + 1);
        let mut other = postcard::to_allocvec(&head).expect("a header");
        other.extend_from_slice(rest);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&other).expect("gzip");
        std::fs::write(&file, gz.finish().expect("gzip")).expect("write");
        let Resume::Failed(msg) = s.resume("tamsin-1", &content()) else {
            panic!("expected failure");
        };
        // The reason is the language's text, never the error's English.
        let reason = Arg::from(Msg::from(text::save::OTHER_GENERATOR));
        assert!(msg.args.values().any(|a| *a == reason), "{msg:?}");
    }

    /// A damaged save is refused in the player's words, never the decoder's English.
    #[test]
    fn a_damaged_save_says_so() {
        use std::io::{Read, Write};
        let s = store("damaged");
        s.save_run("tamsin-1", &world()).expect("save");
        let file = dir(&s).join("saves/tamsin-1.sav");
        let mut plain = Vec::new();
        let bytes = std::fs::read(&file).expect("read");
        flate2::read::GzDecoder::new(&bytes[..])
            .read_to_end(&mut plain)
            .expect("gunzip");
        // The header whole, then the state cut short.
        plain.truncate(plain.len() / 2);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&plain).expect("gzip");
        std::fs::write(&file, gz.finish().expect("gzip")).expect("write");
        let Resume::Failed(msg) = s.resume("tamsin-1", &content()) else {
            panic!("expected failure");
        };
        let reason = Arg::from(Msg::from(text::save::DAMAGED));
        assert!(msg.args.values().any(|a| *a == reason), "{msg:?}");
    }

    #[test]
    fn continue_is_the_character_played_last() {
        let s = store("last");
        s.save_run("tamsin-1", &world()).expect("save");
        s.save_run("brakka-1", &dwarf("Brakka")).expect("save");
        // Saved in the same second, so the times tie: make Tamsin's later.
        let file = dir(&s).join("saves/tamsin-1.toml");
        let mut summary =
            Summary::from_text(&std::fs::read_to_string(&file).expect("summary")).expect("valid");
        summary.played += 60;
        std::fs::write(&file, summary.to_text()).expect("write");
        assert_eq!(ids(&s), ["tamsin-1", "brakka-1"]);
        assert_eq!(s.last_played().map(|c| c.id).as_deref(), Some("tamsin-1"));
    }

    #[test]
    fn a_save_without_its_summary_is_listed_by_its_id() {
        let s = store("bare");
        s.save_run("tamsin-1", &world()).expect("save");
        std::fs::remove_file(dir(&s).join("saves/tamsin-1.toml")).expect("remove");
        let listed = s.characters();
        assert_eq!(listed.len(), 1);
        assert_eq!(
            (listed[0].name(), listed[0].summary.is_none()),
            ("tamsin-1", true)
        );
    }

    #[test]
    fn snapshots_save_and_load_per_character() {
        let s = store("snap");
        let (w, other) = (world(), dwarf("Brakka"));
        assert_eq!(s.save_snapshot("tamsin-1", &w), Ok(true));
        assert_eq!(s.save_snapshot("brakka-1", &other), Ok(true));
        let loaded = s.load_snapshot("tamsin-1", &content()).expect("load");
        assert_eq!(loaded.state(), w.state());
        assert!(s.load_snapshot("nobody-1", &content()).is_err());
        let off = SaveStore {
            dev: false,
            ..s.clone()
        };
        assert_eq!(off.save_snapshot("tamsin-1", &w), Ok(false));
        assert!(off.load_snapshot("tamsin-1", &content()).is_err());
    }

    /// A run that ended in death, bled out (no fight waited out, #2931).
    fn dead_world() -> World {
        crate::test_support::bled_out(content())
    }

    #[test]
    fn death_deletes_only_the_dead_characters_save() {
        let s = store("permadeath");
        s.save_run("pip-1", &world()).expect("save");
        s.save_snapshot("pip-1", &world()).expect("snapshot");
        s.save_run("brakka-1", &dwarf("Brakka")).expect("save");
        s.save_snapshot("brakka-1", &dwarf("Brakka"))
            .expect("snapshot");
        let dead = dead_world();
        // Autosave, quitting, and closing the window all go through `save_run`: it deletes.
        s.save_run("pip-1", &dead).expect("no error");
        assert_eq!(
            ids(&s),
            ["brakka-1"],
            "only the dead character's save is gone"
        );
        assert!(matches!(s.resume("pip-1", &content()), Resume::NoSave));
        let dir = dir(&s);
        assert!(!dir.join("saves/pip-1.toml").exists());
        assert!(!dir.join("snapshots/pip-1.sav").exists());
        assert!(dir.join("snapshots/brakka-1.sav").exists());
        assert!(matches!(
            s.resume("brakka-1", &content()),
            Resume::Loaded(_)
        ));
        // Deleting what is not there is fine, and a dead run is never written.
        s.delete_character("pip-1").expect("nothing to delete");
        assert!(s.save_run("pip-1", &dead).is_ok());
        assert_eq!(ids(&s), ["brakka-1"]);
    }

    #[test]
    fn a_read_only_store_reads_but_never_writes() {
        let s = store("read-only");
        s.save_run("tamsin-1", &world()).expect("save");
        let ro = SaveStore {
            read_only: true,
            ..s.clone()
        };
        assert_eq!(ids(&ro), ["tamsin-1"]);
        assert!(matches!(
            ro.resume("tamsin-1", &content()),
            Resume::Loaded(_)
        ));
        ro.save_run("brakka-1", &dwarf("Brakka")).expect("no error");
        ro.delete_character("tamsin-1").expect("no error");
        assert_eq!(ids(&s), ["tamsin-1"], "nothing written or deleted");
        std::fs::write(dir(&s).join("saves/tamsin-1.sav"), b"garbage").expect("write");
        assert!(matches!(
            ro.resume("tamsin-1", &content()),
            Resume::Failed(_)
        ));
        assert!(dir(&s).join("saves/tamsin-1.sav").exists(), "not renamed");
    }

    /// A save of another version is listed with its summary, skipped by Continue, and never
    /// loaded or renamed: it is kept as it is, to be deleted from the list.
    #[test]
    fn a_save_of_another_version_is_listed_but_never_continued() {
        let s = store("other-version");
        s.save_run("brakka-1", &dwarf("Brakka")).expect("save");
        s.save_run("osric-1", &world()).expect("save");
        let dir = dir(&s);
        // Osric was played last, by version 0.1.0.
        let file = dir.join("saves/osric-1.toml");
        let mut summary =
            Summary::from_text(&std::fs::read_to_string(&file).expect("summary")).expect("valid");
        (summary.played, summary.version) = (summary.played + 60, "0.1.0".into());
        std::fs::write(&file, summary.to_text()).expect("write");
        let save = dir.join("saves/osric-1.sav");
        let mut plain = Vec::new();
        let bytes = std::fs::read(&save).expect("save");
        std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&bytes[..]), &mut plain)
            .expect("gunzip");
        // The header's magic and version, written by 0.1.0.
        let ((magic, _), rest): ((String, String), _) =
            postcard::take_from_bytes(&plain).expect("a header");
        let mut other = postcard::to_allocvec(&(magic, "0.1.0")).expect("a header");
        other.extend_from_slice(rest);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut gz, &other).expect("gzip");
        std::fs::write(&save, gz.finish().expect("gzip")).expect("write");
        assert_eq!(ids(&s), ["osric-1", "brakka-1"]);
        assert!(!s.characters()[0].playable());
        assert_eq!(s.last_played().map(|c| c.id).as_deref(), Some("brakka-1"));
        let Resume::Failed(msg) = s.resume("osric-1", &content()) else {
            panic!("refused");
        };
        let msg = crate::ui::text::ui_msg_in(&content(), msg);
        assert!(msg.contains("made by version 0.1.0"), "{msg}");
        assert!(save.is_file(), "kept as it is");
        assert!(!dir.join("saves/osric-1.sav.bad").exists());
        assert_eq!(ids(&s), ["osric-1", "brakka-1"], "still listed");
    }

    /// The fixture the screen snapshots list (`tests/golden/saved-characters`), as the tests
    /// read it ([`super::saved_characters_fixture`]): its characters are this version's, but
    /// Osric, another's.
    #[test]
    fn the_listed_fixture_is_of_this_version() {
        let s = SaveStore {
            backend: Some(Backend::Dir(super::saved_characters_fixture())),
            read_only: true,
            dev: false,
        };
        let listed: Vec<(String, bool)> = (s.characters().into_iter())
            .map(|c| (c.id.clone(), c.playable()))
            .collect();
        assert_eq!(
            listed,
            [
                ("osric-1".to_string(), false),
                ("brakka-2".to_string(), true),
                ("tamsin-1".to_string(), true),
                ("brakka-1".to_string(), true),
            ],
            "the summaries but Osric's say `version = \"@VERSION@\"`"
        );
    }

    #[test]
    fn disabled_store_is_a_no_op() {
        let s = SaveStore {
            backend: None,
            read_only: false,
            dev: false,
        };
        assert!(s.save_run("tamsin-1", &world()).is_ok());
        assert!(matches!(s.resume("tamsin-1", &content()), Resume::NoSave));
        assert!(s.characters().is_empty());
        assert_eq!(s.new_id("Tamsin"), "tamsin-1");
    }
}
