//! The client: the game as its host sees it, one [`Client::frame`] call a frame
//! (`docs/dev/client.md`, #2227).
//!
//! A host (`crate::host`, Bevy's; later the engine's) translates what happened at its window
//! into [`InputEvent`]s, calls [`Client::frame`], and shows the [`Frame`] it gets back. It
//! knows nothing else of the client.
//!
//! **In transition.** The client is on its way to being plain Rust state. Until it is, most of
//! it is still Bevy resources and the systems of the [`ClientFrame`] schedule, in the world
//! [`Client::frame`] takes as `legacy`: the parameter goes when the last of them has become a
//! field and a method here. What has moved is a field of [`Client`]. The frame's first and
//! last steps, [`render::layout`] and [`render::compose`], are systems too, which
//! [`Client::frame`] calls itself, around the schedule.

use crate::cli::Args;
use crate::frontend::{CaptureRequest, Frame, InputEvent};
use crate::input::{FrameInput, Held};
use crate::render::grid::MapGrid;
use crate::render::post::{self, ScreenTints};
use crate::render::{self, Effects, Surface, VisualTime};
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use std::path::PathBuf;

/// The client's frame: every system of the client that has not become a method yet, run by
/// [`Client::frame`] and by nothing else. Input is routed first, the simulation applies what it
/// asked (`game::SimSet`), and the presentation reads the result.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClientFrame;

/// What the client's systems ask of the host, taken into the next [`Frame`].
#[derive(Resource, Debug, Default)]
pub struct HostRequests {
    /// Close the window and end the process ([`Frame::quit`]).
    pub quit: bool,
}

/// The client. See the module's words on what it holds so far.
#[derive(Debug, Default)]
pub struct Client {
    /// `--capture`: the file, and the frame whose picture goes into it.
    capture: Option<(PathBuf, u32)>,
    /// Frames run, while a capture is still to be asked for.
    frames: u32,
    /// The surface the host draws on, once it has said (`InputEvent::Resized`).
    surface: Option<Surface>,
}

impl Client {
    pub fn new(args: &Args) -> Self {
        Self {
            capture: (args.capture.clone()).map(|path| (path, args.capture_after_frames)),
            frames: 0,
            surface: None,
        }
    }

    /// Runs one frame: takes the `input` since the last one, in order, advances visual time by
    /// `dt` seconds (animation only: no rule reads it, and no outcome depends on how many
    /// frames a second there are), and gives what to show.
    pub fn frame(&mut self, legacy: &mut World, input: &[InputEvent], dt: f32) -> Frame {
        legacy.resource_mut::<Held>().read(input);
        for event in input {
            match event {
                InputEvent::Key(key) => legacy.resource_mut::<FrameInput>().0.push(key.clone()),
                InputEvent::FocusLost => {}
                &InputEvent::Resized { size, scale } => {
                    let size = size.into();
                    self.surface = Some(Surface { size, scale });
                }
            }
        }
        if !legacy.resource::<VisualTime>().frozen {
            legacy.resource_mut::<VisualTime>().seconds += dt;
        }

        // Nothing is laid out until the host has said how large its surface is.
        if let Some(surface) = self.surface {
            legacy
                .run_system_cached_with(render::layout, surface)
                .expect("the layout's resources exist");
        }
        legacy.run_schedule(ClientFrame);
        let layers = legacy
            .run_system_cached(render::compose)
            .expect("the layers' resources exist");

        let time = legacy.resource::<VisualTime>().seconds;
        let effects = *legacy.resource::<Effects>();
        let clip = legacy.resource::<MapGrid>().clip;
        let mut tints = legacy.resource_mut::<ScreenTints>();
        let tint = post::compose(&mut tints, effects.screen_fades, clip, time);
        Frame {
            atlas: layers.atlas,
            anims: layers.anims,
            map: layers.map,
            light: layers.light,
            ui: layers.ui,
            post: crate::frontend::Post {
                bloom: effects.glow,
                tint,
            },
            quit: std::mem::take(&mut legacy.resource_mut::<HostRequests>().quit),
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

    fn world() -> World {
        let mut world = World::new();
        world.init_resource::<Held>();
        world.init_resource::<FrameInput>();
        world.init_resource::<HostRequests>();
        world.init_resource::<MapGrid>();
        world.init_resource::<ScreenTints>();
        world.init_resource::<render::console::Console>();
        world.init_resource::<render::ConsoleLayout>();
        world.init_resource::<render::atlas::GlyphAtlas>();
        world.init_resource::<render::anim::AnimTable>();
        world.init_resource::<render::lighting::SpellLights>();
        world.init_resource::<render::lighting::VisualLight>();
        world.init_resource::<crate::settings::Settings>();
        world.insert_resource(VisualTime::default());
        world.insert_resource(crate::settings::Settings::default().effective_effects(false));
        world.add_schedule(Schedule::new(ClientFrame));
        world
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
        let mut client = Client::default();
        let down = key(KeyCode::ControlLeft, ButtonState::Pressed);
        let frame = client.frame(&mut world, std::slice::from_ref(&down), 0.25);
        assert_eq!(world.resource::<VisualTime>().seconds, 0.25);
        assert!(!frame.quit && frame.capture.is_none() && frame.post.tint.is_none());
        // No system read the press here: it waits for the router, and Ctrl is held.
        assert_eq!(world.resource::<FrameInput>().0.len(), 1);
        assert_eq!(Mods::held(world.resource::<Held>()), Mods::CTRL);

        // Losing the keyboard lets every key go, after the frame's presses.
        world.resource_mut::<HostRequests>().quit = true;
        let frame = client.frame(&mut world, &[down, InputEvent::FocusLost], 0.25);
        assert_eq!(Mods::held(world.resource::<Held>()), Mods::NONE);
        assert!(frame.quit && world.resource::<VisualTime>().seconds == 0.5);
        assert!(!client.frame(&mut world, &[], 0.0).quit, "asked once");
    }

    #[test]
    fn a_frame_carries_what_changed_and_only_that() {
        let mut world = world();
        world.insert_resource(render::atlas::Font::load().unwrap());
        let content = ascmearc_assets::content().expect("built-in content loads");
        world.insert_resource(crate::game::GameContent(content.into()));
        let mut client = Client::default();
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
        assert_eq!(frame.ui.params.grid_size, [800 / w, 600 / h]);

        // A new scale is a new font size: a new atlas, table, and layout.
        let frame = client.frame(&mut world, &[resized(2.0)], 0.0);
        assert!(frame.atlas.is_some() && frame.anims.is_some() && frame.ui.cells.is_some());
        assert_eq!(frame.ui.params.cell_size[0], w as f32 * 2.0);
    }

    #[test]
    fn frozen_time_stands_still() {
        let mut world = world();
        world.insert_resource(VisualTime {
            seconds: 1.0,
            frozen: true,
        });
        Client::default().frame(&mut world, &[], 0.5);
        assert_eq!(world.resource::<VisualTime>().seconds, 1.0);
    }

    #[test]
    fn the_capture_is_asked_for_once_in_its_frame() {
        let mut world = world();
        let mut client = Client {
            capture: Some(("shot.png".into(), 3)),
            ..Client::default()
        };
        let asked: Vec<bool> = (0..5)
            .map(|_| client.frame(&mut world, &[], 0.0).capture.is_some())
            .collect();
        assert_eq!(asked, [false, false, true, false, false]);
    }
}
