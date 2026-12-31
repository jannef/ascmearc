//! The levels' music, decided: a list going round, the fades from place to place, a list taken up
//! again, and a border crossed, each by the clock and the lists alone.

use super::Sound;
use super::levels::{Border, Levels, List, Piece, SLOTS};
use super::music::set_mono;
use crate::client::watch::Tracked;
use crate::frontend::{InputEvent, Mark, StreamCommand};
use crate::game::{Game, GameContent};
use crate::settings::AudioSettings;
use crate::test_support::GAME;
use ascmearc_sfx::files::{LevelsMix, MusicMix, SoundMix};
use ascmearc_simulation::Pos;
use ascmearc_simulation::noise::Volume;
use ascmearc_simulation::perception::CellView;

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
            lost: 20,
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
        self.plays_over(seconds, wanted, None)
    }

    /// The same with `over` heard over the place's list, until nothing more comes of it.
    fn plays_over(
        &mut self,
        seconds: f64,
        place: Option<&List>,
        mut over: Option<Option<&List>>,
    ) -> Vec<(f64, String)> {
        let mut out = Vec::new();
        let start = self.clock;
        while self.clock < start + seconds {
            let told = (self.levels).frame(self.clock, place, over, false, self.at_once, &mix());
            if over.is_some_and(|list| list.is_some()) && self.levels.over() {
                over = None;
            }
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
    let quick = (player.levels).frame(player.clock, Some(&forge), Some(None), false, 2, &mix());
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
fn a_bosss_list_crosses_with_the_places_which_waits_for_it_however_long() {
    let (forge, ride) = (endless(1), endless(2));
    let mut player = Player::default();
    player.plays(30.0, Some(&forge));
    told(
        player.plays_over(300.0, Some(&forge), Some(Some(&ride))),
        &[
            (0.0, "2: to 0 over 4"),
            // Its beginning is heard: only a piece taken up rises.
            (0.0, "3: piece 2 from 0 over 0"),
            (4.0, "2: stop over 0.25"),
        ],
    );
    // Three times `remember` later: from where it was.
    told(
        player.plays(10.0, Some(&forge)),
        &[
            (0.0, "3: to 0 over 4"),
            (0.0, "2: piece 1 from 30 over 4"),
            (4.0, "3: stop over 0.25"),
        ],
    );
    // The boss met again, soon: its own too.
    let again = player.plays_over(10.0, Some(&forge), Some(Some(&ride)));
    assert_eq!(again[1], (0.0, "3: piece 2 from 300 over 4".into()));
    // Not a place left behind in the fight for as long.
    player.plays_over(200.0, None, Some(Some(&ride)));
    player.plays_over(10.0, Some(&forge), Some(Some(&ride)));
    let back = player.plays(10.0, Some(&forge));
    assert_eq!(back[1], (0.0, "2: piece 1 from 0 over 4".into()));
}

#[test]
fn a_list_with_no_end_to_its_silence_plays_once_through_and_gives_the_places_back() {
    let (fire, horn) = (endless(1), list(&[(7, 10.0, 20.0)], 1, f64::INFINITY, 0.0));
    let mut player = Player::default();
    player.plays(10.0, Some(&fire));
    for from in [10.0, 34.5] {
        let (fire_again, horn_again) = (
            format!("2: piece 1 from {from} over 4"),
            "3: piece 7 from 0 over 0",
        );
        told(
            player.plays_over(50.0, Some(&fire), Some(Some(&horn))),
            &[
                (0.0, "2: to 0 over 4"),
                (0.0, horn_again),
                (4.0, "2: stop over 0.25"),
                // Its last 5 s, and in the next frame the two cross.
                (25.0, "3: to 0 over 5"),
                (25.5, "3: to 0 over 4"),
                (25.5, &fire_again),
                (29.5, "3: stop over 0.25"),
            ],
        );
        // It is not taken up again: the next foe's begins anew.
        assert!(!player.levels.over());
    }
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
        troupe: false,
        spots: vec![Some(super::music::Spot {
            offset: (3, 1),
            volume: Volume::Loud,
            seen: true,
        })],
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
fn a_boss_seen_loads_its_pieces_and_plays_over_the_level_and_a_performance_till_it_is_dead() {
    // Whoever is in sight is noticed, and the wælcyrge is weak, her spear blunt: when the two see each
    // other, and that the player lives till the test kills her, hangs on no draw.
    let mut files = ascmearc_assets::files();
    let mut edit = |table: &str, from: &str, to: &str| {
        let mut found = false;
        files.edit_table(table, |text| {
            found |= text.contains(from);
            text.replace(from, to)
        });
        assert!(found, "{from}");
    };
    edit("surprise", "\nbase = 4\n", "\nbase = -100\n");
    edit(
        "creatures",
        "strength = 34, dexterity = 40",
        "strength = 1, dexterity = 40",
    );
    edit("creatures", "damage = \"4d10\"", "damage = \"1d2\"");
    edit("creatures", "damage = \"3d10\"", "damage = \"1d2\"");
    let content = GameContent::load(&files).expect("it loads");
    let settings = AudioSettings::default();
    let mix = content.1.mix().music;
    let number = |id: &str| content.2.all().iter().position(|p| p.id == id).expect(id) as u32;
    let (ride, forge) = (number("walkuere_ride"), number("siegfried_forging"));
    let (farewell, horn) = (number("walkuere_farewell"), number("siegfried_horn_call"));
    let world = ascmearc_simulation::World::new(content.0.clone(), "fyrdelf", None).expect("a run");
    let mut run = Tracked::new(crate::game::Game::from_world(world, "pip-1".into()));
    let mut sound = Sound::new(false);
    sound.event(&InputEvent::AudioOpened { rate: 48000 });
    sound.place(true, false);
    // The commands of `actions`, the first of which kills `dead`; a frame is 2 s.
    let turn = |sound: &mut Sound, run: &mut Tracked<Game>, actions: &str, dead: &str| {
        let actor =
            run.world.perception().actors().iter().find(|a| {
                (content.0.creature_id(dead)).is_some_and(|creature| a.creature == creature)
            });
        let died = actor.map(|a| (run.applied + 1, a.id));
        assert_eq!(died.is_some(), !dead.is_empty());
        for action in ascmearc_simulation::action::parse_actions(actions).expect("actions") {
            run.apply(&action);
        }
        run.fallen.extend(died);
        sound.turn(Some(run), &content, false);
        let streams = sound.frame(&settings, &content, &[], 2.0, false).streams;
        let told = streams.iter().filter_map(|command| match command {
            StreamCommand::Load { piece, .. } => Some(format!("load {piece}")),
            other => said(other),
        });
        told.collect::<Vec<_>>()
    };
    // The wælcyrge beside the player; and the first turns after that have commands.
    let comes = |sound: &mut Sound, run: &mut Tracked<Game>| {
        let view = run.world.perception();
        let open = |p: &Pos| match view.cell(*p) {
            CellView::Visible(terrain) => {
                content.0.terrain(terrain).walkable && view.actor_at(*p).is_none()
            }
            _ => false,
        };
        let me = view.viewer();
        let mut around = (-1..=1).flat_map(|y| (-1..=1).map(move |x| Pos::new(me.x + x, me.y + y)));
        let beside = around.find(open).expect("a cell");
        turn(
            sound,
            run,
            &format!("summon:waelcyrge@{},{}", beside.x, beside.y),
            "",
        )
    };
    let fought = |sound: &mut Sound, run: &mut Tracked<Game>| {
        let mut turns = (0..5).map(|_| turn(sound, run, "wait", ""));
        turns.find(|told| !told.is_empty()).expect("she sees them")
    };
    let over = mix.levels.crossfade;
    let cross = |piece: u32| {
        [
            format!("2: to 0 over {over}"),
            format!("3: piece {piece} from 0 over {}", mix.fade_in),
        ]
    };
    turn(&mut sound, &mut run, "xp:400000 levelup:auto", "");
    let level = turn(&mut sound, &mut run, "wait", "");
    assert_eq!(
        level,
        [format!("2: piece {forge} from 0 over {}", mix.fade_in)]
    );
    // She has come, and not looked about her yet.
    let come = comes(&mut sound, &mut run);
    assert_eq!(come, [format!("load {ride}"), format!("load {farewell}")]);
    assert_eq!(fought(&mut sound, &mut run), cross(ride));
    // A performance heard now goes under it.
    sound.placed = Some(super::music::Placed {
        piece: horn,
        troupe: false,
        spots: vec![Some(super::music::Spot {
            offset: (3, 1),
            volume: Volume::Loud,
            seen: true,
        })],
        since: 0.0,
    });
    assert!(turn(&mut sound, &mut run, "", "").is_empty());
    // Dead, on another floor of the same music: her farewell, on the deck the level's gives up.
    let dead = turn(&mut sound, &mut run, "xp:1 travel:fyrdelf:2", "waelcyrge");
    assert_eq!(dead, [format!("3: to 0 over {over}")]);
    let farewells = turn(&mut sound, &mut run, "", "");
    assert_eq!(
        farewells.last(),
        Some(&format!("2: piece {farewell} from 0 over 0"))
    );
    // One with a piece for its death alone: once, and the level's again.
    let frames = |sound: &mut Sound, run: &mut Tracked<Game>, count| {
        (0..count)
            .flat_map(|_| turn(sound, run, "", ""))
            .collect::<Vec<_>>()
    };
    frames(&mut sound, &mut run, 3);
    let come = turn(&mut sound, &mut run, "summon:fire_drake", "");
    assert_eq!(come, [format!("load {horn}")]);
    let dead = turn(&mut sound, &mut run, "travel:fyrdelf:3", "fire_drake");
    assert_eq!(dead, cross(horn));
    let after = frames(&mut sound, &mut run, 90);
    let mut plays = after.iter().filter(|said| said.contains("piece"));
    let again = plays.next().expect("the level's");
    assert!(
        again.starts_with(&format!("2: piece {forge} from ")),
        "{again}"
    );
    assert_eq!(plays.next(), None);
    // The player's own death in a fight stops it all.
    comes(&mut sound, &mut run);
    let told = fought(&mut sound, &mut run);
    assert!(
        told[1].starts_with(&format!("3: piece {ride} from ")),
        "{told:?}"
    );
    sound.place(true, true);
    let stop = |slot: u8| format!("{slot}: stop over {}", mix.fade_out);
    assert_eq!(turn(&mut sound, &mut run, "", ""), [stop(2), stop(3)]);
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

/// A piece that begins late fades at its own end, not before; and the one that fades under it is
/// stopped only when it is silent.
#[test]
fn a_piece_that_begins_late_ends_as_much_later() {
    let ends = |late: f64| {
        let mut player = Player::default();
        let (first, second) = (endless(1), list(&[(2, 0.0, 60.0)], 1, 9.0, 0.0));
        player.plays(30.0, Some(&first));
        let mut plays = player.plays(1.0, Some(&second));
        player.levels.started(SLOTS[1], 2, late);
        plays.extend((player.plays(90.0, Some(&second)).into_iter()).map(|(at, s)| (at + 1.0, s)));
        let at = |what: &str| {
            plays
                .iter()
                .find(|(_, said)| said.starts_with(what))
                .map(|p| p.0)
        };
        [at("2: stop"), at("3: to 0")].map(|at| at.expect("it is told"))
    };
    let (now, late) = (ends(0.0), ends(2.0));
    for (now, late) in now.into_iter().zip(late) {
        assert!((late - now - 2.0).abs() <= FRAME, "{now}, {late}");
    }
}

/// A place left before its piece had begun is taken up at what was heard of it, not further on.
#[test]
fn a_piece_left_before_it_began_is_taken_up_where_it_got_to() {
    let from = |late: f64| {
        let mut player = Player::default();
        let (first, second) = (endless(1), endless(2));
        player.plays(4.0, Some(&first));
        player.plays(1.0, Some(&second));
        player.levels.started(SLOTS[0], 1, late);
        player.plays(9.0, Some(&second));
        player.plays(1.0, Some(&first)).pop().expect("it plays").1
    };
    assert_eq!(from(0.0), "2: piece 1 from 4 over 4");
    assert_eq!(from(3.0), "2: piece 1 from 1 over 4");
    assert_eq!(from(4.5), "2: piece 1 from 0 over 4");
}
