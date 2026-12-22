use super::*;
use crate::content::ContentFiles;
use crate::test_support::scene;
use crate::world::ActorKind;
use std::sync::{Arc, LazyLock};

// A pane of glass: no built-in terrain has `blocks_sound`, a mod's may.
const GLASS: &str = r##"
[[terrain]]
id = "noise_glass"
form = "wall"
name = "glass pane"
glyph = "!"
fg = "#ffb860"
walkable = false
blocks_sound = true
"##;

// The walker's steps of 50; the mouse makes none and is deaf.
const CREATURES: &str = r##"
[[creature]]
id = "noise_walker"
name = "walker"
glyph = "w"
fg = "#ffffff"
weight = 70000
footsteps = 50
ears = 1

[[creature]]
id = "noise_mouse"
name = "mouse"
glyph = "m"
fg = "#806040"
weight = 1000
"##;

/// The built-in content with `glass` and the creatures above.
fn files(glass: &str) -> ContentFiles {
    (scene("").file("data/terrain/zz_noise.toml", glass))
        .file("data/creatures/zz_noise.toml", CREATURES)
        .files()
}

/// Content with one level `t` drawn by `map` (rows of the built-in legend, `!` glass; it needs
/// no `@`).
fn content(map: &str) -> Arc<Content> {
    let level = format!("name = \"T\"\nmap = '''\n{map}'''\n[legend]\n\"!\" = \"noise_glass\"\n");
    (scene("").file("data/terrain/zz_noise.toml", GLASS))
        .file("data/creatures/zz_noise.toml", CREATURES)
        .file("levels/t.toml", &level)
        .content()
}

fn level(content: &Content) -> LevelState {
    let template = content.level("t").expect("level t");
    LevelState::from_template(template, content, ("", crate::time::GameTime::EPOCH))
}

/// Loudness at `to` of a noise of `loudness` made at `from` on `map`.
fn heard_at(map: &str, from: (i32, i32), loudness: u16, to: (i32, i32)) -> u16 {
    let content = content(map);
    let level = level(&content);
    let field = propagate(&level, &content, Pos::new(from.0, from.1), loudness, 1);
    field.at(Pos::new(to.0, to.1))
}

fn actor(content: &Content, creature: &str) -> Actor {
    let mut actor = Actor {
        id: ActorId(1),
        key: "test".into(),
        kind: ActorKind::Creature,
        level: "t".into(),
        pos: Pos::new(1, 1),
        patrol: None,
        energy: 0,
        heard: Vec::new(),
        mind: Default::default(),
        noticed: Default::default(),
        waited: false,
        hp: 10,
        regen: 0,
        mana: 0,
        mana_regen: 0,
        weapon_skills: Default::default(),
        spells: Default::default(),
        stance: Default::default(),
        frozen_at: None,
        rare: crate::world::Rare {
            resources: Default::default(),
            diseases: Default::default(),
            drained: Default::default(),
            faction_override: None,
            wronged_from: None,
            summoner: None,
            split_from: None,
            risen: None,
            alignment: None,
            alignment_override: None,
            faith: None,
            npc: None,
            talk: Default::default(),
            home: None,
            rage_sleeps: None,
            tallies: Default::default(),
            planted: None,
            gathered: None,
            truce: None,
            shield: None,
            streak: None,
            free_blows: Default::default(),
            boons: Vec::new(),
            stat_marks: Default::default(),
            inputs: crate::world::Locked::new(crate::world::RareInputs {
                underneath: None,
                damage: Default::default(),
                ally: None,
                satiation: None,
                talents: Default::default(),
            }),
        }
        .boxed(),
        inputs: crate::world::Locked::new(crate::world::Inputs {
            creature: content.creature_id(creature).expect("creature"),
            inventory: Default::default(),
            stats: Default::default(),
            hp_base: 0,
            mana_base: 0,
            skills: Default::default(),
            effects: Default::default(),
            grade: 0,
        }),
        derived: Default::default(),
    };
    actor.rebuild(content);
    actor
}

const ROOM: &str = "#########\n#.......#\n#.......#\n#########\n";

#[test]
fn loudness_falls_with_path_distance() {
    let at = |x, y| heard_at(ROOM, (1, 1), 50, (x, y));
    assert_eq!(at(1, 1), 50);
    assert_eq!(at(2, 1), 40);
    assert_eq!(at(2, 2), 36, "a diagonal step loses 14");
    assert_eq!(at(3, 2), 26);
    assert_eq!(at(5, 1), 10);
    assert_eq!(at(6, 1), 0, "out of earshot");
    assert_eq!(at(0, 1), 0, "walls take no sound");
}

#[test]
fn sound_goes_around_corners_but_not_through_walls() {
    // A wall between a and b: the sound walks around it (two diagonals and two steps, 48).
    let map = "#######\n#.#...#\n#.#.#.#\n#.....#\n#######\n";
    assert_eq!(heard_at(map, (1, 1), 60, (3, 1)), 12);
    // Sealed off: nothing at all.
    let sealed = "#######\n#.#...#\n#.#####\n#.....#\n#######\n";
    assert_eq!(heard_at(sealed, (1, 1), 200, (3, 1)), 0);
}

#[test]
fn closed_doors_muffle_and_open_doors_do_not() {
    let closed = "#######\n#..+..#\n#######\n";
    let open = "#######\n#..'..#\n#######\n";
    assert_eq!(
        heard_at(closed, (1, 1), 80, (5, 1)),
        10,
        "4 steps and 30 for the door"
    );
    assert_eq!(heard_at(open, (1, 1), 80, (5, 1)), 40);
    // A door's own noise is made on it, so it carries both ways unmuffled.
    assert_eq!(heard_at(closed, (3, 1), 60, (1, 1)), 40);
    assert_eq!(heard_at(closed, (3, 1), 60, (5, 1)), 40);
}

#[test]
fn blocks_sound_stops_sound_where_sight_passes() {
    // Two rooms whose wall has a pane of glass in it (no built-in terrain, a mod's): it
    // lets light through, never sound.
    let glass = "#######\n#..!..#\n#######\n";
    let wall = "#######\n#..#..#\n#######\n";
    assert_eq!(heard_at(glass, (1, 1), 200, (5, 1)), 0);
    assert_eq!(heard_at(wall, (1, 1), 200, (5, 1)), 0);
    // Nor does it let sound past its corner: a diagonal step beside it needs the other cell open.
    let corner = "####\n#.!#\n#!.#\n####\n";
    assert_eq!(heard_at(corner, (1, 1), 200, (2, 2)), 0);
    let content = content(glass);
    let def = content.terrain(content.terrain_id("noise_glass").expect("a pane"));
    assert!(def.transparent && def.muffle.is_none());
}

#[test]
fn blocks_sound_and_a_muffle_do_not_go_together() {
    let glass = GLASS.replace("blocks_sound = true", "blocks_sound = true\nmuffle = 30");
    let err = Content::load(&files(&glass)).unwrap_err().to_string();
    assert!(err.contains("`blocks_sound` and `muffle`"), "{err}");
}

#[test]
fn sound_never_squeezes_past_a_closed_door_corner() {
    // From (1,1) to (2,2) the diagonal runs between two closed doors: it must go through one.
    let map = "####\n#.+#\n#+.#\n####\n";
    assert_eq!(heard_at(map, (1, 1), 60, (2, 2)), 10);
    let open = "####\n#.'#\n#'.#\n####\n";
    assert_eq!(heard_at(open, (1, 1), 60, (2, 2)), 46);
}

#[test]
fn the_search_stops_at_the_floor() {
    let content = content(ROOM);
    let level = level(&content);
    let field = propagate(&level, &content, Pos::new(1, 1), 50, 25);
    assert_eq!(field.at(Pos::new(3, 1)), 30);
    assert_eq!(field.at(Pos::new(4, 1)), 0, "20 is below the floor");
}

#[test]
fn an_action_s_noise_comes_from_the_actor_and_the_terrain() {
    let content = content("#######\n#.~+'.#\n#######\n");
    let level = level(&content);
    let player = actor(&content, "noise_walker");
    let unburdened = Burden::Unburdened;
    let step = |x| {
        noise(
            &content,
            &level,
            &player,
            unburdened,
            Act::Step(Pos::new(x, 1)),
        )
    };
    let footsteps = step(1).expect("footsteps");
    assert_eq!(
        (footsteps.kind, footsteps.loudness, footsteps.maker),
        (SoundKind::Footsteps, 50, Some(ActorId(1)))
    );
    assert_eq!(step(2).map(|n| n.loudness), Some(100), "water splashes");
    // A load makes steps louder: ×1.25 burdened, ×1.5 strained; doors and
    // attacks sound the same.
    let loaded = |burden, x| {
        noise(&content, &level, &player, burden, Act::Step(Pos::new(x, 1))).map(|n| n.loudness)
    };
    assert_eq!(
        loaded(Burden::Burdened, 1),
        Some(62),
        "50 × 1.25, rounded down"
    );
    assert_eq!(loaded(Burden::Strained, 1), Some(75));
    assert_eq!(
        loaded(Burden::Burdened, 2),
        Some(125),
        "water: 200 % of 62.5"
    );
    assert_eq!(loaded(Burden::Strained, 2), Some(150));
    let door = |act| {
        let strained = noise(&content, &level, &player, Burden::Strained, act);
        assert_eq!(strained, noise(&content, &level, &player, unburdened, act));
        strained.map(|n| (n.kind, n.loudness))
    };
    assert_eq!(
        door(Act::OpenDoor(Pos::new(3, 1))),
        Some((SoundKind::DoorOpened, 60))
    );
    assert_eq!(
        door(Act::CloseDoor(Pos::new(4, 1))),
        Some((SoundKind::DoorClosed, 70))
    );
    // A creature without footsteps moves silently.
    let mouse = actor(&content, "noise_mouse");
    assert_eq!(
        noise(
            &content,
            &level,
            &mouse,
            Burden::Strained,
            Act::Step(Pos::new(1, 1))
        ),
        None
    );
}

#[test]
fn noise_fields_are_validated() {
    let with = |glass: &str| {
        Content::load(&files(glass))
            .map(|_| ())
            .map_err(|e| e.message)
    };
    assert_eq!(with(GLASS), Ok(()));
    let err = with(&GLASS.replace("blocks_sound = true", "toggle_noise = 5")).unwrap_err();
    assert!(
        err.contains("only doors and shut chests have a `toggle_noise`"),
        "{err}"
    );
}

#[test]
fn solid_terrain_blocks_sound_unless_it_muffles() {
    let content = content(ROOM);
    let muffle = |id: &str| {
        content
            .terrain(content.terrain_id(id).expect("terrain"))
            .muffle
    };
    assert_eq!(muffle("wall"), None);
    assert_eq!(muffle("void"), None);
    assert_eq!(muffle("door_closed"), Some(30));
    assert_eq!(muffle("door_open"), Some(0));
    assert_eq!(muffle("water"), Some(0));
}

#[test]
fn a_stage_s_cells_are_the_source_and_its_neighbours_that_pass_sound() {
    let content = content("###########\n#.........#\n#.........#\n#.........#\n###########\n");
    let level = level(&content);
    let at = Pos::new(5, 2);
    assert_eq!(guess_cells(&level, &content, at, Volume::Loud), [at]);
    let clear = guess_cells(&level, &content, at, Volume::Clear);
    assert_eq!(clear.len(), 5, "the plus: {clear:?}");
    assert!(clear.iter().all(|p| p.x == at.x || p.y == at.y));
    let faint = guess_cells(&level, &content, at, Volume::Faint);
    assert_eq!(faint.len(), 9, "the 3×3: {faint:?}");
    assert!(faint.iter().all(|p| p.chebyshev(at) <= 1));
    // Never a wall, nor a closed door's cell.
    let content = self::content("#######\n#..+..#\n#######\n");
    let level = self::level(&content);
    let faint = guess_cells(&level, &content, Pos::new(2, 1), Volume::Faint);
    assert_eq!(faint, [Pos::new(2, 1), Pos::new(1, 1)]);
}

#[test]
fn stages_are_named_and_ordered() {
    assert!(Volume::Faint < Volume::Clear && Volume::Clear < Volume::Loud);
    let names = Volume::ALL.map(|v| Volume::from_name(v.name()));
    assert_eq!(names, Volume::ALL.map(Some));
    assert_eq!(Volume::from_name("roaring"), None);
}

#[test]
fn a_sound_moving_along_is_news_once() {
    let sound = |x, kind| PerceivedSound {
        kind,
        pos: Pos::new(x, 0),
        volume: Volume::Clear,
    };
    let mut recent = Vec::new();
    // Footsteps along a corridor, a cell a turn and placed up to 2 off either way.
    let mut news = 0;
    for turn in 0..20u64 {
        let jitter = if turn % 2 == 0 { 2 } else { -2 };
        let heard = [sound(turn as i32 + jitter, SoundKind::Footsteps)];
        news += super::news(&mut recent, &heard, turn).len();
    }
    assert_eq!(news, 1, "a patrol heard turn after turn is news once");
    // A door far from the footsteps is news; the same footsteps after a long silence again.
    let door = [sound(19, SoundKind::DoorOpened)];
    assert_eq!(super::news(&mut recent, &door, 20).len(), 1);
    let back = [sound(25, SoundKind::Footsteps)];
    assert_eq!(
        super::news(&mut recent, &back, 20 + RECALL_TURNS + 1).len(),
        1
    );
    assert!(recent.len() <= 2, "old sounds are forgotten: {recent:?}");
    // Two places far apart on one turn are two pieces of news.
    let mut recent = Vec::new();
    let two = [
        sound(0, SoundKind::Footsteps),
        sound(20, SoundKind::Footsteps),
    ];
    assert_eq!(super::news(&mut recent, &two, 0).len(), 2);
    assert!(
        super::news(&mut recent, &two, 0).is_empty(),
        "same turn again"
    );
}

#[test]
fn messages_name_the_rough_direction() {
    let sound = |x, y, volume| PerceivedSound {
        kind: SoundKind::Footsteps,
        pos: Pos::new(x, y),
        volume,
    };
    let viewer = Pos::new(10, 10);
    let content = crate::test_support::builtin();
    let said = |s: PerceivedSound| crate::test_support::english_of(&content, &s.message(viewer));
    assert_eq!(
        said(sound(14, 6, Volume::Clear)),
        "You hear footsteps to the north-east."
    );
    assert_eq!(
        said(sound(10, 15, Volume::Faint)),
        "You faintly hear footsteps to the south."
    );
    let door = PerceivedSound {
        kind: SoundKind::DoorClosed,
        ..sound(3, 10, Volume::Loud)
    };
    assert_eq!(said(door), "You hear a door close to the west.");
    assert_eq!(
        said(PerceivedSound {
            pos: viewer,
            ..door
        }),
        "You hear a door close."
    );
}

mod props {
    use super::*;
    use proptest::prelude::*;

    static OPEN: LazyLock<Arc<Content>> = LazyLock::new(|| {
        let (wall, open) = ("#".repeat(12), format!("#{}#\n", ".".repeat(10)));
        content(&format!("{wall}\n{}{wall}\n", open.repeat(10)))
    });

    /// A 10×10 level: a wall where `walls` says so, a door where `doors` does, else floor; walled in.
    fn drawn(walls: &[bool], doors: &[bool]) -> LevelState {
        let id = |id| OPEN.terrain_id(id).expect("a terrain");
        let (wall, door) = (id("wall"), id("door_closed"));
        let mut template = OPEN.level("t").expect("level t").clone();
        for (i, p) in (0..10)
            .flat_map(|y| (0..10).map(move |x| Pos::new(x + 1, y + 1)))
            .enumerate()
        {
            if walls[i] || doors[i] {
                template.terrain[p] = if walls[i] { wall } else { door };
            }
        }
        LevelState::from_template(&template, &OPEN, ("", crate::time::GameTime::EPOCH))
    }

    fn cells() -> impl Strategy<Value = Vec<bool>> {
        prop::collection::vec(prop::bool::weighted(0.25), 100)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn hearing_is_symmetric_between_open_cells(
            walls in cells(), doors in cells(),
            ax in 1i32..11, ay in 1i32..11, bx in 1i32..11, by in 1i32..11,
            loudness in 1u16..200,
        ) {
            let level = drawn(&walls, &doors);
            let (a, b) = (Pos::new(ax, ay), Pos::new(bx, by));
            prop_assume!(muffle(&level, &OPEN, a) == Some(0));
            prop_assume!(muffle(&level, &OPEN, b) == Some(0));
            let ab = propagate(&level, &OPEN, a, loudness, 1).at(b);
            let ba = propagate(&level, &OPEN, b, loudness, 1).at(a);
            prop_assert_eq!(ab, ba);
        }

        #[test]
        fn a_search_for_some_cells_finds_them_as_loud_as_the_whole_field(
            walls in cells(), doors in cells(),
            ox in 1i32..11, oy in 1i32..11, loudness in 1u16..200,
            targets in prop::collection::vec((0i32..12, 0i32..12), 0..6),
        ) {
            let level = drawn(&walls, &doors);
            let origin = Pos::new(ox, oy);
            let targets: Vec<Pos> = targets.into_iter().map(|(x, y)| Pos::new(x, y)).collect();
            let whole = propagate(&level, &OPEN, origin, loudness, 1);
            let some = propagate_to(&level, &OPEN, origin, loudness, &targets);
            for &p in &targets {
                prop_assert_eq!(some.at(p), whole.at(p), "at {}", p);
            }
        }

        #[test]
        fn sound_never_leaves_a_walled_ring(
            walls in cells(), ox in 3i32..9, oy in 3i32..9, loudness in 1u16..300,
        ) {
            let mut walls = walls;
            let origin = Pos::new(ox, oy);
            for y in 0..10 {
                for x in 0..10 {
                    let d = Pos::new(x + 1, y + 1).chebyshev(origin);
                    let i = (y * 10 + x) as usize;
                    if d == 2 { walls[i] = true; }
                    if d < 2 { walls[i] = false; }
                }
            }
            let level = drawn(&walls, &[false; 100]);
            let field = propagate(&level, &OPEN, origin, loudness, 1);
            for y in 0..12 {
                for x in 0..12 {
                    let p = Pos::new(x, y);
                    if p.chebyshev(origin) > 1 {
                        prop_assert_eq!(field.at(p), 0, "heard at {} through the ring", p);
                    }
                }
            }
        }
    }
}

#[test]
fn creature_ids_in_test_content() {
    let content = content(ROOM);
    let mouse = content.creature_id("noise_mouse");
    assert!(mouse.is_some());
    assert_eq!(content.creature(mouse.expect("a mouse")).ears, None, "deaf");
}

#[test]
fn the_player_perceives_a_sound_on_its_guessed_cell_at_its_stage() {
    let heard = [Heard {
        kind: SoundKind::Footsteps,
        at: Pos::new(4, 2),
        source: Pos::new(5, 2),
        loudness: 11,
        volume: Volume::Faint,
        seen: false,
    }];
    let sounds = perceive(&heard, |_| true);
    assert_eq!(sounds.len(), 1);
    assert_eq!(
        (sounds[0].pos, sounds[0].volume),
        (Pos::new(4, 2), Volume::Faint)
    );
    // Whether the player sees the source decides, not the guessed cell.
    assert!(perceive(&heard, |p| p != Pos::new(5, 2)).is_empty());
    assert_eq!(perceive(&heard, |p| p != Pos::new(4, 2)).len(), 1);
}

#[test]
fn a_quick_walker_s_steps_in_one_turn_are_one_sound() {
    let step = |x, y| Heard {
        kind: SoundKind::Footsteps,
        at: Pos::new(x, y),
        source: Pos::new(x, y),
        loudness: 40,
        volume: Volume::Loud,
        seen: false,
    };
    // Two steps a cell apart, then a door and footsteps far off.
    let heard = [
        step(2, 1),
        step(3, 1),
        Heard {
            kind: SoundKind::DoorOpened,
            ..step(3, 2)
        },
        step(7, 2),
    ];
    let sounds = perceive(&heard, |_| true);
    let kinds: Vec<_> = sounds.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [
            SoundKind::Footsteps,
            SoundKind::DoorOpened,
            SoundKind::Footsteps
        ]
    );
    assert_eq!(sounds[0].pos, Pos::new(3, 1), "the later step");
    // Sources the player sees are not perceived at all.
    let unseen = perceive(&heard, |p| p.x > 5);
    assert_eq!(unseen.len(), 1);
}
