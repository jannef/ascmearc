//! The client: the game as its host sees it, one [`Client::frame`] call a frame
//! (`docs/dev/client.md`, #2227).
//!
//! A host (`crate::host`, Bevy's; later the engine's) translates what happened at its window
//! into [`InputEvent`]s, calls [`Client::frame`], and shows the [`Frame`] it gets back. It
//! knows nothing else of the client.
//!
//! **In transition.** The client is on its way to being plain Rust state. What has moved is a
//! field of [`Client`]: the run, the saves, the settings, the keys, the content, the queues
//! between the frame's steps, the frame's keys and the input mode, the screen stack, the
//! graveyard, and the map's presentation ([`MapPresentation`]), with their steps as plain
//! calls in [`Client::frame`] (the input's and the screens' are in [`steps`]). The rest is
//! still Bevy resources and systems in the world [`Client::frame`] takes as `legacy`: the UI's
//! draw, the one system of the schedule [`ClientFrame`]; the frame's first step,
//! [`render::layout`]; and [`render::compose`], which packs the consoles (the last two
//! [`Client::frame`] calls itself). While they run, they borrow the client's fields as
//! resources ([`bridge`]). The parameter goes when the last of them has become a method here.
//!
//! **The client's whole life is [`Client::new`] and [`Client::frame`]**: what starts it, what
//! begins and ends each frame, and what it does before the process ends are steps of those
//! two, in the order written there, and no schedule of the host's runs any of it.

pub mod bridge;
pub mod queue;
mod steps;
#[cfg(test)]
pub mod testing;
pub mod watch;

use crate::cli::Args;
use crate::frontend::{CaptureRequest, Frame, InputEvent};
use crate::game::{Game, GameContent, PlayerAction};
use crate::graveyard::GraveyardStore;
use crate::input::{Bindings, FrameInput, Held, InputMode};
use crate::render::console::Console;
use crate::render::{self, Effects, Surface, VisualTime};
use crate::save::{SaveCommand, SaveStore, Saving};
use crate::settings::{Persisted, Settings, SettingsStore};
use crate::ui::presentation::{MapPresentation, Shared};
use crate::ui::{DevOverlays, LastTarget, MenuChoice, ScreenStack};
use ascmearc_core::content::Content;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bridge::Lent;
use queue::Queue;
use std::path::PathBuf;
use std::sync::Arc;
use watch::{Seen, Tracked};

/// The client's one schedule of systems that have not become methods yet: the UI's draw,
/// which reads the run as the frame's actions left it and the screens as they followed it.
/// Run by [`Client::frame`] and by nothing else.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClientFrame;

/// What a client starts with: what was loaded before there was one, since a failure there
/// ends the process with a message and no window (`main.rs`).
pub struct Start {
    pub content: Arc<Content>,
    pub settings_store: SettingsStore,
    pub settings: Settings,
    pub bindings: Bindings,
    /// Where the fallen are remembered.
    pub graveyard: GraveyardStore,
    /// What the main menu tells as the game starts, if anything: the mods turned on that
    /// could not be used (`game::load_content`).
    pub notice: Option<String>,
    /// The run the command line asks for, if it skips the main menu.
    pub run: Option<Game>,
}

/// The client. See the module's words on what it holds so far.
///
/// The fields that are [`Lent`] are borrowed by the legacy world while its systems run
/// ([`bridge`]), and so is the run. Those that are [`Tracked`] are watched for change
/// ([`watch`]).
pub struct Client {
    /// The command line.
    args: Args,
    /// `--capture`: the file, and the frame whose picture goes into it.
    capture: Option<(PathBuf, u32)>,
    /// Frames run, while a capture is still to be asked for.
    frames: u32,
    /// The surface the host draws on, once it has said (`InputEvent::Resized`).
    surface: Option<Surface>,
    /// The host lost what the frames gave it (`InputEvent::SurfaceLost`): the next frame
    /// carries everything again.
    resend: bool,
    /// `--reduced-effects`: every effect off, whatever the settings say.
    reduced_effects: bool,
    /// The content every run is made of; the Mods screen's Apply swaps it.
    content: Lent<Tracked<GameContent>>,
    /// The run in progress; `None` on the main menu.
    run: Option<Tracked<Game>>,
    /// Where the saves are.
    saves: SaveStore,
    /// What saving remembers between frames (the autosave's last, the quit that saved).
    saving: Saving,
    /// Where the fallen are remembered.
    graveyard: GraveyardStore,
    settings: Lent<Tracked<Settings>>,
    /// Where the settings file is.
    settings_store: SettingsStore,
    /// The keys.
    bindings: Lent<Tracked<Bindings>>,
    /// The settings and the keys as they were last looked at to be written.
    persisted: Persisted,
    /// The settings whose language is shown.
    language: Seen,
    /// The key events of the frame that the router has not read yet.
    keys: FrameInput,
    /// The physical keys held down.
    held: Held,
    /// What keys mean in play: plain play, a prompt, look mode, aiming, `--more--`.
    mode: Lent<Tracked<InputMode>>,
    /// The last target the player loosed a missile at.
    last_target: LastTarget,
    /// Which developer overlays are on.
    overlays: Lent<Tracked<DevOverlays>>,
    /// Every open screen, bottom to top.
    screens: Lent<Tracked<ScreenStack>>,
    /// What the screens that follow the run remember of it between frames.
    follow: steps::Follow,
    /// The map as it is shown: its layers, what moves over it, and what showing it remembers
    /// between frames.
    map: MapPresentation,
    /// The gameplay actions this frame's input asked for.
    actions: Queue<PlayerAction>,
    /// What this frame's input asked of the saves.
    save_commands: Queue<SaveCommand>,
    /// The menu choices of this frame's input.
    choices: Queue<MenuChoice>,
}

impl Client {
    /// Starts the client with what `start` loaded: the font, the effects, and the visual clock
    /// (which are still the `legacy` world's, as its plugins set it up); the screens the
    /// command line asks for; `--fire`, `--look`, and `--keys`. Then the warnings found before
    /// there was a log are logged.
    pub fn new(args: &Args, start: Start, legacy: &mut World) -> Self {
        let saves = SaveStore::from_args(args);
        let mut client = Self {
            args: args.clone(),
            capture: (args.capture.clone()).map(|path| (path, args.capture_after_frames)),
            frames: 0,
            surface: None,
            resend: false,
            reduced_effects: args.reduced_effects,
            content: Lent::new(GameContent(start.content).into()),
            run: start.run.map(Tracked::new),
            saving: Saving::new(&saves),
            saves,
            graveyard: start.graveyard,
            settings: Lent::new(start.settings.into()),
            settings_store: start.settings_store,
            bindings: Lent::new(start.bindings.into()),
            persisted: Persisted::default(),
            language: Seen::default(),
            keys: FrameInput::default(),
            held: Held::default(),
            mode: Lent::default(),
            last_target: LastTarget::default(),
            overlays: Lent::default(),
            screens: Lent::default(),
            follow: steps::Follow::default(),
            map: MapPresentation::default(),
            actions: Queue::default(),
            save_commands: Queue::default(),
            choices: Queue::default(),
        };
        render::start(legacy, args, &client.settings);
        client.start(start.notice.as_deref());
        crate::logging::log_early_warnings();
        client
    }

    /// Runs one frame: takes the `input` since the last one, in order, advances visual time by
    /// `dt` seconds (animation only: no rule reads it, and no outcome depends on how many
    /// frames a second there are), and gives what to show.
    ///
    /// A frame asked to close ([`InputEvent::CloseRequested`]) is the last: it runs as any
    /// other, saves the run, and answers with [`Frame::quit`], as does one in which the player
    /// quit.
    pub fn frame(&mut self, legacy: &mut World, input: &[InputEvent], dt: f32) -> Frame {
        self.held.read(input);
        let mut closing = false;
        for event in input {
            match event {
                InputEvent::Key(key) => self.keys.0.push(key.clone()),
                InputEvent::FocusLost => {}
                InputEvent::SurfaceLost => self.resend = true,
                InputEvent::CloseRequested => closing = true,
                &InputEvent::Resized { size, scale } => {
                    let size = size.into();
                    self.surface = Some(Surface { size, scale });
                }
            }
        }
        if !legacy.resource::<VisualTime>().frozen {
            legacy.resource_mut::<VisualTime>().seconds += dt;
        }
        render::begin_frame(legacy, self.reduced_effects, &self.settings);
        self.map.begin();
        self.begin();

        // Everything again, if the host lost what it had: each payload sent "only when it
        // changed" is made anew by the step that packs it.
        let resend = std::mem::take(&mut self.resend);

        // The layout, which is still a system. Nothing is laid out until the host has said how
        // large its surface is.
        if let Some(surface) = self.surface {
            self.lend(legacy);
            legacy
                .run_system_cached_with(render::layout, (surface, resend))
                .expect("the layout's resources exist");
            self.take_back(legacy);
        }

        // The input: the keys are routed, and a menu's choice is applied.
        let console = legacy.resource::<Console>();
        let console = (console.cols(), console.rows());
        let chosen = self.input(Some(console));

        // What the input asked: the language, the run's actions, then the saves.
        crate::settings::apply_language(&mut self.language, &self.settings);
        let mut quit = closing || chosen.quit;
        if let Some(run) = &mut self.run {
            crate::game::apply_queued(self.actions.read(), run);
            quit |= (self.saving).commands(&self.save_commands, &self.saves, run);
            self.saving.autosave(&self.saves, run);
        }
        #[cfg(target_arch = "wasm32")]
        self.saving.park(self.run.as_deref());

        // The screens follow the run: what it opens, and the wait at `--more--`.
        self.follow(console.0);

        // The presentation, which reads the result: the map's, a step of the client's own,
        // then the UI's draw, which is still a system; and the layers are packed.
        let shared = Shared::of(legacy);
        if let Some(run) = &self.run {
            (self.map).present(run, &self.settings, &self.mode, &self.overlays, shared);
        }
        let light = self.map.pack_light(resend);
        let glow = self.map.pack_glow(resend, shared);
        let glyphs = self.map.pack_glyphs(resend, shared);
        let dim = self.map.dim();
        self.lend(legacy);
        legacy.run_schedule(ClientFrame);
        let layers = legacy
            .run_system_cached_with(render::compose, (resend, dim))
            .expect("the layers' resources exist");
        self.take_back(legacy);

        // The frame's end: if it is the last one, the run is saved before the host is told to
        // go, and what the frame changed in the settings is written.
        if quit {
            (self.saving).on_quit(&self.saves, self.run.as_deref());
        }
        (self.persisted).persist(&self.settings, &self.bindings, &self.settings_store);

        let time = legacy.resource::<VisualTime>().seconds;
        let effects = *legacy.resource::<Effects>();
        let tint = self.map.pack_tint(effects.screen_fades, time);
        Frame {
            atlas: layers.atlas,
            anims: layers.anims,
            map: layers.map,
            light,
            glow,
            glyphs,
            ui: layers.ui,
            post: crate::frontend::Post {
                bloom: effects.glow,
                tint,
            },
            quit,
            capture: self.capture_due(),
        }
    }

    /// The capture request, in the frame `--capture-after-frames` names and never again.
    fn capture_due(&mut self) -> Option<CaptureRequest> {
        self.frames += 1;
        if self.frames < self.capture.as_ref()?.1 {
            return None;
        }
        let (path, _) = self.capture.take()?;
        Some(CaptureRequest { path })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{ButtonState, Key, KeyCode, KeyInput};
    use crate::settings::mods::Mods;
    use crate::ui::ScreenName;
    use clap::Parser;
    use std::ffi::OsString;
    use std::sync::LazyLock;

    /// The command line with `flags`, as a capture's: no file of the player's is read or
    /// written.
    fn args(flags: &[&str]) -> Args {
        Args::parse_from(["ascmearc", "--capture", "shot.png"].iter().chain(flags))
    }

    fn content() -> Arc<Content> {
        static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
            ascmearc_assets::content()
                .expect("built-in content loads")
                .into()
        });
        CONTENT.clone()
    }

    /// A client with the settings' defaults, no run, no screen open, and nowhere to write.
    /// Its world is [`world`].
    fn client() -> Client {
        Client::for_test(&args(&[]), content(), None)
    }

    /// A run of the showcase, saved as `tamsin-1`.
    fn run() -> Tracked<Game> {
        Tracked::new(game())
    }

    fn game() -> Game {
        let world = ascmearc_core::World::new(content(), "showcase", None).expect("a run");
        Game::from_world(world, "tamsin-1".into())
    }

    /// A client whose saves and settings are in a folder of the test's own, which is `name`d,
    /// and that folder.
    fn client_in(name: &str) -> (Client, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ascmearc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let flags: [OsString; 3] = ["ascmearc".into(), "--save-dir".into(), dir.clone().into()];
        let client = Client {
            saves: SaveStore::from_args(&Args::parse_from(flags)),
            settings_store: SettingsStore::at(dir.clone()),
            ..client()
        };
        (client, dir)
    }

    /// The legacy world of a client with no systems in its schedule: what the frame's own
    /// steps read.
    fn world() -> World {
        let mut world = World::new();
        world.init_resource::<render::console::Console>();
        world.init_resource::<render::ConsoleLayout>();
        world.init_resource::<render::atlas::GlyphAtlas>();
        world.init_resource::<render::anim::AnimTable>();
        world.insert_resource(render::atlas::Font::load().unwrap());
        world.insert_resource(VisualTime::default());
        world.insert_resource(crate::settings::Settings::default().effective_effects(false));
        world.add_schedule(Schedule::new(ClientFrame));
        world
    }

    /// A press of the key `key_code`, which types `text` if it types anything.
    fn press(key_code: KeyCode, text: &str) -> InputEvent {
        let logical_key = match text {
            "" => Key::Unidentified,
            text => Key::Character(text.into()),
        };
        InputEvent::Key(KeyInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
        })
    }

    fn key(key_code: KeyCode, state: ButtonState) -> InputEvent {
        InputEvent::Key(KeyInput {
            key_code,
            logical_key: Key::Unidentified,
            state,
            text: None,
            repeat: false,
        })
    }

    #[test]
    fn a_frame_takes_its_input_and_the_time_and_gives_the_requests_once() {
        let mut world = world();
        let mut client = client();
        let down = key(KeyCode::ControlLeft, ButtonState::Pressed);
        let frame = client.frame(&mut world, std::slice::from_ref(&down), 0.25);
        assert_eq!(world.resource::<VisualTime>().seconds, 0.25);
        assert!(!frame.quit && frame.capture.is_none() && frame.post.tint.is_none());
        // The router took the press (a modifier alone means nothing), and Ctrl is held.
        assert!(client.keys.0.is_empty());
        assert_eq!(Mods::held(&client.held), Mods::CTRL);

        // Losing the keyboard lets every key go, after the frame's presses.
        let frame = client.frame(&mut world, &[down, InputEvent::FocusLost], 0.25);
        assert_eq!(Mods::held(&client.held), Mods::NONE);
        assert!(!frame.quit && world.resource::<VisualTime>().seconds == 0.5);

        // Quit on the main menu (its last row, then Yes in the dialog) ends the client, once.
        client.open_startup_screens();
        let quit = [
            press(KeyCode::ArrowUp, ""),
            press(KeyCode::Enter, ""),
            press(KeyCode::KeyY, "y"),
        ];
        assert!(client.frame(&mut world, &quit, 0.0).quit);
        assert!(!client.frame(&mut world, &[], 0.0).quit, "asked once");
    }

    // The start is `Client::new` and nothing else: what the command line asks for is there
    // before the first frame.
    #[test]
    fn the_client_starts_from_the_command_line() {
        let args = args(&[
            "--freeze-time",
            "2",
            "--reduced-effects",
            "--keys",
            "x Enter",
        ]);
        let mut world = World::new();
        let start = Start {
            content: content(),
            settings_store: SettingsStore::default(),
            settings: Settings::default(),
            bindings: Bindings::default(),
            graveyard: GraveyardStore::default(),
            notice: Some("a notice".into()),
            run: None,
        };
        let client = Client::new(&args, start, &mut world);
        assert_eq!(client.settings.font_px, Settings::default().font_px);

        assert!(client.reduced_effects && client.capture.is_some());
        let time = world.resource::<VisualTime>();
        assert!(time.frozen && time.seconds == 2.0);
        let off = Settings::default().effective_effects(true);
        assert_eq!(*world.resource::<Effects>(), off);
        assert!(world.contains_resource::<render::atlas::Font>());
        // No run: the main menu is open, and the keys wait for the first frame's router.
        assert!(!client.screens.is_empty());
        let keys = &client.keys.0;
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].text.as_deref(), Some("x"));
        assert_eq!(keys[1].logical_key, Key::Enter);
    }

    // `--fire` and `--look` start a run in their mode.
    #[test]
    fn a_run_starts_in_the_mode_the_command_line_asks_for() {
        let start = |flags: &[&str]| {
            let args = args(flags);
            let start = Start {
                content: content(),
                settings_store: SettingsStore::default(),
                settings: Settings::default(),
                bindings: Bindings::default(),
                graveyard: GraveyardStore::default(),
                notice: None,
                run: Some(game()),
            };
            Client::new(&args, start, &mut World::new())
        };
        let plain = start(&[]);
        assert!(plain.screens.is_empty() && **plain.mode == InputMode::Normal);
        assert!(matches!(**start(&["--fire"]).mode, InputMode::Aim(_)));
        let at = ascmearc_core::Pos::new(3, 4);
        assert_eq!(**start(&["--look", "3,4"]).mode, InputMode::Look(at));
    }

    // What `PreUpdate` did before the client had its own edges: each frame begins with the
    // pushed layers empty and the effects the settings ask for (or none, by the flag).
    #[test]
    fn a_frame_begins_empty_with_the_effects_of_the_settings() {
        let mut world = world();
        let mut client = client();
        let glyph = render::free_glyph::FreeGlyph {
            pos: Vec2::ZERO,
            ch: '@',
            color: LinearRgba::WHITE,
            scale: 1.0,
            slant: 0.0,
            turn: 0.0,
        };
        client.map.free.push(glyph);
        let first = client.frame(&mut world, &[], 0.0);
        assert_eq!(first.glyphs.vertices, Some(Vec::new()), "pushed last frame");
        assert!(first.post.bloom);

        client.settings.effects.glow = false;
        assert!(!client.frame(&mut world, &[], 0.0).post.bloom);
        client.settings.effects.glow = true;
        assert!(client.frame(&mut world, &[], 0.0).post.bloom);
        client.reduced_effects = true;
        assert!(!client.frame(&mut world, &[], 0.0).post.bloom);
    }

    // What `Last` did: a change in the settings is on disk in its frame, and the frame asked
    // to close saves the run and tells the host to go.
    #[test]
    fn a_frame_writes_the_settings_and_the_last_one_saves_the_run() {
        let mut world = world();
        let (mut client, dir) = client_in("client");
        let (settings, save) = (dir.join("settings.toml"), dir.join("saves/tamsin-1.sav"));

        // The values the client started with are not written; a change is, in its frame.
        assert!(!client.frame(&mut world, &[], 0.0).quit);
        assert!(!settings.exists() && !save.exists());
        client.settings.font_px = 20;
        assert!(!client.frame(&mut world, &[], 0.0).quit);
        assert!(settings.is_file() && !save.exists());
        // So is a change of the keys alone, and nothing is written when neither changed.
        std::fs::remove_file(&settings).expect("the settings file");
        assert!(!client.frame(&mut world, &[], 0.0).quit);
        assert!(!settings.exists(), "nothing changed");
        client.bindings.0.pop();
        client.frame(&mut world, &[], 0.0);
        assert!(settings.is_file());

        // A run is saved in its first frame (the autosave), and not again while its turn and
        // level stand; the frame asked to close saves it.
        client.run = Some(run());
        client.frame(&mut world, &[], 0.0);
        assert!(save.is_file(), "a new run is on the list at once");
        std::fs::remove_file(&save).expect("the save");
        assert!(!client.frame(&mut world, &[], 0.0).quit);
        assert!(!save.exists(), "autosaved once");
        let last = client.frame(&mut world, &[InputEvent::CloseRequested], 0.0);
        assert!(last.quit && save.is_file());
        assert!(!client.frame(&mut world, &[], 0.0).quit, "asked once");
        std::fs::remove_dir_all(&dir).expect("the test's folder");
    }

    // The queues: what the frame's input asked is applied in that frame, once.
    #[test]
    fn a_frame_applies_the_actions_its_input_asked_for() {
        let mut world = world();
        let mut client = client();
        client.run = Some(run());
        client.frame(&mut world, &[], 0.0);
        let before = client.run.as_ref().expect("the run").revision();
        client.frame(&mut world, &[], 0.0);
        let run = client.run.as_ref().expect("the run");
        assert_eq!((run.applied, run.revision()), (0, before), "nothing asked");

        // The Wait key, twice in one frame.
        let wait = [press(KeyCode::KeyS, "s"), press(KeyCode::KeyS, "s")];
        client.frame(&mut world, &wait, 0.0);
        let run = client.run.as_ref().expect("the run");
        assert_eq!((run.applied, run.world.turn()), (2, 2));
        assert_ne!(run.revision(), before, "the run changed");
        assert_eq!(run.made(), before, "and is the same run");
        let after = run.revision();
        client.frame(&mut world, &[], 0.0);
        let run = client.run.as_ref().expect("the run");
        assert_eq!((run.applied, run.revision()), (2, after), "applied once");
    }

    // Save and quit: the run is saved by the command, the frame says `quit`, and the frame's
    // end does not save again.
    #[test]
    fn save_and_quit_saves_once_and_ends_the_client() {
        let mut world = world();
        let (mut client, dir) = client_in("client-quit");
        let save = dir.join("saves/tamsin-1.sav");
        client.run = Some(run());
        assert!(!client.frame(&mut world, &[], 0.0).quit);
        std::fs::remove_file(&save).expect("the autosave");

        // The pause menu's Quit (its last row), then Yes in the dialog.
        let quit = [
            press(KeyCode::Escape, ""),
            press(KeyCode::ArrowUp, ""),
            press(KeyCode::Enter, ""),
        ];
        assert!(!client.frame(&mut world, &quit, 0.0).quit);
        assert!(!save.exists(), "asked first");
        let last = client.frame(&mut world, &[press(KeyCode::KeyY, "y")], 0.0);
        assert!(last.quit && save.is_file() && client.saving.saved_to_quit());
        assert!(!client.frame(&mut world, &[], 0.0).quit, "asked once");
        std::fs::remove_dir_all(&dir).expect("the test's folder");
    }

    // The bridge: while the legacy systems run they have the client's state as resources, and
    // what they leave is the client's.
    #[test]
    fn the_legacy_systems_borrow_the_state_and_the_client_takes_it_back() {
        let mut world = world();
        let (mut client, dir) = client_in("client-bridge");
        client.run = Some(run());
        client.frame(&mut world, &[], 0.0);
        assert!(!world.contains_resource::<Tracked<Settings>>());
        assert!(!world.contains_resource::<Tracked<Game>>());

        let mut once = true;
        world.schedule_scope(ClientFrame, |_, schedule| {
            schedule.add_systems(move |world: &mut World| {
                assert!(world.contains_resource::<Tracked<Game>>());
                assert!(world.contains_resource::<Tracked<ScreenStack>>());
                assert!(world.contains_resource::<Tracked<InputMode>>());
                if std::mem::take(&mut once) {
                    world.resource_mut::<Tracked<Settings>>().font_px = 20;
                }
            });
        });
        client.frame(&mut world, &[], 0.0);
        assert!(client.run.is_some() && !world.contains_resource::<Tracked<Game>>());
        assert_eq!(client.settings.font_px, 20);
        assert!(dir.join("settings.toml").is_file(), "written in its frame");
        std::fs::remove_dir_all(&dir).expect("the test's folder");
    }

    // A menu's choice starts a run and leaves it: the run is the client's in the frame of the
    // choice, saved at once, and gone with the map it left on screen.
    #[test]
    fn a_choice_starts_and_leaves_the_run_in_its_frame() {
        let mut world = world();
        let (mut client, dir) = client_in("client-choice");
        std::fs::create_dir_all(dir.join("saves")).expect("the saves' folder");
        client
            .saves
            .save_run("tamsin-1", &run().world)
            .expect("saved");
        client.open_startup_screens();
        assert_eq!(client.screens.names(), [ScreenName::Main]);

        // Continue is the main menu's first row once someone is saved.
        client.frame(&mut world, &[press(KeyCode::Enter, "")], 0.0);
        assert!(client.run.is_some() && client.screens.is_empty());
        client.map.grid.clip = Rect::new(0.0, 0.0, 8.0, 8.0);

        // The pause menu's Save and return to the menu, its row before Quit.
        let leave = [
            press(KeyCode::Escape, ""),
            press(KeyCode::ArrowUp, ""),
            press(KeyCode::ArrowUp, ""),
            press(KeyCode::Enter, ""),
            press(KeyCode::KeyY, "y"),
        ];
        client.frame(&mut world, &leave, 0.0);
        assert!(client.run.is_none());
        assert_eq!(client.screens.names(), [ScreenName::Main]);
        assert_eq!(client.map.grid.clip, Rect::default());
        std::fs::remove_dir_all(&dir).expect("the test's folder");
    }

    // The map's presentation is the client's own (step 5c): a run is drawn, lit, and its
    // glyphs pushed with nothing of the map in the legacy world, and a frame in which nothing
    // moved carries none of it again (every skip is where it was).
    #[test]
    fn a_run_is_shown_on_the_map_and_a_still_frame_carries_none_of_it_again() {
        let mut world = world();
        let mut client = client();
        client.run = Some(run());
        let resized = InputEvent::Resized {
            size: [800, 600],
            scale: 1.0,
        };
        let first = client.frame(&mut world, &[resized], 0.0);
        let cells = first.map.cells.expect("the map, drawn");
        assert!(cells.size[0] > 1 && cells.glyphs.iter().any(|&b| b != 0));
        assert!(first.light.is_some(), "the light, composited");
        let quads = first.glyphs.vertices.expect("the free glyphs");
        assert!(!quads.is_empty(), "the player's glyph at least");
        assert!(
            !world.contains_resource::<render::grid::MapGrid>(),
            "taken back"
        );

        let still = client.frame(&mut world, &[], 0.0);
        assert!(still.map.cells.is_none() && still.light.is_none());
        assert_eq!(still.glyphs.vertices, None);
        assert_eq!(still.map.params, first.map.params);
    }

    #[test]
    fn a_frame_carries_what_changed_and_only_that() {
        let mut world = world();
        let mut client = client();
        let resized = |scale| InputEvent::Resized {
            size: [800, 600],
            scale,
        };

        // Before the host has said its size nothing is laid out: one transparent cell.
        let frame = client.frame(&mut world, &[], 0.0);
        assert!(frame.atlas.is_none());
        assert_eq!(frame.ui.cells.unwrap().size, [1, 1]);

        // The first size builds the atlas for its scale and lays the console out by its cell.
        let frame = client.frame(&mut world, &[resized(1.0)], 0.0);
        let atlas = frame.atlas.expect("a new atlas");
        let [w, h] = frame.ui.params.cell_size.map(|v| v as u32);
        let columns = frame.ui.params.atlas_columns;
        assert_eq!(atlas.crisp.size[0], columns * w);
        assert_eq!(
            atlas.crisp.pixels.len() as u32,
            columns * w * atlas.crisp.size[1]
        );
        let supersample = frame.ui.params.supersample;
        assert_eq!(atlas.smooth.size, atlas.crisp.size.map(|v| v * supersample));
        assert_eq!(frame.ui.params.grid_size, [800 / w, 600 / h]);
        let cells = frame.ui.cells.expect("the resized console");
        assert_eq!(cells.size, frame.ui.params.grid_size);
        for texture in [&cells.glyphs, &cells.fg, &cells.bg, &cells.anims] {
            assert_eq!(texture.len() as u32, cells.size[0] * cells.size[1] * 4);
        }
        assert!(frame.anims.is_some());

        // Nothing changed: the parameters alone.
        let frame = client.frame(&mut world, &[], 0.0);
        assert!(frame.atlas.is_none() && frame.anims.is_none());
        assert!(frame.ui.cells.is_none() && frame.map.cells.is_none() && frame.light.is_none());
        assert!(frame.glyphs.vertices.is_none() && frame.glyphs.sky.is_none());
        assert!(frame.glow.vertices.is_none() && frame.glow.atlas.is_none());
        assert_eq!(frame.glyphs.params.cell_size, frame.ui.params.cell_size);
        assert_eq!(frame.ui.params.grid_size, [800 / w, 600 / h]);

        // A new scale is a new font size: a new atlas, table, and layout.
        let frame = client.frame(&mut world, &[resized(2.0)], 0.0);
        assert!(frame.atlas.is_some() && frame.anims.is_some() && frame.ui.cells.is_some());
        assert_eq!(frame.ui.params.cell_size[0], w as f32 * 2.0);
    }

    // A host that lost its textures and buffers gets every "only when changed" payload again
    // in the next frame, the same as it had, and then only what changes.
    #[test]
    fn a_lost_surface_gets_everything_again() {
        let mut world = world();
        // A map laid out, as a run has: the glowing glyphs' atlas is made for its cell.
        let mut client = client();
        let glows = &mut client.map.glows;
        (glows.cell_height, glows.glyph_px) = (22.0, 18.0);
        let resized = InputEvent::Resized {
            size: [800, 600],
            scale: 1.0,
        };
        let first = client.frame(&mut world, &[resized], 0.0);
        let idle = client.frame(&mut world, &[], 0.0);
        assert!(idle.atlas.is_none() && idle.glow.atlas.is_none());

        let again = client.frame(&mut world, &[InputEvent::SurfaceLost], 0.0);
        assert!(again.atlas.is_some() && again.atlas == first.atlas);
        assert!(again.anims.is_some() && again.anims == first.anims);
        assert!(again.ui.cells.is_some() && again.ui.cells == first.ui.cells);
        assert!(again.map.cells.is_some() && again.map.cells == first.map.cells);
        assert!(again.light.is_some());
        assert_eq!(again.glyphs.vertices, Some(Vec::new()));
        assert!(again.glyphs.sky.is_some());
        assert_eq!(again.glow.vertices, Some(Vec::new()));
        assert!(again.glow.atlas.is_some() && again.glow.atlas == first.glow.atlas);
        assert_eq!(again.ui.params, first.ui.params, "laid out as it was");

        // Asked once: the next frame is an idle one again.
        let after = client.frame(&mut world, &[], 0.0);
        assert!(after.atlas.is_none() && after.anims.is_none() && after.light.is_none());
        assert!(after.ui.cells.is_none() && after.map.cells.is_none());
        assert!(after.glyphs.vertices.is_none() && after.glyphs.sky.is_none());
        assert!(after.glow.vertices.is_none() && after.glow.atlas.is_none());
    }

    #[test]
    fn frozen_time_stands_still() {
        let mut world = world();
        world.insert_resource(VisualTime {
            seconds: 1.0,
            frozen: true,
        });
        client().frame(&mut world, &[], 0.5);
        assert_eq!(world.resource::<VisualTime>().seconds, 1.0);
    }

    #[test]
    fn the_capture_is_asked_for_once_in_its_frame() {
        let mut world = world();
        let mut client = Client {
            capture: Some(("shot.png".into(), 3)),
            ..client()
        };
        let asked: Vec<bool> = (0..5)
            .map(|_| client.frame(&mut world, &[], 0.0).capture.is_some())
            .collect();
        assert_eq!(asked, [false, false, true, false, false]);
    }
}
