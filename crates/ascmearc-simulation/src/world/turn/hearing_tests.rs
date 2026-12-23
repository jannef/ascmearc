//! Hearing in the turn pipeline: who hears what, what the player perceives,
//! messages, and resting.

use crate::noise::{Act, Heard, RECALL_TURNS, SoundKind, Volume};
use crate::test_support::{Scene, replays_and_saves, scene};
use crate::world::*;

const CREATURES: &str = r##"
[[creature]]
id = "hearing_rat"
name = "rat"
glyph = "r"
fg = "#806040"
weight = 4000
footsteps = 80
ears = 3

[[creature]]
id = "hearing_mole"
name = "mole"
glyph = "m"
fg = "#806040"
ears = 3
weight = 1000
"##;

/// The player in a closet behind a closed door; a rat walks the hall outside, back and forth.
fn closet() -> Scene {
    scene(
        "
##############################
#...........................r#
#############+################
            #@#
            ###",
    )
    .legend('r', "creature = \"hearing_rat\", route = \"W26 E26\"")
}

/// A lit yard: a mole sits still, two rats walk side by side.
fn yard() -> Scene {
    scene(
        "
###########
#@....m...#
#.........#
#..r......#
#..r......#
###########",
    )
    .legend('m', "creature = \"hearing_mole\"")
    .legend('r', "creature = \"hearing_rat\", route = \"E4 W4\"")
}

/// The levels above as scenarios `hearing_closet` and `hearing_yard` on `creatures`, the player's
/// steps 50 loud (and their ears `ears`, a line of the player's type).
fn grounds_of(creatures: &str, ears: &str) -> Scene {
    let player = "fg = \"#f4f4f4\"\nspeed = 1000\ntraits = [\"breathing\", \"sapient\"]\n";
    (scene("").file("data/creatures/hearing.toml", creatures))
        .edit(
            "creatures",
            &format!("{player}footsteps = 60\nears = 1\n"),
            &format!("{player}footsteps = 50\n{ears}"),
        )
        .also("hearing_closet", closet())
        .also("hearing_yard", yard())
        .file(
            "scenarios/hearing_closet.toml",
            "name = \"Closet\"\nstart_level = \"hearing_closet\"\n",
        )
        .file(
            "scenarios/hearing_yard.toml",
            "name = \"Yard\"\nstart_level = \"hearing_yard\"\n",
        )
        .without_noticing()
        .without_stat_training()
        .without_hunger()
}

/// The start of scenario `hearing_<name>` of [`grounds_of`] the fixture creatures.
fn world_at(name: &str) -> World {
    grounds_of(CREATURES, "ears = 1\n").world_of(&format!("hearing_{name}"))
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
    let mut w = world_at("yard");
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
    let mut w = world_at("yard");
    // 50 loud at (1, 1): nothing left 5 cells off, where the mole sits.
    w.make_noise(w.player_id(), Act::Step(Pos::new(1, 1)));
    assert!(heard(&w, 1).is_empty(), "{:?}", heard(&w, 1));
    let deaf = CREATURES.replace(
        "fg = \"#806040\"\nears = 3\nweight = 1000",
        "fg = \"#806040\"\nweight = 1000",
    );
    let mut w = grounds_of(&deaf, "ears = 1\n").world_of("hearing_yard");
    w.make_noise(w.player_id(), Act::Step(Pos::new(2, 1)));
    assert!(heard(&w, 1).is_empty(), "the mole is deaf");
}

#[test]
fn those_who_act_first_hear_the_steps_made_after_them_but_creatures_not_their_own_side_s() {
    let mut w = world_at("yard");
    w.apply(&Action::Wait);
    // Ids go by spawn order, row by row: #2 is the upper rat, #3 the lower. The player acted
    // first and heard both rats' steps after it (but sees them, so perceives none). The rats
    // and the mole, factionless, are hostile to no one: an awake creature pays no heed to the
    // calm sounds of those not hostile to it, so none of them kept a step.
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

/// The closet, the rat put at `x` of the hall outside, walking west.
fn rat_outside(x: i32) -> World {
    let mut w = world_at("closet");
    w.state.actors.set_pos(ActorId(1), Pos::new(x, 1));
    w
}

#[test]
fn the_player_perceives_an_unseen_patrol_roughly_and_never_who() {
    // A step just outside the door.
    let mut w = rat_outside(14);
    w.apply(&Action::Wait);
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
    let keys: Vec<_> = json.as_object().expect("an object").keys().collect();
    assert_eq!(keys, ["kind", "pos", "volume"]);
}

#[test]
fn a_deaf_player_hears_nothing() {
    let mut w = grounds_of(CREATURES, "").world_of("hearing_closet");
    assert!(audible_turns(&mut w, 60).is_empty());
    assert!(hearing_messages(&w).is_empty());
}

#[test]
fn a_patrol_heard_turn_after_turn_is_said_once_per_pass() {
    // From its end of the hall past the door, to the other end, and past again.
    let mut w = world_at("closet");
    let audible = audible_turns(&mut w, 52);
    let passes = stretches(&audible);
    let said = hearing_messages(&w);
    assert_eq!(passes.len(), 2, "{audible:?}");
    assert_eq!(said.len(), passes.len(), "{said:?} for {audible:?}");
    assert!(audible.len() >= 3 * said.len(), "not one message a turn");
    for text in &said {
        let ways = ["north-east", "north-west", "north"];
        let told = ways.iter().any(|w| text.ends_with(&format!("to the {w}.")));
        assert!(told, "{text}");
    }
}

#[test]
fn footsteps_heard_are_said_but_do_not_stop_a_rest() {
    let mut rested = world_at("closet");
    rested.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    let said: Vec<_> = rested.messages().iter().map(|m| m.text.clone()).collect();
    // Footsteps are calm (`SoundKind::calm`): each pass is said, and the rest goes on.
    assert!(hearing_messages(&rested).len() >= 4, "{said:?}");
    assert_eq!(
        said.last().map(String::as_str),
        Some("You rest for 1 hour.")
    );
}

#[test]
fn hearing_is_part_of_the_state_and_replays_reproduce_it() {
    let (w, loaded) = replays_and_saves(world_at("closet"), "wait*14 rest:1h open:N close:N wait");
    assert!(!w.state.recent_sounds.is_empty());
    // A save loaded perceives the same sounds.
    assert_eq!(loaded.perception().sounds(), w.perception().sounds());
}

#[test]
fn doors_are_heard_by_creatures() {
    let mut w = rat_outside(16);
    let door = Pos::new(13, 2);
    w.make_noise(w.player_id(), Act::OpenDoor(door));
    let opened = |h: &Heard| h.kind == SoundKind::DoorOpened && h.source == door;
    assert!(heard(&w, 1).iter().any(opened), "{:?}", heard(&w, 1));
}
