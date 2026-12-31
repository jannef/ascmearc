//! The music's commands (docs/design/music.md §12.3): the cued pieces loaded once a device is
//! open, the title's piece played after `start_delay` and stopped when it is left, the death
//! screen's from a run and back to the title, muted by the Music row and the sound switch, the Speakers row's Mono, another content, a capture, and `--no-audio`. And the
//! maker the host is given builds the shipped Vorspiel and plays it, from its start and from a
//! mark.

use super::*;
use crate::frontend::{Mark, Step, StreamCommand};
use crate::test_support::GAME;
use ascmearc_music::Quality;

/// An eighth of a second, exact in binary: the start delay is eight frames of it.
const FRAME: f32 = 0.125;

/// The frames the title holds before its piece begins.
fn delay(content: &GameContent) -> usize {
    (content.1.mix().music.start_delay / f64::from(FRAME)).ceil() as usize
}

const OPENED: InputEvent = InputEvent::AudioOpened { rate: 48000 };

/// The number of the title's programme, which the Vorspiel begins: its index among the content's pieces.
fn vorspiel(content: &GameContent) -> u32 {
    let (index, piece) = content.2.cue(Place::Title).expect("a title cue");
    assert!(piece.id.starts_with("rheingold_vorspiel+"));
    index as u32
}

/// The death music's number.
fn death(content: &GameContent) -> u32 {
    let (index, piece) = content.2.cue(Place::Death).expect("a death cue");
    assert_eq!(piece.id, "wagner_death");
    index as u32
}

/// The tavern's set's number: the organist's cue, loaded after the places' pieces.
fn tavern(content: &GameContent) -> u32 {
    let performer = &content.2.performers()[0];
    assert_eq!(performer.piece, "tavern_set");
    (content.2.all().iter())
        .position(|p| p.id == "tavern_set")
        .expect("the set") as u32
}

/// The star boys' play's: a troupe's cue, loaded after the organist's.
fn play(content: &GameContent) -> u32 {
    let troupe = &content.2.performers()[1];
    assert_eq!(troupe.creature, "star_bearer");
    (content.2.all().iter())
        .position(|p| p.id == troupe.piece)
        .expect("the play") as u32
}

/// The places [`frames`] holds.
const TITLE: Option<Place> = Some(Place::Title);
const RUN: Option<Place> = None;
const DEATH: Option<Place> = Some(Place::Death);

/// A command's shape, for comparing: its name, and the piece, fade, or value it carries.
fn shape(command: &StreamCommand) -> (&'static str, u32, f32) {
    match command {
        StreamCommand::Load { piece, .. } => ("load", *piece, 0.0),
        StreamCommand::Play { piece, fade, .. } => ("play", *piece, *fade),
        StreamCommand::Gain { gain, .. } => ("gain", 0, *gain),
        StreamCommand::Set { value, .. } => ("set", 0, *value),
        StreamCommand::Stop { fade, .. } => ("stop", 0, *fade),
        StreamCommand::Forget { piece } => ("forget", *piece, 0.0),
    }
}

/// The frames' commands, `frames` frames of `settings` in `place`.
fn frames(
    sound: &mut Sound,
    settings: &AudioSettings,
    content: &GameContent,
    place: Option<Place>,
    frames: usize,
) -> Vec<(usize, (&'static str, u32, f32))> {
    let mut out = Vec::new();
    for frame in 0..frames {
        sound.place = place;
        let audio = sound.frame(settings, content, &[], FRAME, false);
        out.extend(audio.streams.iter().map(|c| (frame, shape(c))));
    }
    out
}

#[test]
fn the_title_plays_its_cue_after_the_delay_and_stops_when_left() {
    let (content, settings) = (GAME.clone(), AudioSettings::default());
    let mix = content.1.mix().music;
    let (piece, dying) = (vorspiel(&content), death(&content));
    let mut sound = Sound::new(false);
    // No device yet: nothing is said of the music.
    assert!(frames(&mut sound, &settings, &content, TITLE, 3).is_empty());
    // A device: the cued pieces' bytes, once, in the cues' order; the title has held for three
    // frames already.
    sound.event(&OPENED);
    let opened = frames(&mut sound, &settings, &content, TITLE, 10);
    let at = delay(&content) - 3;
    assert_eq!(
        opened,
        [
            (0, ("load", piece, 0.0)),
            (0, ("load", dying, 0.0)),
            (0, ("load", tavern(&content), 0.0)),
            (0, ("load", play(&content), 0.0)),
            (at, ("play", piece, mix.fade_in as f32)),
            (at, ("set", 0, 0.0)),
        ]
    );
    // A run: the piece fades out; nothing more while it lasts.
    let run = frames(&mut sound, &settings, &content, RUN, 30);
    assert_eq!(run, [(0, ("stop", 0, mix.fade_out as f32))]);
    // Back to the title: from bar 1 again, after the delay, and the bytes are not sent again.
    let back = frames(&mut sound, &settings, &content, TITLE, 20);
    let at = delay(&content);
    assert_eq!(
        back,
        [
            (at, ("play", piece, mix.fade_in as f32)),
            (at, ("set", 0, 0.0))
        ]
    );
    // A device that closes and opens again: the host resumes the piece; the client says nothing.
    sound.event(&InputEvent::AudioClosed);
    sound.event(&OPENED);
    assert!(frames(&mut sound, &settings, &content, TITLE, 20).is_empty());
}

#[test]
fn the_death_screen_plays_its_cue_from_bar_1_and_the_title_takes_over_when_it_is_left() {
    let (content, settings) = (GAME.clone(), AudioSettings::default());
    let mix = content.1.mix().music;
    let (piece, dying) = (vorspiel(&content), death(&content));
    let mut sound = Sound::new(false);
    sound.event(&OPENED);
    assert_eq!(frames(&mut sound, &settings, &content, TITLE, 20).len(), 6);
    // A run: the Vorspiel fades out.
    let run = frames(&mut sound, &settings, &content, RUN, 10);
    assert_eq!(run, [(0, ("stop", 0, mix.fade_out as f32))]);
    // The player dies: the death screen's piece from bar 1, after the delay.
    let at = delay(&content);
    assert_eq!(
        frames(&mut sound, &settings, &content, DEATH, at + 10),
        [
            (at, ("play", dying, mix.fade_in as f32)),
            (at, ("set", 0, 0.0))
        ]
    );
    // The death screen leads to the title: the death music fades out at once, and the Vorspiel
    // begins after the delay.
    assert_eq!(
        frames(&mut sound, &settings, &content, TITLE, at + 10),
        [
            (0, ("stop", 0, mix.fade_out as f32)),
            (at, ("play", piece, mix.fade_in as f32)),
            (at, ("set", 0, 0.0))
        ]
    );
    // The title straight to death (a piece playing when the place changes): stopped with its
    // fade, then the other piece after the delay.
    assert_eq!(
        frames(&mut sound, &settings, &content, DEATH, at + 1),
        [
            (0, ("stop", 0, mix.fade_out as f32)),
            (at, ("play", dying, mix.fade_in as f32)),
            (at, ("set", 0, 0.0))
        ]
    );
    // The Music row at 0 mutes it as it does the title's.
    let silent = AudioSettings {
        music: 0,
        ..settings
    };
    assert_eq!(
        frames(&mut sound, &silent, &content, DEATH, 20),
        [(0, ("stop", 0, mix.mute_fade as f32))]
    );
}

#[test]
fn the_music_row_and_the_sound_switch_stop_it_and_mono_is_a_control() {
    let (content, settings) = (GAME.clone(), AudioSettings::default());
    let mix = content.1.mix().music;
    let piece = vorspiel(&content);
    let mut sound = Sound::new(false);
    sound.event(&OPENED);
    // The bytes are the pieces' as core packed them, after the Music quality, for the music's
    // maker.
    let first = sound.frame(&settings, &content, &[], FRAME, false).streams;
    let loaded = first.as_slice();
    assert_eq!(loaded.len(), 4, "{first:?}");
    for (command, number) in
        loaded
            .iter()
            .zip([piece, death(&content), tavern(&content), play(&content)])
    {
        let StreamCommand::Load { piece, kind, bytes } = command else {
            panic!("{first:?}");
        };
        assert_eq!((*piece, *kind), (number, MUSIC));
        // By its networks where it has any, and on its patches where the machine is too slow for them.
        let of = &content.2.all()[number as usize];
        let asked = ascmearc_music::request(
            Quality::Auto,
            &of.packed,
            of.sung.as_deref(),
            &content.2.shares(of),
        );
        assert_eq!(bytes[..], asked[..]);
    }
    assert_eq!(frames(&mut sound, &settings, &content, TITLE, 20).len(), 2);
    // Mono: a control of the slot, while it plays.
    let mono = AudioSettings {
        speakers: crate::frontend::Speakers::Mono,
        ..settings
    };
    assert_eq!(
        frames(&mut sound, &mono, &content, TITLE, 3),
        [(0, ("set", 0, 1.0))]
    );
    // The row to 0: stopped over the short fade, and nothing more.
    let silent = AudioSettings { music: 0, ..mono };
    assert_eq!(
        frames(&mut sound, &silent, &content, TITLE, 20),
        [(0, ("stop", 0, mix.mute_fade as f32))]
    );
    // Up again: from bar 1 after `start_delay`, counted from the last muted frame, as on
    // entering the place; in mono.
    let at = delay(&content) - 1;
    assert_eq!(
        frames(&mut sound, &mono, &content, TITLE, at + 2),
        [
            (at, ("play", piece, mix.fade_in as f32)),
            (at, ("set", 0, 1.0))
        ]
    );
    // The sound switched off: the same.
    let off = AudioSettings {
        sound: false,
        ..mono
    };
    assert_eq!(
        frames(&mut sound, &off, &content, TITLE, 5),
        [(0, ("stop", 0, mix.mute_fade as f32))]
    );
}

#[test]
fn another_content_stops_and_forgets_the_old_pieces_first() {
    let (content, settings) = (GAME.clone(), AudioSettings::default());
    let (piece, dying) = (vorspiel(&content), death(&content));
    let mut sound = Sound::new(false);
    sound.event(&OPENED);
    frames(&mut sound, &settings, &content, TITLE, 20);
    // A second load: another `Arc`, as the Mods screen's Apply makes.
    let other: GameContent = GameContent::load(&ascmearc_assets::files()).expect("loads");
    let fade = content.1.mix().music.fade_out as f32;
    let swapped = frames(&mut sound, &settings, &other, TITLE, 1);
    assert_eq!(
        swapped,
        [
            (0, ("stop", 0, fade)),
            (0, ("forget", piece, 0.0)),
            (0, ("forget", dying, 0.0)),
            (0, ("forget", tavern(&content), 0.0)),
            (0, ("forget", play(&content), 0.0)),
            (0, ("load", piece, 0.0)),
            (0, ("load", dying, 0.0)),
            (0, ("load", tavern(&content), 0.0)),
            (0, ("load", play(&content), 0.0)),
            (0, ("play", piece, 0.0)),
            (0, ("set", 0, 0.0)),
        ]
    );
}

#[test]
fn a_capture_and_no_audio_play_nothing() {
    let (content, settings) = (GAME.clone(), AudioSettings::default());
    let mut quiet = Sound::new(false);
    quiet.event(&OPENED);
    for _ in 0..30 {
        let audio = quiet.frame(&settings, &content, &[], FRAME, true);
        assert!(
            audio
                .streams
                .iter()
                .all(|c| matches!(c, StreamCommand::Load { .. }))
        );
    }
    let mut none = Sound::new(true);
    assert!(none.streams(1).is_empty());
    none.event(&OPENED);
    for _ in 0..30 {
        let audio = none.frame(&settings, &content, &[], FRAME, false);
        assert!(audio.streams.is_empty());
    }
}

#[test]
fn another_music_quality_loads_the_pieces_again() {
    let (content, settings) = (GAME.clone(), AudioSettings::default());
    let mix = content.1.mix().music;
    let mut sound = Sound::new(false);
    sound.event(&OPENED);
    sound.frame(&settings, &content, &[], FRAME, false);
    assert_eq!(frames(&mut sound, &settings, &content, TITLE, 20).len(), 2);
    // Max while it plays: stopped, the pieces forgotten, and loaded again at Max; then, as the
    // title has held long enough, played again from bar 1 at once.
    let max = AudioSettings {
        music_quality: Quality::MAX,
        ..settings
    };
    let streams = sound.frame(&max, &content, &[], FRAME, false).streams;
    assert!(matches!(streams[0], StreamCommand::Stop { fade, .. } if fade == mix.fade_out as f32));
    let forgotten = (streams.iter())
        .filter(|c| matches!(c, StreamCommand::Forget { .. }))
        .count();
    assert_eq!(forgotten, 4, "{streams:?}");
    for command in &streams[5..9] {
        let StreamCommand::Load { piece, bytes, .. } = command else {
            panic!("{streams:?}");
        };
        // Its patches only where it has no networks.
        let of = &content.2.all()[*piece as usize];
        let patches = of.sung.as_ref().map_or(&of.packed[..], |_| &[]);
        let asked = ascmearc_music::request(
            Quality::MAX,
            patches,
            of.sung.as_deref(),
            &content.2.shares(of),
        );
        assert_eq!(bytes[..], asked[..]);
    }
    assert!(
        matches!(streams[9], StreamCommand::Play { .. }),
        "{streams:?}"
    );
    assert!(
        matches!(streams[10], StreamCommand::Set { .. }),
        "{streams:?}"
    );
    assert_eq!(streams.len(), 11, "{streams:?}");
    // The same quality again: nothing more.
    assert!(frames(&mut sound, &max, &content, TITLE, 20).is_empty());
}

#[test]
fn the_maker_builds_the_vorspiel_and_plays_it_from_its_start_and_from_a_mark() {
    let content = GAME.clone();
    let piece = vorspiel(&content);
    let packed = &content.2.all()[piece as usize].packed;
    let sound = Sound::new(false);
    let mut makers = sound.streams(1);
    assert_eq!(makers.len(), 1);
    let (kind, maker) = &mut makers[0];
    assert_eq!(*kind, MUSIC);
    let request = ascmearc_music::request(Quality::Auto, packed, None, &[]);
    maker.load(piece, &request).expect("loads");
    // Not built: no stream.
    maker.open(48000);
    assert!(maker.play(piece, None).is_none());
    let mut steps = 0;
    loop {
        steps += 1;
        match maker.build(piece) {
            Step::More => {}
            Step::Done(()) => break,
            Step::Failed(why) => panic!("{why}"),
        }
    }
    assert!(steps > 1, "built in steps");
    // Built: the same bits as the offline rendering, from bar 1, the hall's rears too.
    let mut stream = maker.play(piece, None).expect("a stream");
    assert!(stream.rears(), "the Vorspiel has a hall");
    let mut out = vec![0.0f32; 4 * 4800];
    assert!(stream.render(&mut out));
    let first = ascmearc_music::unbind(packed).expect("scenes")[0];
    let (reference, rears) =
        ascmearc_music::render_rears(first, (48000, Quality::Auto), &[4800], 4800)
            .expect("renders");
    assert!(rears);
    assert_eq!(out, reference);
    let mark = stream.mark();
    assert_eq!(
        mark,
        Mark(ascmearc_sfx::music::words(ascmearc_music::Mark {
            part: ascmearc_music::Part::First,
            frames: 4800,
            rate: 48000,
        }))
    );
    // Another rate: built again, and resumed from the mark.
    maker.open(96000);
    assert!(
        maker.play(piece, None).is_none(),
        "nothing built at 96 kHz yet"
    );
    while let Step::More = maker.build(piece) {}
    assert!(maker.play(piece, Some(mark)).is_some());
    assert!(
        maker.play(piece, Some(Mark([0, u64::MAX]))).is_none(),
        "no such mark"
    );
    maker.forget(piece);
    assert!(maker.play(piece, None).is_none());
}
