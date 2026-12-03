//! The interface's plays: which act plays which buffer, how, and when; what holds a play back
//! (no set yet, a capture, the cooldown, reduced audio, the cap); and the schedule.

use super::*;
use ascmearc_core::content::{ContentFiles, UiAct};
use std::sync::LazyLock;

/// A frame's length: 60 a second.
const FRAME: f32 = 1.0 / 60.0;

const OPENED: InputEvent = InputEvent::AudioOpened { rate: 48000 };

fn content() -> Arc<Content> {
    static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
        ascmearc_assets::content()
            .expect("built-in content loads")
            .into()
    });
    CONTENT.clone()
}

/// The built-in content with the files `changed` (`(path, text)`).
fn content_with(changed: &[(&str, &str)]) -> Arc<Content> {
    let mut files: ContentFiles = ascmearc_assets::files();
    for (path, text) in changed {
        files.insert(path, text);
    }
    Arc::new(Content::load(&files).expect("the changed content loads"))
}

/// A client's sound whose device has opened and whose set has been sent.
fn ready(content: &Arc<Content>, settings: &AudioSettings) -> Sound {
    let mut sound = Sound::new(false);
    sound.event(&OPENED);
    let first = sound.frame(settings, content, &[], FRAME, false);
    assert!(first.sounds.is_some(), "the set is sent");
    sound
}

/// The beep: a volume row changed (on its sound's own bus, the interface's).
fn beep() -> Ui {
    Ui::act(UiAct::Volume)
}

/// The sound each play is of, by the set's numbers.
fn ids(content: &Content, plays: &[Play]) -> Vec<String> {
    let packed = Packed::of(content);
    let sounds = content.sounds().all();
    (plays.iter())
        .map(|play| {
            let id = sounds
                .iter()
                .find(|s| packed.index(&s.sound.id) == Some(play.group));
            id.expect("a sound").sound.id.clone()
        })
        .collect()
}

#[test]
fn a_volume_plays_the_beep_in_the_middle_on_the_interfaces_bus() {
    let (content, settings) = (content(), AudioSettings::default());
    let mut sound = ready(&content, &settings);
    let audio = sound.frame(&settings, &content, &[beep()], FRAME, false);
    let packed = Packed::of(&content);
    let beep = content.sounds().get("beep").expect("the beep");
    let expected = Play {
        buffer: packed.number("beep", 0, None).expect("a buffer"),
        delay: 0.0,
        gain: 1.0,
        pan: 0.0,
        width: 1.0,
        bus: BUS_INTERFACE,
        priority: beep.mix.priority as u8,
        group: packed.index("beep").expect("in the set"),
        instances: beep.mix.instances as u8,
        duck: 1.0,
    };
    assert_eq!(audio.plays, vec![expected]);
    // A move ticks; what the map does not name is silent.
    let moved = sound.frame(&settings, &content, &[Ui::act(UiAct::Move)], FRAME, false);
    assert_eq!(ids(&content, &moved.plays), ["tick"]);
    for act in [UiAct::Choose, UiAct::Back, UiAct::Open, UiAct::More] {
        let audio = sound.frame(&settings, &content, &[Ui::act(act)], FRAME, false);
        assert!(audio.plays.is_empty(), "{act:?}");
    }
}

/// A play before its buffer can be ready is not sent: before a device is open and the set sent,
/// and with the sound off. The host's mixer drops one whose buffer is not rendered yet (the
/// engine's `a_play_before_its_buffer_is_ready_is_dropped`), and none waits to sound late.
#[test]
fn no_play_is_sent_before_the_set_and_none_waits_for_it() {
    let (content, settings) = (content(), AudioSettings::default());
    let mut sound = Sound::new(false);
    for _ in 0..3 {
        let audio = sound.frame(&settings, &content, &[beep()], FRAME, false);
        assert!(audio.plays.is_empty());
    }
    sound.event(&OPENED);
    let audio = sound.frame(&settings, &content, &[], FRAME, false);
    assert!(
        audio.sounds.is_some() && audio.plays.is_empty(),
        "nothing late"
    );
    // The device closes: nothing plays until one opens again.
    sound.event(&InputEvent::AudioClosed);
    let closed = sound.frame(&settings, &content, &[beep()], FRAME, false);
    assert!(closed.plays.is_empty());
    sound.event(&OPENED);
    let back = sound.frame(&settings, &content, &[], FRAME, false);
    assert!(back.plays.is_empty(), "nothing late");
    // Sound off, and `--no-audio`.
    let off = AudioSettings {
        sound: false,
        ..settings
    };
    assert!(
        sound
            .frame(&off, &content, &[beep()], FRAME, false)
            .plays
            .is_empty()
    );
    let mut none = Sound::new(true);
    none.event(&OPENED);
    assert!(
        none.frame(&settings, &content, &[beep()], FRAME, false)
            .plays
            .is_empty()
    );
}

#[test]
fn a_capture_and_frozen_time_are_quiet() {
    let (content, settings) = (content(), AudioSettings::default());
    let mut sound = ready(&content, &settings);
    let quiet = sound.frame(&settings, &content, &[beep()], FRAME, true);
    assert!(quiet.plays.is_empty());
    // And nothing of it waits.
    let after = sound.frame(&settings, &content, &[], FRAME, false);
    assert!(after.plays.is_empty());
}

#[test]
fn a_sound_in_its_cooldown_does_not_start_again() {
    let (content, settings) = (content(), AudioSettings::default());
    let cooldown = content.sounds().get("beep").expect("the beep").mix.cooldown;
    let mut sound = ready(&content, &settings);
    let first = sound.frame(&settings, &content, &[beep()], FRAME, false);
    assert_eq!(first.plays.len(), 1);
    // A frame later: still cooling down.
    let soon = sound.frame(&settings, &content, &[beep()], FRAME, false);
    assert!(soon.plays.is_empty());
    // Its cooldown on: again.
    let later = sound.frame(&settings, &content, &[beep()], cooldown as f32, false);
    assert_eq!(later.plays.len(), 1);
    // Two of one sound in a frame are one play.
    let mut fresh = ready(&content, &settings);
    let twice = fresh.frame(&settings, &content, &[beep(), beep()], FRAME, false);
    assert_eq!(twice.plays.len(), 1);
}

#[test]
fn a_changed_volume_beeps_on_the_rows_own_bus() {
    let (content, settings) = (content(), AudioSettings::default());
    let rows: [(fn(&mut AudioSettings), u8); 4] = [
        (|a| a.master = 50, BUS_INTERFACE),
        (|a| a.interface = 90, BUS_INTERFACE),
        (|a| a.game = 90, BUS_WORLD),
        (|a| a.alerts = 90, BUS_ALERTS),
    ];
    for (change, bus) in rows {
        let mut after = settings;
        change(&mut after);
        let ui = Ui::volume(&settings, &after).expect("a row changed");
        let mut sound = ready(&content, &after);
        let audio = sound.frame(&after, &content, &[ui], FRAME, false);
        assert_eq!(ids(&content, &audio.plays), ["beep"]);
        assert_eq!(audio.plays[0].bus, bus);
    }
    // A change that is no volume beeps nothing.
    let mono = AudioSettings {
        speakers: crate::frontend::Speakers::Mono,
        ..settings
    };
    assert_eq!(Ui::volume(&settings, &mono), None);
    assert_eq!(Ui::volume(&settings, &settings), None);
    // Nor does the Music row: it is heard in the music itself.
    let music = AudioSettings {
        music: 50,
        ..settings
    };
    assert_eq!(Ui::volume(&settings, &music), None);
}

#[test]
fn mono_sends_no_width_and_reduced_audio_only_the_important() {
    let content = content();
    let mono = AudioSettings {
        speakers: crate::frontend::Speakers::Mono,
        ..AudioSettings::default()
    };
    let mut sound = ready(&content, &mono);
    let audio = sound.frame(&mono, &content, &[beep()], FRAME, false);
    assert_eq!((audio.plays[0].pan, audio.plays[0].width), (0.0, 0.0));
    // Reduced: the beep (priority 8) passes `[reduced].priority`, the tick (3) does not.
    let reduced = AudioSettings {
        reduced: true,
        ..AudioSettings::default()
    };
    let floor = content.sounds().mix().reduced.priority;
    assert!(content.sounds().get("beep").expect("beep").mix.priority >= floor);
    assert!(content.sounds().get("tick").expect("tick").mix.priority < floor);
    let mut sound = ready(&content, &reduced);
    let both = [beep(), Ui::act(UiAct::Move)];
    let audio = sound.frame(&reduced, &content, &both, FRAME, false);
    assert_eq!(ids(&content, &audio.plays), ["beep"]);
}

#[test]
fn the_cap_keeps_the_highest_priorities_then_the_earliest() {
    let mix = include_str!("../../../../assets/data/sounds/mix.toml")
        .replace("plays = 8 ", "plays = 1 ")
        .replace("plays = 2 ", "plays = 1 ");
    let map = r#"
[[on]]
event = "ui"
act = "move"
sound = "tick"

[[on]]
event = "ui"
act = "back"
sound = "descend"

[[on]]
event = "ui"
act = "volume"
sound = "beep"
"#;
    let content = content_with(&[
        ("data/sounds/mix.toml", &mix),
        ("data/sounds/map.toml", map),
    ]);
    assert_eq!(content.sounds().mix().turn.plays, 1);
    let settings = AudioSettings::default();
    let mut sound = ready(&content, &settings);
    let (tick, back, beep) = (Ui::act(UiAct::Move), Ui::act(UiAct::Back), beep());
    // The beep (8) and the descent (alerts, 9) over the tick (3): the descent.
    let audio = sound.frame(&settings, &content, &[tick, beep, back], FRAME, false);
    let descend = content
        .sounds()
        .get("descend")
        .expect("descend")
        .mix
        .priority;
    assert!(descend > 8, "{descend}");
    assert_eq!(ids(&content, &audio.plays), ["descend"]);
}

#[test]
fn a_delayed_play_waits_for_the_frame_its_moment_falls_in() {
    let map = r#"
[[on]]
event = "ui"
act = "volume"
play = [{ sound = "beep" }, { sound = "tick", delay = 0.05, gain = -6 }]
"#;
    let content = content_with(&[("data/sounds/map.toml", map)]);
    let settings = AudioSettings::default();
    let mut sound = ready(&content, &settings);
    let now = sound.frame(&settings, &content, &[beep()], 0.02, false);
    assert_eq!(ids(&content, &now.plays), ["beep"]);
    // 0.02 s on: 0.03 to go, more than a frame of 0.02.
    let next = sound.frame(&settings, &content, &[], 0.02, false);
    assert!(next.plays.is_empty());
    // 0.04 s on: 0.01 to go, within this frame: sent with the rest as its delay.
    let due = sound.frame(&settings, &content, &[], 0.02, false);
    assert_eq!(ids(&content, &due.plays), ["tick"]);
    assert!(
        (due.plays[0].delay - 0.01).abs() < 1e-6,
        "{}",
        due.plays[0].delay
    );
    assert!((due.plays[0].gain - 0.501_187_2).abs() < 1e-6);
}

#[test]
fn a_new_content_drops_the_plays_that_wait_in_the_old_set() {
    let map = r#"
[[on]]
event = "ui"
act = "volume"
play = [{ sound = "beep", delay = 0.05 }]
"#;
    let (old, new) = (content_with(&[("data/sounds/map.toml", map)]), content());
    let settings = AudioSettings::default();
    let mut sound = ready(&old, &settings);
    let asked = sound.frame(&settings, &old, &[beep()], 0.02, false);
    assert!(asked.plays.is_empty(), "the beep waits");
    // The Mods screen's Apply: a new set, whose numbers the waiting play is not in.
    let swapped = sound.frame(&settings, &new, &[], 0.1, false);
    assert!(swapped.sounds.is_some() && swapped.plays.is_empty());
    assert!(
        sound
            .frame(&settings, &new, &[], 0.1, false)
            .plays
            .is_empty()
    );
}
