//! The Bevy host of the client (`docs/dev/client.md`, #2227): Bevy is the window, the keyboard,
//! and the GPU, and this is all it does each frame:
//!
//! 1. [`collect`] translates Bevy's keyboard messages, the surface's size, and a request to
//!    close (the window's, or Ctrl+C in a terminal: [`interrupt`]) into [`InputEvent`]s;
//! 2. [`drive`] calls [`Client::frame`] with them and the frame's time;
//! 3. the present systems put the [`Frame`] it gave ([`Presented`]) on the screen: the atlas,
//!    the two consoles, and the light ([`consoles`]), the glow ([`glow`]), the free
//!    glyphs ([`free_glyphs`]), the camera's bloom and the tint overlay ([`post`]), the capture
//!    ([`capture`]), the exit here.
//!
//! The materials, the meshes, the camera, and the shaders (the `.wesl` files beside them) are
//! all under `host/`, and none of it reads the client: the [`Frame`] is all it is given.
//!
//! The client's whole life is two calls: [`Client::new`], when the plugin is built, and
//! [`Client::frame`]. Nothing of the client runs in a Bevy schedule of its own: Bevy's
//! `Startup`, `PreUpdate`, `PostUpdate`, and `Last` hold the host's systems only. The process
//! ends when a frame says so ([`Frame::quit`]), and otherwise only when there is no frame to
//! answer (`docs/dev/client.md` "How the process ends": the capture's own exit, a second Ctrl+C,
//! a renderer that failed): a window asked to close, or Ctrl+C, is an event for the client
//! ([`InputEvent::CloseRequested`]), which saves first. Where the log lines go is the host's too
//! ([`log`]).
//!
//! **Nothing is drawn before the client knows the surface** (the seam's contract,
//! `frontend/layers.rs`): the camera sleeps until [`collect`] has sent the first
//! [`InputEvent::Resized`], so the first picture is of a frame laid out for it.

pub mod capture;
pub mod consoles;
pub mod free_glyphs;
pub mod glow;
pub mod interrupt;
pub mod log;
pub mod post;
#[cfg(feature = "record-frames")]
mod record;

use crate::cli::Args;
use crate::client::Client;
use crate::frontend::input::key_codes;
use crate::frontend::{ButtonState, Frame, InputEvent, Key, KeyCode, KeyInput};
use bevy::input::keyboard as bevy_keys;
use bevy::prelude::{
    App, AppExit, Camera, IntoScheduleConfigs, Local, MessageReader, Plugin, Query, Res, ResMut,
    Resource, Single, Time, Update, With, World,
};
use bevy::window::{PrimaryWindow, Window, WindowCloseRequested};
use interrupt::Interrupt;

/// The client, held by its host.
#[derive(Resource)]
pub struct Hosted(pub Client);

/// The command line, for the host's own systems (the capture's size and scale).
#[derive(Resource)]
pub struct CommandLine(pub Args);

/// The input since the last frame, in order.
#[derive(Resource, Default)]
struct Pending(Vec<InputEvent>);

/// The frame the client gave last, which the present systems show.
#[derive(Resource, Default)]
pub struct Presented(pub Frame);

pub struct HostPlugin;

impl Plugin for HostPlugin {
    /// Added after the client was started (`main.rs`, which gives it as [`Hosted`], with the
    /// [`CommandLine`]).
    fn build(&self, app: &mut App) {
        let interrupt = Interrupt::default();
        #[cfg(not(target_arch = "wasm32"))]
        interrupt.install();
        app.insert_resource(interrupt)
            .init_resource::<Pending>()
            .init_resource::<Presented>()
            .add_plugins((
                capture::CapturePlugin,
                consoles::ConsolesPlugin,
                glow::GlowPlugin,
                free_glyphs::FreeGlyphsPlugin,
                post::PostPlugin,
            ))
            .add_systems(Update, (collect, drive).chain());
    }
}

/// What happened at the window as the client's events: the surface's size if it is new (the
/// first frame's always is), the frame's key events in order, then the loss of the keyboard if
/// there was one (as Bevy's own key state reads them), then a request to close: the window's
/// (`close_when_requested` is off, `main.rs`: the client answers it) or Ctrl+C's
/// ([`interrupt`]), sent once. With the first size the
/// camera wakes: from that frame on there is something laid out to draw.
///
/// This host never sends [`InputEvent::SurfaceLost`]: Bevy does not tell an app that its device
/// or its surface was lost. The engine's host does.
fn collect(
    mut keys: MessageReader<bevy_keys::KeyboardInput>,
    mut lost: MessageReader<bevy_keys::KeyboardFocusLost>,
    mut closes: MessageReader<WindowCloseRequested>,
    mut interrupt: ResMut<Interrupt>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    args: Res<CommandLine>,
    mut told: Local<Option<InputEvent>>,
    mut pending: ResMut<Pending>,
    mut cameras: Query<&mut Camera>,
) {
    let surface = surface(&args.0, window.as_deref().copied());
    if surface.is_some() && *told != surface {
        if told.is_none() {
            cameras.iter_mut().for_each(|mut c| c.is_active = true);
        }
        pending.0.extend(surface.clone());
        *told = surface;
    }
    let interrupted = interrupt.take();
    if keys.is_empty() && lost.is_empty() && closes.is_empty() && !interrupted {
        return;
    }
    pending
        .0
        .extend(keys.read().map(|k| InputEvent::Key(key_input(k))));
    if lost.read().count() > 0 {
        pending.0.push(InputEvent::FocusLost);
    }
    if closes.read().count() > 0 || interrupted {
        pending.0.push(InputEvent::CloseRequested);
    }
}

/// The surface the frames are drawn on: the offscreen image of `--capture`, which has the
/// size and scale the flags give, or else the window (`None` once it has closed).
fn surface(args: &Args, window: Option<&Window>) -> Option<InputEvent> {
    if capture::is_headless(args) {
        return Some(InputEvent::Resized {
            size: args.window.to_array(),
            scale: args.scale.unwrap_or(1.0),
        });
    }
    window.map(|window| InputEvent::Resized {
        size: [window.physical_width(), window.physical_height()],
        scale: window.scale_factor(),
    })
}

/// One frame of the client, and what it asks of the process. A process ended by Ctrl+C keeps
/// the conventional exit code ([`interrupt::EXIT_CODE`]).
fn drive(
    world: &mut World,
    mut input: Local<Vec<InputEvent>>,
    #[cfg(feature = "record-frames")] mut recorder: Local<record::Recorder>,
) {
    input.clear();
    input.append(&mut world.resource_mut::<Pending>().0);
    let dt = world.resource::<Time>().delta_secs();
    let frame = world.resource_mut::<Hosted>().0.frame(&input, dt);
    #[cfg(feature = "record-frames")]
    recorder.record(&frame);
    if frame.quit {
        world.write_message(if world.resource::<Interrupt>().told() {
            AppExit::from_code(interrupt::EXIT_CODE)
        } else {
            AppExit::Success
        });
    }
    world.resource_mut::<Presented>().0 = frame;
}

fn key_input(key: &bevy_keys::KeyboardInput) -> KeyInput {
    KeyInput {
        key_code: key_code(key.key_code),
        logical_key: logical_key(&key.logical_key),
        state: match key.state {
            bevy::input::ButtonState::Pressed => ButtonState::Pressed,
            bevy::input::ButtonState::Released => ButtonState::Released,
        },
        text: key.text.as_ref().map(|text| text.to_string()),
        repeat: key.repeat,
    }
}

/// Bevy's physical key as the client's: the same names, one to one ([`key_codes!`]), so a key
/// Bevy gains fails to compile here until the client's list has it.
fn key_code(code: bevy_keys::KeyCode) -> KeyCode {
    macro_rules! table {
        ($($name:ident),* $(,)?) => {
            match code {
                bevy_keys::KeyCode::Unidentified(_) => KeyCode::Unidentified,
                $(bevy_keys::KeyCode::$name => KeyCode::$name,)*
            }
        };
    }
    key_codes!(table)
}

fn logical_key(key: &bevy_keys::Key) -> Key {
    use bevy_keys::Key as B;
    match key {
        B::Character(text) => Key::Character(text.to_string()),
        B::Dead(ch) => Key::Dead(*ch),
        B::Alt => Key::Alt,
        B::ArrowDown => Key::ArrowDown,
        B::ArrowLeft => Key::ArrowLeft,
        B::ArrowRight => Key::ArrowRight,
        B::ArrowUp => Key::ArrowUp,
        B::Backspace => Key::Backspace,
        B::Clear => Key::Clear,
        B::Control => Key::Control,
        B::Delete => Key::Delete,
        B::End => Key::End,
        B::Enter => Key::Enter,
        B::Escape => Key::Escape,
        B::Home => Key::Home,
        B::Insert => Key::Insert,
        B::PageDown => Key::PageDown,
        B::PageUp => Key::PageUp,
        B::Shift => Key::Shift,
        B::Space => Key::Space,
        B::Super => Key::Super,
        B::Tab => Key::Tab,
        _ => Key::Unidentified,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The engine's host reads winit's keys with a table of its own
    // (`ascmearc_engine::host::keys`): the two must name every key alike, or a binding would
    // mean another key on the other host.
    #[test]
    fn the_engine_host_translates_the_same_keys() {
        macro_rules! bevys {
            ($($name:ident),* $(,)?) => {
                vec![$((
                    format!("{:?}", bevy_keys::KeyCode::$name),
                    key_code(bevy_keys::KeyCode::$name),
                )),*]
            };
        }
        let bevys: Vec<(String, KeyCode)> = key_codes!(bevys);
        let engines: Vec<(String, KeyCode)> = ascmearc_engine::host::keys::key_code_table()
            .into_iter()
            .map(|(winits, ours)| (format!("{winits:?}"), ours))
            .collect();
        assert_eq!(bevys, engines);
    }

    #[test]
    fn keys_keep_their_names_across_the_seam() {
        // The names are the settings file's (`KeyBinding::to_text`).
        for (theirs, ours) in [
            (bevy_keys::KeyCode::ArrowUp, KeyCode::ArrowUp),
            (bevy_keys::KeyCode::Numpad8, KeyCode::Numpad8),
            (bevy_keys::KeyCode::NumpadDecimal, KeyCode::NumpadDecimal),
            (bevy_keys::KeyCode::F35, KeyCode::F35),
            (bevy_keys::KeyCode::KeyA, KeyCode::KeyA),
        ] {
            assert_eq!(key_code(theirs), ours);
            assert_eq!(format!("{theirs:?}"), format!("{ours:?}"));
        }
        let unknown = bevy_keys::KeyCode::Unidentified(bevy_keys::NativeKeyCode::Unidentified);
        assert_eq!(key_code(unknown), KeyCode::Unidentified);
    }

    #[test]
    fn the_surface_is_the_capture_or_the_window() {
        use clap::Parser;
        let flags = ["ascmearc", "--window", "640x480", "--capture", "shot.png"];
        let headless = Args::parse_from(flags);
        let size = [640, 480];
        let scale = 1.0;
        assert_eq!(
            surface(&headless, None),
            Some(InputEvent::Resized { size, scale })
        );
        let windowed = Args::parse_from(["ascmearc"]);
        // A window that has closed says nothing: the client keeps the last size.
        assert_eq!(surface(&windowed, None), None);
        let mut window = Window::default();
        window.resolution.set_physical_resolution(1280, 720);
        window.resolution.set_scale_factor_override(Some(2.0));
        let (size, scale) = ([1280, 720], 2.0);
        assert_eq!(
            surface(&windowed, Some(&window)),
            Some(InputEvent::Resized { size, scale })
        );
    }

    // The seam's contract: nothing is drawn before the first `Resized` has been sent.
    #[test]
    fn the_camera_sleeps_until_the_surface_is_told() {
        use bevy::ecs::message::Messages;
        use clap::Parser;
        let mut world = World::new();
        world.init_resource::<Messages<bevy_keys::KeyboardInput>>();
        world.init_resource::<Messages<bevy_keys::KeyboardFocusLost>>();
        world.init_resource::<Messages<WindowCloseRequested>>();
        world.init_resource::<Pending>();
        world.init_resource::<Interrupt>();
        // No window yet (and no capture): there is no size to tell.
        world.insert_resource(CommandLine(Args::parse_from(["ascmearc"])));
        let asleep = Camera {
            is_active: false,
            ..Camera::default()
        };
        let camera = world.spawn(asleep).id();
        world.run_system_cached(collect).unwrap();
        assert!(world.resource::<Pending>().0.is_empty());
        assert!(!world.get::<Camera>(camera).unwrap().is_active);

        let mut window = Window::default();
        window.resolution.set_physical_resolution(1280, 720);
        world.spawn((window, PrimaryWindow));
        world.run_system_cached(collect).unwrap();
        let sent = &world.resource::<Pending>().0;
        assert!(matches!(sent[..], [InputEvent::Resized { .. }]), "{sent:?}");
        assert!(world.get::<Camera>(camera).unwrap().is_active);

        // The window's close button closes nothing: it is the client's to answer.
        let window = bevy::prelude::Entity::PLACEHOLDER;
        world.write_message(WindowCloseRequested { window });
        world.resource_mut::<Pending>().0.clear();
        world.run_system_cached(collect).unwrap();
        assert_eq!(world.resource::<Pending>().0, [InputEvent::CloseRequested]);
    }

    // Ctrl+C in a terminal closes nothing either: the flag its handler raised is a request to
    // close, sent once, and the client saves and quits on it as for the window's button.
    #[test]
    fn ctrl_c_is_a_request_to_close() {
        use bevy::ecs::message::Messages;
        use clap::Parser;
        let mut world = World::new();
        world.init_resource::<Messages<bevy_keys::KeyboardInput>>();
        world.init_resource::<Messages<bevy_keys::KeyboardFocusLost>>();
        world.init_resource::<Messages<WindowCloseRequested>>();
        world.init_resource::<Pending>();
        world.init_resource::<Interrupt>();
        world.insert_resource(CommandLine(Args::parse_from(["ascmearc"])));
        world.run_system_cached(collect).unwrap();
        assert!(world.resource::<Pending>().0.is_empty());

        world.resource::<Interrupt>().raise();
        world.run_system_cached(collect).unwrap();
        assert_eq!(world.resource::<Pending>().0, [InputEvent::CloseRequested]);
        world.resource_mut::<Pending>().0.clear();
        world.run_system_cached(collect).unwrap();
        assert!(world.resource::<Pending>().0.is_empty(), "sent once");
    }

    #[test]
    fn a_press_crosses_with_its_text() {
        let press = bevy_keys::KeyboardInput {
            key_code: bevy_keys::KeyCode::KeyK,
            logical_key: bevy_keys::Key::Character("K".into()),
            state: bevy::input::ButtonState::Pressed,
            text: Some("K".into()),
            repeat: true,
            window: bevy::prelude::Entity::PLACEHOLDER,
        };
        assert_eq!(
            key_input(&press),
            KeyInput {
                key_code: KeyCode::KeyK,
                logical_key: Key::Character("K".into()),
                state: ButtonState::Pressed,
                text: Some("K".into()),
                repeat: true,
            }
        );
        assert_eq!(logical_key(&bevy_keys::Key::F1), Key::Unidentified);
    }
}
