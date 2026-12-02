//! The interface's sounds through the whole client: keys pressed on the real screens and in
//! play, and the plays the frame carries (docs/design/audio.md §10, PR 6b).

use super::Client;
use crate::audio::Packed;
use crate::cli::Args;
use crate::frontend::{
    BUS_INTERFACE, ButtonState, Frame, InputEvent, Key, KeyCode, KeyInput, Play,
};
use crate::game::Game;
use ascmearc_core::content::Content;
use clap::Parser;
use std::sync::{Arc, LazyLock};

/// Long enough that no sound is still in its cooldown.
const DT: f32 = 0.25;

fn content() -> Arc<Content> {
    static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
        ascmearc_assets::content()
            .expect("built-in content loads")
            .into()
    });
    CONTENT.clone()
}

/// A client of `flags` (with none of the player's files) whose sound device has opened and
/// whose set has been sent.
fn client(flags: &[&str], run: Option<Game>) -> Client {
    let args = Args::parse_from(["ascmearc", "--capture", "shot.png"].iter().chain(flags));
    let mut client = Client::for_test(&args, content(), run);
    client.open_startup_screens();
    let frame = client.frame(&[InputEvent::AudioOpened { rate: 48000 }], DT);
    assert!(frame.audio.sounds.is_some(), "the set is sent");
    client
}

fn press(key_code: KeyCode) -> InputEvent {
    InputEvent::Key(KeyInput {
        key_code,
        logical_key: Key::Unidentified,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
    })
}

/// The sounds a frame plays, by their ids.
fn played(frame: &Frame) -> Vec<String> {
    let content = content();
    let packed = Packed::of(&content);
    let ids = (frame.audio.plays.iter()).map(|play: &Play| {
        let sound = (content.sounds().all().iter())
            .find(|sound| packed.index(&sound.id) == Some(play.group))
            .expect("a sound of the set");
        sound.id.clone()
    });
    ids.collect()
}

#[test]
fn the_menus_cursor_ticks_and_choosing_is_silent() {
    let mut client = client(&[], None);
    // The main menu is open: its cursor moves, both ways.
    for key in [KeyCode::ArrowDown, KeyCode::ArrowUp] {
        let frame = client.frame(&[press(key)], DT);
        assert_eq!(played(&frame), ["tick"], "{key:?}");
        assert_eq!(frame.audio.plays[0].bus, BUS_INTERFACE);
    }
    // No key: no sound. Opening a screen: the shipped map names no sound for it.
    assert!(client.frame(&[], DT).audio.plays.is_empty());
}

#[test]
fn a_key_play_has_no_use_for_beeps() {
    let world = ascmearc_core::World::new(content(), "showcase", None).expect("a run");
    let mut client = client(&[], Some(Game::from_world(world, "tamsin-1".into())));
    // F12 is bound to nothing and is no developer key.
    let frame = client.frame(&[press(KeyCode::F12)], DT);
    assert_eq!(played(&frame), ["beep"]);
    // A held key that did nothing beeps once, at its press.
    let mut held = press(KeyCode::F12);
    if let InputEvent::Key(key) = &mut held {
        key.repeat = true;
    }
    assert!(client.frame(&[held], DT).audio.plays.is_empty());
}

#[test]
fn a_changed_volume_beeps_at_the_new_level() {
    let mut client = client(&["--screen", "settings"], None);
    // Down the settings' rows to the first whose Left changes a volume (the rows above it each
    // stepped back by Right).
    let mut found = None;
    for _ in 0..80 {
        let before = (*client.settings).clone();
        let frame = client.frame(&[press(KeyCode::ArrowLeft)], DT);
        if client.settings.audio.master != before.audio.master {
            found = Some(frame);
            break;
        }
        client.frame(&[press(KeyCode::ArrowRight)], DT);
        client.frame(&[press(KeyCode::ArrowDown)], DT);
    }
    let frame = found.expect("a volume row");
    assert_eq!(client.settings.audio.master, 50);
    assert_eq!(played(&frame), ["beep"]);
    let play = frame.audio.plays[0];
    assert_eq!(play.bus, BUS_INTERFACE);
    // At the new level: the frame's master is the new one.
    assert!((frame.audio.params.master - 0.25).abs() < 1e-6);
}
