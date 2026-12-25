//! The levels' music, decided: a list going round, the fades from place to place, a list taken up
//! again, and a border crossed, each by the clock and the lists alone.

use super::Sound;
use super::levels::{Border, Levels, List, Piece};
use super::music::set_mono;
use crate::client::watch::Tracked;
use crate::frontend::{InputEvent, Mark, StreamCommand};
use crate::settings::AudioSettings;
use crate::test_support::GAME;
use ascmearc_sfx::files::{LevelsMix, MusicMix, SoundMix};
use ascmearc_simulation::noise::Volume;

/// The numbers the cases are written for: none is the mix file's.
fn mix() -> MusicMix {
    MusicMix {
        fade_in: 0.0,
        fade_out: 2.0,
        mute_fade: 0.25,
        levels: LevelsMix {
            fade_out: 16.0,
            crossfade: 4.0,
            ending: 5.0,
            remember: 100.0,
            border: [20, 2],
        },
        ..SoundMix::default().music
    }
}

/// Seconds a frame, exact in binary.
const FRAME: f64 = 0.5;

/// A list of `pieces` as `(number, seconds before the loop, seconds round it)`.
fn list(pieces: &[(u32, f64, f64)], repeats: u32, silence: f64, pause: f64) -> List {
    let piece = |&(number, lead, pass)| Piece { number, lead, pass };
    List {
        pieces: pieces.iter().map(piece).collect(),
        repeats,
        silence,
        pause,
    }
}

/// A piece going round for ever.
fn endless(number: u32) -> List {
    list(&[(number, 0.0, 60.0)], 0, 0.0, 0.0)
}

struct Player {
    levels: Levels,
    clock: f64,
    at_once: usize,
}

impl Default for Player {
    fn default() -> Player {
        Player {
            levels: Levels::default(),
            clock: 0.0,
            at_once: 2,
        }
    }
}

impl Player {
    /// The commands of `seconds` with `wanted`, each with its second from their start: the
    /// slot, and what it is told (a play with its piece, its place in it, and its fade).
    fn plays(&mut self, seconds: f64, wanted: Option<&List>) -> Vec<(f64, String)> {
        let mut out = Vec::new();
        let start = self.clock;
        while self.clock < start + seconds {
            let told = (self.levels).frame(self.clock, wanted, false, false, self.at_once, &mix());
            let at = self.clock - start;
            out.extend(told.iter().filter_map(said).map(|said| (at, said)));
            self.clock += FRAME;
        }
        out
    }
}

/// A command in words; none for the mono that comes with a play.
fn said(command: &StreamCommand) -> Option<String> {
    Some(match command {
        StreamCommand::Play {
            slot,
            piece,
            fade,
            at,
            ..
        } => {
            let from = at.map_or(0.0, |Mark([frames, _])| frames as f64 / 1e6);
            format!("{slot}: piece {piece} from {from} over {fade}")
        }
        StreamCommand::Gain { slot, gain, over } => format!("{slot}: to {gain} over {over}"),
        StreamCommand::Stop { slot, fade } => format!("{slot}: stop over {fade}"),
        StreamCommand::Set { .. } => return None,
        other => panic!("{other:?}"),
    })
}

/// `plays` as expected: `(second, words)`.
#[track_caller]
fn told(plays: Vec<(f64, String)>, expected: &[(f64, &str)]) {
    let plays: Vec<(f64, &str)> = plays.iter().map(|(at, said)| (*at, &said[..])).collect();
    assert_eq!(plays, expected);
}

#[test]
fn one_piece_goes_round_by_its_loop_fades_at_its_last_end_and_begins_again_after_the_silence() {
    let horn = list(&[(7, 10.0, 20.0)], 2, 30.0, 0.0);
    // 10 s before the loop and twice 20 round it: over at 50, the last 5 s of it a fade.
    told(
        Player::default().plays(100.0, Some(&horn)),
        &[
            (0.0, "2: piece 7 from 0 over 0"),
            (45.0, "2: to 0 over 5"),
            (50.0, "2: stop over 0.25"),
            (80.0, "2: piece 7 from 0 over 0"),
        ],
    );
    let ever = list(&[(7, 10.0, 20.0)], 0, 30.0, 0.0);
    told(
        Player::default().plays(1000.0, Some(&ever)),
        &[(0.0, "2: piece 7 from 0 over 0")],
    );
}

#[test]
fn a_list_plays_in_order_as_one_song_with_its_pauses_and_its_silence() {
    // The second has no loop: it ends by itself, its last notes under a fade.
    let songs = list(&[(1, 0.0, 20.0), (2, 10.0, 0.0)], 2, 60.0, 3.0);
    told(
        Player::default().plays(137.0, Some(&songs)),
        &[
            (0.0, "2: piece 1 from 0 over 0"),
            (15.0, "2: to 0 over 5"),
            (20.0, "2: stop over 0.25"),
            (23.0, "2: piece 2 from 0 over 0"),
            (33.0, "2: to 0 over 2"),
            (35.0, "2: stop over 0.25"),
            (38.0, "2: piece 1 from 0 over 0"),
            (53.0, "2: to 0 over 5"),
            (58.0, "2: stop over 0.25"),
            (61.0, "2: piece 2 from 0 over 0"),
            (71.0, "2: to 0 over 2"),
            (73.0, "2: stop over 0.25"),
            (133.0, "2: piece 1 from 0 over 0"),
        ],
    );
}

#[test]
fn a_piece_the_new_list_has_plays_on_and_else_it_fades_by_what_comes() {
    let mut player = Player::default();
    let (forge, both) = (
        endless(1),
        list(&[(5, 0.0, 9.0), (1, 0.0, 60.0)], 0, 0.0, 0.0),
    );
    told(
        player.plays(10.0, Some(&forge)),
        &[(0.0, "2: piece 1 from 0 over 0")],
    );
    // On the next list too: unbroken, to the end of its pass there.
    told(player.plays(40.0, Some(&both)), &[]);
    // Another's: the two cross.
    told(
        player.plays(10.0, Some(&endless(3))),
        &[
            (0.0, "2: to 0 over 4"),
            (0.0, "3: piece 3 from 0 over 4"),
            (4.0, "2: stop over 0.25"),
        ],
    );
    // A place with none: the slow fade.
    told(
        player.plays(20.0, None),
        &[(0.0, "3: to 0 over 16"), (16.0, "3: stop over 0.25")],
    );
}

#[test]
fn back_while_it_fades_it_rises_and_later_it_is_taken_up_where_it_was_or_begins_anew() {
    let forge = endless(1);
    let mut player = Player::default();
    player.plays(30.0, Some(&forge));
    told(player.plays(6.0, None), &[(0.0, "2: to 0 over 16")]);
    told(player.plays(4.0, Some(&forge)), &[(0.0, "2: to 1 over 4")]);
    // Under another's piece, too: the two cross back.
    told(
        player.plays(2.0, Some(&endless(3))),
        &[(0.0, "2: to 0 over 4"), (0.0, "3: piece 3 from 0 over 4")],
    );
    told(
        player.plays(8.0, Some(&forge)),
        &[
            (0.0, "2: to 1 over 4"),
            (0.0, "3: to 0 over 4"),
            (4.0, "3: stop over 0.25"),
        ],
    );
    // Left at 50 s into it, and back a minute later: from there.
    player.plays(60.0, None);
    told(
        player.plays(10.0, Some(&forge)),
        &[(0.0, "2: piece 1 from 50 over 4")],
    );
    // After a long time: from the start.
    player.plays(101.0, None);
    told(
        player.plays(10.0, Some(&forge)),
        &[(0.0, "2: piece 1 from 0 over 0")],
    );
}

#[test]
fn a_silence_left_goes_on_and_is_not_cut_short_by_the_stairs() {
    let horn = list(&[(7, 0.0, 20.0)], 1, 60.0, 0.0);
    let mut player = Player::default();
    player.plays(30.0, Some(&horn));
    told(player.plays(10.0, None), &[]);
    // It was over at 20: the silence lasts to 80.
    told(
        player.plays(50.0, Some(&horn)),
        &[(40.0, "2: piece 7 from 0 over 0")],
    );
}

#[test]
fn a_third_piece_hurries_the_oldest_fade_and_waits_for_its_slot() {
    let mut player = Player::default();
    player.plays(10.0, Some(&endless(1)));
    player.plays(0.5, Some(&endless(2)));
    told(
        player.plays(10.0, Some(&endless(3))),
        &[
            // The first's fade has 3.5 s left; the second goes now.
            (0.0, "3: to 0 over 4"),
            (0.0, "2: to 0 over 2"),
            (2.0, "2: stop over 0.25"),
            (2.0, "2: piece 3 from 0 over 4"),
            (4.0, "3: stop over 0.25"),
        ],
    );
}

#[test]
fn where_one_may_sound_the_next_waits_for_it_to_go_and_a_way_back_still_lifts_it() {
    let (forge, fire) = (endless(1), endless(2));
    let mut player = Player {
        at_once: 1,
        ..Player::default()
    };
    player.plays(10.0, Some(&forge));
    told(
        player.plays(1.0, Some(&fire)),
        &[(0.0, "2: to 0 over 4"), (0.0, "2: to 0 over 2")],
    );
    told(player.plays(10.0, Some(&forge)), &[(0.0, "2: to 1 over 4")]);
    told(
        player.plays(10.0, Some(&fire)),
        &[
            (0.0, "2: to 0 over 4"),
            (0.0, "2: to 0 over 2"),
            (2.0, "2: stop over 0.25"),
            (2.0, "2: piece 2 from 0 over 0"),
        ],
    );
}

#[test]
fn what_is_heard_over_it_silences_it_quickly_and_a_stop_leaves_it_to_be_taken_up() {
    let forge = endless(1);
    let mut player = Player::default();
    player.plays(10.0, Some(&forge));
    let quick = (player.levels).frame(player.clock, None, true, false, 2, &mix());
    assert_eq!(
        quick.iter().filter_map(said).collect::<Vec<_>>(),
        ["2: to 0 over 4"]
    );
    player.plays(5.0, None);
    player.plays(5.0, Some(&forge));
    // The death screen, or the row at 0: nothing of it sounds.
    let stopped = player.levels.stop(player.clock, 0.25);
    assert_eq!(
        stopped.iter().filter_map(said).collect::<Vec<_>>(),
        ["2: stop over 0.25"]
    );
    told(
        player.plays(5.0, Some(&forge)),
        &[(0.0, "2: piece 1 from 15 over 4")],
    );
    // Another run: from the start.
    player.levels.stop(player.clock, 0.25);
    player.levels.forget();
    told(
        player.plays(5.0, Some(&forge)),
        &[(0.0, "2: piece 1 from 0 over 0")],
    );
}

#[test]
fn a_border_is_followed_some_actions_past_it_and_a_stair_at_once() {
    let (wood, town) = (endless(1), endless(2));
    let mut border = Border::default();
    let mut at = |level: &str, list: Option<&List>, actions| {
        border.cross(level, list.cloned(), actions, 3);
        (border.list().cloned(), border.pieces().collect::<Vec<_>>())
    };
    assert_eq!(at("world:0", Some(&wood), 0), (Some(wood.clone()), vec![1]));
    // Over it and back, again and again: the wood's; the town's piece is asked for ahead.
    for _ in 0..4 {
        let over = at("world:0", Some(&town), 2);
        assert_eq!(over, (Some(wood.clone()), vec![1, 2]));
        assert_eq!(at("world:0", Some(&wood), 1), (Some(wood.clone()), vec![1]));
    }
    assert_eq!(at("world:0", Some(&town), 2).0, Some(wood.clone()));
    assert_eq!(at("world:0", Some(&town), 1).0, Some(town));
    assert_eq!(at("world:2", None, 1), (None, vec![]));
}

#[test]
fn a_run_loads_its_places_piece_and_what_is_heard_over_it_or_stops_the_sound_stops_it() {
    let (content, settings) = (GAME.clone(), AudioSettings::default());
    let mix = content.1.mix().music;
    let world = ascmearc_simulation::World::new(content.0.clone(), "fyrdelf", None).expect("a run");
    let named = &world.perception().music().expect("Fyrdelf's music").pieces[0];
    let number = content.2.all().iter().position(|p| p.id == *named);
    let number = number.expect("its piece") as u32;
    let run = Tracked::new(crate::game::Game::from_world(world, "pip-1".into()));
    let mut sound = Sound::new(false);
    sound.event(&InputEvent::AudioOpened { rate: 48000 });
    sound.place(true, false);
    sound.turn(Some(&run), &content, false);
    let frame = |sound: &mut Sound, settings: &AudioSettings| -> Vec<StreamCommand> {
        (sound.frame(settings, &content, &[], 0.125, false)).streams
    };
    // Nothing for as long as the title's piece is given to go.
    let hold = (mix.start_delay / 0.125).ceil() as usize;
    let held = |sound: &mut Sound, settings: &AudioSettings| -> Vec<StreamCommand> {
        (0..hold).flat_map(|_| frame(sound, settings)).collect()
    };
    let loads = held(&mut sound, &settings);
    assert!(
        loads
            .iter()
            .all(|c| matches!(c, StreamCommand::Load { .. }))
    );
    let load =
        |c: &StreamCommand| matches!(c, StreamCommand::Load { piece, .. } if *piece == number);
    assert!(loads.iter().any(load));
    let plays = frame(&mut sound, &settings);
    let plays: Vec<String> = plays.iter().filter_map(said).collect();
    assert_eq!(
        plays,
        [format!("2: piece {number} from 0 over {}", mix.fade_in)]
    );
    assert!(frame(&mut sound, &settings).is_empty());
    let mono = AudioSettings {
        speakers: crate::frontend::Speakers::Mono,
        ..settings
    };
    assert_eq!(frame(&mut sound, &mono), [set_mono(2, true)]);
    // A performance heard: the level's music goes under it, and rises after.
    let organ = &content.2.performers()[0].piece;
    let organ = content.2.all().iter().position(|p| p.id == *organ);
    sound.placed = Some(super::music::Placed {
        piece: organ.expect("a piece") as u32,
        offset: (3, 1),
        volume: Volume::Loud,
        seen: true,
        since: 0.0,
    });
    let over = mix.levels.crossfade as f32;
    let gain = |gain| StreamCommand::Gain {
        slot: 2,
        gain,
        over,
    };
    assert!(frame(&mut sound, &mono).contains(&gain(0.0)));
    sound.placed = None;
    assert!(frame(&mut sound, &mono).contains(&gain(1.0)));
    // The row at 0, up again, and the death screen.
    let silent = AudioSettings { music: 0, ..mono };
    let stop = |fade: f64| StreamCommand::Stop {
        slot: 2,
        fade: fade as f32,
    };
    assert_eq!(frame(&mut sound, &silent), [stop(mix.mute_fade)]);
    assert_eq!(held(&mut sound, &mono).len(), 2);
    sound.place(true, true);
    assert_eq!(frame(&mut sound, &mono), [stop(mix.fade_out)]);
}

#[test]
fn no_time_passes_while_no_device_is_open() {
    let content = GAME.clone();
    let mut sound = Sound::new(false);
    sound.event(&InputEvent::AudioOpened { rate: 48000 });
    sound.place(true, false);
    sound
        .border
        .cross("wood", Some(list(&[(0, 0.0, 20.0)], 1, 9.0, 0.0)), 0, 1);
    let minute = |sound: &mut Sound| -> usize {
        let settings = AudioSettings::default();
        let mut told = |_| (sound.frame(&settings, &content, &[], 1.0, false).streams).len();
        (0..60).map(&mut told).sum()
    };
    assert!(minute(&mut sound) > 0);
    sound.event(&InputEvent::AudioClosed);
    assert_eq!(minute(&mut sound), 0);
    sound.event(&InputEvent::AudioOpened { rate: 48000 });
    assert!(minute(&mut sound) > 0);
}
