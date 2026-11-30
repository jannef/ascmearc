//! The Bevy host of the client (`docs/dev/client.md`, #2227): Bevy is the window, the keyboard,
//! and the GPU, and this is all it does each frame:
//!
//! 1. [`collect`] translates Bevy's keyboard messages and the surface's size into
//!    [`InputEvent`]s;
//! 2. [`drive`] calls [`Client::frame`] with them and the frame's time;
//! 3. the present systems put the [`Frame`] it gave ([`Presented`]) on the screen: the atlas,
//!    the two consoles, and the light ([`consoles`]), the camera's bloom and the tint overlay
//!    (`render/post.rs`), the capture (`capture.rs`), the exit here.
//!
//! The layers the frame does not carry yet (the free glyphs, the circles) are still read by
//! the render systems from the client's resources (`docs/dev/client.md`, "The plan").

pub mod consoles;

use crate::cli::Args;
use crate::client::Client;
use crate::frontend::input::key_codes;
use crate::frontend::{ButtonState, Frame, InputEvent, Key, KeyCode, KeyInput};
use bevy::input::keyboard as bevy_keys;
use bevy::prelude::{
    App, AppExit, IntoScheduleConfigs, Local, MessageReader, Mut, Plugin, Res, ResMut, Resource,
    Single, Time, Update, With, World,
};
use bevy::window::{PrimaryWindow, Window};

/// The client, held by its host.
#[derive(Resource)]
pub struct Hosted(pub Client);

/// The input since the last frame, in order.
#[derive(Resource, Default)]
struct Pending(Vec<InputEvent>);

/// The frame the client gave last, which the present systems show.
#[derive(Resource, Default)]
pub struct Presented(pub Frame);

pub struct HostPlugin;

impl Plugin for HostPlugin {
    fn build(&self, app: &mut App) {
        let client = Client::new(app.world().resource::<Args>());
        app.insert_resource(Hosted(client))
            .init_resource::<Pending>()
            .init_resource::<Presented>()
            .add_plugins(consoles::ConsolesPlugin)
            .add_systems(Update, (collect, drive).chain());
    }
}

/// What happened at the window as the client's events: the surface's size if it is new (the
/// first frame's always is), the frame's key events in order, then the loss of the keyboard if
/// there was one (as Bevy's own key state reads them).
fn collect(
    mut keys: MessageReader<bevy_keys::KeyboardInput>,
    mut lost: MessageReader<bevy_keys::KeyboardFocusLost>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    args: Res<Args>,
    mut told: Local<Option<InputEvent>>,
    mut pending: ResMut<Pending>,
) {
    let surface = surface(&args, window.as_deref().copied());
    if surface.is_some() && *told != surface {
        pending.0.extend(surface.clone());
        *told = surface;
    }
    if keys.is_empty() && lost.is_empty() {
        return;
    }
    pending
        .0
        .extend(keys.read().map(|k| InputEvent::Key(key_input(k))));
    if lost.read().count() > 0 {
        pending.0.push(InputEvent::FocusLost);
    }
}

/// The surface the frames are drawn on: the offscreen image of `--capture`, which has the
/// size and scale the flags give, or else the window (`None` once it has closed).
fn surface(args: &Args, window: Option<&Window>) -> Option<InputEvent> {
    if crate::capture::is_headless(args) {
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

/// One frame of the client, and what it asks of the process.
fn drive(world: &mut World, mut input: Local<Vec<InputEvent>>) {
    input.clear();
    input.append(&mut world.resource_mut::<Pending>().0);
    let dt = world.resource::<Time>().delta_secs();
    let frame =
        world.resource_scope(|world, mut client: Mut<Hosted>| client.0.frame(world, &input, dt));
    if frame.quit {
        world.write_message(AppExit::Success);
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
