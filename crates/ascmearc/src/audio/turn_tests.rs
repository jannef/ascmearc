//! A shown turn as the sound hears it (`turn.rs`): what is not seen is not heard, the moments
//! are the presentation's, and the director's burst rules (`world.rs`).

use super::turn::{Known, Perceived, happenings};
use super::*;
use crate::ui::moments;
use ascmearc_core::combat::Strike;
use ascmearc_core::content::ContentFiles;
use ascmearc_core::content::ObjectId;
use ascmearc_core::noise::Volume;
use ascmearc_core::world::ActorId;
use ascmearc_core::{Action, AttackKind, Dir, Event, MissileEnd, Pos, SpellShape, World};
use ascmearc_sfx::files::{Happening, Key, Trigger};

// Room A and room B, a closed door between them; a rat walks room B.
const LEVEL: &str = r##"
name = "Two rooms"
ambient = [200, 200, 200, 0]
map = '''
###########
#@..#.....#
#...+.r...#
#...#.....#
###########
'''
[legend]
"#" = "wall"
"." = "floor"
"+" = "door_closed"
"@" = { terrain = "floor", spawn = "player" }
"r" = { terrain = "floor", creature = "rat", route = "E2 W2" }
"##;

/// The built-in content with the two rooms as a scenario of their own.
fn content() -> GameContent {
    let mut files: ContentFiles = ascmearc_assets::files();
    files.insert("levels/two_rooms.toml", LEVEL);
    let scenario = "name = \"Two rooms\"\nstart_level = \"two_rooms\"\nseed = 7\n";
    files.insert("scenarios/two_rooms.toml", scenario);
    GameContent::load(&files).expect("the two rooms load")
}

fn game() -> Game {
    let world = World::new(content().0, "two_rooms", None).expect("the two rooms");
    Game::from_world(world, "two-rooms-1".into())
}

/// The triggers of `seen`, in order.
fn triggers(seen: &[Perceived]) -> Vec<Trigger> {
    seen.iter().map(|s| s.happening.trigger).collect()
}

#[test]
fn a_step_behind_a_closed_door_is_not_heard_and_one_seen_is() {
    let mut game = game();
    let mut known = Known::new();
    // The rat walks room B behind the closed door: the player sees nothing of it.
    game.apply(&Action::Wait);
    let unseen = happenings(&game, &GAME.1, true, &mut known);
    assert!(unseen.is_empty(), "{unseen:?}");
    assert!(known.len() == 1, "only the player is known: {known:?}");
    // Up to the door and open it: a door opens, and the rat is seen.
    game.apply(&Action::Move(Dir::SE));
    game.apply(&Action::Move(Dir::E));
    game.apply(&Action::Open(Dir::E));
    let opened = happenings(&game, &GAME.1, true, &mut known);
    let door = Happening::new(Trigger::Door).word(Key::DoorAct, "open");
    let door_terrain = game
        .world
        .content()
        .terrain_id("door_open")
        .map(|t| u32::from(t.0));
    assert_eq!(opened[0].happening, door.id(Key::Terrain, door_terrain));
    // Its steps from now on are heard, as another's, with the map's tags the rat shows (the
    // shipped map names none: a creature seen, no tag).
    let mut heard = Vec::new();
    for _ in 0..4 {
        game.apply(&Action::Wait);
        heard.extend(happenings(&game, &GAME.1, true, &mut known));
    }
    let step = heard.iter().find(|s| s.happening.trigger == Trigger::Step);
    let step = step.expect("the rat's step is heard").happening;
    assert_eq!(step.fact(Key::Who), Some(1), "other");
    assert_eq!(step.fact(Key::Creature), Some(0));
    // The player's own step: `player`, on the floor.
    game.apply(&Action::Move(Dir::W));
    let own = happenings(&game, &GAME.1, true, &mut known);
    let own = own
        .iter()
        .find(|s| s.happening.trigger == Trigger::Step)
        .expect("a step");
    assert_eq!(own.happening.fact(Key::Who), Some(0), "player");
    let floor = game
        .world
        .content()
        .terrain_id("floor")
        .map(|t| u32::from(t.0));
    assert_eq!(own.happening.fact(Key::Terrain), floor);
}

/// A melee hit by actor 1 on actor 2 at the cell `(x, 0)`.
fn hit(kind: AttackKind, x: i32) -> Event {
    Event::Attacked {
        attacker: ActorId(1),
        target: ActorId(2),
        kind,
        from: Pos::new(0, 0),
        to: Pos::new(x, 0),
        strike: Some(Strike::Hit { critical: true }),
        with: None,
        damage: None,
        natural: None,
        caught: None,
    }
}

#[test]
fn the_moments_are_the_presentations_and_without_motion_the_turns_start() {
    let mut game = game();
    let content = game.world.content().clone();
    let fireball = Event::Spell {
        effect: "fireball".into(),
        origin: Pos::new(1, 1),
        shape: SpellShape::Burst {
            center: Pos::new(6, 1),
            radius: 1,
        },
        cells: vec![Pos::new(6, 1)],
        cast: None,
    };
    let events = vec![
        hit(AttackKind::Melee, 1),
        Event::Missile {
            object: ObjectId(0),
            from: Some(Pos::new(0, 0)),
            path: (1..=4).map(|x| Pos::new(x, 0)).collect(),
            end: MissileEnd::Struck,
        },
        hit(AttackKind::Ranged, 4),
        Event::Died {
            actor: ActorId(2),
            at: Pos::new(4, 0),
            of: None,
        },
        fireball,
    ];
    game.last_outcome.events = events.clone();
    let seen = happenings(&game, &GAME.1, true, &mut Known::new());
    assert_eq!(
        triggers(&seen),
        [
            Trigger::Attack,
            Trigger::Launch,
            Trigger::Attack,
            Trigger::Death,
            Trigger::Spell,
            Trigger::Spell,
            Trigger::Spell
        ]
    );
    let at = |i: usize| seen[i].at as f32;
    assert_eq!(at(0), moments::blow(&events, 0));
    assert!(
        at(0) > 0.0,
        "a lunge reaches its target after the turn begins"
    );
    assert_eq!(at(1), moments::launches(&events)[0].1);
    assert_eq!(at(2), moments::blow(&events, 2));
    assert!(at(2) > at(1), "a shot strikes after it is loosed");
    assert_eq!(at(3), moments::death(&events, 3));
    assert_eq!(at(3), at(2), "the death falls with the blow that caused it");
    let (_, _, start, timeline) = moments::spells(&content, &events)[0];
    assert_eq!(
        [at(4), at(5), at(6)],
        [
            start,
            start + timeline.impact_start(),
            start + timeline.linger_start()
        ]
    );
    assert!(at(5) > at(4), "a fireball flies before it bursts");
    let attack = seen[0].happening;
    assert_eq!(attack.fact(Key::Strike), Some(1), "critical");
    assert_eq!(attack.fact(Key::Kind), Some(0), "melee");
    // Without motion: everything at the turn's start.
    let still = happenings(&game, &GAME.1, false, &mut Known::new());
    assert!(still.iter().all(|s| s.at == 0.0), "{still:?}");
    assert_eq!(triggers(&still), triggers(&seen));
}

/// A happening `trigger` at `at` seconds, with no place.
fn at(at: f64, happening: Happening) -> Perceived {
    Perceived {
        at,
        happening,
        place: None,
    }
}

/// The sound of each request, with its moment.
fn heard(content: &GameContent, requests: &[ui::Request]) -> Vec<(String, f64)> {
    let packed = Packed::of(&content.1);
    let sounds = content.1.all();
    (requests.iter())
        .map(|r| {
            let sound = sounds
                .iter()
                .find(|s| packed.index(&s.sound.id) == Some(r.play.group));
            (sound.expect("a sound").sound.id.clone(), r.delay)
        })
        .collect()
}

fn director(
    content: &GameContent,
    seen: &[Perceived],
    settings: &AudioSettings,
) -> Vec<ui::Request> {
    world::requests(seen, &content.1, &Packed::of(&content.1), settings, &mut 0)
}

#[test]
fn the_director_merges_one_sound_and_staggers_the_others() {
    let content = crate::test_support::GAME.clone();
    let settings = AudioSettings::default();
    let step = |who| Happening::new(Trigger::Step).word(Key::Who, who);
    let strike =
        |word| (Happening::new(Trigger::Attack).word(Key::Kind, "melee")).word(Key::Strike, word);
    let stagger = content.1.mix().turn.stagger;
    let seen = [
        at(0.0, step("other")),
        at(0.0, step("player")),
        at(0.01, step("other")),
        at(0.0, strike("hit")),
        at(0.0, Happening::new(Trigger::Level)),
        at(0.5, strike("missed")),
        at(0.5, strike("critical")),
    ];
    let requests = director(&content, &seen, &settings);
    // Three steps within the stagger are one step, at the loudest (the others', 0 dB); the hit
    // and the descent that fall with it follow it a stagger apart, in the events' order; the
    // miss and the critical at 0.5 are two sounds, a stagger apart.
    let expected = [
        ("step", 0.0),
        ("hit", stagger),
        ("descend", 2.0 * stagger),
        ("miss", 0.5),
        ("hit", 0.5 + stagger),
    ];
    let got = heard(&content, &requests);
    assert_eq!(got.len(), expected.len(), "{got:?}");
    for ((id, moment), (want, when)) in got.iter().zip(expected) {
        assert_eq!(id, want);
        assert!((moment - when).abs() < 1e-9, "{id}: {moment} for {when}");
    }
    // The loudest step, 0 dB, less the step's loudness jitter for the turn's first play.
    let step_mix = content.1.get("step").expect("the step").mix;
    let group = Packed::of(&content.1).index("step").expect("in the set");
    let gain = linear(jitter(&step_mix, group, 0));
    assert_eq!(requests[0].play.gain, gain, "the loudest step");
    assert!(gain < 1.0 && gain >= linear(-step_mix.jitter_gain));
    // In the middle, as wide as made, on the category's bus; a turn's play.
    for request in &requests {
        let play = request.play;
        assert_eq!((play.pan, play.width), (0.0, 1.0));
        assert!(request.turn);
    }
    assert_eq!(requests[2].play.bus, crate::frontend::BUS_ALERTS);
    assert_eq!(requests[1].play.bus, crate::frontend::BUS_COMBAT);
    // Nothing the map does not answer.
    let silent = [at(0.0, Happening::new(Trigger::Fall))];
    assert!(director(&content, &silent, &settings).is_empty());
}

#[test]
fn a_sound_never_repeats_a_rendering_while_it_has_another() {
    // Each turn two steps, the second in the first's cooldown and so dropped, a hit, and a miss:
    // each sound still goes through its own slots, whatever else the turn plays or drops.
    let content = crate::test_support::GAME.clone();
    let settings = AudioSettings::default();
    let of = |id| content.1.get(id).expect("a sound");
    let step = Happening::new(Trigger::Step).word(Key::Who, "other");
    let strike =
        |word| (Happening::new(Trigger::Attack).word(Key::Kind, "melee")).word(Key::Strike, word);
    let (stagger, cooldown) = (content.1.mix().turn.stagger, of("step").mix.cooldown);
    assert!(stagger < cooldown);
    let seen = [
        at(0.0, step),
        at((stagger + cooldown) / 2.0, step),
        at(1.0, strike("hit")),
        at(2.0, strike("missed")),
    ];
    let mut sound = Sound::new(false);
    sound.event(&InputEvent::AudioOpened { rate: 48000 });
    sound.frame(&settings, &content, &[], 0.02, false);
    let packed = Packed::of(&content.1);
    for turn in 0..9 {
        sound.shown = Some(seen.to_vec());
        let plays = sound.frame(&settings, &content, &[], 5.0, false).plays;
        let buffers: Vec<u32> = plays.iter().map(|p| p.buffer).collect();
        let slots = ["step", "hit", "miss"].map(|id| {
            let slot = turn % of(id).sound.variations;
            packed.number(id, slot, None).expect("a buffer")
        });
        assert_eq!(buffers, slots, "turn {turn}");
    }
}

#[test]
fn the_turns_cap_keeps_the_highest_priorities_and_reduced_audio_the_loudest_kinds() {
    let content = crate::test_support::GAME.clone();
    let step = Happening::new(Trigger::Step).word(Key::Who, "other");
    let hit = (Happening::new(Trigger::Attack).word(Key::Kind, "melee")).word(Key::Strike, "hit");
    let seen = [
        at(0.0, step),
        at(0.1, hit),
        at(0.2, Happening::new(Trigger::Level)),
    ];
    // Reduced: the cap is `[reduced].plays`, and only `[reduced].priority` and up: the descent.
    let reduced = AudioSettings {
        reduced: true,
        ..AudioSettings::default()
    };
    let kept = heard(&content, &director(&content, &seen, &reduced));
    assert_eq!(kept, [("descend".to_string(), 0.2)]);
    // A cap of two: the descent (9) and the hit (6) over the step (2), in their order.
    let mix =
        include_str!("../../../../assets/data/sounds/mix.toml").replace("plays = 8 ", "plays = 2 ");
    let mut files: ContentFiles = ascmearc_assets::files();
    files.insert("data/sounds/mix.toml", &mix);
    let capped = GameContent::load(&files).expect("loads");
    let kept = heard(
        &capped,
        &director(&capped, &seen, &AudioSettings::default()),
    );
    let ids: Vec<&str> = kept.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["hit", "descend"]);
}

#[test]
fn a_shown_turn_plays_through_the_schedule_and_the_next_turn_completes_it() {
    let content = crate::test_support::GAME.clone();
    let settings = AudioSettings::default();
    let mut sound = Sound::new(false);
    sound.event(&InputEvent::AudioOpened { rate: 48000 });
    assert!(
        sound
            .frame(&settings, &content, &[], 0.02, false)
            .sounds
            .is_some()
    );
    let world = World::new(content.0.clone(), "arena", None).expect("the arena");
    let mut run = crate::client::watch::Tracked::new(Game::from_world(world, "arena-1".into()));
    // A turn with a blow at 0 and one 0.1 s on (as the presentation would place two).
    let strike = hit(AttackKind::Thrown, 3);
    run.last_outcome.events = vec![hit(AttackKind::Spell, 1), strike];
    run.applied += 1;
    sound.turn(Some(&run), &content.1, false);
    let first = sound.frame(&settings, &content, &[], 0.02, false);
    // Both hits fall on the turn's start without motion: one play.
    assert_eq!(first.plays.len(), 1, "{:?}", first.plays);
    // The same turn is not heard twice.
    sound.turn(Some(&run), &content.1, false);
    assert!(
        sound
            .frame(&settings, &content, &[], 0.02, false)
            .plays
            .is_empty()
    );
    // A level change with two delayed plays: the descent, an alert, and a door.
    let map = include_str!("../../../../assets/data/sounds/map.toml").replace(
        "event = \"level\"\nsound = \"descend\"",
        "event = \"level\"\nplay = [{ sound = \"descend\", delay = 0.5 }, { sound = \"door\", delay = 0.5 }]",
    );
    let mut files: ContentFiles = ascmearc_assets::files();
    files.insert("data/sounds/map.toml", &map);
    let delayed = GameContent::load(&files).expect("loads");
    let mut sound = Sound::new(false);
    sound.event(&InputEvent::AudioOpened { rate: 48000 });
    sound.frame(&settings, &delayed, &[], 0.02, false);
    let world = World::new(delayed.clone(), "arena", None).expect("the arena");
    let mut run = crate::client::watch::Tracked::new(Game::from_world(world, "arena-2".into()));
    run.last_outcome.events = vec![Event::LevelChanged {
        from: "a".into(),
        to: "b".into(),
    }];
    run.applied += 1;
    sound.turn(Some(&run), &content.1, false);
    assert!(
        sound
            .frame(&settings, &delayed, &[], 0.02, false)
            .plays
            .is_empty(),
        "both wait"
    );
    // The next turn is shown: the door's play is dropped, the alert's stays.
    run.last_outcome.events.clear();
    run.applied += 1;
    sound.turn(Some(&run), &content.1, false);
    let mut later = Vec::new();
    for _ in 0..40 {
        later.extend(sound.frame(&settings, &delayed, &[], 0.02, false).plays);
    }
    let packed = Packed::of(&delayed);
    let groups: Vec<u32> = later.iter().map(|p| p.group).collect();
    assert_eq!(groups, [packed.index("descend").expect("descend")]);
}

/// The two rooms as they are, or with room B empty.
fn rooms(rat: bool) -> Game {
    let level = if rat {
        LEVEL.to_string()
    } else {
        LEVEL.replace("+.r.", "+...")
    };
    let mut files: ContentFiles = ascmearc_assets::files();
    files.insert("levels/two_rooms.toml", &level);
    let scenario = "name = \"Two rooms\"\nstart_level = \"two_rooms\"\nseed = 7\n";
    files.insert("scenarios/two_rooms.toml", scenario);
    let content = GameContent::load(&files).expect("the two rooms load");
    let world = World::new(content.0, "two_rooms", None).expect("the two rooms");
    Game::from_world(world, "two-rooms-1".into())
}

#[test]
fn a_creature_the_player_cannot_perceive_changes_no_play() {
    // The same turns with the rat walking behind the closed door and without it: the same
    // happenings (every fact of them, also those no rule of today's map reads, such as a
    // `creature`), and so the same plays. The rat is an unheard source as well as an unseen
    // one: its steps do not carry through the door to the player, so core tells of no sound,
    // and the `heard` rules (which answer footsteps) have nothing to answer.
    let settings = AudioSettings::default();
    let plays = |rat: bool| {
        let mut game = rooms(rat);
        let content = GAME.clone();
        let packed = Packed::of(&content.1);
        let (mut known, mut count) = (Known::new(), 0);
        let (mut perceived, mut all) = (Vec::new(), Vec::new());
        let actions = [
            Action::Wait,
            Action::Move(Dir::SE),
            Action::Wait,
            Action::Move(Dir::NW),
        ];
        for action in actions {
            game.apply(&action);
            assert!(game.world.perception().sounds().is_empty(), "unheard");
            let seen = happenings(&game, &GAME.1, true, &mut known);
            let asked = world::requests(&seen, &content.1, &packed, &settings, &mut count);
            all.push(asked.iter().map(|r| (r.play, r.delay)).collect::<Vec<_>>());
            perceived.push(seen);
        }
        (perceived, all)
    };
    let content = GAME.clone();
    assert!(content.1.map().answers(Trigger::Heard));
    let (with, without) = (plays(true), plays(false));
    assert!(
        with.1.iter().any(|turn| !turn.is_empty()),
        "the player's steps are heard"
    );
    assert_eq!(with.0, without.0, "the happenings");
    assert_eq!(with.1, without.1, "the plays");
}

// A goblin walks the hall behind the closed door, nearer and farther: heard, never seen, at the
// stage each hearing check makes (a storm giant's tread is loud on any roll).
const PATROL: &str = r##"
name = "Patrol"
ambient = [200, 200, 200, 0]
map = '''
##########################
#@.+.....................#
##########################
'''
[legend]
"#" = "wall"
"." = "floor"
"+" = "door_closed"
"@" = { terrain = "floor", spawn = "player" }
"G" = { terrain = "floor", creature = "goblin", route = "E12 W12" }
"##;

/// The patrol's game, with the goblin at `x` in the hall, or with none.
fn patrol(walker: Option<usize>) -> Game {
    let mut level = PATROL.to_string();
    if let Some(x) = walker {
        let row = "#@.+.....................#";
        let mut walked = row.to_string();
        walked.replace_range(x..=x, "G");
        level = level.replace(row, &walked);
    }
    let mut files: ContentFiles = ascmearc_assets::files();
    files.insert("levels/patrol.toml", &level);
    // Dull of ear (Willpower 3): the goblin's steps are heard at every stage.
    let scenario =
        "name = \"Patrol\"\nstart_level = \"patrol\"\nseed = 7\nstats = { willpower = 3 }\n";
    files.insert("scenarios/patrol.toml", scenario);
    let content = GameContent::load(&files).expect("the patrol loads");
    let world = World::new(content.0, "patrol", None).expect("the patrol");
    Game::from_world(world, "patrol-1".into())
}

#[test]
fn a_patrol_behind_a_door_is_heard_as_core_tells_it_at_three_volumes() {
    // What is heard is what the perception snapshot says was heard (its kind, its volume, its
    // placed cell), never more; each volume plays its muffle class's rendering at its gain.
    let mut game = patrol(Some(8));
    let content = GAME.clone();
    let packed = Packed::of(&content.1);
    let settings = AudioSettings::default();
    let mix = content.1.mix();
    let mix_of_step = content.1.get("step").expect("the step").mix;
    let (mut known, mut count) = (Known::new(), 0);
    let mut lines = Vec::new();
    let mut volumes = std::collections::BTreeSet::new();
    for turn in 0..40 {
        game.apply(&Action::Wait);
        let view = game.world.perception();
        let viewer = view.viewer();
        let told: Vec<Perceived> = (view.sounds().iter())
            .map(|s| Perceived {
                at: 0.0,
                happening: (Happening::new(Trigger::Heard).word(Key::Heard, s.kind.name()))
                    .word(Key::Volume, s.volume.name()),
                place: Some((s.pos.x - viewer.x, s.pos.y - viewer.y)),
            })
            .collect();
        // Nothing of the goblin is seen: the turn's happenings are the lines it tells ("You
        // hear footsteps to the east") and what it heard.
        let seen = happenings(&game, &GAME.1, true, &mut known);
        let seen: Vec<Perceived> = (seen.into_iter())
            .filter(|s| s.happening.trigger != Trigger::Message)
            .collect();
        assert_eq!(seen, told, "turn {turn}");
        volumes.extend(view.sounds().iter().map(|s| s.volume));
        let asked = world::requests(&seen, &content.1, &packed, &settings, &mut count);
        for (heard, request) in seen.iter().zip(&asked) {
            let volume = Volume::ALL[heard.happening.fact(Key::Volume).expect("a volume") as usize];
            let class = mix.heard.of(volume);
            // The step at its volume's muffle class.
            let step = packed.number("step", 0, class.lowpass);
            assert_eq!(Some(request.play.buffer), step);
            let (dx, _) = heard.place.expect("a place");
            lines.push(format!(
                "turn {turn:>2}: footsteps {:<5} {dx:>3} cells  muffle {:?}  gain {:.3}  pan {}",
                volume.name(),
                class.lowpass,
                request.play.gain,
                request.play.pan
            ));
            // Its volume's gain, less up to the step's loudness jitter.
            let gain = request.play.gain;
            let jittered = linear(class.gain - mix_of_step.jitter_gain)..=linear(class.gain);
            assert!(jittered.contains(&gain), "{gain} in {jittered:?}");
        }
    }
    assert_eq!(volumes.len(), 3, "faint, clear, and loud: {volumes:?}");
    insta::assert_snapshot!(lines.join("\n"));
}

#[test]
fn a_seen_happening_is_placed_and_quieter_away_and_a_heard_one_is_its_volume() {
    // Lightning at 3 cells to the right and at 20 to the left, a pick-up (no place: in the
    // middle), and footsteps heard at each volume: each play's buffer, gain, and pan.
    let content = crate::test_support::GAME.clone();
    let lightning = content
        .effects()
        .iter()
        .position(|e| e.id == "lightning_bolt");
    let strike = (Happening::new(Trigger::Spell).id(Key::Effect, lightning.map(|i| i as u32)))
        .word(Key::Phase, "impact");
    let footsteps = |volume: &str| {
        (Happening::new(Trigger::Heard).word(Key::Heard, "footsteps")).word(Key::Volume, volume)
    };
    let placed = |at: f64, happening, place| Perceived {
        at,
        happening,
        place: Some(place),
    };
    let pickup =
        Happening::new(Trigger::Message).id(Key::Id, content.1.map().message("items.pick_up"));
    let seen = [
        placed(0.0, strike, (3, 0)),
        placed(1.0, strike, (-20, 4)),
        placed(2.0, pickup, (6, 0)),
        placed(3.0, footsteps("loud"), (2, -1)),
        placed(4.0, footsteps("clear"), (-5, 0)),
        placed(5.0, footsteps("faint"), (40, 0)),
    ];
    let mut lines = Vec::new();
    for (name, settings) in [
        ("stereo", AudioSettings::default()),
        (
            "mono",
            AudioSettings {
                speakers: crate::frontend::Speakers::Mono,
                ..AudioSettings::default()
            },
        ),
    ] {
        lines.push(format!("{name}:"));
        let requests = director(&content, &seen, &settings);
        for (request, (id, at)) in requests.iter().zip(heard(&content, &requests)) {
            let play = request.play;
            lines.push(format!(
                "  {id:<9} at {at:.1} s  buffer {:>2}  gain {:.3}  pan {:.2}  width {}",
                play.buffer, play.gain, play.pan, play.width
            ));
        }
    }
    insta::assert_snapshot!(lines.join("\n"));
}

#[test]
fn delay_per_cell_waits_for_each_cell_away_and_reduced_audio_ducks_nothing() {
    let map = include_str!("../../../../assets/data/sounds/map.toml").replace(
        "effect = \"lightning_bolt\"\nphase = \"impact\"\nsound = \"lightning\"",
        "effect = \"lightning_bolt\"\nphase = \"impact\"\nplay = [{ sound = \"lightning\" }, { sound = \"thunder_roll\", delay = 0.08, delay_per_cell = 0.02 }]",
    );
    let mut files: ContentFiles = ascmearc_assets::files();
    files.insert("data/sounds/map.toml", &map);
    let content = GameContent::load(&files).expect("loads");
    let lightning = content
        .effects()
        .iter()
        .position(|e| e.id == "lightning_bolt");
    let strike = (Happening::new(Trigger::Spell).id(Key::Effect, lightning.map(|i| i as u32)))
        .word(Key::Phase, "impact");
    let settings = AudioSettings::default();
    for (cells, place) in [(3, (3, -2)), (20, (-4, 20))] {
        let seen = [Perceived {
            at: 0.5,
            happening: strike,
            place: Some(place),
        }];
        let requests = director(&content, &seen, &settings);
        let got = heard(&content, &requests);
        assert_eq!(got[0], ("lightning".to_string(), 0.5));
        assert_eq!(got[1].0, "thunder_roll");
        let expected = 0.5 + 0.08 + 0.02 * f64::from(cells);
        assert!((got[1].1 - expected).abs() < 1e-9, "{cells}: {:?}", got[1]);
        // The lightning ducks the rest; with reduced audio nothing ducks.
        let duck = content.1.get("lightning").expect("a sound").mix.duck;
        assert_eq!(requests[0].play.duck, linear(-duck));
        assert!(requests[0].play.duck < 1.0);
    }
    let reduced = AudioSettings {
        reduced: true,
        ..settings
    };
    let seen = [Perceived {
        at: 0.0,
        happening: strike,
        place: Some((1, 0)),
    }];
    let requests = director(&content, &seen, &reduced);
    assert!(!requests.is_empty());
    assert!(requests.iter().all(|r| r.play.duck == 1.0));
}
