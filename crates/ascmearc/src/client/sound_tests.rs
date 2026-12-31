//! The interface's sounds through the whole client: keys pressed on the real screens and in
//! play, and the plays the frame carries (docs/design/audio.md §10, PR 6b); and the music's
//! stream commands from the title to a run and back, and through a death (docs/design/music.md
//! §12.3).

use super::Client;
use crate::audio::Packed;
use crate::cli::Args;
use crate::client::watch::Tracked;
use crate::frontend::{
    BUS_INTERFACE, ButtonState, Frame, InputEvent, Key, KeyCode, KeyInput, Play, StreamCommand,
};
use crate::game::Game;
use crate::test_support::{CONTENT, GAME};
use ascmearc_sfx::files::music::Place;
use clap::Parser;

/// Long enough that no sound is still in its cooldown.
const DT: f32 = 0.25;

/// A client of `flags` (with none of the player's files) whose sound device has opened and
/// whose set has been sent.
fn client(flags: &[&str], run: Option<Game>) -> Client {
    let args = Args::parse_from(["ascmearc", "--capture", "shot.png"].iter().chain(flags));
    let mut client = Client::for_test(&args, CONTENT.clone(), run);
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

/// A key that types `ch`.
fn typed(ch: char) -> InputEvent {
    InputEvent::Key(KeyInput {
        key_code: KeyCode::Unidentified,
        logical_key: Key::Character(ch.to_string()),
        state: ButtonState::Pressed,
        text: Some(ch.to_string()),
        repeat: false,
    })
}

/// The sounds a frame plays, by their ids.
fn played(frame: &Frame) -> Vec<String> {
    let packed = Packed::of(&GAME.1);
    let ids = (frame.audio.plays.iter()).map(|play: &Play| {
        let sound = (GAME.1.all().iter())
            .find(|sound| packed.index(&sound.sound.id) == Some(play.group))
            .expect("a sound of the set");
        sound.sound.id.clone()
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
    let world = ascmearc_simulation::World::new(CONTENT.clone(), "showcase", None).expect("a run");
    let mut client = client(&[], Some(Game::from_world(world, "tamsin-1".into())));
    // F12 is bound to nothing and is no developer key: silent, held or not.
    let frame = client.frame(&[press(KeyCode::F12)], DT);
    assert!(frame.audio.plays.is_empty());
    let mut held = press(KeyCode::F12);
    if let InputEvent::Key(key) = &mut held {
        key.repeat = true;
    }
    assert!(client.frame(&[held], DT).audio.plays.is_empty());
}

#[test]
fn a_changed_volume_beeps_at_the_new_level() {
    let mut client = client(&["--screen", "settings"], None);
    // The Sound page by its number, then down to the master volume's row, by its place there.
    let (page, master) = crate::ui::master_row();
    client.frame(&[typed(page)], DT);
    for _ in 0..master {
        client.frame(&[press(KeyCode::ArrowDown)], DT);
    }
    let before = client.settings.audio.master;
    let frame = client.frame(&[press(KeyCode::ArrowLeft)], DT);
    assert_eq!((before, client.settings.audio.master), (60, 50));
    assert_eq!(played(&frame), ["beep"]);
    let play = frame.audio.plays[0];
    assert_eq!(play.bus, BUS_INTERFACE);
    // At the new level: the frame's master is the new one.
    assert!((frame.audio.params.master - 0.25).abs() < 1e-6);
}

#[test]
fn the_players_own_step_is_heard_once_on_the_worlds_bus() {
    let world = ascmearc_simulation::World::new(CONTENT.clone(), "showcase", None).expect("a run");
    let mut client = client(&[], Some(Game::from_world(world, "tamsin-2".into())));
    let run = client.run_mut().expect("a run");
    let stepped = ascmearc_simulation::Dir::ALL.into_iter().any(|dir| {
        run.apply(&ascmearc_simulation::Action::Move(dir));
        run.last_outcome.took_turn
    });
    assert!(stepped, "the player steps somewhere");
    let frame = client.frame(&[], DT);
    let ids = played(&frame);
    let steps: Vec<&Play> = (frame.audio.plays.iter().zip(&ids))
        .filter(|(_, id)| *id == "step")
        .map(|(play, _)| play)
        .collect();
    assert_eq!(steps.len(), 1, "{ids:?}");
    assert_eq!(steps[0].bus, crate::frontend::BUS_WORLD);
    // One's own steps are 6 dB down, and this one up to its jitter more; nobody else walks near.
    let jitter = GAME.1.get("step").expect("a step").mix.jitter_gain;
    let gain = 20.0 * f64::from(steps[0].gain).log10();
    assert!((-6.01 - jitter..=-5.99).contains(&gain), "{gain} dB");
    // The turn is heard once.
    let again = client.frame(&[], DT);
    assert!(!played(&again).contains(&"step".to_string()));
}

/// The stream commands of `frames` frames, each with the frame's number.
fn streamed(client: &mut Client, frames: usize) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    for frame in 0..frames {
        for command in client.frame(&[], DT).audio.streams {
            let name = match command {
                StreamCommand::Load { .. } => "load",
                StreamCommand::Play { .. } => "play",
                StreamCommand::Gain { .. } => "gain",
                StreamCommand::Set { .. } => "set",
                StreamCommand::Stop { .. } => "stop",
                StreamCommand::Forget { .. } => "forget",
            };
            out.push((frame, name));
        }
    }
    out
}

#[test]
fn the_title_plays_the_vorspiel_a_run_stops_it_and_the_title_plays_it_again() {
    let args = Args::parse_from(["ascmearc"]);
    let mut client = Client::for_test(&args, CONTENT.clone(), None);
    client.open_startup_screens();
    // The device opens on the main menu: the cued piece's bytes, then, the title having held
    // for `start_delay`, the piece from bar 1 on the music bus.
    let opened = client.frame(&[InputEvent::AudioOpened { rate: 48000 }], DT);
    let [
        StreamCommand::Load { piece, .. },
        StreamCommand::Load { .. },
        StreamCommand::Load { .. },
        StreamCommand::Load { .. },
    ] = opened.audio.streams.as_slice()
    else {
        panic!("{:?}", opened.audio.streams);
    };
    let delay = GAME.1.mix().music.start_delay;
    let at = (delay / f64::from(DT)).ceil() as usize - 1;
    assert_eq!(streamed(&mut client, 8), [(at, "play"), (at, "set")]);
    let content = CONTENT.clone();
    let (index, cued) = GAME.2.cue(Place::Title).expect("a cue");
    assert_eq!(*piece, index as u32);
    assert!(cued.id.starts_with("rheingold_vorspiel+"));
    // A run begins: the piece fades out, and nothing more is said while it lasts.
    let world = ascmearc_simulation::World::new(content.clone(), "arena", None).expect("a run");
    client.run = Some(Tracked::new(Game::from_world(world, "pip-1".into())));
    assert_eq!(streamed(&mut client, 12), [(0, "stop")]);
    // Back to the title (save and quit, a death): from bar 1 again, after the delay.
    client.run = None;
    let at = (delay / f64::from(DT)).ceil() as usize;
    assert_eq!(streamed(&mut client, 8), [(at, "play"), (at, "set")]);
}

/// The piece of each `Play` among `frames` frames' commands, with the frame's number.
fn plays(client: &mut Client, events: &[InputEvent], frames: usize) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    for frame in 0..frames {
        let events = if frame == 0 { events } else { &[] };
        for command in client.frame(events, DT).audio.streams {
            match command {
                StreamCommand::Play { piece, .. } => {
                    let id = &GAME.2.all()[piece as usize].id;
                    out.push((
                        frame,
                        if id == "wagner_death" {
                            "death"
                        } else {
                            "title"
                        },
                    ));
                }
                StreamCommand::Stop { .. } => out.push((frame, "stop")),
                _ => {}
            }
        }
    }
    out
}

/// A client with its saves in a folder of the test's own (`tag`), its title open, the device
/// open: the client, the frames the music waits before it starts, and the folder.
fn deathcue(tag: &str) -> (Client, usize, std::path::PathBuf) {
    let content = CONTENT.clone();
    let dir = std::env::temp_dir().join(format!("ascmearc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let args = Args::parse_from(["ascmearc", "--save-dir", dir.to_str().expect("utf-8")]);
    let mut client = Client::for_test(&args, content.clone(), None);
    client.open_startup_screens();
    let delay = GAME.1.mix().music.start_delay;
    let at = (delay / f64::from(DT)).ceil() as usize;
    (client, at, dir)
}

/// The device opened under the title: the Vorspiel begins after the delay.
#[test]
fn the_title_plays_the_vorspiel_after_the_delay() {
    let (mut client, at, dir) = deathcue("deathcue-title");
    let opened = [InputEvent::AudioOpened { rate: 48000 }];
    assert_eq!(plays(&mut client, &opened, 8), [(at, "title")]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A run: the Vorspiel fades out.
#[test]
fn a_run_stops_the_vorspiel() {
    let (mut client, _, dir) = deathcue("deathcue-run");
    let opened = [InputEvent::AudioOpened { rate: 48000 }];
    plays(&mut client, &opened, 8);
    let world = ascmearc_simulation::World::new(CONTENT.clone(), "arena", None).expect("a run");
    client.run = Some(Tracked::new(Game::from_world(world, "pip-1".into())));
    assert_eq!(plays(&mut client, &[], 8), [(0, "stop")]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A run under way, then its player dead: the client, the delay, and the folder.
fn dead(tag: &str) -> (Client, usize, std::path::PathBuf) {
    let (mut client, at, dir) = deathcue(tag);
    let opened = [InputEvent::AudioOpened { rate: 48000 }];
    plays(&mut client, &opened, 8);
    let world = ascmearc_simulation::World::new(CONTENT.clone(), "arena", None).expect("a run");
    client.run = Some(Tracked::new(Game::from_world(world, "pip-1".into())));
    plays(&mut client, &[], 8);
    let world = crate::test_support::bled_out(CONTENT.clone());
    client.run = Some(Tracked::new(Game::from_world(world, "pip-1".into())));
    (client, at, dir)
}

/// The death screen opens, and after the delay the death music plays from bar 1.
#[test]
fn a_death_plays_the_death_music_after_the_delay() {
    let (mut client, at, dir) = dead("deathcue-death");
    assert_eq!(plays(&mut client, &[], 8), [(at, "death")]);
    assert!(client.screens.shows_death());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Enter leaves the death screen for the main menu: the death music fades out at once, and the
/// Vorspiel begins after the delay.
#[test]
fn leaving_the_death_screen_brings_the_vorspiel_back() {
    let (mut client, at, dir) = dead("deathcue-leave");
    plays(&mut client, &[], 8);
    let enter = [press(KeyCode::Enter)];
    assert_eq!(plays(&mut client, &enter, 8), [(0, "stop"), (at, "title")]);
    assert!(client.run.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The lines of the run's message log.
fn said(client: &Client) -> usize {
    client.run.as_ref().expect("a run").world.messages().len()
}

/// The host's word that the sound has stopped (its set-up thread or mixer panicked) is
/// told once on the message line, and the game goes on.
#[test]
fn a_stopped_sound_is_told_once_on_the_message_line() {
    let world = ascmearc_simulation::World::new(CONTENT.clone(), "arena", None).expect("a run");
    let mut client = client(&[], Some(Game::from_world(world, "pip-1".into())));
    let before = said(&client);
    client.frame(&[InputEvent::AudioStopped], DT);
    client.frame(&[], DT);
    assert_eq!(said(&client), before + 1);
}

/// A sound that stopped while no run was there is told at the first frame of one.
#[test]
fn a_sound_stopped_on_the_title_is_told_when_a_run_begins() {
    let mut client = client(&[], None);
    client.frame(&[InputEvent::AudioStopped], DT);
    let world = ascmearc_simulation::World::new(CONTENT.clone(), "arena", None).expect("a run");
    client.run = Some(Tracked::new(Game::from_world(world, "pip-1".into())));
    let before = said(&client);
    client.frame(&[], DT);
    client.frame(&[], DT);
    assert_eq!(said(&client), before + 1);
}

/// At `--more--` only a key that turns the page is a page turned: any other command is silent.
#[test]
fn a_command_that_does_nothing_at_more_is_silent() {
    use crate::audio::Ui;
    use crate::input::InputMode;
    use ascmearc_sfx::files::UiAct;
    let world = ascmearc_simulation::World::new(CONTENT.clone(), "arena", None).expect("a run");
    let mut client = client(&[], Some(Game::from_world(world, "pip-1".into())));
    *client.mode = InputMode::More(0);
    let mut turned = |key: InputEvent| {
        client.frame(&[key], DT);
        client.ui.read().any(|act| *act == Ui::act(UiAct::More))
    };
    assert!(!turned(typed('i')), "the inventory's key does nothing here");
    assert!(turned(press(KeyCode::Space)));
}
