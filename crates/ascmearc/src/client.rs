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
//! field and a method here. What has moved is a field of [`Client`].

use crate::cli::Args;
use crate::frontend::{CaptureRequest, Frame, InputEvent};
use crate::input::{FrameInput, Held};
use crate::render::grid::MapGrid;
use crate::render::post::{self, ScreenTints};
use crate::render::{Effects, VisualTime};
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
}

impl Client {
    pub fn new(args: &Args) -> Self {
        Self {
            capture: (args.capture.clone()).map(|path| (path, args.capture_after_frames)),
            frames: 0,
        }
    }

    /// Runs one frame: takes the `input` since the last one, in order, advances visual time by
    /// `dt` seconds (animation only: no rule reads it, and no outcome depends on how many
    /// frames a second there are), and gives what to show.
    pub fn frame(&mut self, legacy: &mut World, input: &[InputEvent], dt: f32) -> Frame {
        legacy.resource_mut::<Held>().read(input);
        let presses = input.iter().filter_map(|event| match event {
            InputEvent::Key(key) => Some(key.clone()),
            InputEvent::FocusLost => None,
        });
        legacy.resource_mut::<FrameInput>().0.extend(presses);
        if !legacy.resource::<VisualTime>().frozen {
            legacy.resource_mut::<VisualTime>().seconds += dt;
        }

        legacy.run_schedule(ClientFrame);

        let time = legacy.resource::<VisualTime>().seconds;
        let effects = *legacy.resource::<Effects>();
        let clip = legacy.resource::<MapGrid>().clip;
        let mut tints = legacy.resource_mut::<ScreenTints>();
        let tint = post::compose(&mut tints, effects.screen_fades, clip, time);
        Frame {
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
            frames: 0,
        };
        let asked: Vec<bool> = (0..5)
            .map(|_| client.frame(&mut world, &[], 0.0).capture.is_some())
            .collect();
        assert_eq!(asked, [false, false, true, false, false]);
    }
}
