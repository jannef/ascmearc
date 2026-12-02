//! A shown turn as the sound hears it (`turn.rs`): what is not seen is not heard, the moments
//! are the presentation's, and the director's burst rules (`world.rs`).

use super::turn::{Known, Perceived, happenings};
use super::*;
use crate::ui::moments;
use ascmearc_core::combat::Strike;
use ascmearc_core::content::ContentFiles;
use ascmearc_core::content::ObjectId;
use ascmearc_core::content::sound::{Happening, Key, Trigger};
use ascmearc_core::world::ActorId;
use ascmearc_core::{Action, AttackKind, Dir, Event, MissileEnd, Pos, SpellShape, World};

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
fn content() -> Arc<Content> {
    let mut files: ContentFiles = ascmearc_assets::files();
    files.insert("levels/two_rooms.toml", LEVEL);
    let scenario = "name = \"Two rooms\"\nstart_level = \"two_rooms\"\nseed = 7\n";
    files.insert("scenarios/two_rooms.toml", scenario);
    Arc::new(Content::load(&files).expect("the two rooms load"))
}

fn game() -> Game {
    let world = World::new(content(), "two_rooms", None).expect("the two rooms");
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
    let unseen = happenings(&game, true, &mut known);
    assert!(unseen.is_empty(), "{unseen:?}");
    assert!(known.len() == 1, "only the player is known: {known:?}");
    // Up to the door and open it: a door opens, and the rat is seen.
    game.apply(&Action::Move(Dir::SE));
    game.apply(&Action::Move(Dir::E));
    game.apply(&Action::Open(Dir::E));
    let opened = happenings(&game, true, &mut known);
    let door = Happening::new(Trigger::Door).word(Key::DoorAct, "open");
    let door_terrain = game
        .world
        .content()
        .terrain_id("door_open")
        .map(|t| u32::from(t.0));
    assert_eq!(opened[0].happening, door.id(Key::Terrain, door_terrain));
    // Its steps from now on are heard, as another's, with the rat's type.
    let rat = game
        .world
        .content()
        .creature_id("rat")
        .map(|c| u32::from(c.0));
    let mut heard = Vec::new();
    for _ in 0..4 {
        game.apply(&Action::Wait);
        heard.extend(happenings(&game, true, &mut known));
    }
    let step = heard.iter().find(|s| s.happening.trigger == Trigger::Step);
    let step = step.expect("the rat's step is heard").happening;
    assert_eq!(step.fact(Key::Who), Some(1), "other");
    assert_eq!(step.fact(Key::Creature), rat);
    // The player's own step: `player`, on the floor.
    game.apply(&Action::Move(Dir::W));
    let own = happenings(&game, true, &mut known);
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
    let seen = happenings(&game, true, &mut Known::new());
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
    let still = happenings(&game, false, &mut Known::new());
    assert!(still.iter().all(|s| s.at == 0.0), "{still:?}");
    assert_eq!(triggers(&still), triggers(&seen));
}

/// A happening `trigger` at `at` seconds.
fn at(at: f64, happening: Happening) -> Perceived {
    Perceived { at, happening }
}

/// The sound of each request, with its moment.
fn heard(content: &Content, requests: &[ui::Request]) -> Vec<(String, f64)> {
    let packed = Packed::of(content);
    let sounds = content.sounds().all();
    (requests.iter())
        .map(|r| {
            let sound = sounds
                .iter()
                .find(|s| packed.index(&s.id) == Some(r.play.group));
            (sound.expect("a sound").id.clone(), r.delay)
        })
        .collect()
}

fn director(content: &Content, seen: &[Perceived], settings: &AudioSettings) -> Vec<ui::Request> {
    world::requests(seen, content, &Packed::of(content), settings, &mut 0)
}

#[test]
fn the_director_merges_one_sound_and_staggers_the_others() {
    let content = ascmearc_assets::content().expect("the built-in content");
    let settings = AudioSettings::default();
    let step = |who| Happening::new(Trigger::Step).word(Key::Who, who);
    let strike =
        |word| (Happening::new(Trigger::Attack).word(Key::Kind, "melee")).word(Key::Strike, word);
    let stagger = content.sounds().mix().turn.stagger;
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
    assert_eq!(requests[0].play.gain, 1.0, "the loudest step");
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
fn the_turns_cap_keeps_the_highest_priorities_and_reduced_audio_the_loudest_kinds() {
    let content = ascmearc_assets::content().expect("the built-in content");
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
    let capped = Content::load(&files).expect("loads");
    let kept = heard(
        &capped,
        &director(&capped, &seen, &AudioSettings::default()),
    );
    let ids: Vec<&str> = kept.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["hit", "descend"]);
}

#[test]
fn a_shown_turn_plays_through_the_schedule_and_the_next_turn_completes_it() {
    let content = ascmearc_assets::content().expect("the built-in content");
    let content = Arc::new(content);
    let settings = AudioSettings::default();
    let mut sound = Sound::new(false);
    sound.event(&InputEvent::AudioOpened { rate: 48000 });
    assert!(
        sound
            .frame(&settings, &content, &[], 0.02, false)
            .sounds
            .is_some()
    );
    let world = World::new(content.clone(), "arena", None).expect("the arena");
    let mut run = crate::client::watch::Tracked::new(Game::from_world(world, "arena-1".into()));
    // A turn with a blow at 0 and one 0.1 s on (as the presentation would place two).
    let strike = hit(AttackKind::Thrown, 3);
    run.last_outcome.events = vec![hit(AttackKind::Spell, 1), strike];
    run.applied += 1;
    sound.turn(Some(&run), false);
    let first = sound.frame(&settings, &content, &[], 0.02, false);
    // Both hits fall on the turn's start without motion: one play.
    assert_eq!(first.plays.len(), 1, "{:?}", first.plays);
    // The same turn is not heard twice.
    sound.turn(Some(&run), false);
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
    let delayed = Arc::new(Content::load(&files).expect("loads"));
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
    sound.turn(Some(&run), false);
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
    sound.turn(Some(&run), false);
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
    let content = Arc::new(Content::load(&files).expect("the two rooms load"));
    let world = World::new(content, "two_rooms", None).expect("the two rooms");
    Game::from_world(world, "two-rooms-1".into())
}

#[test]
fn a_creature_the_player_cannot_perceive_changes_no_play() {
    // The same turns with the rat walking behind the closed door and without it: the same
    // happenings (every fact of them, also those no rule of today's map reads, such as a
    // `creature`), and so the same plays.
    let settings = AudioSettings::default();
    let plays = |rat: bool| {
        let mut game = rooms(rat);
        let content = game.world.content().clone();
        let packed = Packed::of(&content);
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
            let seen = happenings(&game, true, &mut known);
            let asked = world::requests(&seen, &content, &packed, &settings, &mut count);
            all.push(asked.iter().map(|r| (r.play, r.delay)).collect::<Vec<_>>());
            perceived.push(seen);
        }
        (perceived, all)
    };
    let (with, without) = (plays(true), plays(false));
    assert!(
        with.1.iter().any(|turn| !turn.is_empty()),
        "the player's steps are heard"
    );
    assert_eq!(with.0, without.0, "the happenings");
    assert_eq!(with.1, without.1, "the plays");
}

#[test]
fn the_director_over_the_arenas_brawl() {
    // A scripted stretch of the arena (the kobolds and the rats fight in the lit pit while the
    // player walks): each turn's plays, as the director asks for them.
    let content = Arc::new(ascmearc_assets::content().expect("the built-in content"));
    let world = World::new(content.clone(), "arena", None).expect("the arena");
    let mut game = Game::from_world(world, "pip-1".into());
    let packed = Packed::of(&content);
    let settings = AudioSettings::default();
    let (mut known, mut count) = (Known::new(), 0);
    let mut lines = Vec::new();
    for turn in 0..12 {
        game.apply(&Action::Wait);
        let seen = happenings(&game, true, &mut known);
        let asked = world::requests(&seen, &content, &packed, &settings, &mut count);
        lines.push(format!("turn {turn}: {} happenings", seen.len()));
        for (request, (id, at)) in asked.iter().zip(heard(&content, &asked)) {
            let play = request.play;
            lines.push(format!(
                "  {id:<8} at {at:.3} s  gain {:.3}  pan {}  width {}  bus {}",
                play.gain, play.pan, play.width, play.bus
            ));
        }
    }
    insta::assert_snapshot!(lines.join("\n"));
}
