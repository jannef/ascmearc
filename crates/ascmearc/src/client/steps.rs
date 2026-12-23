//! The client's steps over its own state (`docs/dev/client.md`): the start's (the screens and the keys the command line asks for),
//! the input's ([`Client::input`]: the keys are routed and a menu's choice is applied), the
//! screens that follow the run ([`Client::follow`]), and the UI's draw
//! ([`Client::draw`]).
//!
//! Each is a method that borrows the fields its function needs, and they run in the order
//! [`Client::frame`] calls them, which is the order their schedules kept.

use super::Client;
use super::watch::{Seen, Tracked};
use crate::input::{self, FrameInput, Gameplay, InputMode, pointer};
use crate::ui::screens::{self, Chosen, Screens};
use crate::ui::{Shown, controls_screen, encounter, more, parting};
use ascmearc_simulation::Pos;
use glam::Vec2;

/// What the screens that follow the run remember between frames: the run, the settings, and
/// the screen stack as each of them last saw them (`client/watch.rs`).
#[derive(Debug, Default)]
pub(super) struct Follow {
    refresh: [Seen; 2],
    run_start: Seen,
    end: Seen,
    encounter: Seen,
    parting: [Seen; 2],
    level_up: Seen,
    more: more::Waited,
}

/// The screen stack of `$client` with what opening a screen reads. A macro, so that the
/// borrows are of the fields it names and the rest of the client stays free beside it.
macro_rules! screens {
    ($client:ident) => {
        Screens::new(
            &mut $client.screens,
            &$client.content,
            &$client.saves,
            &$client.settings_store,
            &$client.graveyard,
            &$client.args,
            $client.run.as_ref(),
        )
    };
}

impl Client {
    /// The client's start (`Client::new`): the screens the command line asks for are open
    /// before the first frame, the main menu with `notice`; `--fire` and `--look` open their
    /// mode, and `--keys` waits as the presses of the frame `--keys-after-frames` names.
    pub(super) fn start(&mut self, notice: Option<&str>) {
        screens::open_startup_screens(&mut screens!(self), notice);
        if let Some(mode) = input::mode_at_startup(&self.args, self.run.as_deref()) {
            *self.mode = mode;
        }
        input::press_keys_at_startup(&self.args, &mut self.startup_keys);
    }

    /// A frame's beginning: nothing is asked yet of its later steps.
    pub(crate) fn begin(&mut self) {
        self.actions.clear();
        self.save_commands.clear();
        self.choices.clear();
        self.ui.clear();
    }

    /// The frame's input: a keymap the browser's file picker delivered is taken, the keys are
    /// routed to the screens or to play, and a menu's choice is applied (a run started,
    /// resumed, or left, and one that was left is taken off the map; the Mods screen's Apply).
    /// What they ask of the run and of the saves waits in the client's queues. `console` is
    /// the UI console's size (columns, rows).
    ///
    /// Returns what the choice asks beyond the client's own state: to end the process.
    pub(crate) fn input(&mut self, console: Option<(u32, u32)>) -> Chosen {
        controls_screen::receive_keymap(&mut self.bindings, &mut self.screens);
        self.route_keys(console);
        let chosen = self.apply_choice();
        #[cfg(not(target_arch = "wasm32"))]
        crate::mods::apply(
            &self.choices,
            &self.args,
            &mut self.content,
            &mut self.settings,
            &mut self.screens,
        );
        chosen
    }

    /// What the mouse did this frame (`input::pointer`): the keys it pressed, before the
    /// keyboard's, and on the map where it points and clicked.
    pub(crate) fn point(&mut self) {
        let (layout, hot) = (&self.rendering.layout, &self.console.hot);
        let mode = self.screens.is_empty().then_some(*self.mode);
        let FrameInput(keys, click) = &mut self.keys;
        let (run, grid, own) = (self.run.as_ref(), &self.map.grid, &mut self.mode);
        let on_map = |at: Option<Vec2>, clicked| {
            let Some(run) = run else { return };
            let view = run.world.perception();
            let on_level =
                |p: &Pos| (0..view.width()).contains(&p.x) && (0..view.height()).contains(&p.y);
            let at = at.and_then(|at| grid.pos_at(at)).filter(on_level);
            // A click anywhere stops a run.
            let at = if run.world.run_pending() {
                Some(run.world.player_pos())
            } else {
                pointer::hover(own, at);
                at
            };
            *click = at.filter(|_| clicked);
        };
        let pressed = (self.pointer).presses(layout, hot, &self.held, mode, on_map);
        keys.splice(0..0, pressed);
        // The line of fire is found at once, a way to walk once the mouse rests.
        if mode.is_some_and(|was| was != *self.mode) && !matches!(*self.mode, InputMode::Aim(_)) {
            self.map.mouse_moved(self.rendering.visual.seconds);
        }
    }

    /// Routes the frame's key presses (`input::route_keys`, their one reader).
    pub(crate) fn route_keys(&mut self, console: Option<(u32, u32)>) {
        let mut play = Gameplay {
            args: &self.args,
            game: self.run.as_ref(),
            mode: &mut self.mode,
            last: &mut self.last_target,
            held: &self.held,
            overlays: &mut self.overlays,
            actions: &mut self.actions,
            saves: &mut self.save_commands,
            ui: &mut self.ui,
            console,
        };
        input::route_keys(
            &mut self.keys,
            &mut screens!(self),
            &mut self.settings,
            &mut self.bindings,
            &mut play,
            &mut self.choices,
        );
    }

    /// Leaves the run, on screen too: the UI's drawing state is made anew, as the map's is when
    /// the title takes its layers (`MapPresentation::take`).
    pub(crate) fn leave_run(&mut self) {
        self.run = None;
        self.drawn = Default::default();
    }

    /// Applies the frame's menu choices (`screens::apply_choice`): the run they started or
    /// resumed is the client's from here on, and one they left is gone, from the map too.
    pub(crate) fn apply_choice(&mut self) -> Chosen {
        let mut chosen = screens::apply_choice(
            &self.choices,
            &mut screens!(self),
            &mut self.mode,
            &mut self.save_commands,
        );
        if chosen.left {
            self.leave_run();
        }
        if let Some(run) = chosen.run.take() {
            self.run = Some(Tracked::new(run));
        }
        chosen
    }

    /// The screens follow the run as the frame's actions left it, in this order: the open ones
    /// read it again, then what it opens (the story as a run begins, the dialogue, what was
    /// identified, the death screen, the end screen, an encounter's question, a parting's, the level-up
    /// screen), and the message line waits at `--more--` (`cols` is the UI console's width).
    /// Nothing without a run.
    pub(crate) fn follow(&mut self, cols: u32) {
        if self.run.is_none() {
            return;
        }
        self.refresh_screens();
        self.on_run_start();
        self.converse();
        self.show_identified();
        self.on_end();
        self.on_encounter();
        self.on_parting();
        self.on_level_up();
        self.wait_at_more(cols);
    }

    pub(crate) fn refresh_screens(&mut self) {
        if let Some(run) = &self.run {
            let watch = &mut self.follow.refresh;
            screens::refresh(run, &self.settings, &mut self.screens, watch);
        }
    }

    pub(crate) fn on_run_start(&mut self) {
        screens::on_run_start(&mut screens!(self), &mut self.follow.run_start);
    }

    pub(crate) fn converse(&mut self) {
        screens::converse(&self.actions, &mut screens!(self));
    }

    pub(crate) fn show_identified(&mut self) {
        screens::show_identified(&self.actions, &mut screens!(self));
    }

    pub(crate) fn on_end(&mut self) {
        screens::on_end(&mut screens!(self), &mut self.follow.end);
    }

    fn on_encounter(&mut self) {
        encounter::on_encounter(&mut screens!(self), &mut self.follow.encounter);
    }

    fn on_parting(&mut self) {
        parting::on_parting(&mut screens!(self), &mut self.follow.parting);
    }

    fn on_level_up(&mut self) {
        screens::on_level_up(&mut screens!(self), &mut self.follow.level_up);
    }

    pub(crate) fn wait_at_more(&mut self, cols: u32) {
        if let Some(run) = &self.run {
            let waited = &mut self.follow.more;
            more::wait(run, cols, &self.bindings, &mut self.mode, waited);
        }
    }

    /// The UI's draw (`ui::draw`): the UI console shows the gameplay UI over a run and the top
    /// screen over that, drawn again when something it shows changed. Of the map's
    /// presentation it reads the map grid's `level_origin`, the level position at the map's
    /// top-left this frame, and of the layout its number (`ConsoleLayout::generation`).
    pub(crate) fn draw(&mut self) {
        let shown = Shown {
            game: self.run.as_ref(),
            stack: &self.screens,
            limits: self.content.3.particles.limits(),
            mode: &self.mode,
            settings: &self.settings,
            bindings: &self.bindings,
            overlays: &self.overlays,
            level_origin: self.map.grid.level_origin,
            layout: self.rendering.layout.generation,
            dev: input::dev_keys(&self.args),
            visual: &self.rendering.visual,
            motion: self.rendering.effects.motion,
        };
        crate::ui::draw(&shown, &mut self.drawn, &mut self.console);
    }
}
