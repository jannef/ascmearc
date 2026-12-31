//! A piece placed in the world (`music.rs`): the organist's set in slot 1, played while
//! the shown turn's perception says the player hears him, from where his performance has got to
//! on its own clock, placed by the effects' law and following the player; stopped when he is no
//! longer heard, on the death screen, and by the Music row; never in a capture. And through a
//! run in Cēaptūn: played exactly while perception hears the organist, and stopped when he
//! falls asleep at the organ.

use super::music::{Music, Placed, Spot};
use super::*;
use crate::client::watch::Tracked;
use crate::frontend::{GLIDE, LEVEL, StreamCommand, of_part};
use crate::test_support::GAME;
use ascmearc_sfx::music::{MONO, MUFFLE, PAN};
use ascmearc_simulation::noise::Volume;
use ascmearc_simulation::{Action, Dir};

/// An eighth of a second, exact in binary.
const FRAME: f32 = 0.125;

const OPENED: InputEvent = InputEvent::AudioOpened { rate: 48000 };

/// The tavern's set's number.
fn tavern(content: &GameContent) -> u32 {
    (content.2.all().iter())
        .position(|p| p.id == "tavern_set")
        .expect("the set") as u32
}

/// A sound whose device is open and whose pieces are loaded, in a run.
fn in_a_run(content: &GameContent) -> Sound {
    let mut sound = Sound::new(false);
    sound.event(&OPENED);
    sound.place = None;
    sound.frame(&AudioSettings::default(), content, &[], FRAME, false);
    sound
}

const SPOT: Spot = Spot {
    offset: (3, 1),
    volume: Volume::Loud,
    seen: true,
};

/// The organ three cells right of the player and one down, in sight, the level begun at 0.
fn beside(content: &GameContent) -> Placed {
    Placed {
        piece: tavern(content),
        troupe: false,
        spots: vec![Some(SPOT)],
        since: 0.0,
    }
}

fn frame(sound: &mut Sound, content: &GameContent, settings: &AudioSettings) -> Vec<StreamCommand> {
    sound.frame(settings, content, &[], FRAME, false).streams
}

#[test]
fn a_heard_performance_plays_in_slot_1_where_it_has_got_to_and_follows_the_player() {
    let content = GAME.clone();
    let settings = AudioSettings::default();
    let mix = content.1.mix();
    let placed = mix.music.placed;
    let mut sound = in_a_run(&content);
    // Nothing heard: nothing said.
    assert!(frame(&mut sound, &content, &settings).is_empty());
    sound.placed = Some(beside(&content));
    let clock = sound.clock + f64::from(FRAME);
    let streams = frame(&mut sound, &content, &settings);
    // Seen three cells off: half a decibel quieter a cell, and to the right.
    let gain = linear(-3.0 * mix.place.distance_db);
    let pan = (3.0 / mix.place.pan_cells * mix.place.pan_width) as f32;
    let [
        StreamCommand::Play {
            slot: 1,
            piece,
            bus: crate::frontend::BUS_MUSIC,
            gain: played_gain,
            fade,
            at: Some(at),
        },
        StreamCommand::Set {
            slot: 1,
            control: MONO,
            value: 0.0,
        },
        StreamCommand::Set {
            slot: 1,
            control: PAN,
            value: played_pan,
        },
        StreamCommand::Set {
            slot: 1,
            control: MUFFLE,
            value: 0.0,
        },
    ] = streams.as_slice()
    else {
        panic!("{streams:?}");
    };
    assert_eq!(*piece, tavern(&content));
    assert_eq!((*played_gain, *played_pan), (gain, pan));
    assert_eq!(*fade, placed.fade as f32);
    // Where the performance has got to: the seconds since the level began, in microseconds.
    let mark = ascmearc_sfx::music::mark(at.0).expect("a mark");
    assert_eq!(mark.part, ascmearc_music::Part::First);
    assert_eq!((mark.frames, mark.rate), ((clock * 1e6) as u64, 1_000_000));
    // The same place: nothing more.
    assert!(frame(&mut sound, &content, &settings).is_empty());
    // Out of sight behind the door, heard clearly: the volume's gain over the glide, and its
    // muffle; the pan as it was.
    sound.placed = Some(Placed {
        spots: vec![Some(Spot {
            volume: Volume::Clear,
            seen: false,
            ..SPOT
        })],
        ..beside(&content)
    });
    let clear = world::heard(&mix.heard, Volume::Clear);
    assert_eq!(
        frame(&mut sound, &content, &settings),
        [
            StreamCommand::Gain {
                slot: 1,
                gain: linear(clear.gain),
                over: placed.glide as f32,
            },
            StreamCommand::Set {
                slot: 1,
                control: MUFFLE,
                value: clear.lowpass.expect("a muffle") as f32,
            },
        ]
    );
    // Mono: the middle, and the stream told so.
    let mono = AudioSettings {
        speakers: crate::frontend::Speakers::Mono,
        ..settings
    };
    assert_eq!(
        frame(&mut sound, &content, &mono),
        [
            StreamCommand::Set {
                slot: 1,
                control: PAN,
                value: 0.0,
            },
            StreamCommand::Set {
                slot: 1,
                control: MONO,
                value: 1.0,
            },
        ]
    );
    // No longer heard: it fades out over the placed fade.
    sound.placed = None;
    assert_eq!(
        frame(&mut sound, &content, &mono),
        [StreamCommand::Stop {
            slot: 1,
            fade: placed.fade as f32,
        }]
    );
    assert!(frame(&mut sound, &content, &mono).is_empty());
}

#[test]
fn the_death_screen_the_music_row_and_a_capture_stop_it_and_the_title_never_plays_in_a_run() {
    let content = GAME.clone();
    let settings = AudioSettings::default();
    let music = content.1.mix().music;
    let mut sound = in_a_run(&content);
    sound.placed = Some(beside(&content));
    // In a run, for long past the start delay: only the placed piece, in slot 1.
    let mut streams = Vec::new();
    for _ in 0..40 {
        streams.extend(frame(&mut sound, &content, &settings));
    }
    assert!(
        streams.iter().all(|c| match c {
            StreamCommand::Play { slot, .. } | StreamCommand::Set { slot, .. } => *slot == 1,
            _ => false,
        }),
        "{streams:?}"
    );
    // The Music row at 0: it stops over the mute fade.
    let muted = AudioSettings {
        music: 0,
        ..settings
    };
    assert_eq!(
        frame(&mut sound, &content, &muted),
        [StreamCommand::Stop {
            slot: 1,
            fade: music.mute_fade as f32,
        }]
    );
    // Back up: it plays again, at once (no start delay: it is heard).
    let again = frame(&mut sound, &content, &settings);
    assert!(
        matches!(again.first(), Some(StreamCommand::Play { slot: 1, .. })),
        "{again:?}"
    );
    // The death screen: the placed piece stops, and the death music follows in slot 0.
    sound.place = Some(Place::Death);
    let died = frame(&mut sound, &content, &settings);
    assert_eq!(
        died,
        [StreamCommand::Stop {
            slot: 1,
            fade: music.placed.fade as f32,
        }]
    );
    // A capture plays nothing, heard or not.
    let mut quiet = in_a_run(&content);
    quiet.placed = Some(beside(&content));
    for _ in 0..20 {
        let audio = quiet.frame(&settings, &content, &[], FRAME, true);
        assert!(audio.streams.is_empty(), "{:?}", audio.streams);
    }
}

#[test]
fn in_ceaptun_the_organ_plays_while_perception_hears_it() {
    let content = GAME.clone();
    let settings = AudioSettings::default();
    let fade = content.1.mix().music.placed.fade as f32;
    let world = ascmearc_simulation::World::new(content.0.clone(), "ceaptun", None).expect("a run");
    let mut run = Tracked::new(crate::game::Game::from_world(world, "pip-1".into()));
    let mut sound = in_a_run(&content);
    let step = |sound: &mut Sound, run: &mut Tracked<crate::game::Game>, dir: Option<Dir>| {
        if let Some(dir) = dir {
            run.apply(&Action::Move(dir));
        }
        sound.turn(Some(run), &content, false);
        sound.frame(&settings, &content, &[], FRAME, false).streams
    };
    let starts = |streams: &[StreamCommand]| {
        streams
            .iter()
            .any(|c| matches!(c, StreamCommand::Play { slot: 1, .. }))
    };
    let stops =
        |streams: &[StreamCommand]| streams.contains(&StreamCommand::Stop { slot: 1, fade });
    // On the square, a few steps from the inn, where the run begins: the set plays exactly when
    // perception hears it.
    let first = step(&mut sound, &mut run, None);
    let heard = !run.world.perception().played().is_empty();
    assert_eq!(starts(&first), heard, "{first:?}");
    // South, out of earshot: it stops (if it played), and nothing sounds there.
    for _ in 0..8 {
        let streams = step(&mut sound, &mut run, Some(Dir::S));
        assert!(!starts(&streams), "{streams:?}");
        if run.world.perception().played().is_empty() {
            assert_eq!(stops(&streams), heard, "{streams:?}");
            break;
        }
    }
    assert!(run.world.perception().played().is_empty(), "out of earshot");
    assert!(step(&mut sound, &mut run, None).is_empty());
    // North up the road to the inn's row, then east along it to the inn's door: once perception
    // hears it, slot 1 plays the set from where the performance has got to, muffled as its volume
    // says.
    let mut joined = None;
    for _ in 0..30 {
        let toward = match run.world.player_pos().y > 10 {
            true => Dir::N,
            false => Dir::E,
        };
        let streams = step(&mut sound, &mut run, Some(toward));
        if !run.world.perception().played().is_empty() {
            assert!(starts(&streams), "{streams:?}");
            joined = Some(streams);
            break;
        }
        assert!(streams.is_empty(), "{streams:?}");
    }
    let streams = joined.expect("heard near the inn");
    let played = run.world.perception().played()[0];
    assert!(!played.seen);
    let Some(StreamCommand::Play {
        piece,
        at: Some(at),
        ..
    }) = streams.first()
    else {
        panic!("{streams:?}");
    };
    assert_eq!(*piece, tavern(&content));
    let mark = ascmearc_sfx::music::mark(at.0).expect("a mark");
    assert!(mark.frames > 0, "joined in the middle: {mark:?}");
    let muffle = streams.iter().find_map(|c| match c {
        StreamCommand::Set {
            control: MUFFLE,
            value,
            ..
        } => Some(*value),
        _ => None,
    });
    let expected = world::heard(&content.1.mix().heard, played.volume).lowpass;
    assert_eq!(muffle, Some(expected.unwrap_or(0.0) as f32));
}

/// The run `world` with the player moved to `at` and the effects of actor `id` made
/// `effects`, through its state's JSON (the client cannot change a world's state otherwise).
fn altered(
    world: &ascmearc_simulation::World,
    at: ascmearc_simulation::Pos,
    id: ascmearc_simulation::world::ActorId,
    effects: &ascmearc_simulation::status::Effects,
) -> Tracked<crate::game::Game> {
    let mut state = serde_json::to_value(world.state()).expect("json");
    let actors = &mut state["actors"];
    let player = world.player_id().0.to_string();
    actors[player.as_str()]["pos"] = serde_json::to_value(at).expect("a position");
    actors[id.0.to_string().as_str()]["inputs"]["effects"] =
        serde_json::to_value(effects).expect("effects");
    let state = serde_json::from_value(state).expect("a state");
    let world =
        ascmearc_simulation::World::from_state(world.content().clone(), state).expect("restored");
    Tracked::new(crate::game::Game::from_world(world, "pip-1".into()))
}

#[test]
fn in_ceaptun_the_organ_stops_when_the_organist_falls_asleep() {
    // In the inn, the set plays; the same run with the organist asleep on his stool (he
    // cannot play) stops it over the fade.
    let content = GAME.clone();
    let settings = AudioSettings::default();
    let fade = content.1.mix().music.placed.fade as f32;
    let world = ascmearc_simulation::World::new(content.0.clone(), "ceaptun", None).expect("a run");
    let inside = ascmearc_simulation::Pos::new(58, 4);
    let organist = content.0.creature_id("organist").expect("an organist");
    let id = (world.ground_truth().1)
        .find(|a| a.creature == organist)
        .expect("the organist")
        .id;
    let mut sound = in_a_run(&content);
    let awake = altered(&world, inside, id, &Default::default());
    assert_eq!(awake.world.perception().played().len(), 1);
    sound.turn(Some(&awake), &content, false);
    let streams = frame(&mut sound, &content, &settings);
    assert!(
        matches!(streams.first(), Some(StreamCommand::Play { slot: 1, .. })),
        "{streams:?}"
    );
    let asleep = content.0.status_id("asleep").expect("a status");
    let mut effects = ascmearc_simulation::status::Effects::default();
    effects.add(asleep, content.0.status(asleep), 1, None);
    let asleep = altered(&world, inside, id, &effects);
    assert!(asleep.world.perception().played().is_empty());
    sound.turn(Some(&asleep), &content, false);
    assert_eq!(
        frame(&mut sound, &content, &settings),
        [StreamCommand::Stop { slot: 1, fade }]
    );
}

#[test]
fn a_performer_no_cue_names_is_silent() {
    let cues = include_str!("../../../../assets/music/cues.toml");
    let (places, _) = (cues.split_once("[[cue]]\nperformer")).expect("a performer");
    let mut files = ascmearc_assets::files();
    files.insert("music/cues.toml", places);
    let content = GameContent::load(&files).expect("loads");
    let world = ascmearc_simulation::World::new(content.0.clone(), "ceaptun", None).expect("a run");
    let mut game = crate::game::Game::from_world(world, "pip-1".into());
    // Up the road to the inn's row, then along it to the inn.
    for _ in 0..40 {
        if !game.world.perception().played().is_empty() {
            break;
        }
        let north = game.world.player_pos().y > 10;
        game.apply(&Action::Move(if north { Dir::N } else { Dir::E }));
    }
    assert_eq!(game.world.perception().played().len(), 1);
    assert_eq!(super::music::heard(&game, &content.2, 0.0), None);
}

/// A sound in a run whose troupes' draws come from `seed`, and the first troupe of the content all in sight, the
/// second of them a cell further right.
fn troupe(content: &GameContent, seed: u64) -> (Sound, Placed) {
    let mut sound = in_a_run(content);
    sound.music = Music::new(seed);
    frame(&mut sound, content, &AudioSettings::default());
    let pieces = &content.2;
    let mut all = 0..pieces.all().len();
    let piece = all.find(|&k| !pieces.troupe(&pieces.all()[k]).is_empty());
    let piece = piece.expect("a troupe's piece");
    let further = Spot {
        offset: (4, 1),
        ..SPOT
    };
    let mut spots = vec![Some(SPOT); pieces.troupe(&pieces.all()[piece]).len()];
    spots[1] = Some(further);
    let placed = Placed {
        piece: piece as u32,
        troupe: true,
        spots,
        since: 0.0,
    };
    (sound, placed)
}

/// The scene and the seconds into it where these commands begin slot 1's piece.
fn begins(streams: &[StreamCommand]) -> Option<(usize, f64)> {
    let mark = streams.iter().find_map(|command| match command {
        StreamCommand::Play { slot: 1, at, .. } => *at,
        _ => None,
    })?;
    let (scene, mark) = ascmearc_sfx::music::scene_mark(mark.0).expect("a mark");
    Some((scene, mark.frames as f64 / f64::from(mark.rate)))
}

#[test]
fn a_troupe_begins_at_a_scene_drawn_by_chance_and_goes_round_to_it() {
    let content = GAME.clone();
    let settings = AudioSettings::default();
    let remember = content.1.mix().music.levels.remember;
    let mut drawn = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let (mut sound, placed) = troupe(&content, seed);
        let scenes = &content.2.all()[placed.piece as usize].scenes;
        assert!(scenes.len() > 1);
        let round: u64 = scenes.iter().map(|scene| scene.length).sum();
        sound.placed = Some(placed.clone());
        let (first, into) = begins(&frame(&mut sound, &content, &settings)).expect("it plays");
        assert_eq!(into, 0.0, "at its beginning");
        drawn.insert(first);
        // Heard for one round of the programme, and left and met again at once: it is back where it began.
        let whole = (round as f64 / 1000.0 / f64::from(FRAME)).ceil() as u64;
        for _ in 0..whole {
            assert_eq!(begins(&frame(&mut sound, &content, &settings)), None);
        }
        sound.placed = None;
        frame(&mut sound, &content, &settings);
        sound.placed = Some(placed.clone());
        let (scene, into) = begins(&frame(&mut sound, &content, &settings)).expect("again");
        assert_eq!(scene, first);
        assert!(into < 4.0 * f64::from(FRAME), "{into}");
        // Long out of hearing: they begin a scene anew.
        sound.placed = None;
        sound.frame(&settings, &content, &[], remember as f32 + 1.0, false);
        sound.placed = Some(placed);
        let (_, into) = begins(&frame(&mut sound, &content, &settings)).expect("anew");
        assert_eq!(into, 0.0);
    }
    let scenes = content.2.performers().iter().find(|p| !p.voices.is_empty());
    let piece = content.2.get(&scenes.expect("a troupe").piece);
    assert_eq!(
        drawn.len(),
        piece.expect("its piece").scenes.len(),
        "{drawn:?}"
    );
}

#[test]
fn each_of_a_troupe_is_heard_from_their_place_and_one_who_is_gone_is_silent() {
    let content = GAME.clone();
    let settings = AudioSettings::default();
    let (mut sound, placed) = troupe(&content, 0);
    sound.placed = Some(placed.clone());
    let streams = frame(&mut sound, &content, &settings);
    let told = |streams: &[StreamCommand], of: u16| {
        streams.iter().find_map(|command| match *command {
            StreamCommand::Set {
                slot: 1,
                control,
                value,
            } if control == of => Some(value),
            _ => None,
        })
    };
    let mix = content.1.mix();
    let away = |cells: f64| Some(linear(-cells * mix.place.distance_db));
    assert_eq!(told(&streams, of_part(0, LEVEL)), away(3.0));
    assert_eq!(told(&streams, of_part(1, LEVEL)), away(4.0));
    assert!(told(&streams, of_part(1, PAN)) > told(&streams, of_part(0, PAN)));
    assert_eq!(told(&streams, MONO), Some(1.0), "each is one place");
    let glide = mix.music.placed.glide as f32;
    assert_eq!(told(&streams, of_part(3, GLIDE)), Some(glide));
    // The first is killed: his part alone falls silent, and nothing begins anew.
    let mut left = placed;
    left.spots[0] = None;
    sound.placed = Some(left.clone());
    let silenced = StreamCommand::Set {
        slot: 1,
        control: of_part(0, LEVEL),
        value: 0.0,
    };
    assert_eq!(frame(&mut sound, &content, &settings), [silenced]);
    assert!(frame(&mut sound, &content, &settings).is_empty());
}

#[test]
fn two_draws_leave_the_run_as_it_is() {
    let content = GAME.clone();
    let settings = AudioSettings::default();
    let actions =
        ascmearc_simulation::action::parse_actions("move:S*9 move:SW*3 wait*3").expect("actions");
    let run = |seed: u64| {
        let world =
            ascmearc_simulation::World::new(content.0.clone(), "holtwic", None).expect("a run");
        let mut run = Tracked::new(crate::game::Game::from_world(world, "pip-1".into()));
        let mut sound = in_a_run(&content);
        sound.music = Music::new(seed);
        let mut begun = None;
        for action in &actions {
            run.apply(action);
            sound.turn(Some(&run), &content, false);
            begun = begun.or(begins(&frame(&mut sound, &content, &settings)));
        }
        (begun.expect("they are heard").0, run.world.state_hash())
    };
    let (first, state) = run(0);
    let other = (1..40).map(run).find(|&(scene, _)| scene != first);
    assert_eq!(other.expect("another scene").1, state);
}
