//! Hearing in the turn pipeline: who hears what, what the player perceives,
//! messages, and resting.

use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::noise::{Act, Heard, RECALL_TURNS, SoundKind, Volume};
use crate::replay::Replay;
use crate::test_support::{builtin, run};
use crate::world::*;

const TERRAIN: &str = r##"
[[terrain]]
id = "void"
form = "wall"
name = "rock"
glyph = " "
fg = "#000000"
walkable = false
transparent = false

[[terrain]]
id = "floor"
name = "floor"
glyph = "."
fg = "#808080"

[[terrain]]
id = "wall"
form = "wall"
name = "wall"
glyph = "#"
fg = "#a0a0a0"
walkable = false
transparent = false

[[terrain]]
id = "door_closed"
form = "wall"
name = "closed door"
glyph = "+"
fg = "#a06030"
walkable = false
transparent = false
opens_to = "door_open"
toggle_noise = 60
muffle = 30

[[terrain]]
id = "door_open"
ground = "floor"
name = "open door"
glyph = "'"
fg = "#a06030"
closes_to = "door_closed"
toggle_noise = 70
"##;

const CREATURES: &str = r##"
[[creature]]
id = "player"
name = "you"
glyph = "@"
fg = "#ffffff"
weight = 70000
footsteps = 50
ears = 1

[[creature]]
id = "rat"
name = "rat"
glyph = "r"
fg = "#806040"
weight = 4000
footsteps = 80
ears = 3

[[creature]]
id = "mole"
name = "mole"
glyph = "m"
fg = "#806040"
ears = 3
weight = 1000
"##;

const LEGEND: &str = r##"
[legend]
" " = "void"
"." = "floor"
"#" = "wall"
"+" = "door_closed"
"'" = "door_open"
"##;

// The player in a closet behind a closed door; a rat walks the hall outside, back and forth.
const CLOSET: &str = r##"
name = "Closet"
map = '''
##############################
#...........................r#
#############+################
            #@#
            ###
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"r" = { terrain = "floor", creature = "rat", route = "W26 E26" }
"##;

// A lit yard: a mole sits still, two rats walk side by side.
const YARD: &str = r##"
name = "Yard"
map = '''
###########
#@....m...#
#.........#
#..r......#
#..r......#
###########
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"m" = { terrain = "floor", creature = "mole" }
"r" = { terrain = "floor", creature = "rat", route = "E4 W4" }
"##;

fn files(creatures: &str) -> ContentFiles {
    let mut files = ContentFiles::default();
    files.replace_table("terrain", TERRAIN);
    files.insert("data/creatures.toml", creatures);
    files.insert("data/legend.toml", LEGEND);
    files.insert("levels/closet.toml", CLOSET);
    files.insert("levels/yard.toml", YARD);
    files.insert(
        "scenarios/closet.toml",
        "name = \"Closet\"\nstart_level = \"closet\"\n",
    );
    files.insert(
        "scenarios/yard.toml",
        "name = \"Yard\"\nstart_level = \"yard\"\n",
    );
    files
}

fn content() -> Arc<Content> {
    Arc::new(Content::load(&files(CREATURES)).expect("test content is valid"))
}

fn world(scenario: &str) -> World {
    World::new(content(), scenario, None).expect("world")
}

fn heard(world: &World, id: u32) -> &[Heard] {
    &world.state.actors[&ActorId(id)].heard
}

/// What actor `id` heard: the kind, the cell it placed it on, and how loud it was there.
fn heard_as(world: &World, id: u32) -> Vec<(SoundKind, Pos, u16)> {
    (heard(world, id).iter())
        .map(|h| (h.kind, h.at, h.loudness))
        .collect()
}

fn hearing_messages(world: &World) -> Vec<String> {
    world
        .messages()
        .iter()
        .filter(|m| m.text.contains(" hear "))
        .map(|m| m.text.clone())
        .collect()
}

/// Turns (after each of `turns` waits) on which the player perceived a sound.
fn audible_turns(world: &mut World, turns: u64) -> Vec<u64> {
    let mut audible = Vec::new();
    for _ in 0..turns {
        world.apply(&Action::Wait);
        if !world.perception().sounds().is_empty() {
            audible.push(world.turn());
        }
    }
    audible
}

/// Runs of audible turns no more than [`RECALL_TURNS`] apart: what one would call one sound.
fn stretches(audible: &[u64]) -> Vec<u64> {
    let mut starts = Vec::new();
    let mut last = None;
    for &turn in audible {
        if last.is_none_or(|l| turn - l > RECALL_TURNS) {
            starts.push(turn);
        }
        last = Some(turn);
    }
    starts
}

#[test]
fn creatures_hear_noises_until_they_act() {
    let mut w = world("yard");
    // The player's step at (2, 1) is 4 cells from the mole (#1): 50 - 40 = 10 there.
    w.make_noise(w.player_id(), Act::Step(Pos::new(2, 1)));
    assert_eq!(
        heard_as(&w, 1),
        [(SoundKind::Footsteps, Pos::new(2, 1), 10)]
    );
    // Without the hearing check's rules (this content has none) it is heard loud.
    assert_eq!(heard(&w, 1)[0].volume, Volume::Loud);
    // The maker does not hear itself.
    assert!(heard(&w, 0).is_empty());
    // As the mole acts (it only sits), what it heard is spent; the rats' steps after it are new.
    w.apply(&Action::Wait);
    assert!(heard(&w, 1).iter().all(|h| h.at != Pos::new(2, 1)));
}

#[test]
fn a_sound_is_heard_where_it_arrives_and_never_by_the_deaf() {
    let mut w = world("yard");
    // 50 loud at (1, 1): nothing left 5 cells off, where the mole sits.
    w.make_noise(w.player_id(), Act::Step(Pos::new(1, 1)));
    assert!(heard(&w, 1).is_empty(), "{:?}", heard(&w, 1));
    let deaf = CREATURES.replace(
        "fg = \"#806040\"\nears = 3\nweight = 1000",
        "fg = \"#806040\"\nweight = 1000",
    );
    let content = Arc::new(Content::load(&files(&deaf)).expect("content"));
    let mut w = World::new(content, "yard", None).expect("world");
    w.make_noise(w.player_id(), Act::Step(Pos::new(2, 1)));
    assert!(heard(&w, 1).is_empty(), "the mole is deaf");
}

#[test]
fn those_who_act_first_hear_the_steps_made_after_them_but_creatures_not_their_own_side_s() {
    let mut w = world("yard");
    w.apply(&Action::Wait);
    // Ids go by spawn order, row by row: #2 is the upper rat, #3 the lower. The player acted
    // first and heard both rats' steps after it (but sees them, so perceives none). The rats
    // and the mole, factionless, are hostile to no one: an awake creature pays no heed to the
    // calm sounds of those not hostile to it (#3272), so none of them kept a step.
    let (upper, lower) = (
        w.state.actors[&ActorId(2)].pos,
        w.state.actors[&ActorId(3)].pos,
    );
    assert_eq!((upper, lower), (Pos::new(4, 3), Pos::new(4, 4)));
    let player: Vec<(SoundKind, Pos)> = heard(&w, 0).iter().map(|h| (h.kind, h.at)).collect();
    assert_eq!(
        player,
        [(SoundKind::Footsteps, upper), (SoundKind::Footsteps, lower)]
    );
    for creature in [1, 2, 3] {
        assert!(heard(&w, creature).is_empty(), "#{creature}");
    }
    assert!(w.perception().sounds().is_empty(), "seen sources are seen");
}

#[test]
fn the_player_perceives_an_unseen_patrol_roughly_and_never_who() {
    let mut w = world("closet");
    let audible = audible_turns(&mut w, 60);
    assert!(!audible.is_empty(), "the rat passes the door");
    let mut w = world("closet");
    for _ in 0..audible[0] {
        w.apply(&Action::Wait);
    }
    let view = w.perception();
    let rat = w.state.actors[&ActorId(1)].pos;
    let [sound] = view.sounds() else {
        panic!("one sound: {:?}", view.sounds());
    };
    assert_eq!(sound.kind, SoundKind::Footsteps);
    assert!(sound.pos.chebyshev(rat) <= 2, "{} vs {rat}", sound.pos);
    assert!(!view.is_visible(sound.pos));
    assert_eq!(view.sound_at(sound.pos), Some(sound));
    // What the snapshot carries is the kind, a place, and a volume: no actor.
    let json = serde_json::to_value(sound).expect("serializes");
    let keys: Vec<_> = json
        .as_object()
        .expect("an object")
        .keys()
        .cloned()
        .collect();
    assert_eq!(keys, ["kind", "pos", "volume"]);
}

#[test]
fn a_deaf_player_hears_nothing() {
    let deaf = CREATURES.replacen("ears = 1\n", "", 1);
    let content = Arc::new(Content::load(&files(&deaf)).expect("content"));
    let mut w = World::new(content, "closet", None).expect("world");
    assert!(audible_turns(&mut w, 60).is_empty());
    assert!(hearing_messages(&w).is_empty());
}

#[test]
fn a_patrol_heard_turn_after_turn_is_said_once_per_pass() {
    let mut w = world("closet");
    let audible = audible_turns(&mut w, 200);
    let passes = stretches(&audible);
    let said = hearing_messages(&w);
    assert!(passes.len() >= 4, "{audible:?}");
    assert_eq!(said.len(), passes.len(), "{said:?} for {audible:?}");
    assert!(audible.len() >= 3 * said.len(), "not one message a turn");
    for text in &said {
        assert!(
            text.ends_with("to the north-east.")
                || text.ends_with("to the north-west.")
                || text.ends_with("to the north."),
            "{text}"
        );
    }
}

#[test]
fn footsteps_heard_are_said_but_do_not_stop_a_rest() {
    let mut rested = world("closet");
    rested.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    let said: Vec<_> = rested.messages().iter().map(|m| m.text.clone()).collect();
    // Footsteps are calm (`SoundKind::calm`, #1779): each pass is said, and the rest goes on.
    assert!(hearing_messages(&rested).len() >= 4, "{said:?}");
    assert_eq!(
        said.last().map(String::as_str),
        Some("You rest for 1 hour.")
    );
}

#[test]
fn hearing_is_part_of_the_state_and_replays_reproduce_it() {
    let actions = "wait wait wait wait wait wait wait wait wait wait wait wait wait wait \
                   rest:1h open:N close:N wait";
    let mut a = world("closet");
    let mut replay = Replay::new(&a);
    for action in parse_actions(actions).expect("actions") {
        a.apply(&action);
        replay.push(&action, &a);
    }
    assert!(!a.state.recent_sounds.is_empty());
    let played = replay.run(content()).expect("replay verifies");
    assert_eq!(played.state(), a.state());
    // A restored world perceives the same sounds and goes on identically.
    let mut b = World::from_state(content(), a.state().clone()).expect("restores");
    assert_eq!(b.perception().sounds(), a.perception().sounds());
    for _ in 0..30 {
        a.apply(&Action::Wait);
        b.apply(&Action::Wait);
    }
    assert_eq!(a.state(), b.state());
}

#[test]
fn doors_are_heard_by_creatures() {
    let mut w = world("closet");
    // The rat walks west along the hall; open the door while it is near.
    let audible = audible_turns(&mut w, 60);
    let mut w = world("closet");
    for _ in 1..audible[0] {
        w.apply(&Action::Wait);
    }
    w.make_noise(w.player_id(), Act::OpenDoor(Pos::new(13, 2)));
    let rat = &w.state.actors[&ActorId(1)];
    assert!(
        rat.heard
            .iter()
            .any(|h| h.kind == SoundKind::DoorOpened && h.source == Pos::new(13, 2)),
        "{:?}",
        rat.heard
    );
}

/// The showcase with the player put (`goto:`, no walk) before the patrol gallery's closed door
/// (43, 11), waited until the first turn they hear something: the kobold coming along the
/// gallery's north side, behind the door.
fn before_the_gallery_door() -> World {
    let content = builtin();
    let mut w = World::new(content, "showcase", None).expect("world");
    run(&mut w, "goto:43,10");
    assert_eq!(w.player_pos(), Pos::new(43, 10));
    let first = audible_turns(&mut w.clone(), 70)[0];
    while w.turn() < first {
        w.apply(&Action::Wait);
    }
    w
}

#[test]
fn the_hub_s_gallery_patrol_is_heard_through_its_door_as_footsteps_to_the_south() {
    let w = before_the_gallery_door();
    let said = hearing_messages(&w);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("footsteps to the south"), "{said:?}");
}

#[test]
fn the_hub_s_gallery_patrol_is_placed_beyond_its_door() {
    let w = before_the_gallery_door();
    let view = w.perception();
    assert!(!view.sounds().is_empty());
    assert!(
        view.sounds().iter().all(|s| s.pos.y >= 12),
        "beyond the door"
    );
}
