//! A client for the tests of other modules (the screens', the screen snapshots'): one made
//! without a host, and what a test reads of it and sets in it. The steps themselves are the
//! client's own (`client/steps.rs`); nothing here is another way through them.

use super::bridge::Lent;
use super::queue::Queue;
use super::watch::{Seen, Tracked};
use super::{Client, steps};
use crate::cli::Args;
use crate::frontend::KeyInput;
use crate::game::{Game, GameContent, PlayerAction};
use crate::graveyard::GraveyardStore;
use crate::input::{Bindings, FrameInput, Held, InputMode};
use crate::save::{SaveCommand, SaveStore, Saving};
use crate::settings::{Persisted, Settings, SettingsStore};
use crate::ui::presentation::MapPresentation;
use crate::ui::{LastTarget, ScreenStack};
use ascmearc_core::content::Content;
use bevy::prelude::World;
use std::sync::Arc;

impl Client {
    /// A client of the command line `args` on `content`, in `run` or with none, with the
    /// settings' defaults and nowhere to write them, the saves where `args` say, and no
    /// screen open (`open_startup_screens` opens what `args` ask for).
    pub(crate) fn for_test(args: &Args, content: Arc<Content>, run: Option<Game>) -> Self {
        Self {
            args: args.clone(),
            capture: None,
            frames: 0,
            surface: None,
            resend: false,
            reduced_effects: false,
            content: Lent::new(GameContent(content).into()),
            run: run.map(Tracked::new),
            saves: SaveStore::from_args(args),
            saving: Saving::default(),
            graveyard: GraveyardStore::default(),
            settings: Lent::default(),
            settings_store: SettingsStore::default(),
            bindings: Lent::default(),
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

    /// Runs `systems` in the `legacy` world with the client's state lent to it, as the
    /// presentation's run in a frame: for the systems that have not become methods yet.
    pub(crate) fn present(&mut self, legacy: &mut World, systems: impl FnOnce(&mut World)) {
        self.lend(legacy);
        systems(legacy);
        self.take_back(legacy);
    }
}
