//! The Bevy host of the client (`docs/dev/client.md`, #2227): Bevy is the window, the keyboard,
//! and the GPU, and this is all it does each frame:
//!
//! 1. [`collect`] translates Bevy's keyboard messages into [`InputEvent`]s;
//! 2. [`drive`] calls [`Client::frame`] with them and the frame's time;
//! 3. the present systems put the [`Frame`] it gave ([`Presented`]) on the screen: the camera's
//!    bloom and the tint overlay (`render/post.rs`), the capture (`capture.rs`), the exit here.
//!
//! The layers the frame does not carry yet are still read by the render systems from the
//! client's resources (`docs/dev/client.md`, "The plan").

use crate::cli::Args;
use crate::client::{Client, HostRequests};
use crate::frontend::input::key_codes;
use crate::frontend::{ButtonState, Frame, InputEvent, Key, KeyCode, KeyInput};
use bevy::input::keyboard as bevy_keys;
use bevy::prelude::{
    App, AppExit, IntoScheduleConfigs, Local, MessageReader, Mut, Plugin, ResMut, Resource, Time,
    Update, World,
};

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
            .init_resource::<HostRequests>()
            .init_resource::<Pending>()
            .init_resource::<Presented>()
            .add_systems(Update, (collect, drive).chain());
    }
}

/// Bevy's keyboard messages as the client's events: the frame's key events in order, then the
/// loss of the keyboard if there was one (as Bevy's own key state reads them).
fn collect(
    mut keys: MessageReader<bevy_keys::KeyboardInput>,
    mut lost: MessageReader<bevy_keys::KeyboardFocusLost>,
    mut pending: ResMut<Pending>,
) {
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
