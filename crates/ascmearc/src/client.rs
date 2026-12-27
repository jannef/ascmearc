//! The client: the game as its host sees it, one [`Client::frame`] call a frame
//! (`docs/dev/client.md`).
//!
//! A host (the engine's, `ascmearc_host`, which `ascmearc-app`'s binary runs it on)
//! translates what happened at its window into [`InputEvent`]s, calls [`Client::frame`], and
//! shows the [`Frame`] it gets back. It knows nothing else of the client.
//!
//! **The client is plain Rust state**: the run, the saves, the settings, the keys, the content, the queues
//! between the frame's steps, the frame's keys and the input mode, the screen stack, the
//! graveyard, the map's presentation ([`MapPresentation`]), the UI console, and what the
//! rendering keeps ([`Rendering`]: the layout, the atlas, the clock) are fields of [`Client`],
//! and the frame's steps are plain calls in [`Client::frame`] (the input's, the screens', and
//! the UI's draw are in [`steps`]).
//!
//! **The client's whole life is [`Client::new`] and [`Client::frame`]**: what starts it, what
//! begins and ends each frame, and what it does before the process ends are steps of those
//! two, in the order written there, and no schedule of the host's runs any of it.

mod capture;
mod pace;
mod quality;
pub mod queue;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod sound_tests;
mod steps;
#[cfg(test)]
pub mod testing;
pub mod watch;

use crate::cli::Args;
use crate::frontend::{ButtonState, CaptureRequest, Frame, InputEvent, KeyInput};
use crate::game::{Game, GameContent, PlayerAction};
use crate::graveyard::GraveyardStore;
use crate::input::pointer::Pointer;
use crate::input::{Bindings, FrameInput, Held, InputMode};
use crate::render::atlas::Font;
use crate::render::console::Console;
use crate::render::{Rendering, Surface};
use crate::save::{SaveCommand, SaveStore, Saving};
use crate::settings::{Persisted, Settings, SettingsStore};
use crate::ui::presentation::{MapPresentation, Shared};
use crate::ui::{DevOverlays, LastTarget, MenuChoice, ScreenStack};
use capture::Capture;
use queue::Queue;
use watch::{Seen, Tracked};

/// Seconds after a run ends in which a click still means to stop it.
const LATE_CLICK: f32 = 0.3;

/// What a client starts with: what was loaded before there was one, since a failure there
/// ends the process with a message and no window (`startup.rs`).
pub(crate) struct Start {
    pub content: GameContent,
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

/// How long each five minutes of an hour's wait are shown, in seconds: 0.6 s for the hour.
const WAIT_STEP: f32 = 0.05;

/// The client. See the module's words on what it holds so far.
///
/// The fields that are [`Tracked`] are watched for change ([`watch`]).
pub struct Client {
    /// The command line.
    args: Args,
    /// `--capture` or `--clip`: what is saved, and when; `None` once the last is asked for.
    capture: Option<Capture>,
    /// Frames run (the capture's and `--keys-after-frames`' count).
    frames: u32,
    /// The surface the host draws on, once it has said (`InputEvent::Resized`).
    surface: Option<Surface>,
    /// The host lost what the frames gave it (`InputEvent::SurfaceLost`): the next frame
    /// carries everything again.
    resend: bool,
    /// `--reduced-effects`: every effect off, whatever the settings say.
    reduced_effects: bool,
    /// The host's GPU, for the graphics quality the game picks (`quality.rs`).
    machine: quality::Machine,
    /// What the host holds of the frames so far, as far as it moves (`pace.rs`).
    motion: pace::Motion,
    /// The content every run is made of; the Mods screen's Apply swaps it.
    content: Tracked<GameContent>,
    /// The run in progress; `None` on the main menu.
    run: Option<Tracked<Game>>,
    /// Seconds the last step of an hour's wait has been shown ([`WAIT_STEP`]).
    shown: f32,
    /// Where the saves are.
    saves: SaveStore,
    /// What saving remembers between frames (the autosave's last, the quit that saved).
    saving: Saving,
    /// Where the fallen are remembered.
    graveyard: GraveyardStore,
    settings: Tracked<Settings>,
    /// Where the settings file is.
    settings_store: SettingsStore,
    /// The keys.
    bindings: Tracked<Bindings>,
    /// The settings and the keys as they were last looked at to be written.
    persisted: Persisted,
    /// The settings whose language is shown.
    language: Seen,
    /// The key events of the frame that the router has not read yet.
    keys: FrameInput,
    /// `--keys`' presses, until the frame `--keys-after-frames` names takes them.
    startup_keys: FrameInput,
    /// The physical keys held down.
    held: Held,
    /// The mouse, which presses keys on what is drawn.
    pointer: Pointer,
    /// Seconds left in which a click is for the run that just ended.
    late_click: f32,
    /// What keys mean in play: plain play, a prompt, look mode, aiming, `--more--`.
    mode: Tracked<InputMode>,
    /// The last target the player loosed a missile at.
    last_target: LastTarget,
    /// Which developer overlays are on.
    overlays: Tracked<DevOverlays>,
    /// Every open screen, bottom to top.
    screens: Tracked<ScreenStack>,
    /// The UI console: what the UI's draw writes, the layout fits to the surface, and the
    /// frame carries.
    console: Console,
    /// What the rendering keeps from frame to frame: where the console sits, the glyph atlas
    /// and its font, the animation table, the visual clock, and the effect switches.
    rendering: Rendering,
    /// What the UI's draw last drew for.
    drawn: crate::ui::Drawn,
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
    /// What the interface did this frame, for its sounds (`crate::audio::Ui`).
    ui: Queue<crate::audio::Ui>,
    /// What should be heard: the levels, the mixer's numbers, the sound set
    /// (`crate::audio`). Nothing of a sound is made on this thread.
    sound: crate::audio::Sound,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client").finish_non_exhaustive()
    }
}

impl Client {
    /// Starts the client with what `start` loaded: the font, the effects, and the visual clock
    /// ([`Rendering::new`]); the screens the command line asks for; `--fire`, `--look`, and
    /// `--keys`. Then the warnings held since the start are logged.
    pub(crate) fn new(args: &Args, start: Start) -> Self {
        let saves = SaveStore::from_args(args);
        // The atlas's characters, so that the font holds what it draws (the content's glyphs).
        let chars = crate::render::atlas::glyph_set(start.content.glyphs());
        let font = Font::of(&chars).expect("the bundled font is valid");
        let quality = (start.content.3.particles.limits()).quality(start.settings.graphics_quality);
        let mut client = Self {
            args: args.clone(),
            capture: Capture::from_args(args),
            frames: 0,
            surface: None,
            resend: false,
            reduced_effects: args.reduced_effects,
            machine: quality::Machine::default(),
            motion: pace::Motion::default(),
            content: start.content.into(),
            run: start.run.map(Tracked::new),
            shown: 0.0,
            saving: Saving::default(),
            saves,
            graveyard: start.graveyard,
            rendering: Rendering::new(args, &start.settings, &quality, font),
            settings: start.settings.into(),
            settings_store: start.settings_store,
            bindings: start.bindings.into(),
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
            drawn: crate::ui::Drawn::default(),
            follow: steps::Follow::default(),
            map: MapPresentation::default(),
            actions: Queue::default(),
            save_commands: Queue::default(),
            choices: Queue::default(),
            ui: Queue::default(),
            sound: crate::audio::Sound::new(args.no_audio),
        };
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
    pub fn frame(&mut self, input: &[InputEvent], dt: f32) -> Frame {
        self.held.read(input);
        let (after, every) = (self.args.keys_after_frames, self.args.keys_every_frames);
        if every == 0 && self.frames == after {
            // `--keys`' presses, before the host's of the same frame.
            self.keys.0.append(&mut self.startup_keys.0);
        } else if every > 0
            && self.frames >= after
            && (self.frames - after).is_multiple_of(every)
            && !self.startup_keys.0.is_empty()
        {
            // `--keys-every-frames`: one press at a time.
            self.keys.0.push(self.startup_keys.0.remove(0));
        }
        let mut closing = false;
        let (mut gpu, mut measured) = (None, None);
        for event in input {
            match event {
                InputEvent::Key(key) => self.keys.0.push(key.clone()),
                InputEvent::FocusLost => {}
                InputEvent::PointerMoved(_)
                | InputEvent::PointerLeft
                | InputEvent::PointerPressed(_)
                | InputEvent::Wheel(_) => {
                    self.pointer.read(event, self.rendering.layout.cell.y);
                }
                InputEvent::AudioOpened { .. }
                | InputEvent::AudioClosed
                | InputEvent::AudioStarted { .. }
                | InputEvent::AudioStopped => self.sound.event(event),
                InputEvent::SurfaceLost => self.resend = true,
                InputEvent::CloseRequested => closing = true,
                &InputEvent::Resized { size, scale } => {
                    let size = size.into();
                    self.surface = Some(Surface { size, scale });
                }
                InputEvent::Gpu(info) => gpu = Some(info),
                &InputEvent::FillMeasured(ns) => measured = Some(ns),
            }
        }
        // The writer's first look is at the settings as the client started, before this frame's
        // steps: a pick in the first frame (the host names its GPU in it) is written too.
        (self.persisted).persist(&self.settings, &self.bindings, &self.settings_store);
        self.pick_quality(gpu, measured);
        let dt = match &self.capture {
            Some(capture) => capture.step(self.frames, self.rendering.visual.seconds, dt),
            None => dt,
        };
        let quality = (self.content.3.particles.limits()).quality(self.settings.graphics_quality);
        (self.rendering).begin_frame(dt, self.reduced_effects, &self.settings, &quality);
        self.map.begin();
        self.begin();

        // Everything again, if the host lost what it had: each payload sent "only when it
        // changed" is made anew by the step that packs it.
        let resend = std::mem::take(&mut self.resend);

        // The layout. Nothing is laid out until the host has said how large its surface is.
        if let Some(surface) = self.surface {
            let (content, settings) = (&self.content, &self.settings);
            (self.rendering).layout(surface, resend, content, settings, &mut self.console);
        }

        // The mouse's presses, on what the last frame drew, before the keys.
        self.point();

        // A run under way takes its next step, one a frame (a wait's by the clock), so each is
        // shown; a key pressed stops it after the step it took, and only stops it.
        self.run_on(dt);

        // The input: the keys are routed, and a menu's choice is applied.
        let console = (self.console.cols(), self.console.rows());
        let chosen = self.input(Some(console));
        self.pick_after_reset();

        // What the input asked: the language, the run's actions, then the saves.
        crate::settings::apply_language(&mut self.language, &self.settings);
        let mut quit = closing || chosen.quit;
        if let Some(run) = &mut self.run {
            // The sound stopped for the run (a panic on the host's audio side): told once, in
            // the first frame with a run.
            if self.sound.tell_stopped() {
                run.world.notice(crate::ui::text::sound::STOPPED);
            }
            crate::game::apply_queued(self.actions.read(), run);
            // Leaving with a run under way stops it where it is, so the save holds it ended.
            if closing || chosen.quit {
                run.halt();
            }
            quit |= (self.saving).commands(&self.save_commands, &self.saves, run);
            if !run.world.run_pending() {
                self.saving.autosave(&self.saves, run);
            }
        }

        // The screens follow the run: what it opens, and the wait at `--more--`.
        self.follow(console.0);

        // The presentation, which reads the result: the map's, then the UI's draw over the map
        // as this frame placed it; and the layers are packed.
        let shared = Shared::of(&self.rendering, &self.console, &self.content.3);
        match &self.run {
            // Behind the death screen: the world turns to a paper map and burns away.
            Some(run) if self.screens.shows_death() => {
                let (content, settings) = (&self.content, &self.settings);
                (self.map).present_death(run, content, settings, &self.mode, &self.overlays, shared)
            }
            Some(run) => {
                (self.map).present(run, &self.settings, &self.mode, &self.overlays, shared)
            }
            // No run: the title scene, behind the menu and its screens.
            None => (self.map).present_title(&self.content, &self.settings, shared),
        }
        self.draw();
        let shared = Shared::of(&self.rendering, &self.console, &self.content.3);
        let light = self.map.pack_light(resend);
        let light_params = self.map.light_params();
        let burn = self.map.pack_burn(resend);
        let picture = self.map.pack_picture(resend);
        let glow = self.map.pack_glow(resend, shared);
        let shape = (self.map.shape_tilt(shared), self.content.3.shape_light);
        let glyphs = self.map.pack_glyphs(resend, shared, shape.1.lean);
        let dim = self.map.dim();
        let (settings, content) = (&self.settings, &self.content);
        let particles = (self.map).pack_particles(resend, shared, settings, content, dim);
        // The menu's window as frosted glass over the title scene, and the death
        // screen's and the end screen's over the world where the run ended.
        let effects = &self.rendering.effects;
        let playing = self.run.is_some() && !self.screens.shows_end();
        let quality = self.settings.graphics_quality;
        let frost = crate::ui::frosted::frost(&self.content, effects, quality, playing);
        let (console, grid) = (&mut self.console, &mut self.map.grid);
        let glass = frost.is_some();
        let layers =
            (self.rendering).compose(resend, dim, shape, glass, console, grid, &self.settings);
        let frosts = frost.map_or_else(Vec::new, |frost| {
            let (layout, palette) = (&self.rendering.layout, self.settings.palette);
            crate::ui::frosted::frosts(frost, &self.console, layout, palette)
        });

        // The frame's end: if it is the last one, the run is saved before the host is told to
        // go, and what the frame changed in the settings is written.
        if quit {
            (self.saving).on_quit(&self.saves, self.run.as_deref());
        }
        (self.persisted).persist(&self.settings, &self.bindings, &self.settings_store);

        let (time, effects) = (self.rendering.visual.seconds, self.rendering.effects);
        let (tints, fading) = self.map.pack_tints(effects.screen_fades, time);
        let scale = self.rendering.layout.scale;
        let warp = (self.map).pack_warp(self.run.as_ref(), &self.content.3, &effects, time, scale);
        // Before the capture is asked for: the last capture's frame is quiet too.
        let audio = self.audio(dt);
        let mut frame = Frame {
            time,
            atlas: layers.atlas,
            anims: layers.anims,
            map: layers.map,
            light,
            light_params,
            solid: layers.solid,
            burn,
            keep: self.map.keep_picture,
            picture,
            glow,
            particles,
            glyphs,
            ui: layers.ui,
            post: crate::frontend::Post {
                bloom: effects.glow,
                tints,
                frosts,
                warp,
            },
            quit,
            capture: self.capture_due(),
            audio,
            measure_fill: std::mem::take(&mut self.machine.ask),
            multisampling: self.settings.multisampling,
            run: self.run.is_some(),
            wait: std::time::Duration::ZERO,
        };
        frame.wait = self.wait(&frame, fading);
        frame
    }

    /// The run under way, if any (`Game::begin`): a key pressed this frame (a held key's repeat
    /// too), or a click, stops it after the step it took last, and the frame's presses are taken
    /// from its keys, so it does nothing else; with none, the run takes its next step, an hour's
    /// wait only once its last has been shown for [`WAIT_STEP`] (a capture, which counts frames,
    /// does not hold it). A click within [`LATE_CLICK`] of its end was for it too, and starts no
    /// other. `dt`: the seconds since the last frame.
    fn run_on(&mut self, dt: f32) {
        let Some(run) = self.run.as_mut().filter(|run| run.world.run_pending()) else {
            self.shown = 0.0;
            self.late_click = (self.late_click - dt).max(0.0);
            if self.late_click > 0.0 {
                self.keys.1 = None;
            }
            return;
        };
        self.late_click = LATE_CLICK;
        let pressed = |key: &KeyInput| key.state == ButtonState::Pressed;
        if self.keys.1.take().is_some() || self.keys.0.iter().any(pressed) {
            self.keys.0.retain(|key| !pressed(key));
            run.halt();
            return;
        }
        if run.waits() && self.capture.is_none() {
            self.shown += dt;
            if self.shown < WAIT_STEP {
                return;
            }
            // What is over counts for the next step, so the hour is as long at any frame rate.
            self.shown %= WAIT_STEP;
        }
        run.go_on();
    }

    /// How long the host may wait for the next `frame` if nothing happens (`Frame::wait`), so
    /// that the window draws at the frame pace the graphics quality takes (`data/looks/pace.toml`),
    /// not at the display's rate. Over a run, a frame of the pace's `frames` while anything in
    /// it moves, of its `still` while nothing does (`pace.rs`): from the start of this frame,
    /// which is where the host counts the wait from (`fading`: the frame's tints fade). On a
    /// still screen
    /// (the title scene behind the menus, the death scene once its burn is over), until the
    /// scene's next frame (`title_scene::frame_rate`); with no scene, as long as the host lets
    /// it. Zero, a frame as soon as the display takes one: while the death scene burns, under
    /// a tint or a warp but over a run, while a sound waits to start or the GPU's fill measure
    /// is out, and over a run without a frame pace.
    fn wait(&mut self, frame: &Frame, fading: bool) -> std::time::Duration {
        use std::time::Duration;
        let run = self.map.shows_run();
        let moves = self.motion.moves(frame, fading);
        let (quality, effects) = (self.settings.graphics_quality, &self.rendering.effects);
        let (pace, time) = (&self.content.3.pace, self.rendering.visual.seconds);
        let still = if run {
            Some(
                1.0 / if moves {
                    pace.frames(quality)
                } else {
                    pace.still
                },
            )
        } else if frame.post.tints.is_empty() && frame.post.warp.is_none() {
            let rate = crate::ui::title_frame_rate(&self.content.3.title, pace, quality, effects);
            self.map.still_for(time, rate)
        } else {
            None
        };
        let busy = self.sound.waiting() || self.machine.measuring();
        match still {
            Some(still) if !busy => {
                Duration::try_from_secs_f32(still.max(0.0)).unwrap_or(Duration::MAX)
            }
            _ => Duration::ZERO,
        }
    }

    /// This frame's sound: the levels, the set, and the plays of what the interface did and of
    /// the turn shown. Nothing plays in a capture or with frozen visual time.
    fn audio(&mut self, dt: f32) -> crate::frontend::Audio {
        let quiet = self.capture.is_some() || self.rendering.visual.frozen;
        let acts: Vec<crate::audio::Ui> = self.ui.read().copied().collect();
        let death = self.screens.shows_death();
        (self.sound).place(self.run.is_some(), death);
        (self.sound).turn(
            self.run.as_ref(),
            &self.content,
            self.rendering.effects.motion,
        );
        let (settings, content) = (&self.settings.audio, &*self.content);
        (self.sound).frame(settings, content, &acts, dt, quiet)
    }

    /// The page is being hidden or left (web: its `visibilitychange` and `pagehide` listener,
    /// `page.rs`, between frames): the run is saved as it stands, since a hidden page runs no
    /// frame that could (`Saving::on_page_hidden`).
    pub fn on_page_hidden(&self) {
        (self.saving).on_page_hidden(&self.saves, self.run.as_deref());
    }

    /// The maker of the sound's buffers, for the host to render with on its set-up thread
    /// (docs/design/audio.md §2.4); none with `--no-audio`.
    pub fn sound(&mut self) -> Option<Box<dyn crate::frontend::BufferMaker>> {
        self.sound.maker()
    }

    /// The stream makers (the music's), for the host to build and start streams with on its
    /// set-up thread (docs/design/music.md §11.1); none with `--no-audio`.
    /// `auto` is the Music quality's tier that the host's machine is thought good for: Auto begins with as many
    /// players of a voice as that has.
    pub fn streams(&mut self, auto: usize) -> Vec<(u16, Box<dyn crate::frontend::StreamMaker>)> {
        self.sound.streams(auto)
    }

    /// Whether a frame will ask for a capture (`--capture` or `--clip`, not yet all asked
    /// for): such a client is for a host with no window.
    pub fn captures(&self) -> bool {
        self.capture.is_some()
    }

    /// The game's font, parsed once at the client's start: the app icon is drawn in it too
    /// (`crates/ascmearc-icon/src/lib.rs`), so that it is not parsed a second time before the
    /// window opens.
    pub fn font(&self) -> &fontdue::Font {
        &self.rendering.font.0
    }

    /// The capture request of this frame: `--capture`'s in the frame `--capture-after-frames`
    /// names, `--clip`'s in each of its frames; none after the last.
    fn capture_due(&mut self) -> Option<CaptureRequest> {
        let frame = self.frames;
        self.frames += 1;
        let request = self.capture.as_ref()?.request(frame)?;
        if request.last {
            self.capture = None;
        }
        Some(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::PointerButton;
    use crate::frontend::{ButtonState, Key, KeyCode, KeyInput};
    use crate::render::Rect;
    use crate::render::color::LinearRgba;
    use crate::settings::GraphicsQuality;
    use crate::settings::mods::Mods;
    use crate::test_support::{CONTENT, GAME};
    use crate::ui::ScreenName;
    use crate::ui::{Aim, AimKind};
    use ascmearc_simulation::{Action, Dir, Pos};
    use clap::Parser;
    use glam::Vec2;
    use std::ffi::OsString;
    use std::path::PathBuf;

    /// The command line with `flags`, as a capture's: no file of the player's is read or
    /// written.
    fn args(flags: &[&str]) -> Args {
        Args::parse_from(["ascmearc", "--capture", "shot.png"].iter().chain(flags))
    }

    /// A client with the settings' defaults, no run, no screen open, and nowhere to write.
    fn client() -> Client {
        Client::for_test(&args(&[]), CONTENT.clone(), None)
    }

    /// A run of the showcase, saved as `tamsin-1`.
    fn run() -> Tracked<Game> {
        Tracked::new(game())
    }

    fn game() -> Game {
        let world =
            ascmearc_simulation::World::new(CONTENT.clone(), "showcase", None).expect("a run");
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
        let mut client = client();
        let down = key(KeyCode::ControlLeft, ButtonState::Pressed);
        let frame = client.frame(std::slice::from_ref(&down), 0.25);
        assert_eq!(client.rendering.visual.seconds, 0.25);
        assert!(!frame.quit && frame.capture.is_none() && frame.post.tints.is_empty());
        // The router took the press (a modifier alone means nothing), and Ctrl is held.
        assert!(client.keys.0.is_empty());
        assert_eq!(Mods::held(&client.held), Mods::CTRL);

        // Losing the keyboard lets every key go, after the frame's presses.
        let frame = client.frame(&[down, InputEvent::FocusLost], 0.25);
        assert_eq!(Mods::held(&client.held), Mods::NONE);
        assert!(!frame.quit && client.rendering.visual.seconds == 0.5);

        // Quit on the main menu (its last row, then Yes in the dialog) ends the client, once.
        client.open_startup_screens();
        let quit = [
            press(KeyCode::ArrowUp, ""),
            press(KeyCode::Enter, ""),
            press(KeyCode::KeyY, "y"),
        ];
        assert!(client.frame(&quit, 0.0).quit);
        assert!(!client.frame(&[], 0.0).quit, "asked once");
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
        let start = Start {
            content: GAME.clone(),
            settings_store: SettingsStore::default(),
            settings: Settings::default(),
            bindings: Bindings::default(),
            graveyard: GraveyardStore::default(),
            notice: Some("a notice".into()),
            run: None,
        };
        let client = Client::new(&args, start);
        assert_eq!(client.settings.font_px, Settings::default().font_px);

        assert!(client.reduced_effects && client.capture.is_some());
        let time = &client.rendering.visual;
        assert!(time.frozen && time.seconds == 2.0);
        let off = Settings::default().effective_effects(true);
        assert_eq!(client.rendering.effects, off);
        // No run: the main menu is open, and the keys wait for the first frame's router.
        assert!(!client.screens.is_empty());
        let keys = &client.startup_keys.0;
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].text.as_deref(), Some("x"));
        assert_eq!(keys[1].logical_key, Key::Enter);
    }

    // `--keys` are routed in the frame `--keys-after-frames` names (the first by default),
    // before the host's presses of that frame: here Quit on the main menu, and Yes.
    #[test]
    fn the_startup_keys_wait_for_their_frame() {
        let quits_in = |flags: &[&str]| {
            let flags = [&["--keys", "Up Enter y"], flags].concat();
            let mut client = Client::for_test(&args(&flags), CONTENT.clone(), None);
            client.open_startup_screens();
            (0..5).position(|_| client.frame(&[], 0.0).quit)
        };
        assert_eq!(quits_in(&[]), Some(0));
        assert_eq!(quits_in(&["--keys-after-frames", "0"]), Some(0));
        assert_eq!(quits_in(&["--keys-after-frames", "2"]), Some(2));
        // One at a time: Up at frame 1, Enter at 3, and Yes at 5 (`--keys-every-frames`).
        let spaced = ["--keys-after-frames", "1", "--keys-every-frames", "2"];
        let mut client = Client::for_test(
            &args(&[&["--keys", "Up Enter y"], &spaced[..]].concat()),
            CONTENT.clone(),
            None,
        );
        client.open_startup_screens();
        assert_eq!((0..9).position(|_| client.frame(&[], 0.0).quit), Some(5));

        // The host's presses of that frame come after them: its Yes answers their dialog.
        let args = args(&["--keys", "Up Enter", "--keys-after-frames", "1"]);
        let mut client = Client::for_test(&args, CONTENT.clone(), None);
        client.open_startup_screens();
        let yes = press(KeyCode::KeyY, "y");
        assert!(
            !client.frame(std::slice::from_ref(&yes), 0.0).quit,
            "no dialog yet"
        );
        assert!(client.frame(&[yes], 0.0).quit);
    }

    // `--fire` and `--look` start a run in their mode.
    #[test]
    fn a_run_starts_in_the_mode_the_command_line_asks_for() {
        let start = |flags: &[&str]| {
            let args = args(flags);
            let start = Start {
                content: GAME.clone(),
                settings_store: SettingsStore::default(),
                settings: Settings::default(),
                bindings: Bindings::default(),
                graveyard: GraveyardStore::default(),
                notice: None,
                run: Some(game()),
            };
            Client::new(&args, start)
        };
        let plain = start(&[]);
        assert!(plain.screens.is_empty() && *plain.mode == InputMode::Normal);
        assert!(matches!(*start(&["--fire"]).mode, InputMode::Aim(_)));
        let at = Pos::new(3, 4);
        assert_eq!(*start(&["--look", "3,4"]).mode, InputMode::Look(at));
    }

    // What `PreUpdate` did before the client had its own edges: each frame begins with the
    // pushed layers empty and the effects the settings ask for (or none, by the flag).
    #[test]
    fn a_frame_begins_empty_with_the_effects_of_the_settings() {
        let mut client = client();
        let glyph =
            crate::render::free_glyph::FreeGlyph::upright(Vec2::ZERO, '@', LinearRgba::WHITE);
        client.map.free.push(glyph);
        let first = client.frame(&[], 0.0);
        assert_eq!(
            first.glyphs.instances,
            Some(Vec::new()),
            "pushed last frame"
        );
        assert!(first.post.bloom);

        client.settings.effects.glow = false;
        assert!(!client.frame(&[], 0.0).post.bloom);
        client.settings.effects.glow = true;
        assert!(client.frame(&[], 0.0).post.bloom);
        client.reduced_effects = true;
        assert!(!client.frame(&[], 0.0).post.bloom);
    }

    // What `Last` did: a change in the settings is on disk in its frame, and the frame asked
    // to close saves the run and tells the host to go.
    #[test]
    fn a_frame_writes_the_settings_and_the_last_one_saves_the_run() {
        let (mut client, dir) = client_in("client");
        let (settings, save) = (dir.join("settings.toml"), dir.join("saves/tamsin-1.sav"));

        // The values the client started with are not written; a change is, in its frame.
        assert!(!client.frame(&[], 0.0).quit);
        assert!(!settings.exists() && !save.exists());
        client.settings.font_px = 20;
        assert!(!client.frame(&[], 0.0).quit);
        assert!(settings.is_file() && !save.exists());
        // So is a change of the keys alone, and nothing is written when neither changed.
        std::fs::remove_file(&settings).expect("the settings file");
        assert!(!client.frame(&[], 0.0).quit);
        assert!(!settings.exists(), "nothing changed");
        client.bindings.0.pop();
        client.frame(&[], 0.0);
        assert!(settings.is_file());

        // A run is saved in its first frame (the autosave), and not again while its turn and
        // level stand; the frame asked to close saves it.
        client.run = Some(run());
        client.frame(&[], 0.0);
        assert!(save.is_file(), "a new run is on the list at once");
        std::fs::remove_file(&save).expect("the save");
        assert!(!client.frame(&[], 0.0).quit);
        assert!(!save.exists(), "autosaved once");
        let last = client.frame(&[InputEvent::CloseRequested], 0.0);
        assert!(last.quit && save.is_file());
        // On the web the page may stay after its last frame (the host failed), and the run go on
        // in another tab: hiding this one leaves that save be.
        std::fs::remove_file(&save).expect("the save");
        client.on_page_hidden();
        assert!(!save.exists(), "saved for the last time");
        assert!(!client.frame(&[], 0.0).quit, "asked once");
        std::fs::remove_dir_all(&dir).expect("the test's folder");
    }

    // The page being hidden (web): the run is saved as it stands then, though no frame
    // copied it ahead.
    #[test]
    fn hiding_the_page_saves_the_run_as_it_stands() {
        let (mut client, dir) = client_in("hide");
        client.run = Some(run());
        client.frame(&[], 0.0);
        let world = &mut client.run.as_mut().expect("a run").world;
        world.apply(&ascmearc_simulation::Action::Wait);
        let turn = world.turn();
        client.on_page_hidden();
        let crate::save::Resume::Loaded(saved) = client.saves.resume("tamsin-1", &CONTENT) else {
            panic!("the run was saved");
        };
        assert_eq!(saved.turn(), turn);
        std::fs::remove_dir_all(&dir).expect("the test's folder");
    }

    // The queues: what the frame's input asked is applied in that frame, once.
    #[test]
    fn a_frame_applies_the_actions_its_input_asked_for() {
        let mut client = client();
        client.run = Some(run());
        client.frame(&[], 0.0);
        let before = client.run.as_ref().expect("the run").revision();
        client.frame(&[], 0.0);
        let run = client.run.as_ref().expect("the run");
        assert_eq!((run.applied, run.revision()), (0, before), "nothing asked");

        // The Wait key, twice in one frame.
        let wait = [press(KeyCode::KeyS, "s"), press(KeyCode::KeyS, "s")];
        client.frame(&wait, 0.0);
        let run = client.run.as_ref().expect("the run");
        assert_eq!((run.applied, run.world.turn()), (2, 2));
        assert_ne!(run.revision(), before, "the run changed");
        assert_eq!(run.made(), before, "and is the same run");
        let after = run.revision();
        client.frame(&[], 0.0);
        let run = client.run.as_ref().expect("the run");
        assert_eq!((run.applied, run.revision()), (2, after), "applied once");
    }

    // Save and quit: the run is saved by the command, the frame says `quit`, and the frame's
    // end does not save again.
    #[test]
    fn save_and_quit_saves_once_and_ends_the_client() {
        let (mut client, dir) = client_in("client-quit");
        let save = dir.join("saves/tamsin-1.sav");
        client.run = Some(run());
        assert!(!client.frame(&[], 0.0).quit);
        std::fs::remove_file(&save).expect("the autosave");

        // The pause menu's Quit (its last row), then Yes in the dialog.
        let quit = [
            press(KeyCode::Escape, ""),
            press(KeyCode::ArrowUp, ""),
            press(KeyCode::Enter, ""),
        ];
        assert!(!client.frame(&quit, 0.0).quit);
        assert!(!save.exists(), "asked first");
        let last = client.frame(&[press(KeyCode::KeyY, "y")], 0.0);
        assert!(last.quit && save.is_file() && client.saving.saved_to_quit());
        assert!(!client.frame(&[], 0.0).quit, "asked once");
        std::fs::remove_dir_all(&dir).expect("the test's folder");
    }

    // A menu's choice starts a run and leaves it: the run is the client's in the frame of the
    // choice, saved at once, and gone with the map it left on screen.
    #[test]
    fn a_choice_starts_and_leaves_the_run_in_its_frame() {
        let (mut client, dir) = client_in("client-choice");
        std::fs::create_dir_all(dir.join("saves")).expect("the saves' folder");
        client
            .saves
            .save_run("tamsin-1", &run().world)
            .expect("saved");
        client.open_startup_screens();
        assert_eq!(client.screens.names(), [ScreenName::Main]);

        // Continue is the main menu's first row once someone is saved.
        client.frame(&[press(KeyCode::Enter, "")], 0.0);
        assert!(client.run.is_some() && client.screens.is_empty());
        client.map.grid.clip = Rect::from_corners(Vec2::ZERO, Vec2::splat(8.0));

        // The pause menu's Save and return to the menu, its row before Quit.
        let leave = [
            press(KeyCode::Escape, ""),
            press(KeyCode::ArrowUp, ""),
            press(KeyCode::ArrowUp, ""),
            press(KeyCode::Enter, ""),
            press(KeyCode::KeyY, "y"),
        ];
        client.frame(&leave, 0.0);
        assert!(client.run.is_none());
        assert_eq!(client.screens.names(), [ScreenName::Main]);
        assert_eq!(client.map.grid.clip, Rect::default());
        std::fs::remove_dir_all(&dir).expect("the test's folder");
    }

    // The map's presentation is the client's own (step 5c): a run is drawn, lit, and its
    // glyphs pushed by the client's own steps, and a frame in which nothing
    // moved carries none of it again (every skip is where it was), the free glyphs too: the
    // run's producers keep the ones that are the same.
    #[test]
    fn a_run_is_shown_on_the_map_and_a_still_frame_carries_none_of_it_again() {
        let mut client = client();
        client.run = Some(run());
        let resized = InputEvent::Resized {
            size: [800, 600],
            scale: 1.0,
        };
        let first = client.frame(&[resized], 0.0);
        let cells = first.map.cells.expect("the map, drawn");
        assert!(cells.size[0] > 1 && cells.glyphs.iter().any(|&b| b != 0));
        assert!(first.light.is_some(), "the light, composited");
        let quads = first.glyphs.instances.expect("the free glyphs");
        assert!(!quads.is_empty(), "the player's glyph at least");

        let still = client.frame(&[], 0.0);
        assert!(still.map.cells.is_none() && still.light.is_none());
        assert_eq!(still.glyphs.instances, None, "{quads:?} kept");
        assert_eq!(still.map.params, first.map.params);
    }

    // The particles: a run's kinds, emitters, and cell mask cross in its first frame,
    // and while only time passes nothing of them crosses again: the engine draws every
    // particle from the rows and the frame's time. In heavy rain, the densest there is.
    #[test]
    fn the_particles_cross_once_and_time_alone_sends_none_again() {
        use crate::frontend::particles::EMITTER_FIELD;
        use crate::looks::MaskSet;
        let mut world =
            ascmearc_simulation::World::new(CONTENT.clone(), "forest", None).expect("a run");
        let actions = ascmearc_simulation::action::parse_actions("skip:330m weather:heavy");
        for action in actions.expect("actions") {
            world.apply(&action);
        }
        let mut client = client();
        client.run = Some(Tracked::new(Game::from_world(world, "maren-1".into())));
        let resized = InputEvent::Resized {
            size: [1280, 720],
            scale: 1.0,
        };
        let first = client.frame(&[resized], 0.0);
        let kinds = first.particles.kinds.expect("the kinds table");
        assert_eq!(kinds.len(), GAME.3.particles.kinds().len());
        let emitters = first.particles.emitters.expect("the emitters");
        let fields = emitters.iter().filter(|e| e.flags & EMITTER_FIELD != 0);
        // The motes in the light's row too: it spawns only on roofed cells, of which there are
        // none here.
        assert_eq!(fields.count(), 4, "drops, splashes, rings, and motes");
        let mask = first.particles.mask.expect("the cell mask");
        let grid = first.map.params.grid_size;
        assert_eq!(
            mask.size,
            [grid[0] + 8, grid[1] + 8],
            "the grid and its margin"
        );
        let sky = MaskSet::SKY.bits() as u8;
        assert!(mask.bits.iter().step_by(2).any(|low| low & sky != 0));
        let map = &first.map.params;
        let mask_origin = first.particles.params.mask_origin;
        assert_eq!(mask_origin, map.level_origin.map(|v| v - 4));
        assert!(map.clip_max[0] > map.clip_min[0]);

        // A second of rain: the time moves, and no row and no mask crosses.
        for _ in 0..60 {
            let frame = client.frame(&[], 1.0 / 60.0);
            let p = &frame.particles;
            assert!(p.kinds.is_none() && p.emitters.is_none() && p.mask.is_none());
        }

        // A host that lost what it had gets all three again, once.
        let again = client.frame(&[InputEvent::SurfaceLost], 0.0);
        assert_eq!(again.particles.kinds, Some(kinds));
        assert_eq!(again.particles.emitters, Some(emitters));
        assert_eq!(again.particles.mask, Some(mask));
        let idle = client.frame(&[], 0.0);
        assert!(idle.particles.kinds.is_none() && idle.particles.emitters.is_none());

        // With the weather switch off the rain's fields go, in one list, once; the motes' stays.
        client.settings.effects.weather = false;
        let off = client.frame(&[], 0.0);
        let rows = off.particles.emitters.expect("the list without the rain");
        let fields = rows.iter().filter(|e| e.flags & EMITTER_FIELD != 0);
        assert_eq!(fields.count(), 1, "the motes");
        assert!(client.frame(&[], 0.0).particles.emitters.is_none());
    }

    // The quality the frame's chains are cut at, and reduced effects over every quality.
    #[test]
    fn the_graphics_quality_cuts_chains_and_reduced_effects_sends_no_emitters_at_any() {
        use crate::settings::GraphicsQuality;
        let mut world =
            ascmearc_simulation::World::new(CONTENT.clone(), "forest", None).expect("a run");
        let actions = ascmearc_simulation::action::parse_actions("skip:330m weather:heavy");
        for action in actions.expect("actions") {
            world.apply(&action);
        }
        let mut client = client();
        client.run = Some(Tracked::new(Game::from_world(world, "maren-1".into())));
        let resized = InputEvent::Resized {
            size: [1280, 720],
            scale: 1.0,
        };
        let first = client.frame(&[resized], 0.0);
        assert!(!first.particles.emitters.expect("the emitters").is_empty());
        assert_eq!(first.particles.params.chain_depth, 3, "Max: the content's");
        let limits = *GAME.3.particles.limits();
        for quality in [GraphicsQuality::Medium, GraphicsQuality::Low] {
            client.settings.graphics_quality = quality;
            let frame = client.frame(&[], 0.0);
            let depth = limits.chain_depth_at(quality);
            assert_eq!(frame.particles.params.chain_depth, depth, "{quality:?}");
        }
        assert_eq!(client.frame(&[], 0.0).particles.params.chain_depth, 1);

        client.settings.reduced_effects = true;
        let off = client.frame(&[], 0.0);
        assert_eq!(off.particles.emitters, Some(Vec::new()), "none, once");
        for quality in GraphicsQuality::ALL {
            client.settings.graphics_quality = quality;
            let frame = client.frame(&[], 0.0);
            assert_eq!(frame.particles.emitters, None, "still none at {quality:?}");
        }
    }

    // The game picks the quality for the GPU the host names, measures where its kind says too
    // little, and never changes the player's choice; nothing of it in a capture.
    #[test]
    fn the_graphics_quality_is_picked_for_the_gpu_and_kept() {
        use crate::frontend::{GpuInfo, GpuKind};
        use crate::settings::{GraphicsQuality, QualitySource};
        let gpu = |name: &str, kind| {
            InputEvent::Gpu(GpuInfo {
                name: name.into(),
                kind,
                ..GpuInfo::default()
            })
        };
        let mac = gpu("Apple M5", GpuKind::Integrated);
        let resized = InputEvent::Resized {
            size: [1280, 720],
            scale: 1.0,
        };

        // A capture's settings are the file's: Max, and nothing asked of the host.
        let mut capture = client();
        let frame = capture.frame(&[mac.clone(), resized.clone()], 0.0);
        assert!(!frame.measure_fill);
        assert_eq!(capture.settings.graphics_quality, GraphicsQuality::Max);

        let (mut client, dir) = client_in("graphics-quality");
        client.args = Args::parse_from(["ascmearc"]);
        client.capture = None;
        let file = || std::fs::read_to_string(dir.join("settings.toml")).unwrap_or_default();

        // An integrated GPU is measured, once, with Medium meanwhile.
        let frame = client.frame(&[mac.clone(), resized], 0.0);
        assert!(frame.measure_fill);
        assert_eq!(client.settings.graphics_quality, GraphicsQuality::Medium);
        assert!(!client.frame(&[], 0.0).measure_fill, "asked once");
        assert!(!file().contains("graphics_quality"), "nobody's choice yet");

        // The measure picks it, and it is kept with what it was picked for.
        client.frame(&[InputEvent::FillMeasured(Some(0.02))], 0.0);
        assert_eq!(client.settings.graphics_quality, GraphicsQuality::Max);
        let text = file();
        assert!(text.contains("graphics_quality = \"max\""), "{text}");
        assert!(text.contains("adapter = \"Apple M5\""), "{text}");
        // The same GPU next time: nothing to do.
        assert!(!client.frame(std::slice::from_ref(&mac), 0.0).measure_fill);

        // A new GPU of its own: Max with no measure.
        let card = gpu("Radeon", GpuKind::Discrete);
        client.settings.graphics_quality = GraphicsQuality::Low;
        assert!(!client.frame(&[card], 0.0).measure_fill);
        assert_eq!(client.settings.graphics_quality, GraphicsQuality::Max);

        // A measure that failed is Medium, written as nobody's choice: measured again next time.
        let laptop = gpu("Intel UHD", GpuKind::Integrated);
        assert!(client.frame(&[laptop], 0.0).measure_fill);
        client.frame(&[InputEvent::FillMeasured(None)], 0.0);
        assert_eq!(client.settings.graphics_quality, GraphicsQuality::Medium);
        assert_eq!(client.settings.quality_source, QualitySource::Unchosen);
        assert!(!file().contains("graphics_quality"));

        // The player's choice stands, whatever GPU comes, and a late measure changes nothing.
        // (The multisampling the player's too: it is picked on its own, with a measure of its
        // own where it needs one.)
        assert!(client.frame(std::slice::from_ref(&mac), 0.0).measure_fill);
        client.settings.graphics_quality = GraphicsQuality::Low;
        client.settings.quality_source = QualitySource::Player;
        client.settings.multisampling_source = QualitySource::Player;
        client.frame(&[InputEvent::FillMeasured(Some(0.02))], 0.0);
        let other = gpu("Apple M6", GpuKind::Integrated);
        assert!(!client.frame(&[other], 0.0).measure_fill);
        assert_eq!(client.settings.graphics_quality, GraphicsQuality::Low);
        assert!(file().contains("graphics_quality = \"low\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A client that keeps its settings in a folder of `name`, not a capture.
    fn kept(name: &str) -> (Client, PathBuf) {
        let (mut client, dir) = client_in(name);
        client.args = Args::parse_from(["ascmearc"]);
        client.capture = None;
        (client, dir)
    }

    /// The host names an adapter that offers `offered`.
    fn gpu_offering(
        name: &str,
        kind: crate::frontend::GpuKind,
        offered: &[crate::frontend::Multisampling],
    ) -> InputEvent {
        InputEvent::Gpu(crate::frontend::GpuInfo {
            name: name.into(),
            kind,
            multisampling: offered.to_vec(),
        })
    }

    // Reset picks the quality and the multisampling for the GPU again, and leaves the mods on.
    #[test]
    fn reset_picks_the_quality_again_and_keeps_the_mods() {
        use crate::frontend::GpuKind::{Cpu, Integrated};
        use crate::frontend::Multisampling::{self, Off};
        let reset = [KeyCode::ArrowUp, KeyCode::ArrowUp, KeyCode::Enter].map(|k| press(k, ""));
        let (mut client, dir) = kept("reset");
        client.args = Args::parse_from(["ascmearc", "--screen", "settings"]);
        client.open_startup_screens();
        client.settings.mods = vec!["a".into()];
        client.settings.font_px = 30;
        client.frame(&[gpu_offering("llvmpipe", Cpu, &Multisampling::ALL)], 0.0);
        client.frame(&reset, 0.0);
        let expected = Settings {
            mods: vec!["a".into()],
            graphics_quality: GraphicsQuality::Low,
            quality_source: client.settings.quality_source.clone(),
            multisampling: Off,
            multisampling_source: client.settings.multisampling_source.clone(),
            ..Settings::default()
        };
        assert_eq!(*client.settings, expected);

        // A GPU that is measured is measured again, with Medium meanwhile.
        client.frame(
            &[gpu_offering("Apple M5", Integrated, &Multisampling::ALL)],
            0.0,
        );
        client.frame(&[InputEvent::FillMeasured(Some(0.02))], 0.0);
        assert!(client.frame(&[press(KeyCode::Enter, "")], 0.0).measure_fill);
        assert_eq!(client.settings.graphics_quality, GraphicsQuality::Medium);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // The mods turned on could not be used, so none are loaded: Apply with none on turns them off
    // for good. The mods of `--mod` hold for the launch: Apply without a change saves nothing.
    #[test]
    fn apply_turns_off_mods_that_did_not_load() {
        let (_, dir) = client_in("mods-gone");
        let dir = dir.to_str().expect("UTF-8");
        let saved = |flags: &[&str]| {
            let flags = [&["--screen", "mods", "--config-dir", dir], flags].concat();
            let mut client = Client::for_test(&args(&flags), CONTENT.clone(), None);
            client.settings.mods = vec!["gone".into()];
            client.open_startup_screens();
            client.frame(&[press(KeyCode::Enter, "")], 0.0);
            client.settings.mods.clone()
        };
        assert!(saved(&[]).is_empty());
        assert_eq!(saved(&["--mod", "elsewhere"]), ["gone"]);
    }

    // The game picks the multisampling by the graphics quality's detection (Off, 2×, 4× for
    // Low, Medium, Max), the most of what the adapter offers, and the frame asks for it.
    #[test]
    fn the_multisampling_is_picked_with_the_quality_of_what_the_adapter_offers() {
        use crate::frontend::GpuKind::{Cpu, Discrete, Integrated, Other};
        use crate::frontend::Multisampling::{Four, Off, Two};
        use crate::settings::QualitySource;
        let (all, web) = (crate::frontend::Multisampling::ALL, [Off, Four]);
        let (mut client, dir) = kept("multisampling-picked");
        let file = || std::fs::read_to_string(dir.join("settings.toml")).unwrap_or_default();

        let frame = client.frame(&[gpu_offering("Radeon", Discrete, &all)], 0.0);
        assert_eq!(
            (client.settings.multisampling, frame.multisampling),
            (Four, Four)
        );
        assert!(matches!(
            client.settings.multisampling_source,
            QualitySource::Detected(_)
        ));
        assert!(file().contains("multisampling = \"4x\""), "{}", file());

        let frame = client.frame(&[gpu_offering("llvmpipe", Cpu, &web)], 0.0);
        assert_eq!(
            (client.settings.multisampling, frame.multisampling),
            (Off, Off)
        );

        // A measured Medium: 2× where it is offered, Off in a browser, which has no 2×.
        for (name, kind, offered, picked) in [
            ("Intel UHD", Integrated, &all[..], Two),
            ("", Other, &web[..], Off),
        ] {
            assert!(
                client
                    .frame(&[gpu_offering(name, kind, offered)], 0.0)
                    .measure_fill
            );
            let frame = client.frame(&[InputEvent::FillMeasured(Some(0.3))], 0.0);
            assert_eq!(client.settings.graphics_quality, GraphicsQuality::Medium);
            assert_eq!(
                (client.settings.multisampling, frame.multisampling),
                (picked, picked)
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Once the player chooses either, the game picks the other alone, and never the chosen
    // one.
    #[test]
    fn the_multisampling_and_the_quality_are_kept_apart_once_chosen() {
        use crate::frontend::GpuKind::{Discrete, Integrated};
        use crate::frontend::Multisampling::{Four, Off};
        use crate::settings::QualitySource;
        let all = crate::frontend::Multisampling::ALL;
        let (mut client, dir) = kept("multisampling-apart");
        let file = || std::fs::read_to_string(dir.join("settings.toml")).unwrap_or_default();

        // The quality the player's: the multisampling is still picked, with a measure of its
        // own where the GPU needs one.
        client.settings.graphics_quality = GraphicsQuality::Low;
        client.settings.quality_source = QualitySource::Player;
        client.frame(&[gpu_offering("Radeon", Discrete, &all)], 0.0);
        assert_eq!(client.settings.multisampling, Four);
        assert!(
            client
                .frame(&[gpu_offering("Apple M5", Integrated, &all)], 0.0)
                .measure_fill
        );
        client.frame(&[InputEvent::FillMeasured(Some(0.02))], 0.0);
        assert_eq!(client.settings.multisampling, Four);
        assert_eq!(client.settings.graphics_quality, GraphicsQuality::Low);

        // The multisampling the player's: the quality is still picked, the multisampling stays.
        client.settings.quality_source = QualitySource::Unchosen;
        client.settings.multisampling = Off;
        client.settings.multisampling_source = QualitySource::Player;
        let frame = client.frame(&[gpu_offering("GeForce", Discrete, &all)], 0.0);
        assert_eq!(client.settings.graphics_quality, GraphicsQuality::Max);
        assert_eq!(
            (client.settings.multisampling, frame.multisampling),
            (Off, Off)
        );
        let text = file();
        assert!(text.contains("multisampling = \"off\""), "{text}");
        assert!(!text.contains("multisampling_detect"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_frame_carries_what_changed_and_only_that() {
        let mut client = client();
        let resized = |scale| InputEvent::Resized {
            size: [800, 600],
            scale,
        };

        // Before the host has said its size nothing is laid out: one transparent cell.
        let frame = client.frame(&[], 0.0);
        assert!(frame.atlas.is_none());
        assert_eq!(frame.ui.cells.unwrap().size, [1, 1]);

        // The first size builds the atlas for its scale and lays the console out by its cell.
        let frame = client.frame(&[resized(1.0)], 0.0);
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
        let frame = client.frame(&[], 0.0);
        assert!(frame.atlas.is_none() && frame.anims.is_none());
        assert!(frame.ui.cells.is_none() && frame.map.cells.is_none() && frame.light.is_none());
        assert!(frame.glyphs.instances.is_none() && frame.glyphs.sky.is_none());
        assert!(frame.glow.instances.is_none() && frame.glow.atlas.is_none());
        assert_eq!(frame.ui.params.grid_size, [800 / w, 600 / h]);

        // A new scale is a new font size: a new atlas, table, and layout.
        let frame = client.frame(&[resized(2.0)], 0.0);
        assert!(frame.atlas.is_some() && frame.anims.is_some() && frame.ui.cells.is_some());
        assert_eq!(frame.ui.params.cell_size[0], w as f32 * 2.0);
    }

    // A host that lost its textures and buffers gets every "only when changed" payload again
    // in the next frame, the same as it had, and then only what changes.
    #[test]
    fn a_lost_surface_gets_everything_again() {
        // A map laid out, as a run has: the glowing glyphs' atlas is made for its cell (after
        // the title took the layers, which makes the map's state anew).
        let mut client = client();
        client.frame(&[], 0.0);
        let glows = &mut client.map.glows;
        (glows.cell_height, glows.glyph_px) = (22.0, 18.0);
        let resized = InputEvent::Resized {
            size: [800, 600],
            scale: 1.0,
        };
        let first = client.frame(&[resized], 0.0);
        let idle = client.frame(&[], 0.0);
        assert!(idle.atlas.is_none() && idle.glow.atlas.is_none());

        let again = client.frame(&[InputEvent::SurfaceLost], 0.0);
        assert!(again.atlas.is_some() && again.atlas == first.atlas);
        assert!(again.anims.is_some() && again.anims == first.anims);
        assert!(again.ui.cells.is_some() && again.ui.cells == first.ui.cells);
        assert!(again.map.cells.is_some() && again.map.cells == first.map.cells);
        assert!(again.light.is_some());
        // With no run, the free glyphs are the title scene's dabs, cut by its sky mask.
        assert!(
            again.glyphs.instances.is_some() && again.glyphs.instances == first.glyphs.instances
        );
        assert!(again.glyphs.sky.is_some());
        assert_eq!(again.glow.instances, Some(Vec::new()));
        assert!(again.glow.atlas.is_some() && again.glow.atlas == first.glow.atlas);
        assert_eq!(again.ui.params, first.ui.params, "laid out as it was");

        // Asked once: the next frame is an idle one again.
        let after = client.frame(&[], 0.0);
        assert!(after.atlas.is_none() && after.anims.is_none() && after.light.is_none());
        assert!(after.ui.cells.is_none() && after.map.cells.is_none());
        assert!(after.glyphs.instances.is_none() && after.glyphs.sky.is_none());
        assert!(after.glow.instances.is_none() && after.glow.atlas.is_none());
    }

    // With no run the map's layers show the title scene, a run takes them, and they are the
    // scene's again when it is left.
    #[test]
    fn the_title_scene_is_shown_while_there_is_no_run() {
        let mut client = client();
        let resized = InputEvent::Resized {
            size: [800, 600],
            scale: 1.0,
        };
        let scene = client.frame(&[resized], 0.0);
        // The wash: white cells under the scene's light. The painting: free glyphs, many more
        // than the map has cells.
        let land = scene.map.cells.expect("the wash");
        assert!(land.bg.iter().all(|&b| b == 255), "white cells");
        assert!(scene.light.is_some(), "the scene's light");
        let dabs = scene.glyphs.instances.expect("the dabs");
        assert!(dabs.len() > (land.size[0] * land.size[1]) as usize);
        assert_eq!(
            scene.map.params.dim, 1.0,
            "the wash is all the light there is"
        );
        // The whole window, and a cell more on every side.
        let (cols, rows) = (client.console.cols(), client.console.rows());
        assert_eq!(land.size, [cols + 2, rows + 2]);
        assert_eq!(scene.map.params.clip_max, [800.0, 600.0]);
        // The particles are rows the engine draws: the ash's field in tiles and the crater's
        // emitters, all over every dab, lit by their tints and not darkened.
        use crate::frontend::particles::{EMITTER_FIELD, EMITTER_OVER};
        let particles = &scene.particles;
        let rows = particles.emitters.as_ref().expect("the emitters");
        assert!(rows.iter().any(|e| e.flags & EMITTER_FIELD != 0));
        assert!(rows.iter().any(|e| e.flags & EMITTER_FIELD == 0));
        assert!(rows.iter().all(|e| e.flags & EMITTER_OVER != 0));
        assert!(particles.kinds.is_some() && particles.mask.is_some());
        assert_eq!(particles.params.dim, 0.0);
        // The clouds are cut by the land's silhouette, a mask of a cell a pixel.
        assert_eq!(scene.glyphs.sky.expect("the sky mask").size, [800, 600]);
        // The dabs are painted again at their moments only: a frame between two sends none.
        let between = client.frame(&[], 0.01);
        assert!(between.glyphs.instances.is_none() && between.particles.emitters.is_none());

        client.run = Some(run());
        let played = client.frame(&[], 0.0);
        let map = played.map.cells.expect("the run's map");
        assert_ne!(map.glyphs, land.glyphs);
        assert!(played.light.is_some(), "the run's light");
        assert_eq!(played.map.params.dim, 0.0);

        client.leave_run();
        let back = client.frame(&[], 0.0);
        assert_eq!(back.map.cells.expect("the land again").glyphs, land.glyphs);
        assert!(back.light.is_some());
    }

    // Leaving a run leaves nothing of its drawing state, the map's or the UI's: the title after
    // it draws as at a start, never the run's corner shadows, wall edges, drop shadows, or air
    // over its art, with the run's solid field emptied on the host; and the next run
    // draws as in a client that started with it. The atlas, the animation table, the
    // sound, and the pace are the client's, not the run's.
    #[test]
    fn leaving_a_run_draws_as_at_start() {
        let shown = |client: &mut Client, input: &[InputEvent]| {
            client.rendering.visual.seconds = 0.0;
            let mut frame = client.frame(input, 0.0);
            (frame.atlas, frame.anims, frame.audio, frame.wait) = Default::default();
            frame
        };
        let (mut left, mut fresh) = (client(), client());
        let start = shown(&mut left, &[resized()]);
        let sent = start.solid.as_ref().expect("the solid field, empty");
        assert!(sent.size == [1, 1] && sent.cells == [0], "the empty field");
        let world = ascmearc_simulation::World::new(CONTENT.clone(), "glow", None).expect("a run");
        left.run = Some(Tracked::new(Game::from_world(world, "pip-1".into())));
        for _ in 0..8 {
            let played = left.frame(&[], 0.25);
            assert!(
                played.map.params.occlusion > 0.0,
                "the run's corner shadows"
            );
        }
        left.leave_run();
        assert_eq!(shown(&mut left, &[]), start);

        shown(&mut fresh, &[resized()]);
        (left.run, fresh.run) = (Some(run()), Some(run()));
        assert_eq!(shown(&mut left, &[]), shown(&mut fresh, &[]));
    }

    // The title scene's painting and the buffers it fills are freed while a run holds the map's
    // layers, and the free glyphs' room for its dabs with them; they are made again, as
    // large, when the run is left for the title.
    #[test]
    fn the_title_scenes_buffers_are_freed_in_a_run_and_made_again_on_return() {
        let mut client = client();
        let resized = InputEvent::Resized {
            size: [1280, 720],
            scale: 1.0,
        };
        client.frame(&[resized], 0.0);
        let title = client.map.title_held();
        let dabs = client.map.free.glyphs().len();
        assert!(title > 0, "the title scene is painted");
        // A second frame of it: debug builds keep the last frame's glyphs as well.
        client.frame(&[], 0.01);

        client.run = Some(run());
        client.frame(&[], 0.0);
        assert_eq!(client.map.title_held(), 0, "nothing of the scene in a run");
        let room = client.map.free.room();
        assert!(
            room < dabs,
            "the free glyphs keep no room for the dabs: {room}"
        );

        client.leave_run();
        client.frame(&[], 0.0);
        assert_eq!(client.map.title_held(), title, "the scene again");
    }

    // A still screen lets the host wait for the scene's next frame (the shipped pace at Max, the
    // settings' default: 60 a second, a dab moment each): the title scene behind the menus, and
    // the death scene once its burn is over; the burn wants every frame the display takes, and
    // a run its own pace (below).
    fn near(wait: std::time::Duration, seconds: f32) -> bool {
        (wait.as_secs_f32() - seconds).abs() < 1e-3
    }

    fn resized() -> InputEvent {
        InputEvent::Resized {
            size: [800, 600],
            scale: 1.0,
        }
    }

    #[test]
    fn the_title_asks_the_host_to_wait_for_its_next_moment() {
        let mut client = client();
        client.open_startup_screens();
        client.rendering.visual.seconds = 1.21;
        let title = client.frame(&[resized()], 0.0);
        assert!(near(title.wait, 73.0 / 60.0 - 1.21), "{:?}", title.wait);
        let later = client.frame(&[], 0.01);
        assert!(near(later.wait, 74.0 / 60.0 - 1.22), "{:?}", later.wait);
    }

    #[test]
    fn a_run_asks_the_host_for_its_pace() {
        let mut client = client();
        client.open_startup_screens();
        client.frame(&[resized()], 0.0);
        client.run = Some(run());
        assert!(near(client.frame(&[], 0.016).wait, 1.0 / 60.0));
    }

    /// A dead player's run.
    fn dead() -> Game {
        let world = crate::test_support::bled_out(CONTENT.clone());
        Game::from_world(world, "pip-1".into())
    }

    /// A client whose first frame shows a dead player's run.
    fn dying(arguments: &[&str]) -> Client {
        Client::for_test(&args(arguments), CONTENT.clone(), Some(dead()))
    }

    /// A dead player's run, framed a quarter of a second at a time for a minute: the client
    /// and each frame's wait.
    fn death_waits() -> (Client, Vec<std::time::Duration>) {
        let mut client = dying(&[]);
        let mut waits = vec![client.frame(&[resized()], 0.0).wait];
        for _ in 0..240 {
            waits.push(client.frame(&[], 0.25).wait);
        }
        (client, waits)
    }

    /// The frame the burn starts on: from it every frame is drawn.
    fn burns(waits: &[std::time::Duration]) -> usize {
        waits.iter().position(|w| w.is_zero()).expect("the burn")
    }

    /// The frame the burn ends on.
    fn still(waits: &[std::time::Duration]) -> usize {
        let burns = burns(waits);
        burns
            + (waits[burns..].iter())
                .position(|w| !w.is_zero())
                .expect("the burn ends")
    }

    // Once the death scene has taken its sheet, nothing of the run's look is drawn over the
    // paper and the night: no corner shadows, wall edges, drop shadows, or air, and the solid
    // field is the empty one.
    #[test]
    fn the_death_scene_draws_nothing_of_the_runs_solid_field() {
        let mut client = dying(&[]);
        let first = client.frame(&[resized()], 0.0);
        assert!(first.map.params.occlusion > 0.0, "the run's corner shadows");
        let mut solid = first.solid;
        // Past the scene's settle: the sheet is taken.
        let mut frame = client.frame(&[], 0.0);
        for _ in 0..8 {
            frame = client.frame(&[], 0.25);
            solid = frame.solid.or(solid);
        }
        let solid = solid.expect("a solid field sent");
        assert!(
            solid.size == [1, 1] && solid.cells == [0],
            "the empty field"
        );
        let p = frame.map.params;
        assert_eq!([p.occlusion, p.drop, p.air_dim, p.air_glow], [0.0; 4]);
    }

    /// The frames of `client`'s death, a quarter of a second each, to the first with the picture:
    /// whether each asks to be kept.
    fn burnt(client: &mut Client, input: &[InputEvent]) -> (Vec<bool>, Frame) {
        let (mut frame, mut kept) = (client.frame(input, 0.0), Vec::new());
        while frame.picture.is_none() {
            kept.push(frame.keep);
            assert!(kept.len() < 20, "no picture");
            frame = client.frame(&[], 0.25);
        }
        (kept, frame)
    }

    /// One frame of the run is kept, once it has settled, and the next one burns it: its field
    /// comes with it, and not again until the host asks for everything.
    #[test]
    fn a_death_keeps_one_frame_and_burns_it() {
        let mut client = dying(&[]);
        let (kept, frame) = burnt(&mut client, &[resized()]);
        assert!(kept.len() > 1 && kept.iter().position(|&k| k) == Some(kept.len() - 1));
        assert!(!frame.keep && frame.picture.expect("the picture").field.is_some());
        let next = client.frame(&[], 0.25).picture.expect("the picture");
        assert!(next.field.is_none());
    }

    /// With the clock frozen, or nothing moving, the first frame is the one kept.
    #[test]
    fn a_still_death_keeps_its_first_frame() {
        for arguments in [["--freeze-time", "7.5"].as_slice(), &["--reduced-effects"]] {
            let (kept, frame) = burnt(&mut dying(arguments), &[resized()]);
            assert_eq!(kept, [true], "{arguments:?}");
            assert!(frame.picture.expect("the picture").params.time > 0.0);
        }
    }

    /// A window resized while the picture burns stretches it: the same texels, of another size.
    #[test]
    fn a_resize_stretches_the_burning_picture() {
        let mut client = dying(&[]);
        let before = burnt(&mut client, &[resized()]).1.picture.expect("one");
        let wide = InputEvent::Resized {
            size: [1600, 600],
            scale: 1.0,
        };
        let frame = client.frame(&[wide], 0.0);
        let after = frame.picture.expect("the picture").params;
        assert_eq!(after.span, before.params.span);
        assert_eq!(after.texel[0], 2.0 * before.params.texel[0]);
        assert_eq!(after.texel[1], before.params.texel[1]);
    }

    /// A second death soon after the first is shown and kept anew, from its own beginning.
    #[test]
    fn a_second_death_has_its_own_picture() {
        let mut client = dying(&[]);
        burnt(&mut client, &[resized()]);
        client.run = Some(dead().into());
        let (kept, frame) = burnt(&mut client, &[]);
        assert!(kept.len() > 1 && kept.iter().position(|&k| k) == Some(kept.len() - 1));
        assert!(frame.picture.expect("the picture").field.is_some());
    }

    #[test]
    fn a_death_opens_the_death_screen() {
        let (client, _) = death_waits();
        assert!(client.screens.shows_death());
    }

    /// The run at its pace until the death screen opens; then every frame while the world
    /// settles, drains, and burns.
    #[test]
    fn a_death_is_drawn_at_the_runs_pace_until_its_burn() {
        let (_, waits) = death_waits();
        let burns = burns(&waits);
        assert!(burns < 20, "{burns}");
    }

    #[test]
    fn a_deaths_burn_is_drawn_every_frame() {
        let (_, waits) = death_waits();
        let (burns, still) = (burns(&waits), still(&waits));
        assert!(still - burns > 20, "{burns} {still}");
    }

    #[test]
    fn after_the_burn_the_death_scene_waits_for_its_moments() {
        let (_, waits) = death_waits();
        let still = still(&waits);
        assert!(
            waits[still..].iter().all(
                |&w| w > std::time::Duration::ZERO && w <= std::time::Duration::from_millis(17)
            ),
            "{:?}",
            &waits[still..]
        );
    }

    // A run is drawn at the frame pace: at the graphics quality's `frames` while
    // anything in it moves (the showcase's torches flicker), and at `still` while nothing does
    // (only motion on, the player standing); a step slides at `frames`, then the run is still
    // again.
    #[test]
    fn a_run_is_drawn_at_the_frame_pace_and_at_still_when_nothing_moves() {
        use crate::settings::{EffectSwitches, GraphicsQuality};
        use std::time::Duration;
        let pace = GAME.3.pace;
        let every = |rate: f32| Duration::from_secs_f32(1.0 / rate);
        let resized = InputEvent::Resized {
            size: [1280, 720],
            scale: 1.0,
        };
        for quality in GraphicsQuality::ALL {
            let mut client = client();
            client.run = Some(run());
            client.settings.graphics_quality = quality;
            client.frame(std::slice::from_ref(&resized), 0.0);
            for _ in 0..30 {
                let wait = client.frame(&[], 1.0 / 60.0).wait;
                assert_eq!(wait, every(pace.frames(quality)), "{quality:?}");
            }
        }

        let mut client = client();
        let mut run = run();
        // A sound's marker, its ring gone, stands still too.
        let at = run.world.perception().viewer();
        (run.last_outcome.events).push(ascmearc_simulation::Event::VoiceThrown { at });
        client.run = Some(run);
        client.settings.effects = EffectSwitches {
            motion: true,
            ..EffectSwitches::ALL_OFF
        };
        let (frames, still) = (every(pace.frames(GraphicsQuality::Max)), every(pace.still));
        assert_eq!(client.frame(&[resized], 0.0).wait, frames, "all of it sent");
        let mut waits = |input: &[InputEvent]| {
            let mut waits = vec![client.frame(input, 1.0 / 60.0).wait];
            waits.extend((0..30).map(|_| client.frame(&[], 1.0 / 60.0).wait));
            waits
        };
        // Nothing moves: the run's producers keep their glyphs, so nothing is sent and
        // the very next frame is at `still`.
        let standing = waits(&[]);
        assert!(standing.iter().all(|&w| w == still), "{standing:?}");
        let step = waits(&[press(KeyCode::ArrowLeft, "")]);
        let slid = step.iter().take_while(|&&w| w == frames).count();
        assert!(slid > 2, "{step:?}");
        assert!(step[slid..].iter().all(|&w| w == still), "{step:?}");
    }

    // Heat haze alone moves a run while a hot cell is in sight, though nothing is sent; switched
    // off, the heat goes from the host and the run is still.
    #[test]
    fn heat_haze_keeps_a_run_at_the_frame_pace_until_it_is_switched_off() {
        use crate::settings::EffectSwitches;
        let pace = GAME.3.pace;
        let every = |rate: f32| std::time::Duration::from_secs_f32(1.0 / rate);
        let mut client = client();
        let world = ascmearc_simulation::World::new(CONTENT.clone(), "arena", None).expect("a run");
        client.run = Some(Tracked::new(Game::from_world(world, "pip-1".into())));
        client.settings.effects = EffectSwitches {
            distortion: true,
            ..EffectSwitches::ALL_OFF
        };
        let hot = |frame: &Frame| frame.solid.as_ref().map(|s| !s.heat.is_empty());
        assert_eq!(hot(&client.frame(&[resized()], 0.0)), Some(true));
        for _ in 0..5 {
            let frame = client.frame(&[], 1.0 / 60.0);
            let frames = every(pace.frames(client.settings.graphics_quality));
            assert_eq!((hot(&frame), frame.wait), (None, frames));
        }
        client.settings.effects.distortion = false;
        assert_eq!(hot(&client.frame(&[], 1.0 / 60.0)), Some(false));
        assert_eq!(client.frame(&[], 1.0 / 60.0).wait, every(pace.still));
    }

    // With bloom the exposure may ease back after whatever moved last, which no frame shows: a
    // run is still only once nothing has moved for as long as that takes.
    #[test]
    fn with_bloom_a_run_is_still_only_once_the_exposure_has_settled() {
        use crate::settings::{EffectSwitches, GraphicsQuality};
        use std::time::Duration;
        let pace = GAME.3.pace;
        let every = |rate: f32| Duration::from_secs_f32(1.0 / rate);
        let (frames, still) = (every(pace.frames(GraphicsQuality::Max)), every(pace.still));
        let mut client = client();
        client.run = Some(run());
        client.settings.effects = EffectSwitches {
            glow: true,
            ..EffectSwitches::ALL_OFF
        };
        let resized = InputEvent::Resized {
            size: [1280, 720],
            scale: 1.0,
        };
        client.frame(&[resized], 0.0);
        // 80 frames are 1.33 s.
        let waits: Vec<_> = (0..80)
            .map(|_| client.frame(&[], 1.0 / 60.0).wait)
            .collect();
        let settles = waits.iter().take_while(|&&w| w == frames).count();
        assert!((71..=72).contains(&settles), "{waits:?}");
        assert!(waits[settles..].iter().all(|&w| w == still), "{waits:?}");
    }

    // The map's layers changing hands forgets what the other side drew, so each draws its own in
    // full again, even when nothing of its own changed meanwhile (no `leave_run` here): the run's
    // map and light come back as they were, and so does the scene's land.
    #[test]
    fn switching_owners_resets_the_other_side() {
        let mut client = client();
        let resized = InputEvent::Resized {
            size: [800, 600],
            scale: 1.0,
        };
        client.run = Some(run());
        let first = client.frame(&[resized], 0.0);
        let (map, light) = (first.map.cells.expect("the run's map"), first.light);
        assert!(light.is_some(), "the run's light");

        let run = client.run.take();
        let scene = client.frame(&[], 0.0);
        let land = scene.map.cells.expect("the land");
        assert_ne!(land.glyphs, map.glyphs);
        assert!(
            scene.light.is_some() && scene.light != light,
            "the scene's light"
        );

        // The same run, unchanged: only the hand-over says to draw it again.
        client.run = run;
        let again = client.frame(&[], 0.0);
        assert_eq!(
            again.map.cells.expect("the run's map again").glyphs,
            map.glyphs
        );
        assert_eq!(again.light, light, "the run's light again");

        client.run = None;
        let back = client.frame(&[], 0.0);
        assert_eq!(back.map.cells.expect("the land again").glyphs, land.glyphs);
        assert_eq!(back.light, scene.light, "the scene's light again");
    }

    #[test]
    fn frozen_time_stands_still() {
        let mut client = client();
        (
            client.rendering.visual.seconds,
            client.rendering.visual.frozen,
        ) = (1.0, true);
        client.frame(&[], 0.5);
        assert_eq!(client.rendering.visual.seconds, 1.0);
    }

    #[test]
    fn the_capture_is_asked_for_once_in_its_frame() {
        let mut client = Client {
            capture: Some(Capture::Shot {
                path: "shot.png".into(),
                after: 3,
            }),
            ..client()
        };
        let asked: Vec<bool> = (0..5)
            .map(|_| client.frame(&[], 0.0).capture.is_some())
            .collect();
        assert_eq!(asked, [false, false, true, false, false]);
    }

    // A clip's frames are the same whatever time the host says passed between them: its
    // clock steps 1/fps a frame, and so are the pictures drawn from them.
    #[test]
    fn a_clip_is_the_same_whatever_the_hosts_clock_says() {
        let flags = ["ascmearc", "--clip", "clip", "--clip-to", "0.5"];
        let clip = Capture::from_args(&Args::parse_from(flags));
        let frames = |dts: &[f32]| {
            let mut client = Client {
                capture: clip.clone(),
                run: Some(run()),
                ..client()
            };
            let resized = InputEvent::Resized {
                size: [640, 360],
                scale: 1.0,
            };
            let mut frames = vec![client.frame(&[resized], 0.0)];
            frames.extend(dts.iter().cycle().take(14).map(|&dt| client.frame(&[], dt)));
            frames
        };
        let (steady, ragged) = (frames(&[1.0 / 60.0]), frames(&[0.5, 0.0, 0.003]));
        // Up to the clip's last frame, after which the host ends the run.
        assert!(steady[..15] == ragged[..15], "the frames differ");
        let saved: Vec<_> = steady.iter().filter_map(|f| f.capture.clone()).collect();
        assert_eq!(saved.len(), 15, "0.5 s at 30 frames a second");
        assert!(saved[14].last && saved.iter().filter(|r| r.last).count() == 1);
    }

    /// On a high-density display, the console centred on a surface no whole number of cells
    /// fits, the pointer is over the cell the host draws there: to the pixel, by the numbers of
    /// the frame it draws.
    #[test]
    fn the_mouse_finds_the_cell_the_host_draws_under_it() {
        let mut client = client();
        client.open_startup_screens();
        let (size, scale) = ([1999, 1501], 2.0);
        let frame = client.frame(&[InputEvent::Resized { size, scale }], 0.0);
        let params = &frame.ui.params;
        let ([left, top], [w, h]) = (params.origin, params.cell_size);
        assert!(left > 0.0 && top > 0.0, "margins");
        let row = client.console.hot.rows[2].clone();
        let selected = |client: &Client| client.console.hot.rows.iter().position(|r| r.selected);
        let (x, y) = (left + row.x.start as f32 * w, top + row.y.start as f32 * h);
        let to = |x, y| InputEvent::PointerMoved([x, y]);
        client.frame(&[to(0.0, 0.0)], 0.0);
        for (at, over) in [
            ((x, y), Some(2)),
            ((x, y - 1.0), Some(1)),
            ((x, y + h - 1.0), Some(2)),
            ((x, y + h), Some(3)),
            // Left of the row: it stays where it was.
            ((x - 1.0, y), Some(3)),
        ] {
            client.frame(&[to(at.0, at.1)], 0.0);
            assert_eq!(selected(&client), over, "{at:?}");
        }
        let turn = |px| InputEvent::Wheel(crate::frontend::WheelDelta::Pixels(px));
        client.frame(&[turn(h)], 0.0);
        assert_eq!(selected(&client), Some(2), "a cell's height is a line");
    }
    /// The aim comes to the cell the map draws under the pointer when that moves, a click looses
    /// at it, and the right button lets go of the aim.
    #[test]
    fn the_aim_follows_the_mouse_and_a_click_looses() {
        let throw = InputMode::Aim(Aim {
            kind: AimKind::Throw(0),
            at: Pos::new(1, 1),
        });
        let mut client = Client::for_test(&args(&[]), CONTENT.clone(), Some(game()));
        *client.mode = throw;
        let (size, scale) = ([1999, 1501], 2.0);
        client.frame(&[InputEvent::Resized { size, scale }], 0.0);
        let to = |at: Vec2| InputEvent::PointerMoved(at.to_array());
        let button = InputEvent::PointerPressed;
        // The pixel at the top left of a cell of the level.
        let corner = |client: &Client, p| client.map.grid.to_screen(crate::render::grid::point(p));
        let aimed = |client: &Client| match *client.mode {
            InputMode::Aim(aim) => Some(aim.at),
            _ => None,
        };
        let me = client.run.as_ref().expect("a run").world.player_pos();
        let (cell, p) = (client.map.grid.cell, me.step(Dir::E).step(Dir::SE));

        let at = corner(&client, p);
        client.frame(&[to(at)], 0.0);
        assert_eq!(aimed(&client), Some(Pos::new(1, 1)), "its first place");
        for (at, over) in [
            (at + cell, p.step(Dir::SE)),
            (at + cell - Vec2::ONE, p),
            (at - Vec2::X, p.step(Dir::W)),
            // The message line and the status bar are no cells of the map.
            (Vec2::new(at.x, 0.0), p.step(Dir::W)),
            (Vec2::new(at.x, 1500.0), p.step(Dir::W)),
            (at, p),
        ] {
            client.frame(&[to(at)], 0.0);
            assert_eq!(aimed(&client), Some(over), "{at}");
        }
        // Lying still it leaves the aim to the keys; a click is where the pointer is.
        let up = key(KeyCode::ArrowUp, ButtonState::Pressed);
        client.frame(&[up, to(at + Vec2::ONE)], 0.0);
        assert_eq!(aimed(&client), Some(p.step(Dir::N)));
        client.frame(&[button(PointerButton::Primary)], 0.0);
        let asked: Vec<_> = client.actions.read().map(|a| a.0.clone()).collect();
        assert_eq!(asked, [Action::Throw { item: 0, at: p }]);
        assert_eq!(*client.mode, InputMode::Normal);

        *client.mode = throw;
        client.frame(&[button(PointerButton::Secondary)], 0.0);
        assert!(client.actions.read().next().is_none() && *client.mode == InputMode::Normal);
    }
}
