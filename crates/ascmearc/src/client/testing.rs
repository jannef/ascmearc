//! A client for the tests of other modules (the screens', the screen snapshots'): one made
//! without a host, and what a test reads of it and sets in it. The steps themselves are the
//! client's own (`client/steps.rs`); nothing here is another way through them.

use super::queue::Queue;
use super::watch::{Seen, Tracked};
use super::{Client, steps};
use crate::cli::Args;
use crate::frontend::{InputEvent, KeyInput};
use crate::game::{Game, GameContent, PlayerAction};
use crate::graveyard::GraveyardStore;
use crate::input::pointer::Pointer;
use crate::input::{Bindings, FrameInput, Held, InputMode};
use crate::render::Rendering;
use crate::render::atlas::Font;
use crate::render::console::Console;
use crate::render::grid::MapGrid;
use crate::save::{SaveCommand, SaveStore, Saving};
use crate::settings::{Persisted, Settings, SettingsStore};
use crate::test_support::GAME;
use crate::ui::presentation::MapPresentation;
use crate::ui::{LastTarget, ScreenStack};
use ascmearc_simulation::content::Content;
use std::sync::{Arc, LazyLock};

/// The font, parsed once for every test's client.
static FONT: LazyLock<Font> = LazyLock::new(|| Font::load().expect("the bundled font is valid"));

impl Client {
    /// A client of the command line `args` on `content`, in `run` or with none, with the
    /// settings' defaults and nowhere to write them, the saves where `args` say, and no
    /// screen open (`open_startup_screens` opens what `args` ask for).
    pub(crate) fn for_test(args: &Args, content: Arc<Content>, run: Option<Game>) -> Self {
        let quality = (crate::test_support::GAME.3.particles.limits())
            .quality(Settings::default().graphics_quality);
        Self {
            args: args.clone(),
            capture: None,
            frames: 0,
            surface: None,
            resend: false,
            reduced_effects: args.reduced_effects,
            machine: super::quality::Machine::default(),
            motion: super::pace::Motion::default(),
            content: GameContent(content, GAME.1.clone(), GAME.2.clone(), GAME.3.clone()).into(),
            run: run.map(Tracked::new),
            shown: 0.0,
            saves: SaveStore::from_args(args),
            saving: Saving::default(),
            graveyard: GraveyardStore::default(),
            settings: Tracked::default(),
            settings_store: SettingsStore::default(),
            bindings: Tracked::default(),
            persisted: Persisted::default(),
            language: Seen::default(),
            keys: FrameInput::default(),
            startup_keys: FrameInput::default(),
            held: Held::default(),
            pointer: Pointer::default(),
            late_click: 0.0,
            mode: Tracked::default(),
            last_target: LastTarget::default(),
            overlays: Tracked::default(),
            screens: Tracked::default(),
            console: Console::default(),
            rendering: Rendering::new(args, &Settings::default(), &quality, FONT.clone()),
            drawn: crate::ui::Drawn::default(),
            follow: steps::Follow::default(),
            map: MapPresentation::default(),
            actions: Queue::default(),
            save_commands: Queue::default(),
            choices: Queue::default(),
            ui: Queue::default(),
            sound: crate::audio::Sound::new(args.no_audio),
        }
    }

    /// The same client with its saves in `saves`.
    pub(crate) fn with_saves(mut self, saves: SaveStore) -> Self {
        self.saves = saves;
        self
    }

    /// The same client with its fallen in `graveyard`.
    pub(crate) fn with_graveyard(mut self, graveyard: GraveyardStore) -> Self {
        self.graveyard = graveyard;
        self
    }

    /// Opens the screens the command line asks for, as the client's start does.
    pub(crate) fn open_startup_screens(&mut self) {
        self.start(None);
    }

    /// A key event of the next frame.
    pub(crate) fn key(&mut self, key: KeyInput) {
        self.keys.0.push(key);
    }

    /// What the mouse did in the next frame.
    pub(crate) fn mouse(&mut self, events: &[InputEvent]) {
        let cell = self.rendering.layout.cell.y;
        events
            .iter()
            .for_each(|event| self.pointer.read(event, cell));
    }

    /// The keys held down, to set.
    pub(crate) fn held_mut(&mut self) -> &mut Held {
        &mut self.held
    }

    pub(crate) fn run(&self) -> Option<&Tracked<Game>> {
        self.run.as_ref()
    }

    pub(crate) fn run_mut(&mut self) -> Option<&mut Tracked<Game>> {
        self.run.as_mut()
    }

    pub(crate) fn mode(&self) -> &InputMode {
        &self.mode
    }

    pub(crate) fn screens(&self) -> &ScreenStack {
        &self.screens
    }

    pub(crate) fn screens_mut(&mut self) -> &mut ScreenStack {
        &mut self.screens
    }

    pub(crate) fn settings(&self) -> &Settings {
        &self.settings
    }

    pub(crate) fn bindings(&self) -> &Bindings {
        &self.bindings
    }

    pub(crate) fn bindings_mut(&mut self) -> &mut Bindings {
        &mut self.bindings
    }

    pub(crate) fn args(&self) -> &Args {
        &self.args
    }

    /// The actions this frame's input asked for.
    pub(crate) fn actions(&self) -> &Queue<PlayerAction> {
        &self.actions
    }

    /// What this frame's input asked of the saves.
    pub(crate) fn save_commands(&self) -> &Queue<SaveCommand> {
        &self.save_commands
    }

    /// Applies the actions this frame's input asked for to the run, as the frame does.
    pub(crate) fn apply_actions(&mut self) {
        if let Some(run) = &mut self.run {
            crate::game::apply_queued(self.actions.read(), run);
        }
    }

    /// The UI console as it was last drawn (`Client::draw`).
    pub(crate) fn console(&self) -> &Console {
        &self.console
    }

    /// The map grid as the last frame's presentation placed and drew it (`Client::frame`).
    pub(crate) fn map_grid(&self) -> &MapGrid {
        &self.map.grid
    }

    /// The same client with a UI console of `cols` by `rows` cells, as a layout would fit it
    /// on a surface with a pixel a cell.
    pub(crate) fn with_console(mut self, cols: u32, rows: u32) -> Self {
        self.console.resize(cols, rows);
        self.rendering.layout.cell = glam::UVec2::ONE;
        self
    }
}
